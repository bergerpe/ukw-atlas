// Abdeckung lesen. Eine Kachel (256 x 256, gzip) enthält:
//   1 Byte Anzahl n, n x u16 Kennung (Relaisnummer, Bit 15 = Dachantenne), n Ebenen zu 65536 Byte.
// Ebenenwert: 0 = kein Empfang, sonst Dämpfung höchstens 80 + 5 * Wert (dB). Gegenstück: kern/src/kacheln.rs
// Mobil (1,5 m) bis Stufe 11, Dachantenne nur bis Stufe 10.
import type { PMTiles } from 'pmtiles';
import { kachel, N, STUFE, type Punkt } from './orte';
import { stufe, type Geraet } from './relais';

export interface Kachel { nr: Uint16Array; ebenen: Uint8Array }
export const DACH = 0x8000;
export const dbVon = (w: number) => w ? 80 + 5 * w : 255;

export function entpacke(roh: ArrayBuffer): Kachel {
  const b = new Uint8Array(roh), n = b[0], nr = new Uint16Array(n), kopf = 1 + 2 * n;
  if (b.length !== kopf + n * N * N) throw Error('Kachel beschädigt');
  for (let i = 0; i < n; i++) nr[i] = b[1 + 2 * i] | b[2 + 2 * i] << 8;
  return { nr, ebenen: b.subarray(kopf) };
}

const speicher = new Map<string, Promise<Kachel | null>>();
export function hole(p: PMTiles, z: number, x: number, y: number): Promise<Kachel | null> {
  const k = `${z}/${x}/${y}`; let t = speicher.get(k);
  if (t) { speicher.delete(k); speicher.set(k, t); return t; }
  t = p.getZxy(z, x, y).then(r => r ? entpacke(r.data) : null); t.catch(() => speicher.delete(k)); speicher.set(k, t);
  if (speicher.size > 40) speicher.delete(speicher.keys().next().value!);
  return t;
}

/** Dämpfung aller Relais an einem Punkt; `null`, wenn dort nichts gerechnet ist.
 * `gipfel`: bester Platz im Umkreis von rund 100 m, denn an Graten entscheiden wenige Schritte. */
export async function anPunkt(p: PMTiles, ort: Punkt, g: Geraet, gipfel = false): Promise<Map<number, number> | null> {
  const dach = g === 'dach', z = dach ? STUFE - 1 : STUFE, { x, y, px, py } = kachel(ort, z), r = gipfel ? dach ? 1 : 2 : 0, k = await hole(p, z, x, y); if (!k) return null;
  const m = new Map<number, number>();
  for (let j = -r; j <= r; j++) for (let i = -r; i <= r; i++) {
    const u = px + i, v = py + j, ax = Math.floor(u / N), ay = Math.floor(v / N), t = ax || ay ? await hole(p, z, x + ax, y + ay) : k;
    t?.nr.forEach((n, e) => { if ((n >= DACH) !== dach) return; const w = t.ebenen[e * N * N + (v - ay * N) * N + u - ax * N], nr = n & ~DACH; if (w && dbVon(w) < (m.get(nr) ?? Infinity)) m.set(nr, dbVon(w)); });
  }
  return m;
}

/** Kachel fürs Kartenbild. Dachantennen gibt es nur bis Stufe 10, darüber wird das passende Viertel vergrößert. */
export async function fuersBild(p: PMTiles, z: number, x: number, y: number, g: Geraet): Promise<Kachel | null> {
  if (g !== 'dach' || z < STUFE) return hole(p, z, x, y);
  const k = await hole(p, z - 1, x >> 1, y >> 1); if (!k) return null;
  const e = new Uint8Array(k.ebenen.length), ox = (x & 1) * N / 2, oy = (y & 1) * N / 2;
  k.nr.forEach((n, i) => { if (n >= DACH) for (let v = 0; v < N; v++) for (let u = 0; u < N; u++) e[i * N * N + v * N + u] = k.ebenen[i * N * N + (oy + (v >> 1)) * N + ox + (u >> 1)]; });
  return { nr: k.nr, ebenen: e };
}

type Farben = readonly (readonly [number, number, number, number])[];
/** Ebenenwerte einfärben. `abzug` in dB kommt bei eigenen Standorten dazu. */
export function faerbe(werte: Uint8Array, g: Geraet, farben: Farben, abzug = 0): ImageData {
  const bild = new ImageData(N, N), tab = Array.from({ length: 256 }, (_, w) => w === 0 || w === 255 ? 0 : stufe(dbVon(w) + abzug, g));
  for (let j = 0; j < N * N; j++) { const s = tab[werte[j]]; if (s) bild.data.set(farben[s], j * 4); }
  return bild;
}
/** Farbbild: beste Stufe über die gewählten Relais. */
export function male(k: Kachel, wahl: (nr: number) => boolean, g: Geraet, farben: Farben): ImageData {
  const best = new Uint8Array(N * N).fill(255), dach = g === 'dach';
  k.nr.forEach((n, i) => { if ((n >= DACH) !== dach || !wahl(n & ~DACH)) return; const o = i * N * N; for (let j = 0; j < N * N; j++) { const w = k.ebenen[o + j]; if (w && w < best[j]) best[j] = w; } });
  return faerbe(best, g, farben);
}
