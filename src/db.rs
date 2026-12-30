use crate::crypto::{new_id, sha256_hex};
use crate::date::{days_in_month, Date};
use crate::sqlite::{Db, Val};
use std::path::Path;

pub fn init_db<P: AsRef<Path>>(path: P) -> Result<Db, String> {
    let db = Db::open(path)?;
    db.execute_batch(
        "
        PRAGMA journal_mode = WAL;
        PRAGMA foreign_keys = ON;

        CREATE TABLE IF NOT EXISTS accounts (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            institution TEXT NOT NULL,
            account_type TEXT NOT NULL,
            balance_cents INTEGER NOT NULL,
            currency TEXT NOT NULL DEFAULT 'USD',
            mask TEXT,
            sync_source TEXT NOT NULL DEFAULT 'manual',
            external_id TEXT,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS transactions (
            id TEXT PRIMARY KEY,
            account_id TEXT NOT NULL,
            date TEXT NOT NULL,
            merchant TEXT NOT NULL,
            raw_description TEXT NOT NULL,
            amount_cents INTEGER NOT NULL,
            category TEXT NOT NULL DEFAULT 'Uncategorized',
            is_recurring INTEGER NOT NULL DEFAULT 0,
            recurring_id TEXT,
            pending INTEGER NOT NULL DEFAULT 0,
            notes TEXT,
            fingerprint TEXT NOT NULL UNIQUE,
            created_at TEXT NOT NULL,
            FOREIGN KEY (account_id) REFERENCES accounts(id) ON DELETE CASCADE
        );

        CREATE INDEX IF NOT EXISTS idx_tx_date ON transactions(date DESC);
        CREATE INDEX IF NOT EXISTS idx_tx_account ON transactions(account_id);
        CREATE INDEX IF NOT EXISTS idx_tx_category ON transactions(category);
        CREATE INDEX IF NOT EXISTS idx_tx_merchant ON transactions(merchant);

        CREATE TABLE IF NOT EXISTS recurring_items (
            id TEXT PRIMARY KEY,
            merchant TEXT NOT NULL,
            category TEXT NOT NULL,
            cadence TEXT NOT NULL,
            avg_amount_cents INTEGER NOT NULL,
            last_amount_cents INTEGER NOT NULL,
            prev_amount_cents INTEGER,
            price_hike_cents INTEGER NOT NULL DEFAULT 0,
            price_hike_pct REAL NOT NULL DEFAULT 0.0,
            last_date TEXT NOT NULL,
            next_expected_date TEXT NOT NULL,
            annual_cost_cents INTEGER NOT NULL,
            confidence REAL NOT NULL DEFAULT 0.9,
            occurrences INTEGER NOT NULL DEFAULT 1,
            status TEXT NOT NULL DEFAULT 'active',
            saved_annual_cents INTEGER NOT NULL DEFAULT 0,
            provider_slug TEXT,
            is_income INTEGER NOT NULL DEFAULT 0,
            duplicate_group TEXT,
            UNIQUE(merchant, is_income)
        );

        CREATE TABLE IF NOT EXISTS budgets (
            id TEXT PRIMARY KEY,
            category TEXT NOT NULL UNIQUE,
            monthly_limit_cents INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS category_rules (
            id TEXT PRIMARY KEY,
            pattern TEXT NOT NULL,
            category TEXT NOT NULL,
            priority INTEGER NOT NULL DEFAULT 10
        );

        CREATE TABLE IF NOT EXISTS savings_goals (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            target_cents INTEGER NOT NULL,
            current_cents INTEGER NOT NULL DEFAULT 0,
            target_date TEXT,
            monthly_contribution_cents INTEGER NOT NULL DEFAULT 0,
            color TEXT NOT NULL DEFAULT '#0d9488'
        );

        CREATE TABLE IF NOT EXISTS settings (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS networth_snapshots (
            month TEXT PRIMARY KEY,
            assets_cents INTEGER NOT NULL,
            liabilities_cents INTEGER NOT NULL,
            net_worth_cents INTEGER NOT NULL
        );
        ",
    )?;

    seed_default_rules(&db)?;
    seed_default_settings(&db)?;
    Ok(db)
}

fn seed_default_settings(db: &Db) -> Result<(), String> {
    let defaults = [
        ("low_balance_threshold_cents", "100000"),
        ("plaid_env", "sandbox"),
    ];
    for (k, v) in defaults {
        db.execute(
            "INSERT OR IGNORE INTO settings (key, value) VALUES (?1, ?2)",
            &[Val::from(k), Val::from(v)],
        )?;
    }
    Ok(())
}

pub fn seed_default_rules(db: &Db) -> Result<(), String> {
    let count = db
        .query_one("SELECT COUNT(*) FROM category_rules", &[], |r| r.get_i64(0))?
        .unwrap_or(0);
    if count > 0 {
        return Ok(());
    }
    let rules = [
        ("netflix|hulu|spotify|disney|hbo|max|apple tv|youtube premium|peacock|paramount|siriusxm", "Subscriptions", 10),
        ("icloud|dropbox|google one|chatgpt|openai|adobe|notion|github|1password|nytimes|amazon prime", "Subscriptions", 12),
        ("comcast|xfinity|verizon|vzwrlss|at&t|t-mobile|spectrum|pg&e|coned|water util|electric|city power", "Bills & Utilities", 15),
        ("geico|progressive|state farm|allstate|lemonade|insurance", "Insurance", 16),
        ("planet fitness|equinox|peloton|ymca|la fitness|orangetheory|gym", "Health & Fitness", 18),
        ("trader joe|whole foods|wholefds|kroger|safeway|costco|aldi|publix|wegmans|sprouts|grocery", "Groceries", 20),
        ("starbucks|chipotle|sweetgreen|doordash|ubereats|grubhub|cafe|coffee|bistro|pizza|sushi|osteria|restaurant", "Dining", 22),
        ("shell|chevron|exxon|uber |lyft|metro|transit|parking|delta|united|southwest|airbnb|auto loan", "Transport & Travel", 25),
        ("amazon|amzn|target|walmart|best buy|apple store|apple.com/us|ikea|home depot|uniqlo|nike", "Shopping", 30),
        ("cvs|walgreens|pharmacy|dental|clinic|doctor|hospital|quest diag", "Health & Fitness", 32),
        ("rent|mortgage|avalon|equity residential|hoa", "Housing", 5),
        ("payroll|direct deposit|salary|gusto|adp|stripe payout", "Income", 1),
    ];
    for (pattern, category, priority) in rules {
        db.execute(
            "INSERT INTO category_rules (id, pattern, category, priority) VALUES (?1, ?2, ?3, ?4)",
            &[
                Val::from(new_id("rule")),
                Val::from(pattern),
                Val::from(category),
                Val::from(priority),
            ],
        )?;
    }
    Ok(())
}

pub fn tx_fingerprint(
    account_id: &str,
    date: &str,
    amount_cents: i64,
    merchant: &str,
    salt: &str,
) -> String {
    sha256_hex(
        format!(
            "{}|{}|{}|{}|{}",
            account_id,
            date,
            amount_cents,
            merchant.to_lowercase().trim(),
            salt
        )
        .as_bytes(),
    )
}

pub fn get_setting(db: &Db, key: &str) -> Option<String> {
    db.query_one(
        "SELECT value FROM settings WHERE key = ?1",
        &[Val::from(key)],
        |r| r.get_str(0),
    )
    .ok()
    .flatten()
}

pub fn set_setting(db: &Db, key: &str, value: &str) -> Result<(), String> {
    db.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        &[Val::from(key), Val::from(value)],
    )?;
    Ok(())
}

pub fn clear_all_user_data(db: &Db) -> Result<(), String> {
    db.execute_batch(
        "
        DELETE FROM transactions;
        DELETE FROM recurring_items;
        DELETE FROM budgets;
        DELETE FROM savings_goals;
        DELETE FROM accounts;
        DELETE FROM networth_snapshots;
        ",
    )
}

pub fn seed_demo_data(db: &Db) -> Result<(), String> {
    clear_all_user_data(db)?;
    seed_default_rules(db)?;

    let now = Date::today_utc();
    let now_ts = Date::now_iso8601();

    let checking_id = "acc-checking-01";
    let savings_id = "acc-savings-01";
    let card_id = "acc-card-01";
    let invest_id = "acc-invest-01";
    let loan_id = "acc-loan-01";

    let accounts = [
        (
            checking_id,
            "Everyday Checking",
            "Chase",
            "checking",
            482_500_i64,
            Some("4821"),
        ),
        (
            savings_id,
            "High-Yield Savings",
            "Ally Bank",
            "savings",
            1_845_000_i64,
            Some("9014"),
        ),
        (
            card_id,
            "Sapphire Preferred",
            "Chase",
            "credit",
            -142_850_i64,
            Some("3309"),
        ),
        (
            invest_id,
            "Index Portfolio & IRA",
            "Vanguard",
            "investment",
            6_420_000_i64,
            Some("7742"),
        ),
        (
            loan_id,
            "Auto Loan (3.9% APR)",
            "Credit Union",
            "loan",
            -1_180_000_i64,
            Some("1105"),
        ),
    ];

    for (id, name, inst, atype, bal, mask) in accounts {
        db.execute(
            "INSERT INTO accounts (id, name, institution, account_type, balance_cents, currency, mask, sync_source, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 'USD', ?6, 'demo', ?7)",
            &[
                Val::from(id),
                Val::from(name),
                Val::from(inst),
                Val::from(atype),
                Val::from(bal),
                Val::from(mask),
                Val::from(&now_ts),
            ],
        )?;
    }

    let make_date = |months_ago: i32, day: u32| -> Date {
        let base = now.add_months(-months_ago);
        let d = day.min(days_in_month(base.year, base.month));
        Date::new(base.year, base.month, d).unwrap()
    };

    let insert_tx = |acc: &str,
                     d: Date,
                     merchant: &str,
                     raw: &str,
                     amt: i64,
                     cat: &str,
                     salt: &str|
     -> Result<(), String> {
        if d > now {
            return Ok(());
        }
        let date_str = d.format_ymd();
        let fp = tx_fingerprint(acc, &date_str, amt, merchant, salt);
        db.execute(
            "INSERT OR IGNORE INTO transactions
             (id, account_id, date, merchant, raw_description, amount_cents, category, is_recurring, pending, fingerprint, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, 0, ?8, ?9)",
            &[
                Val::from(new_id("tx")),
                Val::from(acc),
                Val::from(date_str),
                Val::from(merchant),
                Val::from(raw),
                Val::from(amt),
                Val::from(cat),
                Val::from(fp),
                Val::from(&now_ts),
            ],
        )?;
        Ok(())
    };

    for m_ago in (0..=5).rev() {
        // Bi-monthly paychecks
        insert_tx(
            checking_id,
            make_date(m_ago, 1),
            "Acme Corp Payroll",
            "ACH CREDIT ACME CORP PAYROLL PPD",
            345_000,
            "Income",
            "pay1",
        )?;
        insert_tx(
            checking_id,
            make_date(m_ago, 15),
            "Acme Corp Payroll",
            "ACH CREDIT ACME CORP PAYROLL PPD",
            345_000,
            "Income",
            "pay2",
        )?;

        // Housing & fixed bills
        insert_tx(
            checking_id,
            make_date(m_ago, 2),
            "Avalon Apartments",
            "ACH DEBIT AVALON BAY RENT",
            -215_000,
            "Housing",
            "rent",
        )?;
        insert_tx(
            checking_id,
            make_date(m_ago, 18),
            "Credit Union Auto Loan",
            "AUTOPAY CU AUTO LOAN #1105",
            -38_500,
            "Transport & Travel",
            "auto",
        )?;
        insert_tx(
            checking_id,
            make_date(m_ago, 20),
            "GEICO Auto Insurance",
            "GEICO *AUTO INS 800-841-3000",
            -14_200,
            "Insurance",
            "ins",
        )?;
        insert_tx(
            checking_id,
            make_date(m_ago, 22),
            "City Power & Light",
            "CITY POWER UTIL BILLPAY",
            -(11_200 + (m_ago as i64 % 3) * 850),
            "Bills & Utilities",
            "power",
        )?;

        // Price hikes!
        let xfinity_amt = if m_ago <= 1 { -9_499 } else { -7_999 };
        insert_tx(
            card_id,
            make_date(m_ago, 6),
            "Comcast Xfinity",
            "COMCAST CALIFORNIA XFINITY",
            xfinity_amt,
            "Bills & Utilities",
            "isp",
        )?;

        let netflix_amt = if m_ago == 0 { -1_799 } else { -1_549 };
        insert_tx(
            card_id,
            make_date(m_ago, 9),
            "Netflix",
            "NETFLIX.COM LOS GATOS CA",
            netflix_amt,
            "Subscriptions",
            "nflx",
        )?;

        let spotify_amt = if m_ago <= 1 { -1_199 } else { -1_099 };
        insert_tx(
            card_id,
            make_date(m_ago, 12),
            "Spotify",
            "SPOTIFY USA NEW YORK NY",
            spotify_amt,
            "Subscriptions",
            "spot",
        )?;

        // Overlapping streaming & cloud storage
        insert_tx(
            card_id,
            make_date(m_ago, 14),
            "Max",
            "HBO MAX SUBSCRIPTION",
            -1_699,
            "Subscriptions",
            "max",
        )?;
        insert_tx(
            card_id,
            make_date(m_ago, 16),
            "Hulu",
            "HULU 877-8244858 CA",
            -1_799,
            "Subscriptions",
            "hulu",
        )?;
        insert_tx(
            card_id,
            make_date(m_ago, 4),
            "Apple iCloud+",
            "APPLE.COM/BILL ICLOUD 2TB",
            -999,
            "Subscriptions",
            "icloud",
        )?;
        insert_tx(
            card_id,
            make_date(m_ago, 19),
            "Dropbox Plus",
            "DROPBOX*PLUS SAN FRANCISCO",
            -1_199,
            "Subscriptions",
            "dropbox",
        )?;

        // SaaS, gym, mobile, news
        insert_tx(
            card_id,
            make_date(m_ago, 7),
            "ChatGPT Plus",
            "OPENAI *CHATGPT SUBSCR",
            -2_000,
            "Subscriptions",
            "openai",
        )?;
        insert_tx(
            card_id,
            make_date(m_ago, 11),
            "Adobe Creative Cloud",
            "ADOBE *CREATIVE CLOUD",
            -5_999,
            "Subscriptions",
            "adobe",
        )?;
        insert_tx(
            card_id,
            make_date(m_ago, 17),
            "Planet Fitness",
            "PLANET FITNESS CLUB #402",
            -2_499,
            "Health & Fitness",
            "gym",
        )?;
        insert_tx(
            card_id,
            make_date(m_ago, 24),
            "Verizon Wireless",
            "VZWRLSS*APOCC VISB",
            -8_500,
            "Bills & Utilities",
            "vzw",
        )?;
        insert_tx(
            card_id,
            make_date(m_ago, 26),
            "NYTimes Digital",
            "NYTIMES DIGITAL SUBS",
            -1_700,
            "Subscriptions",
            "nyt",
        )?;

        // Variable everyday spending
        let groceries = [
            (3, "Trader Joe's", "TRADER JOE S #142", -9_420_i64),
            (10, "Whole Foods Market", "WHOLEFDS MKT #1024", -12_850_i64),
            (17, "Trader Joe's", "TRADER JOE S #142", -8_640_i64),
            (24, "Costco Wholesale", "COSTCO WHSE #0471", -16_230_i64),
        ];
        for (i, (d_num, m, raw, base)) in groceries.iter().enumerate() {
            let jitter = ((m_ago as i64 * 1731 + i as i64 * 911) % 3_600) - 1_800;
            insert_tx(
                card_id,
                make_date(m_ago, *d_num),
                m,
                raw,
                base + jitter,
                "Groceries",
                &format!("gr{}", i),
            )?;
        }

        let dining = [
            (5, "Sweetgreen", "TST* SWEETGREEN #44", -1_875_i64),
            (8, "Starbucks", "STARBUCKS STORE 04812", -745_i64),
            (13, "Osteria Bella", "SQ *OSTERIA BELLA", -8_450_i64),
            (21, "Chipotle", "CHIPOTLE 2910 ONLINE", -1_620_i64),
            (25, "Blue Bottle Coffee", "SQ *BLUE BOTTLE COFFEE", -890_i64),
            (27, "DoorDash", "DOORDASH*THAI BASIL", -4_380_i64),
        ];
        for (idx, (d_num, m, raw, base)) in dining.iter().enumerate() {
            let jitter = ((m_ago as i64 * 1123 + idx as i64 * 577) % 1_200) - 600;
            insert_tx(
                card_id,
                make_date(m_ago, *d_num),
                m,
                raw,
                base + jitter,
                "Dining",
                &format!("dn{}", idx),
            )?;
        }

        let misc = [
            (
                6,
                "Shell Oil",
                "SHELL OIL 57442910",
                -5_420_i64,
                "Transport & Travel",
            ),
            (15, "Amazon", "AMZN MKTP US*2K9X18", -6_890_i64, "Shopping"),
            (21, "Target", "TARGET 00019284", -5_240_i64, "Shopping"),
            (
                23,
                "Shell Oil",
                "SHELL OIL 57442910",
                -5_180_i64,
                "Transport & Travel",
            ),
            (
                26,
                "CVS Pharmacy",
                "CVS/PHARMACY #04129",
                -2_890_i64,
                "Health & Fitness",
            ),
        ];
        for (idx, (d_num, m, raw, base, cat)) in misc.iter().enumerate() {
            let jitter = ((m_ago as i64 * 1949 + idx as i64 * 733) % 2_400) - 1_200;
            insert_tx(
                card_id,
                make_date(m_ago, *d_num),
                m,
                raw,
                base + jitter,
                cat,
                &format!("ms{}", idx),
            )?;
        }
    }

    // Add one unusual/large charge in the current month for anomaly detection
    insert_tx(
        card_id,
        now.add_days(-3),
        "Apple Store",
        "APPLE.COM/US R284 ONLINE",
        -42_900,
        "Shopping",
        "unusual1",
    )?;

    // Monthly budgets
    let budgets = [
        ("Groceries", 55_000_i64),
        ("Dining", 25_000_i64),
        ("Subscriptions", 18_000_i64),
        ("Bills & Utilities", 32_000_i64),
        ("Shopping", 30_000_i64),
        ("Transport & Travel", 55_000_i64),
        ("Health & Fitness", 12_000_i64),
    ];
    for (cat, limit) in budgets {
        db.execute(
            "INSERT INTO budgets (id, category, monthly_limit_cents) VALUES (?1, ?2, ?3)",
            &[Val::from(new_id("bud")), Val::from(cat), Val::from(limit)],
        )?;
    }

    // Savings goals
    let goals = [
        (
            "Emergency Fund (6 Months)",
            2_400_000_i64,
            1_845_000_i64,
            Some("2027-06-01"),
            50_000_i64,
            "#0d9488",
        ),
        (
            "Japan Autumn Trip",
            450_000_i64,
            295_000_i64,
            Some("2027-10-01"),
            25_000_i64,
            "#d97706",
        ),
        (
            "Home Down Payment",
            6_000_000_i64,
            2_180_000_i64,
            Some("2029-01-01"),
            120_000_i64,
            "#2563eb",
        ),
    ];
    for (name, target, curr, tdate, monthly, color) in goals {
        db.execute(
            "INSERT INTO savings_goals (id, name, target_cents, current_cents, target_date, monthly_contribution_cents, color)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            &[
                Val::from(new_id("goal")),
                Val::from(name),
                Val::from(target),
                Val::from(curr),
                Val::from(tdate),
                Val::from(monthly),
                Val::from(color),
            ],
        )?;
    }

    // 6-month historical net worth snapshots
    let current_assets: i64 = 482_500 + 1_845_000 + 6_420_000;
    let current_liab: i64 = 142_850 + 1_180_000;
    let deltas = [
        (5, -620_000_i64, 185_000_i64),
        (4, -490_000_i64, 145_000_i64),
        (3, -340_000_i64, 105_000_i64),
        (2, -210_000_i64, 70_000_i64),
        (1, -95_000_i64, 35_000_i64),
        (0, 0_i64, 0_i64),
    ];
    for (m_ago, a_delta, l_delta) in deltas {
        let d = make_date(m_ago, 1);
        let a = current_assets + a_delta;
        let l = current_liab + l_delta;
        db.execute(
            "INSERT OR REPLACE INTO networth_snapshots (month, assets_cents, liabilities_cents, net_worth_cents)
             VALUES (?1, ?2, ?3, ?4)",
            &[Val::from(d.format_ym()), Val::from(a), Val::from(l), Val::from(a - l)],
        )?;
    }

    crate::detector::run_recurring_detection(db)?;
    Ok(())
}
