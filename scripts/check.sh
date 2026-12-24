#!/usr/bin/env bash
# Fechamento de marco: segredos, formato, lint, testes e build.
set -euo pipefail
cd "$(dirname "$0")/.."
if git grep -InE "BEGIN [A-Z ]*PRIVATE KEY|(api[_-]?key|token|secret)[[:space:]]*[:=][[:space:]]*['\"][A-Za-z0-9_\-]{16,}" -- . ':!scripts/check.sh'; then
  echo "Possível segredo encontrado. Pare e revise."
  exit 1
fi
cargo clippy --locked --all-targets --quiet -- -D warnings
cargo test --locked --quiet
cargo build --release --locked --quiet
AGENTE_DADOS="$(mktemp -d)" ./target/release/agente eval >/dev/null
echo "OK"
