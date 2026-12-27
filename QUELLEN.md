# Quellen und Lizenzen

Die Lizenz in [LICENSE.md](LICENSE.md) gilt für den Programmcode. Für alles Folgende gelten die Bedingungen der Quelle.

## Daten

| Daten | Quelle | Lizenz |
|---|---|---|
| Relais | ÖVSV, <https://repeater.oevsv.at>; einzelne Standorte korrigiert (`gelaende/relais_korrektur.json`) | CC BY 4.0 |
| Gelände in Österreich | BEV – Bundesamt für Eich- und Vermessungswesen, Airborne Laserscanning, Stand 15.09.2025 | CC BY 4.0 |
| Gelände außerhalb | Copernicus DEM GLO-30, © DLR e.V. 2010–2014 und © Airbus Defence and Space GmbH 2014–2018, bereitgestellt im Rahmen von COPERNICUS durch die Europäische Union und die ESA | Copernicus-DEM-Lizenz, freie Nutzung mit Quellenangabe |
| Straßen, Orte, Gewässer, Grenzen, Gipfel | © OpenStreetMap-Mitwirkende, <https://www.openstreetmap.org/copyright>, aufbereitet von Protomaps | ODbL 1.0 |
| Bodenbedeckung | © ESA WorldCover 2021, enthält veränderte Copernicus-Sentinel-Daten | CC BY 4.0 |
| SOTA-Gipfel | Summit database © Summits on the Air, <https://www.sota.org.uk> | keine Lizenz genannt |

Alle Daten sind verändert: zugeschnitten, verkleinert, umgerechnet. `karte.pmtiles` ist eine aus OpenStreetMap abgeleitete
Datenbank und steht unter der ODbL.

Summits on the Air und SOTA sind Marken des SOTA-Programms. Diese App ist kein Angebot davon.

## Programm

| Teil | Quelle | Lizenz |
|---|---|---|
| Ausbreitungsmodell (`kern/src/itm.rs`) | nach Rust übertragen aus dem ITM der NTIA/ITS, <https://github.com/NTIA/itm> | gemeinfrei (17 U.S.C. § 105) |
| MapLibre GL JS | <https://github.com/maplibre/maplibre-gl-js> | BSD-3-Clause |
| PMTiles | <https://github.com/protomaps/PMTiles> | BSD-3-Clause |
| Svelte | <https://svelte.dev> | MIT |
| Noto Sans (`public/schrift`) | Google | SIL Open Font License 1.1, Text in `public/schrift/OFL.txt` |
