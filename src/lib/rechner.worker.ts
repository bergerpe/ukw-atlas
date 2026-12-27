// Rechenkern (WebAssembly) in einem eigenen Thread. Gegenstück: kern/src/wasm.rs
interface Kern {
  memory: WebAssembly.Memory; speicher(n: number): number; freigeben(p: number, n: number): void;
  fenster_neu(x: number, y: number, b: number, leer: number): number; fenster_kachel(f: number, i: number, j: number, p: number, n: number): number; fenster_meter(f: number, lat: number, lon: number): number;
  standort_aus_fenster(f: number, lat: number, lon: number, antenne: number, grund: number, radius: number, schritt: number, quer: number): number;
  strahlen_zeiger(s: number): number; strahlen_anzahl(s: number): number;
  standort_aus_strahlen(p: number, n: number, lat: number, lon: number, antenne: number, radius: number, schritt: number): number;
  standort_kachel(s: number, z: number, x: number, y: number, h: number, raster: number, f: number, aus: number): void; standort_punkt(s: number, lat: number, lon: number, grund: number, h: number, f: number): number;
}
export interface Ort { lat: number; lon: number; antenne: number; grund: number }
export interface Mass { radius: number; schritt: number; quer: number }
export type Auftrag =
  | { art: 'modul'; modul: WebAssembly.Module }
  | { art: 'strahlen'; x: number; y: number; b: number; kacheln: { i: number; j: number; daten: ArrayBuffer }[]; ort: Ort; mass: Mass }
  | { art: 'hoehen'; x: number; y: number; b: number; kacheln: { i: number; j: number; daten: ArrayBuffer }[]; punkte: { lat: number; lon: number }[] }
  | { art: 'standort'; strahlen: ArrayBuffer; ort: Ort; mass: Mass }
  | { art: 'kachel'; z: number; x: number; y: number; h: number; raster: number; f: number }
  | { art: 'punkt'; lat: number; lon: number; grund: number; h: number; f: number };

const LEER_M = 4500; // Wo kein Gelände vorliegt, steht eine Wand: dort wird nichts versprochen.
const GROESSE = 65536;
let modul: WebAssembly.Module, kern: Kern | null = null, standort = 0;
const frisch = async () => (await WebAssembly.instantiate(modul)).exports as unknown as Kern;
const hinein = (k: Kern, d: ArrayBuffer) => { const p = k.speicher(d.byteLength); new Uint8Array(k.memory.buffer).set(new Uint8Array(d), p); return p; };

function fensterAus(k: Kern, a: { x: number; y: number; b: number; kacheln: { i: number; j: number; daten: ArrayBuffer }[] }) {
  const f = k.fenster_neu(a.x, a.y, a.b, LEER_M);
  for (const t of a.kacheln) { const p = hinein(k, t.daten), r = k.fenster_kachel(f, t.i, t.j, p, t.daten.byteLength); k.freigeben(p, t.daten.byteLength); if (r) throw Error('Geländekachel beschädigt'); }
  return f;
}

async function erledige(a: Auftrag): Promise<unknown> {
  if (a.art === 'modul') { modul = a.modul; return null; }
  if (a.art === 'strahlen') {
    // eigene Instanz: WebAssembly gibt Speicher nie zurück, so verschwindet das große Fenster danach wieder
    const k = await frisch(), f = fensterAus(k, a);
    const meter = k.fenster_meter(f, a.ort.lat, a.ort.lon), s = k.standort_aus_fenster(f, a.ort.lat, a.ort.lon, a.ort.antenne, a.ort.grund, a.mass.radius, a.mass.schritt, a.mass.quer), p = k.strahlen_zeiger(s);
    return { meter, strahlen: k.memory.buffer.slice(p, p + 2 * k.strahlen_anzahl(s)) };
  }
  if (a.art === 'hoehen') { const k = await frisch(), f = fensterAus(k, a); return a.punkte.map(p => k.fenster_meter(f, p.lat, p.lon)); }
  if (a.art === 'standort') {
    kern = await frisch(); const p = hinein(kern, a.strahlen);
    standort = kern.standort_aus_strahlen(p, a.strahlen.byteLength / 2, a.ort.lat, a.ort.lon, a.ort.antenne, a.mass.radius, a.mass.schritt); kern.freigeben(p, a.strahlen.byteLength); return null;
  }
  if (!kern) throw Error('Kein Standort geladen');
  if (a.art === 'punkt') return kern.standort_punkt(standort, a.lat, a.lon, a.grund, a.h, a.f);
  const p = kern.speicher(GROESSE); kern.standort_kachel(standort, a.z, a.x, a.y, a.h, a.raster, a.f, p);
  const aus = kern.memory.buffer.slice(p, p + GROESSE); kern.freigeben(p, GROESSE); return aus;
}

const ich = self as unknown as Worker;
let kette: Promise<unknown> = Promise.resolve();
ich.onmessage = (e: MessageEvent<{ nr: number; a: Auftrag }>) => {
  const { nr, a } = e.data;
  kette = kette.then(() => erledige(a)).then(
    r => ich.postMessage({ nr, r }, r instanceof ArrayBuffer ? [r] : r && typeof r === 'object' && 'strahlen' in r ? [r.strahlen as ArrayBuffer] : []),
    (f: unknown) => ich.postMessage({ nr, fehler: f instanceof Error ? f.message : String(f) }));
};
