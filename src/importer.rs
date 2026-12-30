use crate::crypto::new_id;
use crate::date::Date;
use crate::db::tx_fingerprint;
use crate::sqlite::{Db, Val};

#[derive(Debug, Clone)]
pub struct ImportSummary {
    pub imported_count: usize,
    pub duplicate_count: usize,
    pub skipped_count: usize,
    pub detected_recurring_count: usize,
    pub errors: Vec<String>,
}

/// Cleans noisy bank/card statement merchant strings into clean display names.
pub fn normalize_merchant(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    let upper = s.to_uppercase();

    // Known merchant canonicalizations first for accuracy
    let known = [
        ("NETFLIX", "Netflix"),
        ("SPOTIFY", "Spotify"),
        ("HULU", "Hulu"),
        ("HBO MAX", "Max"),
        ("MAX.COM", "Max"),
        ("DISNEY+", "Disney+"),
        ("DISNEY PLUS", "Disney+"),
        ("COMCAST", "Comcast Xfinity"),
        ("XFINITY", "Comcast Xfinity"),
        ("VZWRLSS", "Verizon Wireless"),
        ("VERIZON", "Verizon Wireless"),
        ("AT&T", "AT&T"),
        ("SPECTRUM", "Spectrum"),
        ("ADOBE", "Adobe Creative Cloud"),
        ("PLANET FITNESS", "Planet Fitness"),
        ("NYTIMES", "NYTimes Digital"),
        ("NEW YORK TIMES", "NYTimes Digital"),
        ("DROPBOX", "Dropbox Plus"),
        ("ICLOUD", "Apple iCloud+"),
        ("OPENAI", "ChatGPT Plus"),
        ("CHATGPT", "ChatGPT Plus"),
        ("GEICO", "GEICO Auto Insurance"),
        ("AMAZON PRIME", "Amazon Prime"),
        ("AMZN MKTP", "Amazon"),
        ("AMAZON.COM", "Amazon"),
        ("TRADER JOE", "Trader Joe's"),
        ("WHOLEFDS", "Whole Foods Market"),
        ("WHOLE FOODS", "Whole Foods Market"),
        ("COSTCO", "Costco Wholesale"),
        ("STARBUCKS", "Starbucks"),
        ("CHIPOTLE", "Chipotle"),
        ("SWEETGREEN", "Sweetgreen"),
        ("DOORDASH", "DoorDash"),
        ("SHELL OIL", "Shell Oil"),
        ("TARGET", "Target"),
        ("CVS/PHARMACY", "CVS Pharmacy"),
        ("APPLE.COM/US", "Apple Store"),
        ("SIRIUSXM", "SiriusXM"),
    ];
    for (needle, canonical) in known {
        if upper.contains(needle) {
            return canonical.to_string();
        }
    }

    // Strip common POS/payment processor prefixes
    let prefixes = [
        "POS DEBIT ",
        "POS PURCHASE ",
        "DEBIT CARD PURCHASE ",
        "ACH DEBIT ",
        "ACH CREDIT ",
        "CHECKCARD ",
        "TST* ",
        "SQ *",
        "PAYPAL *",
        "SP ",
        "DD *",
    ];
    for p in prefixes {
        if s.to_ascii_uppercase().starts_with(p) {
            s = s[p.len()..].trim().to_string();
        }
    }

    // Strip trailing store numbers (#1234) or long digit runs
    let words: Vec<&str> = s
        .split_whitespace()
        .filter(|w| {
            let trimmed = w.trim_start_matches('#');
            !(trimmed.len() >= 3 && trimmed.chars().all(|c| c.is_ascii_digit()))
        })
        .collect();
    let cleaned = if words.is_empty() {
        raw.trim().to_string()
    } else {
        words.join(" ")
    };

    // Title-case if ALL CAPS
    if cleaned.chars().any(|c| c.is_ascii_alphabetic())
        && cleaned
            .chars()
            .filter(|c| c.is_ascii_alphabetic())
            .all(|c| c.is_ascii_uppercase())
    {
        cleaned
            .split_whitespace()
            .map(|w| {
                let mut chars = w.chars();
                match chars.next() {
                    Some(first) => {
                        format!("{}{}", first.to_uppercase(), chars.as_str().to_lowercase())
                    }
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        cleaned
    }
}

/// Evaluates user & built-in category rules (pipe-delimited case-insensitive substring patterns).
pub fn categorize_transaction(db: &Db, merchant: &str, raw: &str, amount_cents: i64) -> String {
    let haystack = format!("{} {}", merchant, raw).to_lowercase();
    let rules = db
        .query_map(
            "SELECT pattern, category FROM category_rules ORDER BY priority ASC",
            &[],
            |r| (r.get_str(0), r.get_str(1)),
        )
        .unwrap_or_default();

    for (pattern, category) in rules {
        for part in pattern.split('|') {
            let needle = part.trim().to_lowercase();
            if !needle.is_empty() && haystack.contains(&needle) {
                return category;
            }
        }
    }
    if amount_cents > 0 {
        "Income".to_string()
    } else {
        "Uncategorized".to_string()
    }
}

pub fn reapply_rules(db: &Db) -> Result<usize, String> {
    let rows = db.query_map(
        "SELECT id, merchant, raw_description, amount_cents, category FROM transactions",
        &[],
        |r| {
            (
                r.get_str(0),
                r.get_str(1),
                r.get_str(2),
                r.get_i64(3),
                r.get_str(4),
            )
        },
    )?;
    let mut updated = 0usize;
    for (id, merchant, raw, amt, old_cat) in rows {
        let new_cat = categorize_transaction(db, &merchant, &raw, amt);
        if new_cat != old_cat && new_cat != "Uncategorized" {
            db.execute(
                "UPDATE transactions SET category = ?1 WHERE id = ?2",
                &[Val::from(new_cat), Val::from(id)],
            )?;
            updated += 1;
        }
    }
    Ok(updated)
}

/// Parses RFC 4180 CSV content into rows of fields.
pub fn parse_csv_rows(content: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let chars: Vec<char> = content.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let ch = chars[i];
        if in_quotes {
            if ch == '"' {
                if i + 1 < chars.len() && chars[i + 1] == '"' {
                    field.push('"');
                    i += 2;
                    continue;
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(ch);
            }
        } else {
            match ch {
                '"' => in_quotes = true,
                ',' => {
                    row.push(field.trim().to_string());
                    field.clear();
                }
                '\r' => {}
                '\n' => {
                    row.push(field.trim().to_string());
                    field.clear();
                    if row.iter().any(|c| !c.is_empty()) {
                        rows.push(std::mem::take(&mut row));
                    } else {
                        row.clear();
                    }
                }
                _ => field.push(ch),
            }
        }
        i += 1;
    }

    if !field.is_empty() || !row.is_empty() {
        row.push(field.trim().to_string());
        if row.iter().any(|c| !c.is_empty()) {
            rows.push(row);
        }
    }
    rows
}

/// Parses currency strings like "-$15.49", "($42.00)", "1,234.56" into exact integer cents.
/// Uses checked `i128` decimal parsing (no floating-point drift, rejects NaN/inf/exponent forms),
/// rounding a 3rd fractional digit >= 5 half-up.
pub fn parse_amount_cents(raw: &str) -> Option<i64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let (paren_neg, inner) =
        if let Some(rest) = trimmed.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
            (true, rest.trim())
        } else {
            (false, trimmed)
        };
    let cleaned = inner.replace(['$', ',', ' '], "");
    if cleaned.is_empty() {
        return None;
    }
    let (sign_neg, unsigned) = if let Some(rest) = cleaned.strip_prefix('-') {
        (true, rest)
    } else if let Some(rest) = cleaned.strip_prefix('+') {
        (false, rest)
    } else {
        (false, cleaned.as_str())
    };
    if paren_neg && sign_neg {
        return None;
    }
    if unsigned.is_empty() || unsigned.starts_with(['+', '-']) {
        return None;
    }
    let negative = paren_neg || sign_neg;
    let (int_part, frac_part) = match unsigned.split_once('.') {
        Some((i, f)) => {
            if f.contains('.') {
                return None;
            }
            (i, f)
        }
        None => (unsigned, ""),
    };
    if int_part.is_empty() && frac_part.is_empty() {
        return None;
    }
    if !int_part.bytes().all(|b| b.is_ascii_digit())
        || !frac_part.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }

    let mut dollars: i128 = 0;
    for b in int_part.bytes() {
        dollars = dollars.checked_mul(10)?.checked_add((b - b'0') as i128)?;
    }

    let fb = frac_part.as_bytes();
    let d1 = fb.first().map(|b| (b - b'0') as i128).unwrap_or(0);
    let d2 = fb.get(1).map(|b| (b - b'0') as i128).unwrap_or(0);
    let round_up = fb.get(2).map(|b| *b >= b'5').unwrap_or(false);

    let mut total_cents = dollars
        .checked_mul(100)?
        .checked_add(d1 * 10 + d2)?
        .checked_add(if round_up { 1 } else { 0 })?;
    if negative && total_cents != 0 {
        total_cents = -total_cents;
    }
    i64::try_from(total_cents).ok()
}

pub fn import_csv(db: &Db, account_id: &str, content: &str) -> Result<ImportSummary, String> {
    let rows = parse_csv_rows(content);
    if rows.len() < 2 {
        return Err("CSV must include a header row and at least one transaction row.".into());
    }

    let headers: Vec<String> = rows[0]
        .iter()
        .map(|h| h.to_lowercase().trim().to_string())
        .collect();
    let find_col = |names: &[&str]| -> Option<usize> {
        headers
            .iter()
            .position(|h| names.iter().any(|n| h == n || h.contains(n)))
    };

    let date_col = find_col(&["date", "posting date", "transaction date", "posted"])
        .ok_or_else(|| "Could not find a Date column in CSV headers.".to_string())?;
    let desc_col =
        find_col(&["description", "merchant", "name", "payee", "memo"]).ok_or_else(|| {
            "Could not find a Description/Merchant column in CSV headers.".to_string()
        })?;
    let amount_col = find_col(&["amount", "value", "total"]);
    let debit_col = find_col(&["debit", "withdrawal", "outflow"]);
    let credit_col = find_col(&["credit", "deposit", "inflow"]);
    let cat_col = find_col(&["category"]);

    if amount_col.is_none() && debit_col.is_none() && credit_col.is_none() {
        return Err("CSV must contain an Amount column or Debit/Credit columns.".into());
    }

    let now_ts = Date::now_iso8601();
    let mut imported_count = 0usize;
    let mut duplicate_count = 0usize;
    let mut skipped_count = 0usize;
    let mut errors = Vec::new();

    for (line_idx, r) in rows.iter().enumerate().skip(1) {
        let raw_date = r.get(date_col).map(|s| s.as_str()).unwrap_or("");
        let raw_desc = r.get(desc_col).map(|s| s.as_str()).unwrap_or("");

        let date = match Date::parse_flexible(raw_date) {
            Some(d) => d.format_ymd(),
            None => {
                skipped_count += 1;
                if errors.len() < 5 {
                    errors.push(format!("Row {}: invalid date '{}'", line_idx + 1, raw_date));
                }
                continue;
            }
        };

        if raw_desc.trim().is_empty() {
            skipped_count += 1;
            continue;
        }

        let amount_cents = if let Some(ac) = amount_col {
            match r.get(ac).and_then(|s| parse_amount_cents(s)) {
                Some(v) => v,
                None => {
                    skipped_count += 1;
                    continue;
                }
            }
        } else {
            let deb = debit_col
                .and_then(|c| r.get(c))
                .and_then(|s| parse_amount_cents(s))
                .unwrap_or(0);
            let cred = credit_col
                .and_then(|c| r.get(c))
                .and_then(|s| parse_amount_cents(s))
                .unwrap_or(0);
            if deb == 0 && cred == 0 {
                skipped_count += 1;
                continue;
            }
            if deb != 0 {
                -deb.abs()
            } else {
                cred.abs()
            }
        };

        let merchant = normalize_merchant(raw_desc);
        let csv_cat = cat_col
            .and_then(|c| r.get(c))
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let category = csv_cat
            .unwrap_or_else(|| categorize_transaction(db, &merchant, raw_desc, amount_cents));
        let fp = tx_fingerprint(account_id, &date, amount_cents, &merchant, raw_desc);

        let inserted = db.execute(
            "INSERT OR IGNORE INTO transactions
             (id, account_id, date, merchant, raw_description, amount_cents, category, is_recurring, pending, fingerprint, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, 0, ?8, ?9)",
            &[
                Val::from(new_id("tx")),
                Val::from(account_id),
                Val::from(date),
                Val::from(merchant),
                Val::from(raw_desc),
                Val::from(amount_cents),
                Val::from(category),
                Val::from(fp),
                Val::from(&now_ts),
            ],
        )?;

        if inserted > 0 {
            imported_count += 1;
        } else {
            duplicate_count += 1;
        }
    }

    let detected = crate::detector::run_recurring_detection(db)?;

    Ok(ImportSummary {
        imported_count,
        duplicate_count,
        skipped_count,
        detected_recurring_count: detected,
        errors,
    })
}

/// Parses OFX / QFX (both SGML 1.x and XML 2.x) <STMTTRN> transaction blocks.
pub fn import_ofx(db: &Db, account_id: &str, content: &str) -> Result<ImportSummary, String> {
    let upper = content.to_ascii_uppercase();
    let mut cursor = 0usize;
    let now_ts = Date::now_iso8601();

    let mut imported_count = 0usize;
    let mut duplicate_count = 0usize;
    let mut skipped_count = 0usize;
    let mut errors = Vec::new();
    let mut found_any = false;

    while let Some(start_rel) = upper[cursor..].find("<STMTTRN>") {
        found_any = true;
        let block_start = cursor + start_rel + "<STMTTRN>".len();
        let block_end = upper[block_start..]
            .find("</STMTTRN>")
            .map(|e| block_start + e)
            .unwrap_or(content.len());
        let block = &content[block_start..block_end];
        cursor = block_end;

        let dt = extract_ofx_tag(block, "DTPOSTED");
        let amt_raw = extract_ofx_tag(block, "TRNAMT");
        let name = extract_ofx_tag(block, "NAME").unwrap_or_default();
        let memo = extract_ofx_tag(block, "MEMO").unwrap_or_default();
        let fitid = extract_ofx_tag(block, "FITID").unwrap_or_default();

        let date = match dt.as_deref().and_then(Date::parse_flexible) {
            Some(d) => d.format_ymd(),
            None => {
                skipped_count += 1;
                continue;
            }
        };
        let amount_cents = match amt_raw.as_deref().and_then(parse_amount_cents) {
            Some(v) => v,
            None => {
                skipped_count += 1;
                continue;
            }
        };

        let raw_desc = if !name.is_empty() && !memo.is_empty() && !name.eq_ignore_ascii_case(&memo)
        {
            format!("{} {}", name, memo)
        } else if !name.is_empty() {
            name
        } else {
            memo
        };
        if raw_desc.trim().is_empty() {
            skipped_count += 1;
            continue;
        }

        let merchant = normalize_merchant(&raw_desc);
        let category = categorize_transaction(db, &merchant, &raw_desc, amount_cents);
        let salt = if fitid.is_empty() {
            raw_desc.as_str()
        } else {
            fitid.as_str()
        };
        let fp = tx_fingerprint(account_id, &date, amount_cents, &merchant, salt);

        let inserted = db.execute(
            "INSERT OR IGNORE INTO transactions
             (id, account_id, date, merchant, raw_description, amount_cents, category, is_recurring, pending, fingerprint, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, 0, ?8, ?9)",
            &[
                Val::from(new_id("tx")),
                Val::from(account_id),
                Val::from(date),
                Val::from(merchant),
                Val::from(raw_desc),
                Val::from(amount_cents),
                Val::from(category),
                Val::from(fp),
                Val::from(&now_ts),
            ],
        )?;

        if inserted > 0 {
            imported_count += 1;
        } else {
            duplicate_count += 1;
        }
    }

    if !found_any {
        errors.push("No <STMTTRN> blocks found in OFX/QFX payload.".into());
        return Err("No valid OFX/QFX transaction blocks (<STMTTRN>) found.".into());
    }

    let detected = crate::detector::run_recurring_detection(db)?;
    Ok(ImportSummary {
        imported_count,
        duplicate_count,
        skipped_count,
        detected_recurring_count: detected,
        errors,
    })
}

fn extract_ofx_tag(block: &str, tag: &str) -> Option<String> {
    let upper = block.to_ascii_uppercase();
    let open = format!("<{}>", tag.to_ascii_uppercase());
    let start = upper.find(&open)? + open.len();
    let rest = &block[start..];
    let end = rest.find(['<', '\r', '\n']).unwrap_or(rest.len());
    let val = rest[..end].trim().to_string();
    if val.is_empty() {
        None
    } else {
        Some(val)
    }
}
