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
            println!("Initialized OrbitMoney with 6-month sample dataset (clear anytime in Settings).");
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
        let raw = r#"{"name":"Netflix","amount":-1799,"tags":["video","hd"],"active":true,"note":null}"#;
        let parsed = Json::parse(raw).unwrap();
        assert_eq!(parsed.get_str("name").unwrap(), "Netflix");
        assert_eq!(parsed.get_i64("amount").unwrap(), -1799);
        assert_eq!(parsed.get("active").unwrap().as_bool().unwrap(), true);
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
    }

    #[test]
    fn test_sha256_and_base64() {
        assert_eq!(
            crypto::sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let decoded = crypto::base64_decode("aHR0cHM6Ly9leGFtcGxlLmNvbS9jbGFpbQ==").unwrap();
        assert_eq!(String::from_utf8(decoded).unwrap(), "https://example.com/claim");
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
    }
}
