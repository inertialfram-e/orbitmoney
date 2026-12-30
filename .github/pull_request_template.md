## Summary

Describe what changed and why.

## Checklist

- [ ] Keeps zero external Rust crate dependencies (`Cargo.toml` unchanged)
- [ ] `cargo fmt --all -- --check` passes
- [ ] `cargo clippy --all-targets -- -D warnings` passes
- [ ] `cargo test` passes
- [ ] `node --check static/app.js && node --check static/charts.js` passes (if UI changed)
- [ ] `./scripts/formal-check.sh` passes (zero `sorry`/`admit`/custom axioms, TLC deadlock-free)
- [ ] No real financial data, tokens, or secrets committed
