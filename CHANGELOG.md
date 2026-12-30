# Changelog

All notable changes to OrbitMoney are documented in this file.

## [Unreleased]

### Added
- **Formal verification suite** (`.formal-verify.json`, `scripts/formal-check.sh`):
  - Zero-dependency **Lean 4** proofs (`proofs/OrbitMoneyProofs/`) covering net worth accounting, cadence multipliers, savings clamping, effective cost conservation, price-hike safety, budget conservation, calendar month bounds, `addMonths` validity preservation, and Hinnant epoch boundary roundtrips.
  - **TLA+** specifications (`specs/RecurringLifecycle.tla`, `specs/CashFlowForecast.tla`) model-checking recurring lifecycle atomicity, composite-key preservation, orphan-free transaction links, balance accounting, and low-balance alert accuracy with deadlock checking enabled.
- **GitHub polish & CI**:
  - Added `.github/workflows/ci.yml` (`rust`, `frontend`, `docker`, and `formal-verification` jobs).
  - Added issue templates, pull request template, `CONTRIBUTING.md`, `SECURITY.md`, and `CHANGELOG.md`.
- **Spec-to-code bridge & hardening tests** in `src/main.rs` (exact decimal parsing, UTF-8 OFX/merchant handling, JSON hardening, CSV injection neutralization, SSRF validation, net worth accounting identity, recurring lifecycle invariant trace, and 400-year Hinnant date cycle verification).

### Changed
- `recurring_items` uniqueness changed to composite `UNIQUE(merchant, is_income)` so a merchant with both recurring inflows and outflows never collides.
- `run_recurring_detection` executes all deletes, inserts, and transaction re-links atomically inside `BEGIN IMMEDIATE` / `COMMIT` (with `ROLLBACK` on error) and clamps preserved savings to `[0, annual_cost_cents]`.
- `effective_annual_cost` now deducts negotiated annual savings from projected annual/monthly recurring burn on Overview and Subscriptions views.
- `handle_update_recurring` validates status values and clamps explicit `saved_annual_cents` to `[0, annual_cost_cents]`.
- `parse_amount_cents` replaced floating-point parsing with exact checked `i128` decimal parsing (half-up rounding on the 3rd fractional digit).
- `Dockerfile` updated to `rust:1-slim-bookworm`.

### Fixed
- HTTP parameterized routes now return `405 Method Not Allowed` instead of `404 Not Found` for unsupported methods.
- HTTP server caps header lines/bytes, rejects oversized bodies with `413 Payload Too Large`, and emits `nosniff`/`DENY`/`no-referrer` headers.
- JSON parser rejects nesting depths > `128`, invalid UTF-16 surrogates (fixing potential subtraction underflow), and non-finite numbers.
- CSV export neutralizes OWASP spreadsheet formula injection (`=`, `+`, `-`, `@`, `\t`, `\r`).
- Merchant normalization and OFX tag scanning use `.to_ascii_uppercase()` before byte-slice indexing to prevent panics on multibyte UTF-8 characters.
- Slash-delimited date parsing rejects negative year/month inputs and validates `1900..=9999` year bounds.
- SimpleFIN claim/access URLs validate public `https://` hosts against SSRF targets and pass `--proto =https` to `curl`.
- Resolved all `cargo clippy --all-targets -- -D warnings` lints and formatted code with `cargo fmt`.

## [0.1.0] - 2026-12-28

### Added
- Initial release of OrbitMoney: zero-dependency Rust + SQLite backend with embedded SPA frontend.
- CSV / OFX / QFX statement importer with SHA-256 deduplication, merchant cleanup, and auto-categorization rules.
- Automatic recurring subscription, price-hike, overlapping-plan, and unusual-charge radar.
- Interactive Bills Calendar with 60-day projected checking balance forecast.
- Cancel & Negotiate Hub with 18 provider guides and email/letter/phone script generator.
- Budgets with day-of-month pace markers, Net Worth & Savings Goals, Light/Dark themes, and optional SimpleFIN / Plaid sync adapters.
- Docker / Docker Compose packaging and MIT license.
