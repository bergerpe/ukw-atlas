// Rand um Österreich: Die Rechnung endet 50 km hinter der Grenze, die Karte läuft bis 60 km aus. Linien: gelaende/umriss.py
import { N, type Punkt } from './orte';
import rand from './rand.json';

type Linie = [number, number][];
const RECHNUNG = rand.rechnung as Linie, VERLAUF = rand.verlauf as Linie[];
/** Weltkoordinaten 0 bis 1 wie bei den Kacheln */
const welt = ([lon, lat]: [number, number]): [number, number] => [(lon + 180) / 360, (1 - Math.asinh(Math.tan(lat * Math.PI / 180)) / Math.PI) / 2];
const LINIE = RECHNUNG.map(welt);

function innen(l: Linie, x: number, y: number) {
  let d = false;
  for (let i = 0, j = l.length - 1; i < l.length; j = i++) { const [a, b] = l[i], [c, e] = l[j]; if ((b > y) !== (e > y) && x < a + (y - b) / (e - b) * (c - a)) d = !d; }
  return d;
}
/** Liegt der Punkt höchstens 50 km außerhalb Österreichs? */
export const drin = (p: Punkt) => innen(LINIE, ...welt([p.lon, p.lat]));

/** Lage einer Kachel zum Rand der Rechnung */
export function lageKachel(z: number, x: number, y: number): 'innen' | 'aussen' | 'rand' {
  const n = 2 ** z, [x0, y0, x1, y1] = [x / n, y / n, (x + 1) / n, (y + 1) / n];
  for (let i = 0, j = LINIE.length - 1; i < LINIE.length; j = i++) { const [a, b] = LINIE[i], [c, d] = LINIE[j]; if (Math.max(a, c) >= x0 && Math.min(a, c) <= x1 && Math.max(b, d) >= y0 && Math.min(b, d) <= y1) return 'rand'; }
  return innen(LINIE, (x0 + x1) / 2, (y0 + y1) / 2) ? 'innen' : 'aussen';
}
/** Bild einer Randkachel genau an der Linie abschneiden */
export function beschneide(bild: ImageData, z: number, x: number, y: number): OffscreenCanvas {
  const c = new OffscreenCanvas(N, N), g = c.getContext('2d')!, n = 2 ** z; g.putImageData(bild, 0, 0); g.globalCompositeOperation = 'destination-in';
  g.beginPath(); for (const [a, b] of LINIE) g.lineTo((a * n - x) * N, (b * n - y) * N); g.closePath(); g.fill(); return c;
}
/** Flächen außerhalb jeder Verlaufslinie. Übereinander ergeben sie einen gleichmäßigen Übergang, außen ganz deckend. */
export function verlauf(): GeoJSON.FeatureCollection {
  const aussen: Linie = [[-5, 38], [32, 38], [32, 56], [-5, 56], [-5, 38]], k = VERLAUF.length;
  return { type: 'FeatureCollection', features: VERLAUF.map((l, i) => ({ type: 'Feature', properties: { deckung: 1 - (1 - (i + 1) / k) / (1 - i / k) }, geometry: { type: 'Polygon', coordinates: [aussen, [...l, l[0]]] } })) };
}
