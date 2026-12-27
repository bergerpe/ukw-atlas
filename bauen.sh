#!/bin/bash
# Fertige Abdeckung packen, Kartendateien teilen, App bauen.
# Voraussetzung: gelaende/abdeckung.py ist gelaufen, die übrigen Kartendateien liegen in public/daten (docs/technik.md).
set -euo pipefail
cd "$(dirname "$0")"
OE="${1:-$HOME/archiv/gelaende/relais/oe}"
STAND="${2:-$(date +%F)}"
cargo build --release --quiet --manifest-path kern/Cargo.toml
npm run --silent kern
kern/target/release/packen "$OE" "$OE/pack.roh"
node werkzeug/abdeckung.mjs "$OE/pack.roh" "$OE/relais.json" public/daten "$STAND"
rm "$OE/pack.roh"
node werkzeug/stand.mjs public/daten "$STAND"
npm test -- --silent
npm run build
