#!/usr/bin/env bash
# Comando único do dono: compila e sobe a demo local com dados sintéticos.
set -euo pipefail
cd "$(dirname "$0")/.."

[ "${1:-}" = "--reset" ] && rm -rf .data

command -v cargo >/dev/null || PATH="$HOME/.cargo/bin:$PATH"
if ! command -v cargo >/dev/null; then
  echo "Falta o Rust. Rode: sudo apt install -y rustup build-essential && rustup default stable && ./scripts/dev.sh"
  exit 1
fi
if ! command -v cc >/dev/null; then
  echo "Falta o compilador C. Rode: sudo apt install -y build-essential && ./scripts/dev.sh"
  exit 1
fi

echo "Compilando (a primeira vez baixa as dependências fixadas no Cargo.lock)..."
if ! cargo build --release --locked --quiet; then
  echo "A compilação falhou. Rode: rustup update stable && ./scripts/dev.sh"
  exit 1
fi
exec ./target/release/agente
