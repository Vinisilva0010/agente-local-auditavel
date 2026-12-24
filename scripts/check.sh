#!/usr/bin/env bash
# Milestone close: required files, secrets, lint, tests, build, and evals.
set -euo pipefail
cd "$(dirname "$0")/.."
for f in CLAUDE.md README.md PROGRESS.md SECURITY.md docs/validacao-desenho.md docs/arquitetura-e-testes.md docs/seguranca-e-credito.md; do
  test -f "$f" || { echo "Missing $f"; exit 1; }
done
if git grep -InE "BEGIN [A-Z ]*PRIVATE KEY|(api[_-]?key|token|secret)[[:space:]]*[:=][[:space:]]*['\"][A-Za-z0-9_\-]{16,}" -- . ':!scripts/check.sh'; then
  echo "Possible secret found. Stop and review."
  exit 1
fi
cargo clippy --locked --all-targets --quiet -- -D warnings
cargo test --locked --quiet
cargo build --release --locked --quiet
AGENTE_DADOS="$(mktemp -d)" ./target/release/agente eval >/dev/null
echo "OK"
