// Kacheln, Entfernungen, Locator
export const STUFE = 11, N = 256;
export interface Punkt { lat: number; lon: number }
/** Angetippter Punkt; Name, Höhe und SOTA-Nummer nur bei Gipfeln und gemerkten Orten, `antenne` nur bei Relais */
export interface Ziel extends Punkt { name?: string; hoehe?: number; sota?: string; antenne?: number }
export interface Sota extends Punkt { ref: string; name: string; hoehe: number; punkte: number }
export interface Sotaliste { stand: string; gipfel: Sota[] }

/** Kachel der Stufe z und Bildpunkt darin. */
export function kachel(p: Punkt, z = STUFE) {
  const n = 2 ** z * N, x = (p.lon + 180) / 360 * n, y = (1 - Math.asinh(Math.tan(p.lat * Math.PI / 180)) / Math.PI) / 2 * n;
  return { x: Math.floor(x / N), y: Math.floor(y / N), px: Math.floor(x) % N, py: Math.floor(y) % N };
}
export function km(a: Punkt, b: Punkt) {
  const r = Math.PI / 180, s = Math.sin((b.lat - a.lat) * r / 2) ** 2 + Math.cos(a.lat * r) * Math.cos(b.lat * r) * Math.sin((b.lon - a.lon) * r / 2) ** 2;
  return 2 * 6371 * Math.asin(Math.sqrt(s));
}
/** Richtung von a nach b in Grad, 0 = Nord. */
export function richtung(a: Punkt, b: Punkt) {
  const r = Math.PI / 180, l = (b.lon - a.lon) * r;
  return (Math.atan2(Math.sin(l) * Math.cos(b.lat * r), Math.cos(a.lat * r) * Math.sin(b.lat * r) - Math.sin(a.lat * r) * Math.cos(b.lat * r) * Math.cos(l)) / r + 360) % 360;
}
export const himmel = (g: number) => ['N', 'NO', 'O', 'SO', 'S', 'SW', 'W', 'NW'][Math.round(g / 45) % 8];
export function locator({ lat, lon }: Punkt) {
  const a = lat + 90, o = lon + 180, b = (n: number, k = 65) => String.fromCharCode(k + Math.floor(n));
  return b(o / 20) + b(a / 10) + Math.floor(o % 20 / 2) + Math.floor(a % 10) + b(o % 2 * 12, 97) + b(a % 1 * 24, 97);
}
