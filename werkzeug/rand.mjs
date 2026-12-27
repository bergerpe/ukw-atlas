// Randlinien um Österreich (src/lib/rand.json aus gelaende/umriss.py) für die Werkzeuge
import { readFileSync } from 'node:fs';
const r = JSON.parse(readFileSync(new URL('../src/lib/rand.json', import.meta.url)));
/** Ende der Rechnung (50 km) und Ende der Karte (60 km) */
export const RECHNUNG = r.rechnung, KARTE = r.verlauf.at(-1);
export function drin(linie, lon, lat) {
  let d = false;
  for (let i = 0, j = linie.length - 1; i < linie.length; j = i++) { const [a, b] = linie[i], [c, e] = linie[j]; if ((b > lat) !== (e > lat) && lon < a + (lat - b) / (e - b) * (c - a)) d = !d; }
  return d;
}
/** Reicht die Kachel in das Gebiet? */
export function beruehrt(linie, z, x, y) {
  const n = 2 ** z, lon = i => (x + i) / n * 360 - 180, lat = j => Math.atan(Math.sinh(Math.PI * (1 - 2 * (y + j) / n))) * 180 / Math.PI;
  for (let i = 0; i <= 4; i++) for (let j = 0; j <= 4; j++) if (drin(linie, lon(i / 4), lat(j / 4))) return true;
  return linie.some(([a, b]) => a >= lon(0) && a <= lon(1) && b <= lat(0) && b >= lat(1));
}
