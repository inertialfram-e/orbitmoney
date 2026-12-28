use crate::cancel_hub::match_provider_slug;
use crate::crypto::new_id;
use crate::date::Date;
use crate::db::get_setting;
use crate::models::{AlertItem, RecurringItem};
use crate::sqlite::{Db, Val};
use std::collections::BTreeMap;

/// Analyzes transaction history to automatically detect recurring subscriptions,
/// utility bills, paychecks, price hikes, and overlapping/duplicate subscriptions.
pub fn run_recurring_detection(db: &Db) -> Result<usize, String> {
    // Preserve any user-managed status & saved amounts by merchant name
    let existing_meta: BTreeMap<String, (String, String, i64)> = db
        .query_map(
            "SELECT merchant, id, status, saved_annual_cents FROM recurring_items",
            &[],
            |r| (r.get_str(0), (r.get_str(1), r.get_str(2), r.get_i64(3))),
        )?
        .into_iter()
        .collect();

    let txs = db.query_map(
        "SELECT id, date, merchant, amount_cents, category FROM transactions ORDER BY date ASC",
        &[],
        |r| (r.get_str(0), r.get_str(1), r.get_str(2), r.get_i64(3), r.get_str(4)),
    )?;

    // Group by (merchant, is_income)
    let mut grouped: BTreeMap<(String, bool), Vec<(String, Date, i64, String)>> = BTreeMap::new();
    for (id, date_s, merchant, amt, cat) in txs {
        if let Some(d) = Date::parse_ymd(&date_s) {
            let is_income = amt > 0;
            grouped
                .entry((merchant, is_income))
                .or_default()
                .push((id, d, amt.abs(), cat));
        }
    }

    // Clear auto-flag on transactions before re-linking
    db.execute("UPDATE transactions SET is_recurring = 0, recurring_id = NULL", &[])?;

    let mut detected_items: Vec<(RecurringItem, Vec<String>)> = Vec::new();
    let today = Date::today_utc();

    for ((merchant, is_income), entries) in grouped {
        if entries.len() < 2 {
            continue;
        }

        // Collapse same-day multiple entries
        let mut intervals: Vec<i64> = Vec::new();
        for w in entries.windows(2) {
            let gap = w[1].1.days_since(w[0].1);
            if gap > 0 {
                intervals.push(gap);
            }
        }
        if intervals.is_empty() {
            continue;
        }

        intervals.sort();
        let median_gap = intervals[intervals.len() / 2];

        // Classify cadence
        let (cadence, cycle_days, annual_mult): (&str, i64, f64) = if (6..=8).contains(&median_gap) {
            ("weekly", 7, 52.0)
        } else if (12..=17).contains(&median_gap) {
            ("biweekly", 14, 26.0)
        } else if (25..=36).contains(&median_gap) {
            ("monthly", 30, 12.0)
        } else if (80..=100).contains(&median_gap) {
            ("quarterly", 91, 4.0)
        } else if (350..=380).contains(&median_gap) {
            ("annual", 365, 1.0)
        } else {
            continue;
        };

        // Check interval consistency (skip sporadic variable stores like Trader Joe's/Starbucks unless amounts are steady)
        let matching_gaps = intervals
            .iter()
            .filter(|&&g| (g - cycle_days).abs() <= (cycle_days / 4).max(3))
            .count();
        let cadence_ratio = matching_gaps as f64 / intervals.len() as f64;

        let amounts: Vec<i64> = entries.iter().map(|e| e.2).collect();
        let avg_amt = amounts.iter().sum::<i64>() / amounts.len() as i64;
        if avg_amt == 0 {
            continue;
        }
        let max_amt = *amounts.iter().max().unwrap();
        let min_amt = *amounts.iter().min().unwrap();
        let spread = (max_amt - min_amt) as f64 / avg_amt as f64;

        // Require either high cadence consistency AND reasonable amount stability,
        // or a known subscription/bill provider/category.
        let last_cat = entries.last().unwrap().3.clone();
        let known_provider = match_provider_slug(&merchant);
        let is_bill_cat = matches!(
            last_cat.as_str(),
            "Subscriptions" | "Bills & Utilities" | "Housing" | "Insurance" | "Income"
        );

        // Exclude discretionary retail/grocery/dining merchants unless explicitly matched
        // to a known subscription provider (e.g. Amazon Prime). For other non-bill categories
        // (e.g. Auto Loan, Gym), require strict fixed-amount consistency (<= 3% spread).
        let is_discretionary_cat = matches!(last_cat.as_str(), "Groceries" | "Dining" | "Shopping");
        if is_discretionary_cat && known_provider.is_none() {
            continue;
        }
        if !is_bill_cat && known_provider.is_none() && (spread > 0.03 || cadence_ratio < 0.75) {
            continue;
        }
        if cadence_ratio < 0.55 {
            continue;
        }

        let last_entry = entries.last().unwrap();
        let last_amt = last_entry.2;
        let last_date = last_entry.1;

        // Detect price hike by comparing latest charge to earlier baseline (median of prior charges)
        let mut prev_amt: Option<i64> = None;
        let mut hike_cents: i64 = 0;
        let mut hike_pct: f64 = 0.0;
        if !is_income && entries.len() >= 2 {
            // Find the earliest distinct baseline if there was a recent jump
            let earlier: Vec<i64> = entries[..entries.len() - 1].iter().map(|e| e.2).collect();
            let mut sorted_earlier = earlier.clone();
            sorted_earlier.sort();
            let baseline = sorted_earlier[0]; // lowest prior baseline catches multi-month hikes
            let immediate_prev = earlier[earlier.len() - 1];
            let ref_prev = if last_amt == immediate_prev && last_amt > baseline {
                baseline
            } else {
                immediate_prev
            };
            prev_amt = Some(ref_prev);
            let diff = last_amt - ref_prev;
            let pct = if ref_prev > 0 {
                (diff as f64 / ref_prev as f64) * 100.0
            } else {
                0.0
            };
            // Flag genuine price hikes (>= $0.50 AND >= 3% increase) for fixed subscriptions/bills
            if diff >= 50 && pct >= 3.0 && spread < 0.45 {
                hike_cents = diff;
                hike_pct = pct;
            }
        }

        // Compute next expected date >= today
        let mut next_date = advance_date(last_date, cadence);
        let mut guard = 0;
        while next_date < today && guard < 24 {
            next_date = advance_date(next_date, cadence);
            guard += 1;
        }

        let annual_cost = ((last_amt as f64) * annual_mult).round() as i64;
        let confidence = (0.55 + 0.35 * cadence_ratio + if spread < 0.08 { 0.1 } else { 0.0 }).min(0.99);

        let (id, status, saved_annual) = match existing_meta.get(&merchant) {
            Some((eid, st, saved)) => (eid.clone(), st.clone(), *saved),
            None => (new_id("rec"), "active".to_string(), 0),
        };

        let dup_group = detect_duplicate_group(&merchant);

        let item = RecurringItem {
            id,
            merchant,
            category: last_cat,
            cadence: cadence.to_string(),
            avg_amount_cents: avg_amt,
            last_amount_cents: last_amt,
            prev_amount_cents: prev_amt,
            price_hike_cents: hike_cents,
            price_hike_pct: hike_pct,
            last_date: last_date.format_ymd(),
            next_expected_date: next_date.format_ymd(),
            annual_cost_cents: annual_cost,
            confidence,
            occurrences: entries.len() as i64,
            status,
            saved_annual_cents: saved_annual,
            provider_slug: known_provider,
            is_income,
            duplicate_group: dup_group,
        };

        let tx_ids = entries.into_iter().map(|e| e.0).collect();
        detected_items.push((item, tx_ids));
    }

    // Only keep duplicate_group when >= 2 active items share the same overlap group
    let mut group_counts: BTreeMap<String, usize> = BTreeMap::new();
    for (item, _) in &detected_items {
        if item.status == "active" {
            if let Some(g) = &item.duplicate_group {
                *group_counts.entry(g.clone()).or_insert(0) += 1;
            }
        }
    }

    db.execute("DELETE FROM recurring_items", &[])?;
    for (mut item, tx_ids) in detected_items {
        if let Some(g) = &item.duplicate_group {
            if group_counts.get(g).copied().unwrap_or(0) < 2 {
                item.duplicate_group = None;
            }
        }
        db.execute(
            "INSERT INTO recurring_items
             (id, merchant, category, cadence, avg_amount_cents, last_amount_cents, prev_amount_cents,
              price_hike_cents, price_hike_pct, last_date, next_expected_date, annual_cost_cents,
              confidence, occurrences, status, saved_annual_cents, provider_slug, is_income, duplicate_group)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19)",
            &[
                Val::from(&item.id),
                Val::from(&item.merchant),
                Val::from(&item.category),
                Val::from(&item.cadence),
                Val::from(item.avg_amount_cents),
                Val::from(item.last_amount_cents),
                Val::from(item.prev_amount_cents),
                Val::from(item.price_hike_cents),
                Val::from(item.price_hike_pct),
                Val::from(&item.last_date),
                Val::from(&item.next_expected_date),
                Val::from(item.annual_cost_cents),
                Val::from(item.confidence),
                Val::from(item.occurrences),
                Val::from(&item.status),
                Val::from(item.saved_annual_cents),
                Val::from(item.provider_slug.clone()),
                Val::from(item.is_income),
                Val::from(item.duplicate_group.clone()),
            ],
        )?;
        for tid in tx_ids {
            db.execute(
                "UPDATE transactions SET is_recurring = 1, recurring_id = ?1 WHERE id = ?2",
                &[Val::from(&item.id), Val::from(tid)],
            )?;
        }
    }

    let count = db
        .query_one("SELECT COUNT(*) FROM recurring_items", &[], |r| r.get_i64(0))?
        .unwrap_or(0) as usize;
    Ok(count)
}

fn advance_date(d: Date, cadence: &str) -> Date {
    match cadence {
        "weekly" => d.add_days(7),
        "biweekly" => d.add_days(14),
        "monthly" => d.add_months(1),
        "quarterly" => d.add_months(3),
        "annual" => d.add_months(12),
        _ => d.add_months(1),
    }
}

fn detect_duplicate_group(merchant: &str) -> Option<String> {
    let m = merchant.to_lowercase();
    if ["netflix", "hulu", "max", "disney", "peacock", "paramount", "apple tv"]
        .iter()
        .any(|k| m.contains(k))
    {
        return Some("Video Streaming".into());
    }
    if ["icloud", "dropbox", "google one", "onedrive"]
        .iter()
        .any(|k| m.contains(k))
    {
        return Some("Cloud Storage".into());
    }
    if ["spotify", "apple music", "tidal", "youtube music", "sirius"]
        .iter()
        .any(|k| m.contains(k))
    {
        return Some("Music & Audio".into());
    }
    None
}

/// Builds actionable alerts: price hikes, overlapping subscriptions, unusual charges,
/// upcoming renewals within 7 days, and low checking balance.
pub fn compute_alerts(db: &Db, recurring: &[RecurringItem]) -> Vec<AlertItem> {
    let mut alerts = Vec::new();
    let today = Date::today_utc();

    // 1. Price hike alerts
    for item in recurring {
        if item.status == "active" && !item.is_income && item.price_hike_cents > 0 {
            let prev = item.prev_amount_cents.unwrap_or(item.last_amount_cents - item.price_hike_cents);
            alerts.push(AlertItem {
                id: format!("hike-{}", item.id),
                kind: "price_hike".into(),
                severity: "high".into(),
                title: format!("{} increased by +${:.2}/mo", item.merchant, item.price_hike_cents as f64 / 100.0),
                detail: format!(
                    "Jumped from ${:.2} to ${:.2} (+{:.1}%). Open Cancel & Negotiate Hub to lower or cancel.",
                    prev as f64 / 100.0,
                    item.last_amount_cents as f64 / 100.0,
                    item.price_hike_pct
                ),
                amount_cents: Some(item.price_hike_cents * 12),
                action_label: Some("Negotiate / Cancel".into()),
                target_id: Some(item.id.clone()),
            });
        }
    }

    // 2. Overlapping / duplicate subscription alerts
    let mut groups: BTreeMap<String, Vec<&RecurringItem>> = BTreeMap::new();
    for item in recurring {
        if item.status == "active" && !item.is_income {
            if let Some(g) = &item.duplicate_group {
                groups.entry(g.clone()).or_default().push(item);
            }
        }
    }
    for (group, items) in groups {
        if items.len() >= 2 {
            let total_mo: i64 = items.iter().map(|i| i.last_amount_cents).sum();
            let names: Vec<&str> = items.iter().map(|i| i.merchant.as_str()).collect();
            alerts.push(AlertItem {
                id: format!("dup-{}", group.to_lowercase().replace(' ', "-")),
                kind: "duplicate".into(),
                severity: "medium".into(),
                title: format!("{} overlapping {} plans", items.len(), group),
                detail: format!(
                    "{} cost ${:.2}/mo combined (${:.0}/yr). Consolidating could save significantly.",
                    names.join(", "),
                    total_mo as f64 / 100.0,
                    (total_mo * 12) as f64 / 100.0
                ),
                amount_cents: Some(total_mo),
                action_label: Some("Review Plans".into()),
                target_id: None,
            });
        }
    }

    // 3. Unusual / large charge in last 30 days (> 2.5x category average and >= $150)
    let cutoff = today.add_days(-30).format_ymd();
    let unusual = db
        .query_map(
            "SELECT t.id, t.merchant, t.category, ABS(t.amount_cents), t.date,
                    (SELECT AVG(ABS(t2.amount_cents)) FROM transactions t2
                     WHERE t2.category = t.category AND t2.amount_cents < 0 AND t2.id != t.id)
             FROM transactions t
             WHERE t.date >= ?1 AND t.amount_cents <= -15000 AND t.is_recurring = 0
             ORDER BY ABS(t.amount_cents) DESC LIMIT 3",
            &[Val::from(cutoff)],
            |r| (r.get_str(0), r.get_str(1), r.get_str(2), r.get_i64(3), r.get_str(4), r.get_f64(5)),
        )
        .unwrap_or_default();

    for (id, merchant, cat, amt, date, avg) in unusual {
        if avg > 0.0 && (amt as f64) > avg * 2.5 {
            alerts.push(AlertItem {
                id: format!("unusual-{}", id),
                kind: "unusual_charge".into(),
                severity: "medium".into(),
                title: format!("Unusual {} charge: ${:.2}", merchant, amt as f64 / 100.0),
                detail: format!(
                    "On {} — {:.1}× higher than your typical {} transaction (${:.2}).",
                    date,
                    amt as f64 / avg,
                    cat,
                    avg / 100.0
                ),
                amount_cents: Some(amt),
                action_label: Some("Inspect".into()),
                target_id: Some(id),
            });
        }
    }

    // 4. Low checking balance check
    let threshold = get_setting(db, "low_balance_threshold_cents")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(100_000);
    let checking_total: i64 = db
        .query_one(
            "SELECT COALESCE(SUM(balance_cents), 0) FROM accounts WHERE account_type = 'checking'",
            &[],
            |r| r.get_i64(0),
        )
        .ok()
        .flatten()
        .unwrap_or(0);
    let has_checking = db
        .query_one(
            "SELECT COUNT(*) FROM accounts WHERE account_type = 'checking'",
            &[],
            |r| r.get_i64(0),
        )
        .ok()
        .flatten()
        .unwrap_or(0)
        > 0;

    if has_checking && checking_total < threshold {
        alerts.push(AlertItem {
            id: "low-balance".into(),
            kind: "low_balance".into(),
            severity: "high".into(),
            title: format!("Checking balance below ${:.0} threshold", threshold as f64 / 100.0),
            detail: format!(
                "Current checking total is ${:.2}. Check your Bills Calendar for upcoming charges.",
                checking_total as f64 / 100.0
            ),
            amount_cents: Some(checking_total),
            action_label: Some("View Calendar".into()),
            target_id: None,
        });
    }

    alerts
}
