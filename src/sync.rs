use crate::crypto::{base64_decode, new_id};
use crate::date::Date;
use crate::db::{get_setting, set_setting, tx_fingerprint};
use crate::importer::{categorize_transaction, normalize_merchant, parse_amount_cents};
use crate::json::Json;
use crate::sqlite::{Db, Val};
use std::process::Command;

/// Validates that a URL is a well-formed public `https://` endpoint (no control chars,
/// localhost, loopback, link-local, or RFC1918 private addresses) to prevent SSRF.
pub fn validate_https_public_url(raw: &str) -> Result<(), String> {
    if !raw.starts_with("https://") {
        return Err("URL must use https://".into());
    }
    if raw
        .bytes()
        .any(|b| b.is_ascii_whitespace() || b < 0x20 || b == 0x7f)
    {
        return Err("URL contains invalid whitespace or control characters".into());
    }
    let after_scheme = &raw["https://".len()..];
    let authority = after_scheme.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority
        .rsplit_once('@')
        .map(|(_, hp)| hp)
        .unwrap_or(authority);
    let host = if let Some(rest) = host_port.strip_prefix('[') {
        rest.split(']').next().unwrap_or("")
    } else {
        host_port.split(':').next().unwrap_or("")
    };
    let lower = host.to_ascii_lowercase();
    if lower.is_empty() {
        return Err("URL host cannot be empty".into());
    }
    if lower == "localhost"
        || lower.ends_with(".localhost")
        || lower.ends_with(".local")
        || lower.ends_with(".internal")
        || lower == "::1"
        || lower == "::"
        || lower == "0:0:0:0:0:0:0:1"
    {
        return Err("Private or loopback host is not allowed".into());
    }
    let octets: Vec<&str> = lower.split('.').collect();
    if octets.len() == 4 && octets.iter().all(|o| o.parse::<u8>().is_ok()) {
        let a: u8 = octets[0].parse().unwrap();
        let b: u8 = octets[1].parse().unwrap();
        if a == 0
            || a == 10
            || a == 127
            || (a == 169 && b == 254)
            || (a == 192 && b == 168)
            || (a == 172 && (16..=31).contains(&b))
        {
            return Err("Private, loopback, or link-local IP address is not allowed".into());
        }
    }
    Ok(())
}

/// Executes an HTTPS request via system `curl` without shell interpolation.
fn curl_request(
    method: &str,
    url: &str,
    body: Option<&str>,
    headers: &[(&str, &str)],
) -> Result<(u16, String), String> {
    let mut cmd = Command::new("curl");
    cmd.args([
        "-sS",
        "--proto",
        "=https",
        "--max-time",
        "20",
        "-w",
        "\n%{http_code}",
        "-X",
        method,
    ]);
    for (k, v) in headers {
        cmd.arg("-H").arg(format!("{}: {}", k, v));
    }
    if let Some(b) = body {
        cmd.arg("--data-raw").arg(b);
    }
    cmd.arg(url);

    let output = cmd
        .output()
        .map_err(|e| format!("Failed to execute curl for bank sync: {}", e))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Network request failed: {}", stderr.trim()));
    }
    let full = String::from_utf8_lossy(&output.stdout).into_owned();
    let (resp_body, code_str) = full.rsplit_once('\n').unwrap_or((full.as_str(), "0"));
    let status = code_str.trim().parse::<u16>().unwrap_or(0);
    Ok((status, resp_body.to_string()))
}

/// Claims a SimpleFIN Bridge Base64 Setup Token and saves the resulting Access URL locally.
/// Reference: https://www.simplefin.org/protocol.html
pub fn claim_simplefin_token(db: &Db, setup_token: &str) -> Result<String, String> {
    let token = setup_token.trim();
    if token.is_empty() {
        return Err("Setup token cannot be empty.".into());
    }
    let decoded = base64_decode(token)?;
    let claim_url = String::from_utf8(decoded)
        .map_err(|_| "Decoded SimpleFIN setup token is not valid UTF-8.".to_string())?;
    let claim_url = claim_url.trim();
    validate_https_public_url(claim_url)
        .map_err(|e| format!("Invalid SimpleFIN claim URL: {}", e))?;

    let (status, access_url) = curl_request("POST", claim_url, Some(""), &[])?;
    if !(200..300).contains(&status) {
        return Err(format!(
            "SimpleFIN claim returned HTTP {} ({}). Tokens are single-use.",
            status,
            access_url.trim()
        ));
    }
    let access_url = access_url.trim().to_string();
    validate_https_public_url(&access_url)
        .map_err(|e| format!("SimpleFIN returned an invalid Access URL: {}", e))?;
    set_setting(db, "simplefin_access_url", &access_url)?;
    Ok("SimpleFIN Bridge connected! Ready to sync accounts & transactions.".into())
}

/// Pulls accounts & last 90 days of transactions from SimpleFIN Bridge and upserts them.
pub fn run_simplefin_sync(db: &Db) -> Result<Json, String> {
    let access_url = get_setting(db, "simplefin_access_url")
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "SimpleFIN is not configured. Claim a Setup Token first.".to_string())?;
    validate_https_public_url(&access_url)
        .map_err(|e| format!("Stored SimpleFIN Access URL rejected: {}", e))?;

    let start_epoch = (Date::today_utc().add_days(-90).to_epoch_days()) * 86_400;
    let endpoint = format!(
        "{}/accounts?start-date={}",
        access_url.trim_end_matches('/'),
        start_epoch
    );
    let (status, body) = curl_request("GET", &endpoint, None, &[("Accept", "application/json")])?;
    if !(200..300).contains(&status) {
        return Err(format!(
            "SimpleFIN sync failed with HTTP {}: {}",
            status, body
        ));
    }

    let parsed = Json::parse(&body)?;
    let accounts = parsed
        .get("accounts")
        .and_then(|a| a.as_array())
        .ok_or_else(|| "SimpleFIN response missing 'accounts' array.".to_string())?;

    let now_ts = Date::now_iso8601();
    let mut synced_accounts = 0usize;
    let mut synced_txs = 0usize;

    for acc in accounts {
        let ext_id = acc.get_str("id").unwrap_or_else(|| new_id("sf"));
        let name = acc.get_str("name").unwrap_or_else(|| "Bank Account".into());
        let inst = acc
            .get("org")
            .and_then(|o| o.get_str("name"))
            .unwrap_or_else(|| "SimpleFIN".into());
        let bal_cents = acc
            .get_str("balance")
            .and_then(|b| parse_amount_cents(&b))
            .unwrap_or(0);
        let atype = if bal_cents < 0 || name.to_lowercase().contains("credit") {
            "credit"
        } else if name.to_lowercase().contains("saving") {
            "savings"
        } else {
            "checking"
        };

        let local_id = db
            .query_one(
                "SELECT id FROM accounts WHERE external_id = ?1",
                &[Val::from(&ext_id)],
                |r| r.get_str(0),
            )?
            .unwrap_or_else(|| new_id("acc"));

        db.execute(
            "INSERT INTO accounts (id, name, institution, account_type, balance_cents, currency, sync_source, external_id, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 'USD', 'simplefin', ?6, ?7)
             ON CONFLICT(id) DO UPDATE SET name = excluded.name, balance_cents = excluded.balance_cents, updated_at = excluded.updated_at",
            &[
                Val::from(&local_id),
                Val::from(&name),
                Val::from(&inst),
                Val::from(atype),
                Val::from(bal_cents),
                Val::from(&ext_id),
                Val::from(&now_ts),
            ],
        )?;
        synced_accounts += 1;

        if let Some(txs) = acc.get("transactions").and_then(|t| t.as_array()) {
            for tx in txs {
                let posted = tx.get_i64("posted").unwrap_or(0);
                let d = Date::from_epoch_days(posted.div_euclid(86_400)).format_ymd();
                let raw_desc = tx
                    .get_str("description")
                    .or_else(|| tx.get_str("payee"))
                    .unwrap_or_else(|| "Transaction".into());
                let amt_cents = tx
                    .get_str("amount")
                    .and_then(|a| parse_amount_cents(&a))
                    .unwrap_or(0);
                let tx_ext = tx.get_str("id").unwrap_or_default();
                let merchant = normalize_merchant(&raw_desc);
                let category = categorize_transaction(db, &merchant, &raw_desc, amt_cents);
                let fp = tx_fingerprint(&local_id, &d, amt_cents, &merchant, &tx_ext);

                let inserted = db.execute(
                    "INSERT OR IGNORE INTO transactions
                     (id, account_id, date, merchant, raw_description, amount_cents, category, is_recurring, pending, fingerprint, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, 0, ?8, ?9)",
                    &[
                        Val::from(new_id("tx")),
                        Val::from(&local_id),
                        Val::from(d),
                        Val::from(merchant),
                        Val::from(raw_desc),
                        Val::from(amt_cents),
                        Val::from(category),
                        Val::from(fp),
                        Val::from(&now_ts),
                    ],
                )?;
                if inserted > 0 {
                    synced_txs += 1;
                }
            }
        }
    }

    set_setting(db, "simplefin_last_sync", &now_ts)?;
    let detected = crate::detector::run_recurring_detection(db)?;

    Ok(Json::obj(vec![
        ("accounts_synced", Json::Int(synced_accounts as i64)),
        ("transactions_imported", Json::Int(synced_txs as i64)),
        ("recurring_detected", Json::Int(detected as i64)),
        ("synced_at", Json::s(now_ts)),
    ]))
}

/// Tests Plaid API credentials (from local settings or env vars PLAID_CLIENT_ID / PLAID_SECRET)
/// by creating a Link Token against Plaid's configured environment.
pub fn test_plaid_connection(db: &Db) -> Result<Json, String> {
    let client_id = get_setting(db, "plaid_client_id")
        .filter(|s| !s.is_empty())
        .or_else(|| std::env::var("PLAID_CLIENT_ID").ok())
        .ok_or_else(|| "PLAID_CLIENT_ID is not configured.".to_string())?;
    let secret = get_setting(db, "plaid_secret")
        .filter(|s| !s.is_empty())
        .or_else(|| std::env::var("PLAID_SECRET").ok())
        .ok_or_else(|| "PLAID_SECRET is not configured.".to_string())?;
    let env_name = get_setting(db, "plaid_env")
        .or_else(|| std::env::var("PLAID_ENV").ok())
        .unwrap_or_else(|| "sandbox".into());

    let host = match env_name.as_str() {
        "production" => "https://production.plaid.com",
        "development" => "https://development.plaid.com",
        _ => "https://sandbox.plaid.com",
    };

    let payload = Json::obj(vec![
        ("client_id", Json::s(&client_id)),
        ("secret", Json::s(&secret)),
        ("client_name", Json::s("OrbitMoney Self-Hosted")),
        ("language", Json::s("en")),
        ("country_codes", Json::arr(vec![Json::s("US")])),
        ("products", Json::arr(vec![Json::s("transactions")])),
        (
            "user",
            Json::obj(vec![("client_user_id", Json::s("orbitmoney-local-user"))]),
        ),
    ])
    .to_json_string();

    let url = format!("{}/link/token/create", host);
    let (status, body) = curl_request(
        "POST",
        &url,
        Some(&payload),
        &[("Content-Type", "application/json")],
    )?;

    if !(200..300).contains(&status) {
        return Err(format!("Plaid returned HTTP {}: {}", status, body));
    }

    let parsed = Json::parse(&body)?;
    let link_token = parsed.get_str("link_token").unwrap_or_default();
    let now_ts = Date::now_iso8601();
    set_setting(db, "plaid_last_sync", &now_ts)?;
    Ok(Json::obj(vec![
        ("connected", Json::Bool(true)),
        ("env", Json::s(env_name)),
        (
            "link_token_preview",
            Json::s(if link_token.len() > 16 {
                format!("{}...", &link_token[..16])
            } else {
                link_token
            }),
        ),
        ("checked_at", Json::s(now_ts)),
    ]))
}
