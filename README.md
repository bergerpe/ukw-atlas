# UKW Atlas OE

Welche Amateurfunk-Relais gehen an deinem Standort, und wie weit kommst du direkt auf 2 m und 70 cm?
Karte für ganz Österreich und 50 km dahinter. Läuft im Browser (Handy zuerst), ohne Anmeldung, auf Wunsch ganz ohne Netz.
Adresse: <https://ukw.oe2pdr.org>

- **Relais:** Ort antippen, die App nennt die erreichbaren Relaisstandorte mit Frequenz, Ablage, Ton und Betriebsart.
- **Ausbreitung:** Reichweite vom eigenen Standort oder von einem SOTA-Gipfel, gerechnet auf dem eigenen Gerät.
- **Link-Profil:** Gelände zwischen zwei Punkten mit Sichtlinie und erster Fresnelzone.

Alle Angaben sind gerechnet (Longley-Rice auf Laserscan-Gelände), nicht gemessen. Wie verlässlich sie sind und wie alles
zusammenhängt, steht in [docs/technik.md](docs/technik.md).

## Entwickeln

Gebraucht werden Node 24 und Rust mit dem Ziel `wasm32-unknown-unknown`. Die Kartendateien (272 MB) liegen nicht im Repository,
sondern als Release `daten-…`.

```bash
npm ci
npm run kern     # Rechenkern als WebAssembly
gh release download "daten-$(cat datenstand.txt)" --dir public/daten
npm run dev      # Entwicklungsserver
npm run check    # Typprüfung
npm test         # Tests
npm run build    # fertige Seite nach dist/
```

## Fehler melden

Als Issue oder an peter@oe2pdr.org. Falsche Relaisdaten bitte auch dem ÖVSV melden
(<https://repeater.oevsv.at>), von dort kommt die Liste.

## Lizenz

Programmcode: PolyForm Noncommercial 1.0.0, siehe [LICENSE.md](LICENSE.md). Karten- und Geländedaten, Schrift und
Bibliotheken haben eigene Lizenzen: [QUELLEN.md](QUELLEN.md).
