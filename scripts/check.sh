#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
echo "Checando arquivos obrigatórios do setup..."
for f in CLAUDE.md README.md PROGRESS.md SECURITY.md docs/validacao-desenho.md docs/arquitetura-e-testes.md docs/seguranca-e-credito.md; do
  test -f "$f" || { echo "Falta $f"; exit 1; }
done
if grep -RInE "(BEGIN (RSA|OPENSSH|EC) PRIVATE KEY|api[_-]?key[[:space:]]*=[[:space:]]*[^[:space:]]+|token[[:space:]]*=[[:space:]]*[^[:space:]]+)" --exclude-dir=.git .; then
  echo "Possível segredo encontrado. Pare e revise."
  exit 1
fi
echo "Setup OK. Quando houver código, este script deve rodar testes, build e lint do marco."
