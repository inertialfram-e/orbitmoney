# OrbitMoney

**Open-source, self-hosted alternative to Rocket Money — built in pure, zero-dependency Rust + SQLite.**

OrbitMoney compiles in ~2 seconds into a single standalone native binary with the entire web UI embedded inside. Keep 100% of your financial data locally in SQLite with zero cloud lock-in, zero subscription fees, and zero external crate bloat.

## Features

- **Automatic Subscription & Price-Hike Radar (`src/detector.rs`)**
  - Auto-detects weekly, biweekly, monthly, quarterly, and annual recurring bills & paychecks from transaction history.
  - Flags **quiet price hikes** (e.g. `$15.49 -> $17.99 (+16.1%)`), **overlapping/duplicate services** (multiple video streaming or cloud storage plans), **unusual large charges**, and **low checking balances**.
- **Bills Calendar & 60-Day Cash Flow Forecast**
  - Interactive monthly calendar showing every upcoming bill and paycheck date.
  - 60-day projected checking balance chart with a low-balance warning line so you spot dips before overdrafting.
- **Cancel & Negotiate Hub (`src/cancel_hub.rs`)**
  - Curated directory of 18+ major providers with direct cancellation URLs, difficulty ratings, step-by-step instructions, and retention tips.
  - Built-in generator for **cancellation emails** (with `mailto:` launch), **formal certified-mail letters** (for gyms/stubborn bills), and **bill-negotiation phone scripts** pre-filled with your detected price hike and competitor leverage.
  - Tracks **Annual Savings Realized** whenever you cancel or negotiate a bill down.
- **Zero-Cost CSV / OFX / QFX Statement Importer (`src/importer.rs`)**
  - Supports Chase, Bank of America, Amex, Capital One, Mint, generic CSVs, and OFX/QFX files.
  - SHA-256 deterministic deduplication, automatic merchant cleanup, and customizable auto-categorization rules.
- **Smart Budgets, Net Worth & Savings Goals**
  - Category budgets with day-of-month pacing markers, 6-month income vs. spending charts, assets vs. liabilities net worth tracking, and goal contribution milestones.
- **Optional Bank Sync Adapters (`src/sync.rs`)**
  - **SimpleFIN Bridge**: Claim a Base64 Setup Token and sync US/Canada accounts locally.
  - **Plaid API**: Bring-your-own Sandbox / Development / Production keys.

## Quickstart

### Prerequisites
- Rust (`rustc` / `cargo`) and `libsqlite3-dev` (preinstalled on most Linux/macOS setups).

### Run Locally
```bash
cargo run --release
```
Then open `http://localhost:8080`. On first launch, OrbitMoney seeds a realistic 6-month demo dataset (including price hikes and overlapping subscriptions) so you can explore immediately—clear it anytime in **Bank Sync & Settings** to import your own statements.

### Run with Docker
```bash
docker compose up -d --build
```

## Configuration (Environment Variables)

| Variable | Default | Description |
| :--- | :--- | :--- |
| `ORBITMONEY_HOST` | `0.0.0.0` | Bind address |
| `ORBITMONEY_PORT` | `8080` | HTTP port |
| `ORBITMONEY_DB` | `data/orbitmoney.db` | SQLite database file path |
| `ORBITMONEY_SEED_DEMO` | `true` | Seed sample data if DB is empty |
| `PLAID_ENV` | `sandbox` | Optional: `sandbox`, `development`, or `production` |
| `PLAID_CLIENT_ID` | *(unset)* | Optional Plaid Client ID |
| `PLAID_SECRET` | *(unset)* | Optional Plaid Secret |

## Running Tests
```bash
cargo test
```

## Architecture
- **Zero external Rust crates**: pure Rust HTTP/1.1 server (`src/http.rs`), RFC 8259 JSON parser (`src/json.rs`), civil calendar math (`src/date.rs`), FIPS 180-4 SHA-256 & Base64 (`src/crypto.rs`), safe RAII `libsqlite3` wrapper (`src/sqlite.rs`), and embedded static assets (`src/assets.rs`).
- **License**: MIT
