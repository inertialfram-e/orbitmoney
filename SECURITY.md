# Security Policy

## Local-First Privacy Model

- All accounts, transactions, budgets, rules, and bank-sync tokens stay in your local SQLite database (`ORBITMONEY_DB`).
- OrbitMoney ships with zero telemetry, zero analytics trackers, and zero cloud lock-in.
- **Network binding warning**: By default OrbitMoney binds to `0.0.0.0:8080` for Docker convenience without built-in authentication. For single-user desktop use, bind to `127.0.0.1` (`ORBITMONEY_HOST=127.0.0.1`). If exposing on a LAN or internet, place OrbitMoney behind a reverse proxy with TLS and authentication.

## Built-In Hardening Controls

- **Parameterized SQLite queries** — All user inputs are bound via `sqlite3_bind_*` prepared statements (no SQL string interpolation).
- **SSRF protection (`src/sync.rs`)** — SimpleFIN Claim/Access URLs must use public `https://` endpoints (rejecting `http://`, `file://`, control characters, `localhost`, `.local`/`.internal`, loopback, link-local, and RFC1918 private IPs), and `curl` enforces `--proto =https`.
- **CSV formula-injection neutralization (`src/api.rs`)** — Exported text cells starting with `=`, `+`, `-`, `@`, `\t`, or `\r` are prefixed with `'` before quoting.
- **HTTP server bounds (`src/http.rs`)** — Enforces request-line limit (8 KB), header caps (100 lines / 64 KB), body limit (10 MB with HTTP `413`), and security headers (`X-Content-Type-Options: nosniff`, `X-Frame-Options: DENY`, `Referrer-Policy: no-referrer`).
- **JSON parser hardening (`src/json.rs`)** — Enforces nesting depth cap (`128`), validates UTF-16 surrogate pairs without underflow, and rejects non-finite numbers (`NaN`/`inf`).
- **Exact decimal parsing (`src/importer.rs`)** — Parses currency amounts with checked `i128` arithmetic instead of floating-point parsing.

## Reporting a Vulnerability

Please report security issues privately using **GitHub Security Advisories** ("Report a vulnerability" in the repository's **Security** tab) rather than opening a public issue. Include:
- Affected file/endpoint and version/commit
- Minimal reproduction steps (using synthetic/anonymized data only)
- Impact assessment

We aim to acknowledge reports within 72 hours.
