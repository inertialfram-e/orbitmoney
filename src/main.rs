mod api;
mod assets;
mod cancel_hub;
mod crypto;
#[allow(dead_code)]
mod date;
mod db;
mod detector;
#[allow(dead_code)]
mod http;
mod importer;
#[allow(dead_code)]
mod json;
#[allow(dead_code)]
mod models;
mod sqlite;
mod sync;

use api::{route_api, SharedDb};
use std::sync::{Arc, Mutex};

fn main() {
    let host = std::env::var("ORBITMONEY_HOST").unwrap_or_else(|_| "0.0.0.0".into());
    let port = std::env::var("ORBITMONEY_PORT").unwrap_or_else(|_| "8080".into());
    let db_path = std::env::var("ORBITMONEY_DB").unwrap_or_else(|_| "data/orbitmoney.db".into());
    let seed_demo = std::env::var("ORBITMONEY_SEED_DEMO")
        .map(|v| v != "0" && v.to_lowercase() != "false")
        .unwrap_or(true);

    let conn = db::init_db(&db_path).expect("Failed to initialize SQLite database");

    // Seed demo data on first run if database is empty and seeding is enabled
    let tx_count = conn
        .query_one("SELECT COUNT(*) FROM transactions", &[], |r| r.get_i64(0))
        .ok()
        .flatten()
        .unwrap_or(0);
    if tx_count == 0 && seed_demo {
        if let Err(e) = db::seed_demo_data(&conn) {
            eprintln!("Warning: could not seed demo data: {}", e);
        } else {
            println!(
                "Initialized OrbitMoney with 6-month sample dataset (clear anytime in Settings)."
            );
        }
    }

    let shared_db: SharedDb = Arc::new(Mutex::new(conn));
    let addr = format!("{}:{}", host, port);

    if let Err(e) = http::serve(&addr, move |req| {
        if req.path.starts_with("/api/") {
            route_api(&shared_db, &req)
        } else {
            assets::serve_static(&req.path)
        }
    }) {
        eprintln!("Server error: {}", e);
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::date::Date;
    use crate::http::Request;
    use crate::json::Json;
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    fn test_db() -> SharedDb {
        let conn = db::init_db(":memory:").expect("in-memory sqlite failed");
        Arc::new(Mutex::new(conn))
    }

    fn make_req(method: &str, path: &str, body: &str) -> Request {
        Request {
            method: method.into(),
            path: path.into(),
            query: HashMap::new(),
            headers: HashMap::new(),
            body: body.as_bytes().to_vec(),
        }
    }

    #[test]
    fn test_json_roundtrip() {
        let raw =
            r#"{"name":"Netflix","amount":-1799,"tags":["video","hd"],"active":true,"note":null}"#;
        let parsed = Json::parse(raw).unwrap();
        assert_eq!(parsed.get_str("name").unwrap(), "Netflix");
        assert_eq!(parsed.get_i64("amount").unwrap(), -1799);
        assert!(parsed.get("active").unwrap().as_bool().unwrap());
        let reparsed = Json::parse(&parsed.to_json_string()).unwrap();
        assert_eq!(parsed, reparsed);
    }

    #[test]
    fn test_date_math_and_parsing() {
        let d = Date::parse_flexible("12/28/2026").unwrap();
        assert_eq!(d.format_ymd(), "2026-12-28");
        assert_eq!(d.add_days(4).format_ymd(), "2027-01-01");
        assert_eq!(d.add_months(2).format_ymd(), "2027-02-28");
        let ofx = Date::parse_flexible("20260915120000[-5:EST]").unwrap();
        assert_eq!(ofx.format_ymd(), "2026-09-15");
        assert!(Date::parse_flexible("-1/10/2026").is_none());
        assert!(Date::parse_flexible("12/10/-5").is_none());
    }

    #[test]
    fn test_sha256_and_base64() {
        assert_eq!(
            crypto::sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let decoded = crypto::base64_decode("aHR0cHM6Ly9leGFtcGxlLmNvbS9jbGFpbQ==").unwrap();
        assert_eq!(
            String::from_utf8(decoded).unwrap(),
            "https://example.com/claim"
        );
    }

    #[test]
    fn test_csv_import_deduplication_and_price_hike_detection() {
        let db = test_db();
        {
            let guard = db.lock().unwrap();
            guard
                .execute(
                    "INSERT INTO accounts (id, name, institution, account_type, balance_cents, currency, sync_source, updated_at)
                     VALUES ('a1', 'Checking', 'Chase', 'checking', 250000, 'USD', 'manual', '2026-12-01T00:00:00Z')",
                    &[],
                )
                .unwrap();

            let csv_data = "\
Date,Description,Amount
2026-09-10,NETFLIX.COM LOS GATOS CA,-15.49
2026-10-10,NETFLIX.COM LOS GATOS CA,-15.49
2026-11-10,NETFLIX.COM LOS GATOS CA,-17.99
2026-12-10,NETFLIX.COM LOS GATOS CA,-17.99
2026-10-14,HBO MAX SUBSCRIPTION,-16.99
2026-11-14,HBO MAX SUBSCRIPTION,-16.99
2026-12-14,HBO MAX SUBSCRIPTION,-16.99
";
            let res = importer::import_csv(&guard, "a1", csv_data).unwrap();
            assert_eq!(res.imported_count, 7);
            assert_eq!(res.duplicate_count, 0);
            assert!(res.detected_recurring_count >= 2);

            // Re-importing the exact same CSV should deduplicate all 7 rows
            let res2 = importer::import_csv(&guard, "a1", csv_data).unwrap();
            assert_eq!(res2.imported_count, 0);
            assert_eq!(res2.duplicate_count, 7);

            // Verify Netflix price hike ($15.49 -> $17.99 = +$2.50 = +250 cents)
            let hike = guard
                .query_one(
                    "SELECT price_hike_cents, duplicate_group FROM recurring_items WHERE merchant = 'Netflix'",
                    &[],
                    |r| (r.get_i64(0), r.get_opt_str(1)),
                )
                .unwrap()
                .expect("Netflix recurring item should exist");
            assert_eq!(hike.0, 250);
            assert_eq!(hike.1.as_deref(), Some("Video Streaming"));
        }
    }

    #[test]
    fn test_ofx_import() {
        let db = test_db();
        let guard = db.lock().unwrap();
        guard
            .execute(
                "INSERT INTO accounts (id, name, institution, account_type, balance_cents, currency, sync_source, updated_at)
                 VALUES ('a1', 'Card', 'Bank', 'credit', -50000, 'USD', 'manual', '2026-12-01T00:00:00Z')",
                &[],
            )
            .unwrap();

        let ofx = r#"
<OFX>
<STMTTRN>
<TRNTYPE>DEBIT
<DTPOSTED>20261105120000
<TRNAMT>-11.99
<FITID>20261105001
<NAME>SPOTIFY USA
</STMTTRN>
<STMTTRN>
<TRNTYPE>DEBIT
<DTPOSTED>20261205120000
<TRNAMT>-11.99
<FITID>20261205001
<NAME>SPOTIFY USA
</STMTTRN>
</OFX>
"#;
        let res = importer::import_ofx(&guard, "a1", ofx).unwrap();
        assert_eq!(res.imported_count, 2);
        assert_eq!(res.detected_recurring_count, 1);
    }

    #[test]
    fn test_demo_seed_and_api_endpoints() {
        let db = test_db();
        {
            let guard = db.lock().unwrap();
            db::seed_demo_data(&guard).unwrap();
        }

        let dash = route_api(&db, &make_req("GET", "/api/dashboard", ""));
        assert_eq!(dash.status, 200);
        let dj = Json::parse(std::str::from_utf8(&dash.body).unwrap()).unwrap();
        assert!(dj.get_i64("active_subscriptions_count").unwrap() >= 10);
        assert!(dj.get("alerts").unwrap().as_array().unwrap().len() >= 3);

        let cal = route_api(&db, &make_req("GET", "/api/calendar", ""));
        assert_eq!(cal.status, 200);
        let cj = Json::parse(std::str::from_utf8(&cal.body).unwrap()).unwrap();
        assert_eq!(cj.get("forecast").unwrap().as_array().unwrap().len(), 61);

        let script = route_api(
            &db,
            &make_req(
                "POST",
                "/api/cancel-hub/generate-script",
                r#"{"provider_name":"Comcast Xfinity","mode":"negotiate_phone","current_monthly_cents":9499,"previous_monthly_cents":7999}"#,
            ),
        );
        assert_eq!(script.status, 200);
        let sj = Json::parse(std::str::from_utf8(&script.body).unwrap()).unwrap();
        assert!(sj.get_str("body").unwrap().contains("$79.99"));
        assert!(sj.get_str("body").unwrap().contains("$94.99"));

        // Unsupported method returns 405 Method Not Allowed
        let method_err = route_api(&db, &make_req("POST", "/api/accounts/acc-checking-01", ""));
        assert_eq!(method_err.status, 405);
    }

    #[test]
    fn test_parse_amount_cents_exact_and_edge_cases() {
        assert_eq!(importer::parse_amount_cents("$1,234.56"), Some(123_456));
        assert_eq!(importer::parse_amount_cents("-$15.49"), Some(-1_549));
        assert_eq!(importer::parse_amount_cents("($42.00)"), Some(-4_200));
        assert_eq!(importer::parse_amount_cents("+99.9"), Some(9_990));
        assert_eq!(importer::parse_amount_cents("10.005"), Some(1_001));
        assert_eq!(importer::parse_amount_cents("10.004"), Some(1_000));
        assert_eq!(importer::parse_amount_cents("-.50"), Some(-50));
        assert_eq!(importer::parse_amount_cents("(0.00)"), Some(0));
        assert_eq!(importer::parse_amount_cents("-0.00"), Some(0));
        assert_eq!(importer::parse_amount_cents("NaN"), None);
        assert_eq!(importer::parse_amount_cents("inf"), None);
        assert_eq!(importer::parse_amount_cents("1e5"), None);
        assert_eq!(importer::parse_amount_cents("1.2.3"), None);
        assert_eq!(importer::parse_amount_cents("(-5.00)"), None);
        assert_eq!(
            importer::parse_amount_cents("99999999999999999999.00"),
            None
        );
    }

    #[test]
    fn test_utf8_ofx_and_merchant_no_panic() {
        let name = importer::normalize_merchant("Straße Café Berlin ß");
        assert!(!name.is_empty());

        let db = test_db();
        let guard = db.lock().unwrap();
        guard
            .execute(
                "INSERT INTO accounts (id, name, institution, account_type, balance_cents, currency, sync_source, updated_at)
                 VALUES ('a1', 'Euro Card', 'Bank', 'credit', -10000, 'USD', 'manual', '2026-12-01T00:00:00Z')",
                &[],
            )
            .unwrap();

        let ofx = "<OFX><STMTTRN><DTPOSTED>20261201<TRNAMT>-12.50<NAME>Bäckerei Straße ß</STMTTRN><STMTTRN><DTPOSTED>20261101<TRNAMT>-12.50<NAME>Bäckerei Straße ß</STMTTRN></OFX>";
        let res = importer::import_ofx(&guard, "a1", ofx).unwrap();
        assert_eq!(res.imported_count, 2);
    }

    #[test]
    fn test_json_hardening() {
        // Exceeding MAX_JSON_DEPTH (128) is cleanly rejected
        let deep = format!("{}{}", "[".repeat(140), "]".repeat(140));
        assert!(Json::parse(&deep).is_err());

        // Valid depth works
        let ok_deep = format!("{}{}", "[".repeat(20), "]".repeat(20));
        assert!(Json::parse(&ok_deep).is_ok());

        // Invalid low surrogate must not underflow/panic
        assert!(Json::parse(r#""\uD800\u0041""#).is_err());
        assert!(Json::parse(r#""\uD800""#).is_err());
        assert!(Json::parse(r#""\uDC00""#).is_err());

        // Valid surrogate pair decodes cleanly (😀 U+1F600)
        let smile = Json::parse(r#""\uD83D\uDE00""#).unwrap();
        assert_eq!(smile.as_str(), Some("😀"));

        // Non-finite float rejected
        assert!(Json::parse("1e500").is_err());
    }

    #[test]
    fn test_csv_export_formula_injection_neutralized() {
        assert_eq!(
            api::csv_escape_safe("=CMD|' /C calc'!A0"),
            "\"'=CMD|' /C calc'!A0\""
        );
        assert_eq!(api::csv_escape_safe("+1+2"), "\"'+1+2\"");
        assert_eq!(api::csv_escape_safe("-SUM(A1:A2)"), "\"'-SUM(A1:A2)\"");
        assert_eq!(api::csv_escape_safe("@evil"), "\"'@evil\"");
        assert_eq!(api::csv_escape_safe("\tleading"), "\"'\tleading\"");
        assert_eq!(
            api::csv_escape_safe("Trader \"Joe's\""),
            "\"Trader \"\"Joe's\"\"\""
        );

        let db = test_db();
        {
            let guard = db.lock().unwrap();
            guard
                .execute(
                    "INSERT INTO accounts (id, name, institution, account_type, balance_cents, currency, sync_source, updated_at)
                     VALUES ('a1', 'Checking', 'Bank', 'checking', 10000, 'USD', 'manual', '2026-12-01T00:00:00Z')",
                    &[],
                )
                .unwrap();
        }
        let created = route_api(
            &db,
            &make_req(
                "POST",
                "/api/transactions",
                r#"{"account_id":"a1","date":"2026-12-10","merchant":"=SUM(1,2)","amount_cents":-500}"#,
            ),
        );
        assert_eq!(created.status, 201);
        let export = route_api(&db, &make_req("GET", "/api/export/transactions.csv", ""));
        assert_eq!(export.status, 200);
        let csv_out = std::str::from_utf8(&export.body).unwrap();
        assert!(csv_out.contains("\"'=SUM(1,2)\""));
    }

    #[test]
    fn test_ssrf_url_validation() {
        assert!(sync::validate_https_public_url("http://example.com/claim").is_err());
        assert!(sync::validate_https_public_url("file:///etc/passwd").is_err());
        assert!(sync::validate_https_public_url("https://127.0.0.1/claim").is_err());
        assert!(
            sync::validate_https_public_url("https://169.254.169.254/latest/meta-data").is_err()
        );
        assert!(sync::validate_https_public_url("https://10.0.0.1/internal").is_err());
        assert!(sync::validate_https_public_url("https://172.16.5.4/internal").is_err());
        assert!(sync::validate_https_public_url("https://192.168.1.1/router").is_err());
        assert!(sync::validate_https_public_url("https://localhost/admin").is_err());
        assert!(sync::validate_https_public_url("https://service.local/api").is_err());
        assert!(sync::validate_https_public_url("https://[::1]/api").is_err());
        assert!(sync::validate_https_public_url("https://example.com/a\nb").is_err());
        assert!(sync::validate_https_public_url(
            "https://user:pass@beta-bridge.simplefin.org/simplefin"
        )
        .is_ok());
    }

    #[test]
    fn test_networth_accounting_identity_property() {
        let cases: Vec<Vec<i64>> = vec![
            vec![],
            vec![100_000],
            vec![-50_000],
            vec![482_500, 1_845_000, -142_850, 6_420_000, -1_180_000],
            vec![0, -1, 1, 9_999_999, -9_999_999],
        ];
        for balances in cases {
            let mut assets = 0i64;
            let mut liabilities = 0i64;
            let mut direct_sum = 0i64;
            for b in balances {
                direct_sum += b;
                if b >= 0 {
                    assets += b;
                } else {
                    liabilities += b.abs();
                }
            }
            assert!(assets >= 0);
            assert!(liabilities >= 0);
            assert_eq!(assets - liabilities, direct_sum);
        }
    }

    #[test]
    fn test_recurring_lifecycle_trace_invariants() {
        let db = test_db();
        let assert_invariants = |guard: &sqlite::Db| {
            // Every recurring item satisfies Lean FinancialKernel bounds
            let rows = guard
                .query_map(
                    "SELECT status, annual_cost_cents, saved_annual_cents, is_income, price_hike_cents, duplicate_group
                     FROM recurring_items",
                    &[],
                    |r| {
                        (
                            r.get_str(0),
                            r.get_i64(1),
                            r.get_i64(2),
                            r.get_bool(3),
                            r.get_i64(4),
                            r.get_opt_str(5),
                        )
                    },
                )
                .unwrap();
            for (status, annual, saved, is_income, hike, dup_group) in rows {
                assert!(matches!(
                    status.as_str(),
                    "active" | "canceled" | "negotiated" | "ignored"
                ));
                assert!(annual >= 0);
                assert!(saved >= 0 && saved <= annual);
                let eff = detector::effective_annual_cost(annual, &status, saved);
                assert!(eff >= 0 && eff <= annual);
                if status == "active" || status == "ignored" {
                    assert_eq!(saved, 0);
                }
                if status == "negotiated" {
                    assert_eq!(eff + saved, annual);
                }
                if is_income {
                    assert_eq!(hike, 0);
                    assert!(dup_group.is_none());
                }
            }
            // No orphan recurring_id links
            let orphans = guard
                .query_one(
                    "SELECT COUNT(*) FROM transactions
                     WHERE (is_recurring = 1 AND (recurring_id IS NULL OR recurring_id NOT IN (SELECT id FROM recurring_items)))
                        OR (is_recurring = 0 AND recurring_id IS NOT NULL)",
                    &[],
                    |r| r.get_i64(0),
                )
                .unwrap()
                .unwrap_or(0);
            assert_eq!(orphans, 0);
        };

        // 1. Seed account & import same merchant as BOTH expense and income (composite key test!)
        let csv_data = "\
Date,Description,Amount,Category
2026-09-05,ACME SERVICE,-100.00,Bills & Utilities
2026-10-05,ACME SERVICE,-100.00,Bills & Utilities
2026-11-05,ACME SERVICE,-120.00,Bills & Utilities
2026-12-05,ACME SERVICE,-120.00,Bills & Utilities
2026-09-15,ACME SERVICE,500.00,Income
2026-10-15,ACME SERVICE,500.00,Income
2026-11-15,ACME SERVICE,600.00,Income
2026-12-15,ACME SERVICE,600.00,Income
";
        let expense_id: String;
        {
            let guard = db.lock().unwrap();
            guard
                .execute(
                    "INSERT INTO accounts (id, name, institution, account_type, balance_cents, currency, sync_source, updated_at)
                     VALUES ('a1', 'Checking', 'Chase', 'checking', 300000, 'USD', 'manual', '2026-12-01T00:00:00Z')",
                    &[],
                )
                .unwrap();
            let res = importer::import_csv(&guard, "a1", csv_data).unwrap();
            assert_eq!(res.imported_count, 8);
            assert_eq!(res.detected_recurring_count, 2);
            assert_invariants(&guard);

            expense_id = guard
                .query_one(
                    "SELECT id FROM recurring_items WHERE merchant = 'Acme Service' AND is_income = 0",
                    &[],
                    |r| r.get_str(0),
                )
                .unwrap()
                .unwrap();
        }

        // 2. Negotiate with out-of-range savings (must clamp to [0, annual_cost] = 144_000)
        let neg_resp = route_api(
            &db,
            &make_req(
                "PATCH",
                &format!("/api/recurring/{}", expense_id),
                r#"{"status":"negotiated","saved_annual_cents":30000}"#,
            ),
        );
        assert_eq!(neg_resp.status, 200);
        let list_after_neg = route_api(&db, &make_req("GET", "/api/recurring", ""));
        let lj = Json::parse(std::str::from_utf8(&list_after_neg.body).unwrap()).unwrap();
        assert_eq!(lj.get_i64("annual_recurring_cents").unwrap(), 114_000);
        assert_eq!(lj.get_i64("total_saved_annual_cents").unwrap(), 30_000);
        assert_invariants(&db.lock().unwrap());

        // 3. Re-import deduplicates cleanly & preserves negotiated status/savings
        {
            let guard = db.lock().unwrap();
            let res2 = importer::import_csv(&guard, "a1", csv_data).unwrap();
            assert_eq!(res2.imported_count, 0);
            assert_eq!(res2.duplicate_count, 8);
            assert_invariants(&guard);
        }

        // 4. Explicit over-large savings clamps down to annual_cost
        let clamp_resp = route_api(
            &db,
            &make_req(
                "PATCH",
                &format!("/api/recurring/{}", expense_id),
                r#"{"saved_annual_cents":9999999}"#,
            ),
        );
        assert_eq!(clamp_resp.status, 200);
        assert_invariants(&db.lock().unwrap());

        // 5. Cancel -> Reactivate -> InvalidStatus(400)
        let cancel = route_api(
            &db,
            &make_req(
                "PATCH",
                &format!("/api/recurring/{}", expense_id),
                r#"{"status":"canceled"}"#,
            ),
        );
        assert_eq!(cancel.status, 200);
        assert_invariants(&db.lock().unwrap());

        let reactivate = route_api(
            &db,
            &make_req(
                "PATCH",
                &format!("/api/recurring/{}", expense_id),
                r#"{"status":"active"}"#,
            ),
        );
        assert_eq!(reactivate.status, 200);
        assert_invariants(&db.lock().unwrap());

        let bad_status = route_api(
            &db,
            &make_req(
                "PATCH",
                &format!("/api/recurring/{}", expense_id),
                r#"{"status":"bogus_state"}"#,
            ),
        );
        assert_eq!(bad_status.status, 400);
        assert_invariants(&db.lock().unwrap());
    }

    #[test]
    fn test_hinnant_date_400_year_cycle() {
        let start = Date::new(1900, 1, 1).unwrap().to_epoch_days();
        let end = Date::new(2300, 12, 31).unwrap().to_epoch_days();
        for z in start..=end {
            let d = Date::from_epoch_days(z);
            assert_eq!(d.to_epoch_days(), z);
            let max_d = date::days_in_month(d.year, d.month);
            assert!((28..=31).contains(&max_d));
            assert!((1..=12).contains(&d.month));
            assert!((1..=max_d).contains(&d.day));
            if d.day == 31 || (d.month == 2 && d.day >= 28) {
                for delta in [-12, -1, 1, 3, 12] {
                    let shifted = d.add_months(delta);
                    let smax = date::days_in_month(shifted.year, shifted.month);
                    assert!((1..=12).contains(&shifted.month));
                    assert!((1..=smax).contains(&shifted.day));
                }
            }
        }
    }
}
