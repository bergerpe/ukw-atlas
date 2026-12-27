# Technik

Stand 27.12.2026. Entstanden aus einem Projekt zur Simulation der APRS-Kanallast, seit 27.12.2026 eigenständig.

## Teile

| Ordner | Inhalt |
|---|---|
| `src/` | die App: Svelte, TypeScript, MapLibre, PMTiles |
| `kern/` | Rechenkern in Rust, ohne Abhängigkeiten: ITM (Longley-Rice), Höhenprofile, Raster, Kachelformat |
| `gelaende/` | Python: Höhendaten laden, Höhenraster, Relaisliste, Randlinien, Reliefkarte |
| `werkzeug/` | Node: baut die Kartendateien |

## Rohdaten

Alles liegt außerhalb des Repositorys unter `~/archiv/gelaende`:

| Ordner | Inhalt | Herkunft |
|---|---|---|
| `als/` | Laserscan-Gelände 8 m, etwa 10 GB Download | `gelaende/bev_als.py` |
| `glo30/` | Copernicus GLO-30, Kacheln 45–50° N, 8–18° O | als GeoTIFF laden, dann `gelaende/dem.py --umwandeln` |
| `worldcover/` | ESA WorldCover 2021, 10 m | als GeoTIFF laden |
| `relais/site.json`, `relais/trx.json` | Relaisliste | `https://repeater.oevsv.at/api/site` und `/api/trx` |
| `sota/summitslist.csv` | SOTA-Gipfel | `https://storage.sota.org.uk/summitslist.csv` |

## Kartendateien bauen

    python3 -m venv .venv && .venv/bin/pip install numpy tifffile
    npm ci
    O=~/archiv/gelaende/relais/oe
    .venv/bin/python gelaende/abdeckung.py                         # viele Stunden, jederzeit fortsetzbar
    .venv/bin/python gelaende/umriss.py $O src/lib/rand.json       # nur wenn sich das Gebiet ändert
    .venv/bin/python gelaende/relief.py                            # 4 Minuten
    node werkzeug/osm.mjs JJJJMMTT ~/archiv/gelaende/osm           # Ausschnitt aus der Protomaps-Tagesdatei
    node werkzeug/gipfel.mjs ~/archiv/gelaende/osm/gipfel.json
    node werkzeug/grenze.mjs ~/archiv/gelaende/osm/umriss.json
    node werkzeug/karte.mjs ~/archiv/gelaende/osm ~/archiv/gelaende/relais/relief public/daten
    kern/target/release/gelaendekacheln $O/hoehen.npy 4221000 2955080 24 $O/bedarf.npy 960 $O/gelaende.roh
    node werkzeug/gelaende.mjs $O/gelaende.roh public/daten
    node werkzeug/sota.mjs ~/archiv/gelaende/sota/summitslist.csv public/daten
    ./bauen.sh                                                     # Abdeckung packen, teilen, testen, App bauen

Neue Relaisliste: `site.json` und `trx.json` ersetzen und `abdeckung.py` in einen **neuen** Ordner rechnen lassen (`--ziel`).
Die fertigen Raster sind nach der Stelle in der Liste benannt; kommt ein Relais dazu oder fällt eines weg, passen sie im alten
Ordner nicht mehr.

## Veröffentlichen

- Der Workflow `.github/workflows/build.yml` testet und baut bei jedem Push auf `main` und veröffentlicht auf GitHub Pages
  (`ukw.oe2pdr.org`), sobald das Repository öffentlich ist.
- Die Kartendateien holt er aus dem Release `daten-STAND`; welcher Stand gilt, steht in `datenstand.txt`.
  Neue Karten: `./daten-hochladen.sh`, dann `datenstand.txt` übernehmen.
- Dateien über 90 MB werden geteilt (`abdeckung.1.pmtiles`, `abdeckung.2.pmtiles`), denn in git und auf vielen Servern ist bei
  100 MB Schluss. Die App setzt sie beim Lesen zusammen (`src/lib/teile.js`, `dateien.ts`). An den Adressen hängt der Stand,
  damit nie alte und neue Teile gemischt werden.

## Gebiet

Alles reicht bis zu einer festen Linie um Österreich, keine Schnitte durch Raster oder Blattränder.

| Was | Bis |
|---|---|
| Relais, eigene Ausbreitung, Auswahl von Orten, SOTA-Gipfel (auch ausländische, für Summit to Summit) | 50 km |
| Landkarte, ab 54 km gleichmäßig auslaufend | 60 km |
| Höhenmodell in der App | 50 km und dazu alles, was eine Strecke bis 160 km zwischen zwei Punkten im Gebiet berührt |

- Die Linien stehen in `src/lib/rand.json` (aus `gelaende/umriss.py`). Gerechnet wird bis 51 km, die App schneidet das Bild
  genau an der Linie (`rand.ts`). Den Auslauf der Karte zeichnen 13 übereinanderliegende Flächen in der Kartenfarbe.
- Gemessen wird ab dem österreichischen Ufer: Im Bodensee zeichnet OpenStreetMap die Grenze weiter draußen.
- Umkreis je Relais 160 km auf beiden Bändern. Davor waren es 130 km (2 m) und 110 km (70 cm); bei 108 von 165 Relais gab es
  am alten Rand noch Empfang.
- Größe der Kartendateien: Abdeckung 154 MB, Relief 43 MB, Höhenmodell 38 MB, Landkarte 37 MB, zusammen 272 MB.
- `gelaende/rand.py ALT NEU` erweitert eine fertige Rechnung, ohne von vorn zu beginnen.

## Stufen

Grenzen der Streckendämpfung (ITM, Median) in dB für stark / mittel / schwach:

| Station | 2 m und 70 cm |
|---|---|
| Portabel (Relais) | 105 / 120 / 135 |
| Mobil, Station | 115 / 130 / 145 |

Ausgangspunkt ist eine Gegenprobe mit APRS-Paketen auf 144,8 MHz an **einer** Empfangsstation
(22.12.2026, 17,4 Stunden):

| ITM-Dämpfung | Sendeorte | gehört |
|---|---:|---:|
| bis 110 dB | 9 | 100 % |
| 110–120 dB | 25 | 77 % |
| 120–130 dB | 21 | 60 % |
| 130–140 dB | 15 | 36 % |
| 140–150 dB | 28 | 0 % |
| 150–170 dB | 65 | 3 % |
| über 170 dB | 946 | 0 % |

Die Grenzen sind etwas großzügiger gewählt als dort gemessen. Die unter 140 dB gehörten Pakete stammen
von wenigen Sendern. In einer zweiten Auswertung (gehörte APRS-Strecken, 19.–21.12.2026) war im Winter kein Einfluss von Wald und
Bebauung auf Stationen unterwegs messbar, deshalb gibt es dafür keinen Zuschlag. Für den Sommer fehlen Daten.

## Eigener Standort

- `kern/src/standort.rs` als WebAssembly (75 KB) in bis zu vier Threads (`src/lib/rechner.ts`, `rechner.worker.ts`).
- Gelände: `gelaende.pmtiles`, 38 MB, Punkte alle 51 m in ganzen Metern. Umkreis 100 km, höchstens bis zur 50-km-Linie.
- Gerechnet werden nur die Kacheln, die gerade zu sehen sind, zuerst jeder vierte Punkt, dann alle.
- Stufen wie bei den Relais. Abzug für die eigene Station, **geschätzt**: Portabel 10 dB, Portabel+ 5 dB, Mobil und Station 0 dB.
  Stufen: stark (ab S9+10), mittel (S8–S9), schwach (S5–S7). S-Wert geschätzt: Grenze 145 dB (Portabel 135) = −117 dBm = S5
  (Annahme, nicht gemessen), 6 dB je Stufe, S9 = −93 dBm.
  Portabel = Handfunkgerät (1,5 m), Portabel+ = mit besserer Antenne (3 m), Mobil = Auto (1,5 m), Station = Dachantenne (10 m). Direktverbindungen sind an keiner Messung geprüft.
- Bei Gipfeln und Relais gilt die bekannte Höhe, wenn sie über dem Gelände liegt. Beim Nachschlagen der Relais an einem
  Gipfel zählt der beste Platz im Umkreis von rund 100 m: Am Schafberg entscheiden 40 m über Empfang oder keinen.
- Gemerkte Orte liegen nur im Browser (localStorage).

## Link-Profil

- Erscheint, sobald zwei Punkte feststehen: Ausbreitung und angetippter Punkt, Relais und gewählter Ort oder Relais und
  angetippter Punkt (`src/lib/profil.ts`, `Profil.svelte`).
- Höhen aus `gelaende.pmtiles`, ein Punkt je 50 m, also ein geglättetes Gelände: schmale Grate wirken etwas niedriger.
- Die Höhen bleiben echt. Erdkrümmung und Brechung (Faktor 4/3) stecken in der Sichtlinie.
- „Knapp“ heißt: weniger als 60 % der ersten Fresnelzone frei, die ersten und letzten 300 m ausgenommen.
- Das Profil ist nur Anzeige. Die Stufe kommt weiter aus dem ITM.

## SOTA

- Quelle ist die öffentliche Gipfelliste `https://storage.sota.org.uk/summitslist.csv`, einmal geladen nach `~/archiv/gelaende/sota`.
  `node werkzeug/sota.mjs LISTE.csv public/daten` übernimmt gültige Gipfel bis 50 km hinter der Grenze: 3.720, davon 2.171 in Österreich.
- Vergleich SOTLAS (sotl.as): Dessen Server holt dieselbe öffentliche Liste und zeigt „Summit database © Summits on the Air“,
  den Hinweis auf die Marken und die Quelle. Das haben wir übernommen. Eine Lizenz oder Genehmigung ist dort nicht genannt.
- Bedingungen für die Weitergabe der Liste waren nicht zu finden. Die SOTA-Schnittstelle (API) schließt mit KI geschriebene
  Software ohne vorherige Genehmigung aus und wird nicht verwendet.

## Prüfung

- ITM in Rust gegen das C++-Original der NTIA: fünf Testfälle gleich, 60.000 Zufallsprofile, größte Abweichung 2·10⁻¹² dB.
- Gaisberg gegen die Salzburger Karte (250 m): Median 0 dB, mittlere 80 % −7 bis +15 dB. Unterschiede durch feinere Auflösung.
- Höhenprofile auf Strahlen (dreimal schneller) statt einzeln: Median 0 dB, mittlere 80 % ±3 dB, erreichbarer Anteil gleich (21,5 %).
- Das Gelände wird alle 24 m abgetastet, ein Rasterpunkt. Bei 50 m fielen schmale Grate durch.
- Eigener Standort gegen das 24-m-Gelände (`probe_standort`, acht Orte, 32.000 Punkte): Median 0 dB, mittlere 80 % −5,5 bis
  +4,6 dB, 94 % gleiche Stufe, erreichbar 23,0 statt 22,3 %.
- Browser: Chrome (Pixel 10) und Safari (iPhone 18 Pro) am Gerät geprüft. Firefox 162 zeigte grelle, fleckige Farben: Es gibt
  halbdurchsichtige `ImageBitmap`s ohne Vorabmultiplikation an WebGL weiter. Deshalb sind die Kachelbilder voll deckend, die
  Durchsichtigkeit macht `raster-opacity`. Danach gleich wie in Chrome.
- Offline mit den geteilten Karten (27.12., Chromium): Karten geladen, Server beendet, App neu geöffnet, alles vorhanden.

## Grenzen

- Stufen vorläufig, 70 cm nur gerechnet, Handfunkgerät 10 dB strenger (geschätzt).
- Punkte alle 51 m (Dachantenne 103 m), Dämpfung in Schritten von 5 dB.
- Standort, Installation und Offline-Karten gibt der Browser nur über HTTPS frei, im Heimnetz über http also nicht.

## Offen

- [ ] S-Werte mit einem Funkgerät vergleichen
- [ ] Direktverbindungen mit echten Funkverbindungen vergleichen, besonders solche ohne Sicht
- [ ] 70 cm an Messungen prüfen
- [ ] SOTA fragen, ob die Gipfelliste in der App weitergegeben werden darf
- [ ] Eigene Erfahrung („geht / geht nicht“) in der App vermerken
- [ ] Suche nach Ort, Gipfel, Rufzeichen

Bewusst weggelassen: ein Schalter für Bewuchs und Gebäude. Die Bedienung soll einfach bleiben, der Hinweis steht im Infotext.
