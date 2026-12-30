# Contributing to OrbitMoney

Thank you for contributing to OrbitMoney! This repository prioritizes simplicity, local-first privacy, **zero external Rust crate dependencies**, and formally verified core invariants.

## Principles

1. **Zero external Rust crates** — OrbitMoney compiles offline in seconds against standard `libsqlite3`. Avoid adding crates to `Cargo.toml`.
2. **Exact integer money math** — Represent all monetary values in integer cents (`i64` / checked `i128` during parsing/aggregation), never floating-point dollars.
3. **Never commit sensitive data** — Always anonymize bank CSV/OFX fixtures, account IDs, and tokens.
4. **Keep proofs & specs aligned** — Changes to `src/detector.rs`, `src/date.rs`, or recurring/forecast logic in `src/api.rs` must preserve the invariants in `proofs/` and `specs/`.

## Local Development Checks

```bash
# Rust checks (required)
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release

# Frontend syntax checks
node --check static/app.js
node --check static/charts.js
```

## Formal Verification (Lean 4 & TLA+)

OrbitMoney uses `.formal-verify.json` with zero-dependency Lean 4 proofs (`proofs/`) and TLA+ model checking (`specs/`).

### Install toolchains
```bash
# Lean 4 via elan
curl -sSfL https://raw.githubusercontent.com/leanprover/elan/master/elan-init.sh \
  | sh -s -- -y --default-toolchain "$(tr -d '[:space:]' < proofs/lean-toolchain)"

# TLA+ TLC (requires Java 21+)
curl -fsSL --create-dirs -o "$HOME/.local/share/tla/tla2tools.jar" \
  https://github.com/tlaplus/tlaplus/releases/download/v1.8.0/tla2tools.jar
```

### Run verification
```bash
./scripts/formal-check.sh
```

No `sorry`, `admit`, `sorryAx`, or custom axioms are permitted in `.lean` files, and TLC deadlock checking remains enabled.
