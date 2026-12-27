#!/bin/bash
# Kartendateien aus public/daten als Release daten-STAND zu GitHub laden und den Stand in datenstand.txt eintragen.
# Der Workflow holt sie von dort. Danach datenstand.txt übernehmen (Commit), erst damit gelten die neuen Karten.
set -euo pipefail
cd "$(dirname "$0")"
STAND=$(node -p "JSON.parse(fs.readFileSync('public/daten/stand.json')).stand")
gh release create "daten-$STAND" public/daten/*.pmtiles public/daten/*.json --latest=false --title "Kartendaten $STAND" \
  --notes "Kartendateien der App, vom Build automatisch geladen. Quellen und Lizenzen: QUELLEN.md"
echo "$STAND" > datenstand.txt
