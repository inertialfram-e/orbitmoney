# OrbitMoney

[![CI](https://github.com/inertialfram-e/orbitmoney/actions/workflows/ci.yml/badge.svg)](https://github.com/inertialfram-e/orbitmoney/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-0f766e.svg)](LICENSE)
[![Rust: Zero Crates](https://img.shields.io/badge/Rust-zero%20external%20crates-orange.svg)](Cargo.toml)
[![Formal Verification: Lean 4 & TLA+](https://img.shields.io/badge/Formal%20Verification-Lean%204%20%26%20TLA%2B-2563eb.svg)](.formal-verify.json)

**Open-source, self-hosted alternative to Rocket Money — built in pure, zero-dependency Rust + SQLite.**

OrbitMoney compiles in ~3 seconds into a single standalone native binary (~1.3 MB) with the entire web UI embedded inside. Keep 100% of your financial data locally in SQLite with zero cloud lock-in, zero subscription fees, and zero external crate bloat.

## Features

- **Automatic Subscription & Price-Hike Radar (`src/detector.rs`)**
  - Auto-detects weekly, biweekly, monthly, quarterly, and annual recurring bills & paychecks from transaction history.
  - Flags **quiet price hikes** (e.g. `$15.49 -> $17.99 (+16.1%)`), **overlapping/duplicate services** (multiple video streaming, cloud storage, or music plans), **unusual large charges**, and **low checking balances**.
  - Runs atomically inside SQLite `BEGIN IMMEDIATE` / `COMMIT` transactions with composite `(merchant, is_income)` keys and clamped savings bounds.
- **Bills Calendar & 60-Day Cash Flow Forecast**
  - Interactive monthly calendar showing every upcoming bill and paycheck date.
  - 60-day projected checking balance chart with a low-balance warning line so you spot dips before overdrafting.
- **Cancel & Negotiate Hub (`src/cancel_hub.rs`)**
  - Curated directory of 18+ major providers with direct cancellation URLs, difficulty ratings, step-by-step instructions, and retention tips.
  - Built-in generator for **cancellation emails** (with `mailto:` launch), **formal certified-mail letters** (for gyms/stubborn bills), and **bill-negotiation phone scripts** pre-filled with your detected price hike and competitor leverage.
  - Tracks **Annual Savings Realized** whenever you cancel or negotiate a bill down — and immediately reduces projected recurring burn.
- **Zero-Cost CSV / OFX / QFX Statement Importer (`src/importer.rs`)**
  - Supports Chase, Bank of America, Amex, Capital One, Mint, generic CSVs, and OFX/QFX files.
  - Exact checked `i128` decimal parsing, SHA-256 deterministic deduplication, UTF-8-safe merchant cleanup, and customizable auto-categorization rules.
- **Smart Budgets, Net Worth & Savings Goals**
  - Category budgets with day-of-month pacing markers, 6-month income vs. spending charts, assets vs. liabilities net worth tracking, and goal contribution milestones.
- **Optional Bank Sync Adapters (`src/sync.rs`)**
  - **SimpleFIN Bridge**: Claim a Base64 Setup Token and sync US/Canada accounts locally.
  - **Plaid API**: Bring-your-own Sandbox / Development / Production keys.

## Formal Verification

Core financial and calendar invariants are formally specified and verified with **zero `sorry`, zero `admit`, and zero custom axioms**:

- **Lean 4 Proofs (`proofs/OrbitMoneyProofs/`)**:
  - `FinancialKernel.lean`: proves `assets_nonneg`, `liabilities_nonneg`, `netWorth_eq_sumBalances`, `annualMultiplier_pos`, `annualCost_ge_charge`, `annualCost_mono`, `clamp_bounds`, `computeSavedAnnual_bounds`, `active_and_ignored_zero_savings`, `effectiveAnnualCost_bounds`, `negotiated_conservation`, `income_never_hikes`, `detectPriceHike_nonneg`, `detectPriceHike_implies_increase`, `no_increase_no_hike`, and `budget_conservation`.
  - `DateMath.lean`: proves `daysInMonth_bounds`, `addMonths_preserves_valid`, `unix_epoch_is_zero`, and `hinnant_boundary_roundtrips`.
- **TLA+ Specifications (`specs/`)**:
  - `RecurringLifecycle.tla`: model-checks atomic rescans, idempotent imports, clamped status/savings updates, income hike exclusion, and orphan-free transaction links with deadlock checking enabled.
  - `CashFlowForecast.tla`: model-checks daily running balance accounting, lowest-balance bounds, min-day validity, and low-balance alert accuracy with deadlock checking enabled.
- Run locally via `./scripts/formal-check.sh` (and automatically in GitHub Actions CI via `.github/workflows/ci.yml`). See [CONTRIBUTING.md](CONTRIBUTING.md) for toolchain installation.

## Security & Privacy

- **100% local SQLite storage** with parameterized prepared statements (`sqlite3_bind_*`).
- **SSRF protection** on SimpleFIN URLs (public `https://` only, rejecting private/loopback/link-local IPs and enforcing `curl --proto =https`).
- **CSV formula-injection neutralization** on exported spreadsheets (`=`, `+`, `-`, `@`, `\t`, `\r` prefixed with `'`).
- **Hardened HTTP/1.1 & JSON parsers** (header caps, 10 MB body limit returning `413`, `nosniff`/`DENY`/`no-referrer` headers, JSON depth cap `128`, UTF-16 surrogate validation, and non-finite number rejection).
- See [SECURITY.md](SECURITY.md) for deployment advice (bind `ORBITMONEY_HOST=127.0.0.1` for single-user local use or place behind TLS + auth on a LAN).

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
| `ORBITMONEY_HOST` | `0.0.0.0` | Bind address (use `127.0.0.1` for local-only) |
| `ORBITMONEY_PORT` | `8080` | HTTP port |
| `ORBITMONEY_DB` | `data/orbitmoney.db` | SQLite database file path |
| `ORBITMONEY_SEED_DEMO` | `true` | Seed sample data if DB is empty |
| `PLAID_ENV` | `sandbox` | Optional: `sandbox`, `development`, or `production` |
| `PLAID_CLIENT_ID` | *(unset)* | Optional Plaid Client ID |
| `PLAID_SECRET` | *(unset)* | Optional Plaid Secret |

## Running Tests & Checks
```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
./scripts/formal-check.sh
```

## Architecture
- **Zero external Rust crates**: pure Rust HTTP/1.1 server (`src/http.rs`), RFC 8259 JSON parser (`src/json.rs`), civil calendar math (`src/date.rs`), FIPS 180-4 SHA-256 & Base64 (`src/crypto.rs`), safe RAII `libsqlite3` wrapper (`src/sqlite.rs`), and embedded static assets (`src/assets.rs`).
- **License**: [MIT](LICENSE)
