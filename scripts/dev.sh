#!/usr/bin/env bash
# The owner's one command: builds and starts the local demo with synthetic data.
set -euo pipefail
cd "$(dirname "$0")/.."

# Starting over archives the previous folder (the proof is never deleted).
if [ "${1:-}" = "--reset" ] && [ -d .data ]; then
  mv .data ".data-old-$(date +%Y%m%d-%H%M%S-%N)"
fi

command -v cargo >/dev/null || PATH="$HOME/.cargo/bin:$PATH"
if ! command -v cargo >/dev/null; then
  echo "Rust is missing. Run: sudo apt install -y rustup build-essential && rustup default stable && ./scripts/dev.sh"
  exit 1
fi
if ! command -v cc >/dev/null; then
  echo "A C compiler is missing. Run: sudo apt install -y build-essential && ./scripts/dev.sh"
  exit 1
fi

echo "Building (the first run downloads the dependencies pinned in Cargo.lock)..."
if ! cargo build --release --locked --quiet; then
  echo "The build failed; the error is above. The first run needs internet access for the dependencies."
  echo "If Rust is old, run: rustup update stable && ./scripts/dev.sh"
  exit 1
fi
exec ./target/release/agente
