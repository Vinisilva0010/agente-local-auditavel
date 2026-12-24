#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
echo "Checking required setup files..."
for f in CLAUDE.md README.md PROGRESS.md SECURITY.md docs/validacao-desenho.md docs/arquitetura-e-testes.md docs/seguranca-e-credito.md; do
  test -f "$f" || { echo "Missing $f"; exit 1; }
done
if grep -RInE "(BEGIN (RSA|OPENSSH|EC) PRIVATE KEY|api[_-]?key[[:space:]]*=[[:space:]]*[^[:space:]]+|token[[:space:]]*=[[:space:]]*[^[:space:]]+)" --exclude-dir=.git .; then
  echo "Possible secret found. Stop and review."
  exit 1
fi
echo "Setup OK. Once code exists, this script must run the milestone tests, build, and lint."
