use crate::cancel_hub::{generate_script, provider_directory};
use crate::crypto::new_id;
use crate::date::{days_in_month, month_short_name, Date};
use crate::db::{clear_all_user_data, get_setting, seed_demo_data, set_setting, tx_fingerprint};
use crate::detector::{
    compute_alerts, compute_saved_annual, effective_annual_cost, run_recurring_detection,
};
use crate::http::{Request, Response};
use crate::importer::{
    categorize_transaction, import_csv, import_ofx, normalize_merchant, reapply_rules,
};
use crate::json::Json;
use crate::models::{
    Account, Budget, CategoryRule, GenerateScriptRequest, RecurringItem, SavingsGoal, Transaction,
};
use crate::sqlite::{Db, Val};
use crate::sync::{claim_simplefin_token, run_simplefin_sync, test_plaid_connection};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

pub type SharedDb = Arc<Mutex<Db>>;

pub fn route_api(db_arc: &SharedDb, req: &Request) -> Response {
    let path = req.path.as_str();
    let method = req.method.as_str();

    // Health check
    if method == "GET" && path == "/api/health" {
        return Response::ok(Json::obj(vec![
            ("status", Json::s("ok")),
            ("service", Json::s("orbitmoney")),
            ("version", Json::s(env!("CARGO_PKG_VERSION"))),
        ]));
    }

    let db = match db_arc.lock() {
        Ok(guard) => guard,
        Err(_) => return Response::server_error("Database lock poisoned"),
    };

    let result: Result<Response, String> = (|| match (method, path) {
        ("GET", "/api/dashboard") => handle_dashboard(&db, req),

        ("GET", "/api/accounts") => handle_list_accounts(&db),
        ("POST", "/api/accounts") => handle_create_account(&db, req),

        ("GET", "/api/transactions") => handle_list_transactions(&db, req),
        ("POST", "/api/transactions") => handle_create_transaction(&db, req),

        ("POST", "/api/import/csv") => handle_import(&db, req, false),
        ("POST", "/api/import/ofx") => handle_import(&db, req, true),
        ("GET", "/api/export/transactions.csv") => handle_export_csv(&db),

        ("GET", "/api/recurring") => handle_list_recurring(&db),
        ("POST", "/api/recurring/detect") => {
            let count = run_recurring_detection(&db)?;
            Ok(Response::ok(Json::obj(vec![(
                "detected_count",
                Json::Int(count as i64),
            )])))
        }

        ("GET", "/api/calendar") => handle_calendar(&db, req),

        ("GET", "/api/cancel-hub") => handle_cancel_hub(&db),
        ("POST", "/api/cancel-hub/generate-script") => handle_generate_script(req),

        ("GET", "/api/budgets") => handle_list_budgets(&db, req),
        ("POST", "/api/budgets") => handle_upsert_budget(&db, req),

        ("GET", "/api/rules") => handle_list_rules(&db),
        ("POST", "/api/rules") => handle_create_rule(&db, req),
        ("POST", "/api/rules/apply") => {
            let updated = reapply_rules(&db)?;
            let detected = run_recurring_detection(&db)?;
            Ok(Response::ok(Json::obj(vec![
                ("updated_transactions", Json::Int(updated as i64)),
                ("detected_recurring", Json::Int(detected as i64)),
            ])))
        }

        ("GET", "/api/goals") => handle_list_goals(&db),
        ("POST", "/api/goals") => handle_create_goal(&db, req),

        ("GET", "/api/networth/history") => handle_networth_history(&db),

        ("GET", "/api/sync/config") => handle_get_sync_config(&db),
        ("POST", "/api/sync/settings") => handle_update_settings(&db, req),
        ("POST", "/api/sync/simplefin/claim") => handle_simplefin_claim(&db, req),
        ("POST", "/api/sync/simplefin/run") => run_simplefin_sync(&db).map(Response::ok),
        ("POST", "/api/sync/plaid/test") => test_plaid_connection(&db).map(Response::ok),

        ("POST", "/api/demo/load") => {
            seed_demo_data(&db)?;
            Ok(Response::ok(Json::obj(vec![("loaded", Json::Bool(true))])))
        }
        ("POST", "/api/demo/clear") => {
            clear_all_user_data(&db)?;
            Ok(Response::ok(Json::obj(vec![("cleared", Json::Bool(true))])))
        }

        _ => {
            // Parameterized routes
            if let Some(id) = path.strip_prefix("/api/accounts/") {
                match method {
                    "PATCH" | "PUT" => handle_update_account(&db, id, req),
                    "DELETE" => handle_delete_by_id(&db, "accounts", id),
                    _ => Ok(Response::method_not_allowed("Method not allowed")),
                }
            } else if let Some(id) = path.strip_prefix("/api/transactions/") {
                match method {
                    "PATCH" | "PUT" => handle_update_transaction(&db, id, req),
                    "DELETE" => handle_delete_by_id(&db, "transactions", id),
                    _ => Ok(Response::method_not_allowed("Method not allowed")),
                }
            } else if let Some(id) = path.strip_prefix("/api/recurring/") {
                match method {
                    "PATCH" | "PUT" => handle_update_recurring(&db, id, req),
                    "DELETE" => handle_delete_by_id(&db, "recurring_items", id),
                    _ => Ok(Response::method_not_allowed("Method not allowed")),
                }
            } else if let Some(id) = path.strip_prefix("/api/budgets/") {
                match method {
                    "DELETE" => handle_delete_by_id(&db, "budgets", id),
                    _ => Ok(Response::method_not_allowed("Method not allowed")),
                }
            } else if let Some(id) = path.strip_prefix("/api/rules/") {
                match method {
                    "DELETE" => handle_delete_by_id(&db, "category_rules", id),
                    _ => Ok(Response::method_not_allowed("Method not allowed")),
                }
            } else if let Some(id) = path.strip_prefix("/api/goals/") {
                match method {
                    "PATCH" | "PUT" => handle_update_goal(&db, id, req),
                    "DELETE" => handle_delete_by_id(&db, "savings_goals", id),
                    _ => Ok(Response::method_not_allowed("Method not allowed")),
                }
            } else {
                Ok(Response::not_found("API endpoint not found"))
            }
        }
    })();

    match result {
        Ok(resp) => resp,
        Err(msg) => Response::bad_request(msg),
    }
}

fn load_accounts(db: &Db) -> Result<Vec<Account>, String> {
    db.query_map(
        "SELECT id, name, institution, account_type, balance_cents, currency, mask, sync_source, external_id, updated_at
         FROM accounts ORDER BY account_type, name",
        &[],
        |r| Account {
            id: r.get_str(0),
            name: r.get_str(1),
            institution: r.get_str(2),
            account_type: r.get_str(3),
            balance_cents: r.get_i64(4),
            currency: r.get_str(5),
            mask: r.get_opt_str(6),
            sync_source: r.get_str(7),
            external_id: r.get_opt_str(8),
            updated_at: r.get_str(9),
        },
    )
}

fn load_recurring(db: &Db) -> Result<Vec<RecurringItem>, String> {
    db.query_map(
        "SELECT id, merchant, category, cadence, avg_amount_cents, last_amount_cents, prev_amount_cents,
                price_hike_cents, price_hike_pct, last_date, next_expected_date, annual_cost_cents,
                confidence, occurrences, status, saved_annual_cents, provider_slug, is_income, duplicate_group
         FROM recurring_items
         ORDER BY CASE status WHEN 'active' THEN 0 WHEN 'negotiated' THEN 1 WHEN 'canceled' THEN 2 ELSE 3 END,
                  is_income ASC, price_hike_cents DESC, annual_cost_cents DESC",
        &[],
        |r| RecurringItem {
            id: r.get_str(0),
            merchant: r.get_str(1),
            category: r.get_str(2),
            cadence: r.get_str(3),
            avg_amount_cents: r.get_i64(4),
            last_amount_cents: r.get_i64(5),
            prev_amount_cents: r.get_opt_i64(6),
            price_hike_cents: r.get_i64(7),
            price_hike_pct: r.get_f64(8),
            last_date: r.get_str(9),
            next_expected_date: r.get_str(10),
            annual_cost_cents: r.get_i64(11),
            confidence: r.get_f64(12),
            occurrences: r.get_i64(13),
            status: r.get_str(14),
            saved_annual_cents: r.get_i64(15),
            provider_slug: r.get_opt_str(16),
            is_income: r.get_bool(17),
            duplicate_group: r.get_opt_str(18),
        },
    )
}

fn handle_dashboard(db: &Db, req: &Request) -> Result<Response, String> {
    let today = Date::today_utc();
    let target_ym = req
        .query_param("month")
        .filter(|s| s.len() == 7)
        .map(|s| s.to_string())
        .unwrap_or_else(|| today.format_ym());

    let accounts = load_accounts(db)?;
    let mut assets_cents = 0i64;
    let mut liabilities_cents = 0i64;
    let mut checking_cash_cents = 0i64;
    for a in &accounts {
        if a.balance_cents >= 0 {
            assets_cents = assets_cents.saturating_add(a.balance_cents);
        } else {
            liabilities_cents = liabilities_cents.saturating_add(a.balance_cents.saturating_abs());
        }
        if a.account_type == "checking" {
            checking_cash_cents = checking_cash_cents.saturating_add(a.balance_cents);
        }
    }
    let net_worth_cents = assets_cents.saturating_sub(liabilities_cents);

    let like_ym = format!("{}%", target_ym);
    let month_income_cents = db
        .query_one(
            "SELECT COALESCE(SUM(amount_cents), 0) FROM transactions WHERE date LIKE ?1 AND amount_cents > 0",
            &[Val::from(&like_ym)],
            |r| r.get_i64(0),
        )?
        .unwrap_or(0);
    let month_spend_cents = db
        .query_one(
            "SELECT COALESCE(SUM(ABS(amount_cents)), 0) FROM transactions WHERE date LIKE ?1 AND amount_cents < 0",
            &[Val::from(&like_ym)],
            |r| r.get_i64(0),
        )?
        .unwrap_or(0);
    let month_budget_total_cents = db
        .query_one(
            "SELECT COALESCE(SUM(monthly_limit_cents), 0) FROM budgets",
            &[],
            |r| r.get_i64(0),
        )?
        .unwrap_or(0);

    // Category breakdown for current month
    let cat_rows = db.query_map(
        "SELECT category, SUM(ABS(amount_cents)), COUNT(*) FROM transactions
         WHERE date LIKE ?1 AND amount_cents < 0
         GROUP BY category ORDER BY SUM(ABS(amount_cents)) DESC",
        &[Val::from(&like_ym)],
        |r| (r.get_str(0), r.get_i64(1), r.get_i64(2)),
    )?;
    let cat_json: Vec<Json> = cat_rows
        .into_iter()
        .map(|(cat, amt, cnt)| {
            let pct = if month_spend_cents > 0 {
                ((amt as f64 / month_spend_cents as f64) * 1000.0).round() / 10.0
            } else {
                0.0
            };
            Json::obj(vec![
                ("category", Json::s(cat)),
                ("amount_cents", Json::Int(amt)),
                ("pct", Json::Float(pct)),
                ("tx_count", Json::Int(cnt)),
            ])
        })
        .collect();

    // 6-month cash flow trend
    let mut trend = Vec::new();
    for m_ago in (0..6).rev() {
        let md = today.add_months(-m_ago);
        let ym = md.format_ym();
        let pat = format!("{}%", ym);
        let inc = db
            .query_one(
                "SELECT COALESCE(SUM(amount_cents), 0) FROM transactions WHERE date LIKE ?1 AND amount_cents > 0",
                &[Val::from(&pat)],
                |r| r.get_i64(0),
            )?
            .unwrap_or(0);
        let spd = db
            .query_one(
                "SELECT COALESCE(SUM(ABS(amount_cents)), 0) FROM transactions WHERE date LIKE ?1 AND amount_cents < 0",
                &[Val::from(&pat)],
                |r| r.get_i64(0),
            )?
            .unwrap_or(0);
        trend.push(Json::obj(vec![
            ("month", Json::s(ym)),
            ("label", Json::s(month_short_name(md.month))),
            ("income_cents", Json::Int(inc)),
            ("spend_cents", Json::Int(spd)),
            ("net_cents", Json::Int(inc - spd)),
        ]));
    }

    let recurring = load_recurring(db)?;
    let active_bills: Vec<&RecurringItem> = recurring
        .iter()
        .filter(|r| !r.is_income && (r.status == "active" || r.status == "negotiated"))
        .collect();
    let annual_recurring_cents: i64 = active_bills
        .iter()
        .map(|r| effective_annual_cost(r.annual_cost_cents, &r.status, r.saved_annual_cents))
        .fold(0i64, i64::saturating_add);
    let monthly_recurring_cents = annual_recurring_cents / 12;
    let total_saved_annual_cents: i64 = recurring
        .iter()
        .map(|r| r.saved_annual_cents)
        .fold(0i64, i64::saturating_add);

    let mut upcoming: Vec<&RecurringItem> = active_bills.clone();
    upcoming.sort_by(|a, b| a.next_expected_date.cmp(&b.next_expected_date));
    let upcoming_json: Vec<Json> = upcoming.into_iter().take(6).map(|r| r.to_json()).collect();

    let alerts = compute_alerts(db, &recurring);
    let alerts_json: Vec<Json> = alerts.into_iter().map(|a| a.to_json()).collect();

    let recent_txs = db.query_map(
        "SELECT t.id, t.account_id, a.name, t.date, t.merchant, t.raw_description, t.amount_cents,
                t.category, t.is_recurring, t.recurring_id, t.pending, t.notes, t.fingerprint, t.created_at
         FROM transactions t
         LEFT JOIN accounts a ON a.id = t.account_id
         ORDER BY t.date DESC, t.created_at DESC LIMIT 8",
        &[],
        map_tx_row,
    )?;

    let month_label = Date::parse_ymd(&format!("{}-01", target_ym))
        .map(|d| format!("{} {}", d.month_long(), d.year))
        .unwrap_or_else(|| target_ym.clone());

    Ok(Response::ok(Json::obj(vec![
        ("net_worth_cents", Json::Int(net_worth_cents)),
        ("assets_cents", Json::Int(assets_cents)),
        ("liabilities_cents", Json::Int(liabilities_cents)),
        ("checking_cash_cents", Json::Int(checking_cash_cents)),
        ("month", Json::s(target_ym)),
        ("month_label", Json::s(month_label)),
        ("month_income_cents", Json::Int(month_income_cents)),
        ("month_spend_cents", Json::Int(month_spend_cents)),
        (
            "month_net_cents",
            Json::Int(month_income_cents - month_spend_cents),
        ),
        (
            "month_budget_total_cents",
            Json::Int(month_budget_total_cents),
        ),
        (
            "active_subscriptions_count",
            Json::Int(active_bills.len() as i64),
        ),
        (
            "monthly_recurring_cents",
            Json::Int(monthly_recurring_cents),
        ),
        ("annual_recurring_cents", Json::Int(annual_recurring_cents)),
        (
            "total_saved_annual_cents",
            Json::Int(total_saved_annual_cents),
        ),
        ("alerts", Json::arr(alerts_json)),
        ("upcoming_bills", Json::arr(upcoming_json)),
        ("category_breakdown", Json::arr(cat_json)),
        ("monthly_trend", Json::arr(trend)),
        (
            "recent_transactions",
            Json::arr(recent_txs.into_iter().map(|t| t.to_json()).collect()),
        ),
        ("has_data", Json::Bool(!accounts.is_empty())),
    ])))
}

fn map_tx_row(r: &crate::sqlite::Row) -> Transaction {
    Transaction {
        id: r.get_str(0),
        account_id: r.get_str(1),
        account_name: r.get_opt_str(2),
        date: r.get_str(3),
        merchant: r.get_str(4),
        raw_description: r.get_str(5),
        amount_cents: r.get_i64(6),
        category: r.get_str(7),
        is_recurring: r.get_bool(8),
        recurring_id: r.get_opt_str(9),
        pending: r.get_bool(10),
        notes: r.get_opt_str(11),
        fingerprint: r.get_str(12),
        created_at: r.get_str(13),
    }
}

fn handle_list_accounts(db: &Db) -> Result<Response, String> {
    let accounts = load_accounts(db)?;
    Ok(Response::ok(Json::obj(vec![(
        "accounts",
        Json::arr(accounts.into_iter().map(|a| a.to_json()).collect()),
    )])))
}

fn handle_create_account(db: &Db, req: &Request) -> Result<Response, String> {
    let body = req.json_body()?;
    let name = body
        .get_str("name")
        .filter(|s| !s.trim().is_empty())
        .ok_or("Account name is required")?;
    let institution = body
        .get_str("institution")
        .unwrap_or_else(|| "Manual".into());
    let account_type = body
        .get_str("account_type")
        .unwrap_or_else(|| "checking".into());
    let balance_cents = body.get_i64("balance_cents").unwrap_or(0);
    let mask = body.get_str("mask").filter(|s| !s.trim().is_empty());
    let id = new_id("acc");
    let now_ts = Date::now_iso8601();

    db.execute(
        "INSERT INTO accounts (id, name, institution, account_type, balance_cents, currency, mask, sync_source, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, 'USD', ?6, 'manual', ?7)",
        &[
            Val::from(&id),
            Val::from(&name),
            Val::from(&institution),
            Val::from(&account_type),
            Val::from(balance_cents),
            Val::from(mask),
            Val::from(&now_ts),
        ],
    )?;
    update_current_networth_snapshot(db)?;
    Ok(Response::created(Json::obj(vec![("id", Json::s(id))])))
}

fn handle_update_account(db: &Db, id: &str, req: &Request) -> Result<Response, String> {
    let body = req.json_body()?;
    let now_ts = Date::now_iso8601();
    if let Some(bal) = body.get_i64("balance_cents") {
        db.execute(
            "UPDATE accounts SET balance_cents = ?1, updated_at = ?2 WHERE id = ?3",
            &[Val::from(bal), Val::from(&now_ts), Val::from(id)],
        )?;
    }
    if let Some(name) = body.get_str("name") {
        db.execute(
            "UPDATE accounts SET name = ?1, updated_at = ?2 WHERE id = ?3",
            &[Val::from(name), Val::from(&now_ts), Val::from(id)],
        )?;
    }
    update_current_networth_snapshot(db)?;
    Ok(Response::ok(Json::obj(vec![("updated", Json::Bool(true))])))
}

fn handle_list_transactions(db: &Db, req: &Request) -> Result<Response, String> {
    let search = req.query_param("q").unwrap_or("").trim().to_lowercase();
    let category = req.query_param("category").unwrap_or("").trim().to_string();
    let account_id = req
        .query_param("account_id")
        .unwrap_or("")
        .trim()
        .to_string();
    let limit = req
        .query_param("limit")
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(200)
        .clamp(1, 1000);

    let mut sql = String::from(
        "SELECT t.id, t.account_id, a.name, t.date, t.merchant, t.raw_description, t.amount_cents,
                t.category, t.is_recurring, t.recurring_id, t.pending, t.notes, t.fingerprint, t.created_at
         FROM transactions t
         LEFT JOIN accounts a ON a.id = t.account_id
         WHERE 1=1",
    );
    let mut vals: Vec<Val> = Vec::new();
    let mut idx = 1;

    if !search.is_empty() {
        sql.push_str(&format!(
            " AND (LOWER(t.merchant) LIKE ?{} OR LOWER(t.raw_description) LIKE ?{} OR LOWER(t.category) LIKE ?{})",
            idx, idx, idx
        ));
        vals.push(Val::from(format!("%{}%", search)));
        idx += 1;
    }
    if !category.is_empty() && category != "All" {
        sql.push_str(&format!(" AND t.category = ?{}", idx));
        vals.push(Val::from(category));
        idx += 1;
    }
    if !account_id.is_empty() && account_id != "All" {
        sql.push_str(&format!(" AND t.account_id = ?{}", idx));
        vals.push(Val::from(account_id));
        idx += 1;
    }
    sql.push_str(&format!(
        " ORDER BY t.date DESC, t.created_at DESC LIMIT ?{}",
        idx
    ));
    vals.push(Val::from(limit));

    let txs = db.query_map(&sql, &vals, map_tx_row)?;
    Ok(Response::ok(Json::obj(vec![
        ("count", Json::Int(txs.len() as i64)),
        (
            "transactions",
            Json::arr(txs.into_iter().map(|t| t.to_json()).collect()),
        ),
    ])))
}

fn handle_create_transaction(db: &Db, req: &Request) -> Result<Response, String> {
    let body = req.json_body()?;
    let account_id = body
        .get_str("account_id")
        .or_else(|| {
            db.query_one("SELECT id FROM accounts LIMIT 1", &[], |r| r.get_str(0))
                .ok()
                .flatten()
        })
        .ok_or("No account found. Create an account first.")?;
    let raw_desc = body
        .get_str("merchant")
        .filter(|s| !s.trim().is_empty())
        .ok_or("Merchant/description is required")?;
    let date = body
        .get_str("date")
        .and_then(|s| Date::parse_flexible(&s))
        .unwrap_or_else(Date::today_utc)
        .format_ymd();
    let amount_cents = body
        .get_i64("amount_cents")
        .ok_or("amount_cents is required")?;
    let merchant = normalize_merchant(&raw_desc);
    let category = body
        .get_str("category")
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| categorize_transaction(db, &merchant, &raw_desc, amount_cents));
    let notes = body.get_str("notes").filter(|s| !s.trim().is_empty());
    let id = new_id("tx");
    let now_ts = Date::now_iso8601();
    let fp = tx_fingerprint(&account_id, &date, amount_cents, &merchant, &id);

    db.execute(
        "INSERT INTO transactions
         (id, account_id, date, merchant, raw_description, amount_cents, category, is_recurring, pending, notes, fingerprint, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, 0, ?8, ?9, ?10)",
        &[
            Val::from(&id),
            Val::from(&account_id),
            Val::from(&date),
            Val::from(&merchant),
            Val::from(&raw_desc),
            Val::from(amount_cents),
            Val::from(&category),
            Val::from(notes),
            Val::from(&fp),
            Val::from(&now_ts),
        ],
    )?;

    let _ = run_recurring_detection(db);
    Ok(Response::created(Json::obj(vec![("id", Json::s(id))])))
}

fn handle_update_transaction(db: &Db, id: &str, req: &Request) -> Result<Response, String> {
    let body = req.json_body()?;
    if let Some(cat) = body.get_str("category") {
        db.execute(
            "UPDATE transactions SET category = ?1 WHERE id = ?2",
            &[Val::from(cat), Val::from(id)],
        )?;
    }
    if let Some(merchant) = body.get_str("merchant") {
        db.execute(
            "UPDATE transactions SET merchant = ?1 WHERE id = ?2",
            &[Val::from(merchant), Val::from(id)],
        )?;
    }
    if let Some(notes) = body.get_str("notes") {
        db.execute(
            "UPDATE transactions SET notes = ?1 WHERE id = ?2",
            &[Val::from(notes), Val::from(id)],
        )?;
    }
    Ok(Response::ok(Json::obj(vec![("updated", Json::Bool(true))])))
}

fn handle_import(db: &Db, req: &Request, is_ofx: bool) -> Result<Response, String> {
    let body = req.json_body()?;
    let content = body
        .get_str("content")
        .filter(|s| !s.trim().is_empty())
        .ok_or("File content is empty")?;

    let account_id = match body.get_str("account_id").filter(|s| !s.trim().is_empty()) {
        Some(aid) => aid,
        None => {
            if let Some(existing) =
                db.query_one("SELECT id FROM accounts LIMIT 1", &[], |r| r.get_str(0))?
            {
                existing
            } else {
                let id = new_id("acc");
                db.execute(
                    "INSERT INTO accounts (id, name, institution, account_type, balance_cents, currency, sync_source, updated_at)
                     VALUES (?1, 'Imported Account', 'Statement Import', 'checking', 0, 'USD', 'import', ?2)",
                    &[Val::from(&id), Val::from(Date::now_iso8601())],
                )?;
                id
            }
        }
    };

    let summary = if is_ofx {
        import_ofx(db, &account_id, &content)?
    } else {
        import_csv(db, &account_id, &content)?
    };

    Ok(Response::ok(Json::obj(vec![
        ("imported_count", Json::Int(summary.imported_count as i64)),
        ("duplicate_count", Json::Int(summary.duplicate_count as i64)),
        ("skipped_count", Json::Int(summary.skipped_count as i64)),
        (
            "detected_recurring_count",
            Json::Int(summary.detected_recurring_count as i64),
        ),
        (
            "errors",
            Json::arr(summary.errors.into_iter().map(Json::s).collect()),
        ),
    ])))
}

/// Escapes a CSV text cell and neutralizes spreadsheet formula injection (OWASP CSV Injection).
pub fn csv_escape_safe(s: &str) -> String {
    let needs_prefix = matches!(s.chars().next(), Some('=' | '+' | '-' | '@' | '\t' | '\r'));
    let safe = if needs_prefix {
        format!("'{}", s)
    } else {
        s.to_string()
    };
    format!("\"{}\"", safe.replace('"', "\"\""))
}

fn handle_export_csv(db: &Db) -> Result<Response, String> {
    let rows = db.query_map(
        "SELECT t.date, COALESCE(a.name, ''), t.merchant, t.category, t.amount_cents, t.raw_description
         FROM transactions t LEFT JOIN accounts a ON a.id = t.account_id
         ORDER BY t.date DESC",
        &[],
        |r| {
            (
                r.get_str(0),
                r.get_str(1),
                r.get_str(2),
                r.get_str(3),
                r.get_i64(4),
                r.get_str(5),
            )
        },
    )?;

    let mut out = String::from("Date,Account,Merchant,Category,Amount,Raw Description\n");
    for (d, acc, m, cat, amt, raw) in rows {
        let sign = if amt < 0 { "-" } else { "" };
        let abs = amt.saturating_abs();
        out.push_str(&format!(
            "{},{},{},{},{}{}.{:02},{}\n",
            d,
            csv_escape_safe(&acc),
            csv_escape_safe(&m),
            csv_escape_safe(&cat),
            sign,
            abs / 100,
            abs % 100,
            csv_escape_safe(&raw)
        ));
    }

    Ok(
        Response::text(200, "text/csv; charset=utf-8", out).with_header(
            "Content-Disposition",
            "attachment; filename=\"orbitmoney-transactions.csv\"",
        ),
    )
}

fn handle_list_recurring(db: &Db) -> Result<Response, String> {
    let items = load_recurring(db)?;
    let active_annual: i64 = items
        .iter()
        .filter(|i| !i.is_income && (i.status == "active" || i.status == "negotiated"))
        .map(|i| effective_annual_cost(i.annual_cost_cents, &i.status, i.saved_annual_cents))
        .fold(0i64, i64::saturating_add);
    let total_saved: i64 = items
        .iter()
        .map(|i| i.saved_annual_cents)
        .fold(0i64, i64::saturating_add);
    let hike_count = items
        .iter()
        .filter(|i| !i.is_income && i.status == "active" && i.price_hike_cents > 0)
        .count() as i64;

    Ok(Response::ok(Json::obj(vec![
        (
            "items",
            Json::arr(items.into_iter().map(|i| i.to_json()).collect()),
        ),
        ("annual_recurring_cents", Json::Int(active_annual)),
        ("monthly_recurring_cents", Json::Int(active_annual / 12)),
        ("total_saved_annual_cents", Json::Int(total_saved)),
        ("price_hike_count", Json::Int(hike_count)),
    ])))
}

fn handle_update_recurring(db: &Db, id: &str, req: &Request) -> Result<Response, String> {
    let body = req.json_body()?;
    let existing = db.query_one(
        "SELECT annual_cost_cents, status FROM recurring_items WHERE id = ?1",
        &[Val::from(id)],
        |r| (r.get_i64(0), r.get_str(1)),
    )?;
    let (annual_cost, current_status) = existing.ok_or("Recurring item not found")?;

    if let Some(status) = body.get_str("status") {
        if !matches!(
            status.as_str(),
            "active" | "canceled" | "negotiated" | "ignored"
        ) {
            return Err("Invalid status. Must be active, canceled, negotiated, or ignored.".into());
        }
        let saved = compute_saved_annual(annual_cost, &status, body.get_i64("saved_annual_cents"));
        db.execute(
            "UPDATE recurring_items SET status = ?1, saved_annual_cents = ?2 WHERE id = ?3",
            &[Val::from(status), Val::from(saved), Val::from(id)],
        )?;
    } else if let Some(saved) = body.get_i64("saved_annual_cents") {
        let clamped = compute_saved_annual(annual_cost, &current_status, Some(saved));
        db.execute(
            "UPDATE recurring_items SET saved_annual_cents = ?1 WHERE id = ?2",
            &[Val::from(clamped), Val::from(id)],
        )?;
    }

    if let Some(cat) = body.get_str("category") {
        db.execute(
            "UPDATE recurring_items SET category = ?1 WHERE id = ?2",
            &[Val::from(cat), Val::from(id)],
        )?;
    }

    Ok(Response::ok(Json::obj(vec![("updated", Json::Bool(true))])))
}

fn handle_calendar(db: &Db, req: &Request) -> Result<Response, String> {
    let today = Date::today_utc();
    let month_str = req
        .query_param("month")
        .filter(|s| s.len() == 7)
        .map(|s| s.to_string())
        .unwrap_or_else(|| today.format_ym());

    let first_day = Date::parse_ymd(&format!("{}-01", month_str))
        .unwrap_or(Date::new(today.year, today.month, 1).unwrap());
    let dim = days_in_month(first_day.year, first_day.month);
    let last_day = Date::new(first_day.year, first_day.month, dim).unwrap();

    let recurring = load_recurring(db)?;
    let active: Vec<&RecurringItem> = recurring
        .iter()
        .filter(|r| r.status == "active" || r.status == "negotiated")
        .collect();

    // Project occurrences across [first_day ..= last_day] AND 60-day cash-flow horizon
    let forecast_end = today.add_days(60);
    let mut cal_events: Vec<Json> = Vec::new();
    let mut total_bills = 0i64;
    let mut total_income = 0i64;

    let mut daily_deltas: BTreeMap<String, (i64, Vec<String>)> = BTreeMap::new();

    for item in &active {
        let Some(anchor) = Date::parse_ymd(&item.last_date) else {
            continue;
        };
        let mut cursor = anchor;
        // Walk backwards if needed so we cover past/current month start
        let window_start = if first_day < today { first_day } else { today };
        let window_end = if last_day > forecast_end {
            last_day
        } else {
            forecast_end
        };

        let mut guard = 0;
        while cursor > window_start && guard < 40 {
            let prev = step_cadence(cursor, &item.cadence, -1);
            if prev < window_start {
                break;
            }
            cursor = prev;
            guard += 1;
        }
        guard = 0;
        while cursor <= window_end && guard < 120 {
            if cursor >= first_day && cursor <= last_day {
                if item.is_income {
                    total_income += item.last_amount_cents;
                } else {
                    total_bills += item.last_amount_cents;
                }
                cal_events.push(Json::obj(vec![
                    ("date", Json::s(cursor.format_ymd())),
                    ("merchant", Json::s(&item.merchant)),
                    ("category", Json::s(&item.category)),
                    ("amount_cents", Json::Int(item.last_amount_cents)),
                    ("is_income", Json::Bool(item.is_income)),
                    ("status", Json::s(&item.status)),
                    ("recurring_id", Json::s(&item.id)),
                ]));
            }
            if cursor >= today && cursor <= forecast_end {
                let key = cursor.format_ymd();
                let entry = daily_deltas.entry(key).or_insert((0, Vec::new()));
                if item.is_income {
                    entry.0 += item.last_amount_cents;
                    entry.1.push(format!(
                        "+{} (${:.0})",
                        item.merchant,
                        item.last_amount_cents as f64 / 100.0
                    ));
                } else {
                    entry.0 -= item.last_amount_cents;
                    entry.1.push(format!(
                        "-{} (${:.0})",
                        item.merchant,
                        item.last_amount_cents as f64 / 100.0
                    ));
                }
            }
            cursor = step_cadence(cursor, &item.cadence, 1);
            guard += 1;
        }
    }

    let starting_cash = db
        .query_one(
            "SELECT COALESCE(SUM(balance_cents), 0) FROM accounts WHERE account_type = 'checking'",
            &[],
            |r| r.get_i64(0),
        )?
        .unwrap_or(0);

    let mut running = starting_cash;
    let mut lowest_bal = starting_cash;
    let mut lowest_date = today.format_ymd();
    let mut forecast_json = Vec::new();

    for offset in 0..=60 {
        let d = today.add_days(offset);
        let key = d.format_ymd();
        let (delta, evs) = daily_deltas.remove(&key).unwrap_or((0, Vec::new()));
        running += delta;
        if running < lowest_bal {
            lowest_bal = running;
            lowest_date = key.clone();
        }
        forecast_json.push(Json::obj(vec![
            ("date", Json::s(key)),
            ("projected_balance_cents", Json::Int(running)),
            ("delta_cents", Json::Int(delta)),
            ("events", Json::arr(evs.into_iter().map(Json::s).collect())),
        ]));
    }

    Ok(Response::ok(Json::obj(vec![
        ("month", Json::s(month_str)),
        (
            "month_label",
            Json::s(format!("{} {}", first_day.month_long(), first_day.year)),
        ),
        ("days_in_month", Json::Int(dim as i64)),
        ("events", Json::arr(cal_events)),
        ("total_upcoming_bills_cents", Json::Int(total_bills)),
        ("total_upcoming_income_cents", Json::Int(total_income)),
        ("starting_cash_cents", Json::Int(starting_cash)),
        ("forecast", Json::arr(forecast_json)),
        ("lowest_balance_cents", Json::Int(lowest_bal)),
        ("lowest_balance_date", Json::s(lowest_date)),
    ])))
}

fn step_cadence(d: Date, cadence: &str, dir: i32) -> Date {
    match cadence {
        "weekly" => d.add_days(7 * dir as i64),
        "biweekly" => d.add_days(14 * dir as i64),
        "quarterly" => d.add_months(3 * dir),
        "annual" => d.add_months(12 * dir),
        _ => d.add_months(dir),
    }
}

fn handle_cancel_hub(db: &Db) -> Result<Response, String> {
    let providers = provider_directory();
    let recurring = load_recurring(db)?;
    let total_saved: i64 = recurring.iter().map(|r| r.saved_annual_cents).sum();
    let active_subs: Vec<Json> = recurring
        .into_iter()
        .filter(|r| !r.is_income)
        .map(|r| r.to_json())
        .collect();

    Ok(Response::ok(Json::obj(vec![
        (
            "providers",
            Json::arr(providers.into_iter().map(|p| p.to_json()).collect()),
        ),
        ("subscriptions", Json::arr(active_subs)),
        ("total_saved_annual_cents", Json::Int(total_saved)),
    ])))
}

fn handle_generate_script(req: &Request) -> Result<Response, String> {
    let body = req.json_body()?;
    let provider_name = body
        .get_str("provider_name")
        .filter(|s| !s.trim().is_empty())
        .ok_or("provider_name is required")?;
    let mode = body
        .get_str("mode")
        .unwrap_or_else(|| "cancel_email".into());

    let gen_req = GenerateScriptRequest {
        provider_name,
        mode,
        customer_name: body.get_str("customer_name"),
        account_email: body.get_str("account_email"),
        current_monthly_cents: body.get_i64("current_monthly_cents"),
        previous_monthly_cents: body.get_i64("previous_monthly_cents"),
        competitor_offer: body.get_str("competitor_offer"),
        reason: body.get_str("reason"),
    };
    let resp = generate_script(&gen_req);
    Ok(Response::ok(resp.to_json()))
}

fn handle_list_budgets(db: &Db, req: &Request) -> Result<Response, String> {
    let today = Date::today_utc();
    let ym = req
        .query_param("month")
        .filter(|s| s.len() == 7)
        .map(|s| s.to_string())
        .unwrap_or_else(|| today.format_ym());
    let like_ym = format!("{}%", ym);

    let dim = days_in_month(today.year, today.month) as f64;
    let month_pace_pct = (today.day as f64 / dim) * 100.0;

    let rows = db.query_map(
        "SELECT id, category, monthly_limit_cents FROM budgets ORDER BY category",
        &[],
        |r| (r.get_str(0), r.get_str(1), r.get_i64(2)),
    )?;

    let mut budgets = Vec::new();
    for (id, cat, limit) in rows {
        let spent = db
            .query_one(
                "SELECT COALESCE(SUM(ABS(amount_cents)), 0) FROM transactions
                 WHERE category = ?1 AND date LIKE ?2 AND amount_cents < 0",
                &[Val::from(&cat), Val::from(&like_ym)],
                |r| r.get_i64(0),
            )?
            .unwrap_or(0);
        let pct = if limit > 0 {
            (spent as f64 / limit as f64) * 100.0
        } else {
            0.0
        };
        let pace = if pct > 100.0 {
            "over"
        } else if pct > month_pace_pct + 12.0 {
            "caution"
        } else {
            "on_track"
        };
        budgets.push(Budget {
            id,
            category: cat,
            monthly_limit_cents: limit,
            spent_cents: spent,
            remaining_cents: limit - spent,
            pct_used: pct,
            pace_status: pace.into(),
        });
    }

    Ok(Response::ok(Json::obj(vec![
        ("month", Json::s(ym)),
        (
            "month_pace_pct",
            Json::Float((month_pace_pct * 10.0).round() / 10.0),
        ),
        (
            "budgets",
            Json::arr(budgets.into_iter().map(|b| b.to_json()).collect()),
        ),
    ])))
}

fn handle_upsert_budget(db: &Db, req: &Request) -> Result<Response, String> {
    let body = req.json_body()?;
    let cat = body
        .get_str("category")
        .filter(|s| !s.trim().is_empty())
        .ok_or("Category is required")?;
    let limit = body
        .get_i64("monthly_limit_cents")
        .ok_or("monthly_limit_cents is required")?;
    let id = new_id("bud");
    db.execute(
        "INSERT INTO budgets (id, category, monthly_limit_cents) VALUES (?1, ?2, ?3)
         ON CONFLICT(category) DO UPDATE SET monthly_limit_cents = excluded.monthly_limit_cents",
        &[Val::from(&id), Val::from(&cat), Val::from(limit.max(0))],
    )?;
    Ok(Response::ok(Json::obj(vec![("saved", Json::Bool(true))])))
}

fn handle_list_rules(db: &Db) -> Result<Response, String> {
    let rules = db.query_map(
        "SELECT id, pattern, category, priority FROM category_rules ORDER BY priority ASC, category ASC",
        &[],
        |r| CategoryRule {
            id: r.get_str(0),
            pattern: r.get_str(1),
            category: r.get_str(2),
            priority: r.get_i64(3),
        },
    )?;
    Ok(Response::ok(Json::obj(vec![(
        "rules",
        Json::arr(rules.into_iter().map(|r| r.to_json()).collect()),
    )])))
}

fn handle_create_rule(db: &Db, req: &Request) -> Result<Response, String> {
    let body = req.json_body()?;
    let pattern = body
        .get_str("pattern")
        .filter(|s| !s.trim().is_empty())
        .ok_or("Pattern is required")?;
    let category = body
        .get_str("category")
        .filter(|s| !s.trim().is_empty())
        .ok_or("Category is required")?;
    let priority = body.get_i64("priority").unwrap_or(10);
    let id = new_id("rule");
    db.execute(
        "INSERT INTO category_rules (id, pattern, category, priority) VALUES (?1, ?2, ?3, ?4)",
        &[
            Val::from(&id),
            Val::from(&pattern),
            Val::from(&category),
            Val::from(priority),
        ],
    )?;
    Ok(Response::created(Json::obj(vec![("id", Json::s(id))])))
}

fn handle_list_goals(db: &Db) -> Result<Response, String> {
    let goals = db.query_map(
        "SELECT id, name, target_cents, current_cents, target_date, monthly_contribution_cents, color
         FROM savings_goals ORDER BY name",
        &[],
        |r| SavingsGoal {
            id: r.get_str(0),
            name: r.get_str(1),
            target_cents: r.get_i64(2),
            current_cents: r.get_i64(3),
            target_date: r.get_opt_str(4),
            monthly_contribution_cents: r.get_i64(5),
            color: r.get_str(6),
        },
    )?;
    Ok(Response::ok(Json::obj(vec![(
        "goals",
        Json::arr(goals.into_iter().map(|g| g.to_json()).collect()),
    )])))
}

fn handle_create_goal(db: &Db, req: &Request) -> Result<Response, String> {
    let body = req.json_body()?;
    let name = body
        .get_str("name")
        .filter(|s| !s.trim().is_empty())
        .ok_or("Goal name is required")?;
    let target = body
        .get_i64("target_cents")
        .ok_or("target_cents is required")?;
    let current = body.get_i64("current_cents").unwrap_or(0);
    let monthly = body.get_i64("monthly_contribution_cents").unwrap_or(0);
    let target_date = body.get_str("target_date").filter(|s| !s.trim().is_empty());
    let color = body.get_str("color").unwrap_or_else(|| "#0d9488".into());
    let id = new_id("goal");

    db.execute(
        "INSERT INTO savings_goals (id, name, target_cents, current_cents, target_date, monthly_contribution_cents, color)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        &[
            Val::from(&id),
            Val::from(&name),
            Val::from(target.max(100)),
            Val::from(current.max(0)),
            Val::from(target_date),
            Val::from(monthly.max(0)),
            Val::from(&color),
        ],
    )?;
    Ok(Response::created(Json::obj(vec![("id", Json::s(id))])))
}

fn handle_update_goal(db: &Db, id: &str, req: &Request) -> Result<Response, String> {
    let body = req.json_body()?;
    if let Some(add) = body.get_i64("add_cents") {
        db.execute(
            "UPDATE savings_goals SET current_cents = MAX(0, current_cents + ?1) WHERE id = ?2",
            &[Val::from(add), Val::from(id)],
        )?;
    }
    if let Some(curr) = body.get_i64("current_cents") {
        db.execute(
            "UPDATE savings_goals SET current_cents = ?1 WHERE id = ?2",
            &[Val::from(curr.max(0)), Val::from(id)],
        )?;
    }
    if let Some(target) = body.get_i64("target_cents") {
        db.execute(
            "UPDATE savings_goals SET target_cents = ?1 WHERE id = ?2",
            &[Val::from(target.max(100)), Val::from(id)],
        )?;
    }
    Ok(Response::ok(Json::obj(vec![("updated", Json::Bool(true))])))
}

fn update_current_networth_snapshot(db: &Db) -> Result<(), String> {
    let accounts = load_accounts(db)?;
    let mut assets = 0i64;
    let mut liab = 0i64;
    for a in accounts {
        if a.balance_cents >= 0 {
            assets = assets.saturating_add(a.balance_cents);
        } else {
            liab = liab.saturating_add(a.balance_cents.saturating_abs());
        }
    }
    let ym = Date::today_utc().format_ym();
    db.execute(
        "INSERT OR REPLACE INTO networth_snapshots (month, assets_cents, liabilities_cents, net_worth_cents)
         VALUES (?1, ?2, ?3, ?4)",
        &[
            Val::from(ym),
            Val::from(assets),
            Val::from(liab),
            Val::from(assets.saturating_sub(liab)),
        ],
    )?;
    Ok(())
}

fn handle_networth_history(db: &Db) -> Result<Response, String> {
    let rows = db.query_map(
        "SELECT month, assets_cents, liabilities_cents, net_worth_cents
         FROM networth_snapshots ORDER BY month ASC",
        &[],
        |r| (r.get_str(0), r.get_i64(1), r.get_i64(2), r.get_i64(3)),
    )?;
    let history: Vec<Json> = rows
        .into_iter()
        .map(|(m, a, l, nw)| {
            let label = Date::parse_ymd(&format!("{}-01", m))
                .map(|d| month_short_name(d.month).to_string())
                .unwrap_or_else(|| m.clone());
            Json::obj(vec![
                ("month", Json::s(m)),
                ("label", Json::s(label)),
                ("assets_cents", Json::Int(a)),
                ("liabilities_cents", Json::Int(l)),
                ("net_worth_cents", Json::Int(nw)),
            ])
        })
        .collect();

    Ok(Response::ok(Json::obj(vec![(
        "history",
        Json::arr(history),
    )])))
}

fn handle_get_sync_config(db: &Db) -> Result<Response, String> {
    let sf_ok = get_setting(db, "simplefin_access_url")
        .map(|s| !s.is_empty())
        .unwrap_or(false);
    let plaid_ok = get_setting(db, "plaid_client_id")
        .filter(|s| !s.is_empty())
        .or_else(|| std::env::var("PLAID_CLIENT_ID").ok())
        .is_some();
    let plaid_env = get_setting(db, "plaid_env").unwrap_or_else(|| "sandbox".into());
    let low_bal = get_setting(db, "low_balance_threshold_cents")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(100_000);

    Ok(Response::ok(Json::obj(vec![
        ("simplefin_configured", Json::Bool(sf_ok)),
        (
            "simplefin_last_sync",
            Json::opt_str(get_setting(db, "simplefin_last_sync")),
        ),
        ("plaid_configured", Json::Bool(plaid_ok)),
        ("plaid_env", Json::s(plaid_env)),
        (
            "plaid_last_sync",
            Json::opt_str(get_setting(db, "plaid_last_sync")),
        ),
        ("low_balance_threshold_cents", Json::Int(low_bal)),
    ])))
}

fn handle_update_settings(db: &Db, req: &Request) -> Result<Response, String> {
    let body = req.json_body()?;
    if let Some(th) = body.get_i64("low_balance_threshold_cents") {
        set_setting(db, "low_balance_threshold_cents", &th.max(0).to_string())?;
    }
    if let Some(cid) = body.get_str("plaid_client_id") {
        if !cid.trim().is_empty() {
            set_setting(db, "plaid_client_id", cid.trim())?;
        }
    }
    if let Some(sec) = body.get_str("plaid_secret") {
        if !sec.trim().is_empty() {
            set_setting(db, "plaid_secret", sec.trim())?;
        }
    }
    if let Some(env) = body.get_str("plaid_env") {
        if matches!(env.as_str(), "sandbox" | "development" | "production") {
            set_setting(db, "plaid_env", &env)?;
        }
    }
    Ok(Response::ok(Json::obj(vec![("saved", Json::Bool(true))])))
}

fn handle_simplefin_claim(db: &Db, req: &Request) -> Result<Response, String> {
    let body = req.json_body()?;
    let token = body
        .get_str("setup_token")
        .ok_or("setup_token is required")?;
    let msg = claim_simplefin_token(db, &token)?;
    Ok(Response::ok(Json::obj(vec![("message", Json::s(msg))])))
}

fn handle_delete_by_id(db: &Db, table: &str, id: &str) -> Result<Response, String> {
    let sql = match table {
        "accounts" => "DELETE FROM accounts WHERE id = ?1",
        "transactions" => "DELETE FROM transactions WHERE id = ?1",
        "recurring_items" => "DELETE FROM recurring_items WHERE id = ?1",
        "budgets" => "DELETE FROM budgets WHERE id = ?1",
        "category_rules" => "DELETE FROM category_rules WHERE id = ?1",
        "savings_goals" => "DELETE FROM savings_goals WHERE id = ?1",
        _ => return Err("Invalid resource table".into()),
    };
    db.execute(sql, &[Val::from(id)])?;
    if table == "accounts" {
        let _ = update_current_networth_snapshot(db);
    }
    Ok(Response::ok(Json::obj(vec![("deleted", Json::Bool(true))])))
}
