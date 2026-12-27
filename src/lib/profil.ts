// Link-Profil: Gelände zwischen zwei Punkten mit Sichtlinie und erster Fresnelzone
import { km, type Punkt } from './orte';

/** Ein Ende der Strecke; `hoehe` ist die bekannte Höhe und zählt nur über dem Gelände, `antenne` in Metern über Grund. */
export interface Ende extends Punkt { hoehe?: number | null; antenne: number }
export type Sicht = 'frei' | 'knapp' | 'verdeckt';
export interface Profil { km: number; punkte: Punkt[]; boden: number[]; linie: number[]; fresnel: number[]; sicht: Sicht; engste: number }

const ERDE_M = 6_371_000, KRUEMMUNG = 4 / 3, SCHRITT_M = 50, RAND_M = 300;

/** Punkte auf dem Großkreis, etwa alle 50 m, beide Enden dabei. */
export function strecke(a: Punkt, b: Punkt): Punkt[] {
  const r = Math.PI / 180, w = km(a, b) * 1000 / ERDE_M, n = Math.max(2, Math.round(w * ERDE_M / SCHRITT_M));
  const v = (p: Punkt) => [Math.cos(p.lat * r) * Math.cos(p.lon * r), Math.cos(p.lat * r) * Math.sin(p.lon * r), Math.sin(p.lat * r)], [p, q] = [v(a), v(b)];
  return Array.from({ length: n + 1 }, (_, i) => {
    if (i === 0 || i === n || w === 0) return i === n ? { lat: b.lat, lon: b.lon } : { lat: a.lat, lon: a.lon };
    const s = Math.sin((1 - i / n) * w) / Math.sin(w), t = Math.sin(i / n * w) / Math.sin(w), [x, y, z] = p.map((m, k) => m * s + q[k] * t);
    return { lat: Math.atan2(z, Math.hypot(x, y)) / r, lon: Math.atan2(y, x) / r };
  });
}

/** Die Höhen bleiben, wie sie sind. Die Erdkrümmung (mit üblicher Brechung, 4/3) steckt in der Sichtlinie, die deshalb durchhängt. */
export function profil(punkte: Punkt[], hoehen: ArrayLike<number>, a: Ende, b: Ende, mhz: number): Profil {
  const n = punkte.length - 1, lang = km(a, b) * 1000, boden = Array.from(hoehen), welle = 299.792458 / mhz;
  boden[0] = Math.max(boden[0], a.hoehe ?? -Infinity); boden[n] = Math.max(boden[n], b.hoehe ?? -Infinity);
  const von = boden[0] + a.antenne, bis = boden[n] + b.antenne, linie: number[] = [], fresnel: number[] = [];
  let engste = 1, eng = Infinity, verdeckt = false, knapp = false;
  for (let i = 0; i <= n; i++) {
    const d1 = lang * i / n, d2 = lang - d1; linie.push(von + (bis - von) * i / n - d1 * d2 / (2 * KRUEMMUNG * ERDE_M)); fresnel.push(lang ? Math.sqrt(welle * d1 * d2 / lang) : 0);
    if (i === 0 || i === n) continue;
    const luft = (linie[i] - boden[i]) / fresnel[i], amRand = Math.min(d1, d2) < RAND_M;
    if (luft < 0) verdeckt = true;
    // gleich neben einer niedrigen Antenne ragt der Boden immer in die Fresnelzone, das sagt nichts
    else if (luft < .6 && !amRand) knapp = true;
    if ((luft < 0 || !amRand) && luft < eng) { eng = luft; engste = i; }
  }
  return { km: lang / 1000, punkte, boden, linie, fresnel, sicht: verdeckt ? 'verdeckt' : knapp ? 'knapp' : 'frei', engste };
}

/** Runde Höhen für die Achse, zwei bis vier Linien. */
export function teilung(min: number, max: number) {
  const roh = Math.max(1, max - min) / 3, z = 10 ** Math.floor(Math.log10(roh)), s = [1, 2, 5, 10].map(f => f * z).find(f => f >= roh)!, aus: number[] = [];
  for (let m = Math.ceil(min / s) * s; m <= max; m += s) aus.push(m);
  return aus;
}
