#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export PATH="$HOME/.elan/bin:$PATH"

echo "==> [1/3] Static Lean 4 & TLA+ hygiene checks"
python3 - "$ROOT_DIR" <<'PY'
import re, sys
from pathlib import Path

root = Path(sys.argv[1])
errors = []

forbidden = re.compile(r"\b(sorry|admit|sorryAx)\b")
axiom_re = re.compile(r"^\s*(?:private\s+|protected\s+)?axiom\s+([A-Za-z0-9_'.]+)")

def strip_lean(src: str) -> str:
    out, i, n, depth, line_c, in_str = [], 0, len(src), 0, False, False
    while i < n:
        ch, nxt = src[i], (src[i+1] if i+1 < n else "")
        if line_c:
            if ch == "\n": line_c = False; out.append("\n")
            else: out.append(" ")
            i += 1; continue
        if depth > 0:
            if ch == "/" and nxt == "-": depth += 1; out.append("  "); i += 2; continue
            if ch == "-" and nxt == "/": depth -= 1; out.append("  "); i += 2; continue
            out.append("\n" if ch == "\n" else " "); i += 1; continue
        if in_str:
            if ch == "\\" and i+1 < n: out.append("\n" if nxt == "\n" else "  "); i += 2; continue
            if ch == '"': in_str = False; out.append(" "); i += 1; continue
            out.append("\n" if ch == "\n" else " "); i += 1; continue
        if ch == "-" and nxt == "-": line_c = True; out.append("  "); i += 2; continue
        if ch == "/" and nxt == "-": depth = 1; out.append("  "); i += 2; continue
        if ch == '"': in_str = True; out.append(" "); i += 1; continue
        out.append(ch); i += 1
    return "".join(out)

lean_files = sorted((root / "proofs").rglob("*.lean"))
if not lean_files:
    errors.append("No .lean files found in proofs/")
for lf in lean_files:
    cleaned = strip_lean(lf.read_text(encoding="utf-8"))
    for idx, line in enumerate(cleaned.splitlines(), 1):
        m = forbidden.search(line)
        if m:
            errors.append(f"{lf.relative_to(root)}:{idx}: forbidden '{m.group(1)}'")
        ax = axiom_re.match(line)
        if ax:
            errors.append(f"{lf.relative_to(root)}:{idx}: unauthorized axiom '{ax.group(1)}'")

for cfg in sorted((root / "specs").glob("*.cfg")):
    tla = cfg.with_suffix(".tla")
    if not tla.is_file():
        errors.append(f"Missing matching .tla for {cfg.relative_to(root)}")
    txt = cfg.read_text(encoding="utf-8")
    stripped = re.sub(r"\\\*.*", "", txt)
    stripped = re.sub(r"\(\*.*?\*\)", "", stripped, flags=re.S)
    has_spec = bool(re.search(r"^\s*SPECIFICATION\s+\S+", stripped, re.M))
    has_init = bool(re.search(r"^\s*INIT\s+\S+", stripped, re.M))
    has_next = bool(re.search(r"^\s*NEXT\s+\S+", stripped, re.M))
    if not (has_spec or (has_init and has_next)):
        errors.append(f"{cfg.relative_to(root)} must declare SPECIFICATION or INIT+NEXT")
    if not re.search(r"^\s*INVARIANT\s+\S+", stripped, re.M):
        errors.append(f"{cfg.relative_to(root)} must declare at least one INVARIANT")

if errors:
    for e in errors:
        print(f"ERROR: {e}", file=sys.stderr)
    sys.exit(1)
print(f"Static checks passed ({len(lean_files)} Lean files checked).")
PY

echo "==> [2/3] Building Lean 4 proofs & auditing axioms"
if ! command -v lake >/dev/null 2>&1; then
  echo "ERROR: 'lake' (Lean 4) not found on PATH." >&2
  exit 2
fi
LEAN_LOG="$(mktemp)"
trap 'rm -f "$LEAN_LOG"' EXIT
(cd "$ROOT_DIR/proofs" && lake build) 2>&1 | tee "$LEAN_LOG"
if grep -qE "sorryAx|depends on axioms:.*[^A-Za-z0-9_.](sorryAx)" "$LEAN_LOG"; then
  echo "ERROR: Forbidden axiom sorryAx detected in Lean build output!" >&2
  exit 1
fi
# Ensure any printed axiom list only contains standard Lean 4 axioms
python3 - "$LEAN_LOG" <<'PY'
import re, sys
from pathlib import Path
allowed = {"propext", "Classical.choice", "Quot.sound"}
txt = Path(sys.argv[1]).read_text(encoding="utf-8", errors="replace")
bad = []
for m in re.finditer(r"depends on axioms:\s*\[([^\]]+)\]", txt):
    for ax in [a.strip() for a in m.group(1).split(",") if a.strip()]:
        if ax not in allowed:
            bad.append(ax)
if bad:
    print(f"ERROR: Non-standard Lean axioms found: {sorted(set(bad))}", file=sys.stderr)
    sys.exit(1)
print("Lean 4 axiom audit passed (only standard axioms or none).")
PY

echo "==> [3/3] Model-checking TLA+ specifications with TLC (deadlock check enabled)"
TLA_JAR="${TLA2TOOLS_JAR:-$HOME/.local/share/tla/tla2tools.jar}"
if [[ ! -f "$TLA_JAR" ]]; then
  echo "ERROR: tla2tools.jar not found at $TLA_JAR (set TLA2TOOLS_JAR)." >&2
  exit 2
fi
if ! command -v java >/dev/null 2>&1; then
  echo "ERROR: 'java' not found on PATH." >&2
  exit 2
fi

for spec in RecurringLifecycle CashFlowForecast; do
  echo "--> Checking specs/${spec}.tla"
  METADIR="$(mktemp -d)"
  java -XX:+UseParallelGC -cp "$TLA_JAR" tlc2.TLC \
    -workers auto \
    -cleanup \
    -metadir "$METADIR" \
    -config "$ROOT_DIR/specs/${spec}.cfg" \
    "$ROOT_DIR/specs/${spec}.tla"
  rm -rf "$METADIR"
done

echo "==> All formal verification checks PASSED!"
