// Ausbreitung von einem eigenen Standort, gerechnet am Gerät: Gelände holen, auf Threads verteilen, Kacheln auf Abruf.
import type { PMTiles } from 'pmtiles';
import kernUrl from './funkkern.wasm?url';
import { kachel, type Punkt } from './orte';
import type { Auftrag, Mass } from './rechner.worker';
import Arbeiter from './rechner.worker?worker';

export const RADIUS_KM = 100;
const MASS: Mass = { radius: RADIUS_KM * 1000, schritt: 50, quer: 100 }, STUFE_GELAENDE = 10;
type Wartend = { ja: (r: unknown) => void; nein: (e: Error) => void };

class Faden {
  private w = new Arbeiter(); private nr = 0; private offen = new Map<number, Wartend>();
  constructor() {
    this.w.onmessage = (e: MessageEvent<{ nr: number; r?: unknown; fehler?: string }>) => { const o = this.offen.get(e.data.nr); this.offen.delete(e.data.nr); if (e.data.fehler) o?.nein(Error(e.data.fehler)); else o?.ja(e.data.r); };
    this.w.onerror = e => { for (const o of this.offen.values()) o.nein(Error(e.message || 'Rechenkern gestört')); this.offen.clear(); };
  }
  frage<T>(a: Auftrag, mit: Transferable[] = []): Promise<T> { return new Promise((ja, nein) => { const nr = ++this.nr; this.offen.set(nr, { ja: ja as Wartend['ja'], nein }); this.w.postMessage({ nr, a }, mit); }); }
  ende() { this.w.terminate(); for (const o of this.offen.values()) o.nein(new DOMException('beendet', 'AbortError')); this.offen.clear(); }
}

/** Geländekacheln rund um den Standort: linke obere Kachel und Kantenlänge des quadratischen Fensters. */
export function fenster(p: Punkt, km = RADIUS_KM) {
  const dLat = km / 111.2, dLon = km / (111.2 * Math.cos((p.lat + dLat) * Math.PI / 180));
  const a = kachel({ lat: p.lat + dLat, lon: p.lon - dLon }, STUFE_GELAENDE), b = kachel({ lat: p.lat - dLat, lon: p.lon + dLon }, STUFE_GELAENDE);
  return { x: a.x, y: a.y, b: Math.max(b.x - a.x, b.y - a.y) + 1 };
}

let modul: Promise<WebAssembly.Module> | undefined;
const ladeModul = () => (modul ??= fetch(kernUrl).then(async r => { if (!r.ok) throw Error('Rechenkern ' + r.status); return WebAssembly.compile(await r.arrayBuffer()); })).catch(e => { modul = undefined; throw e; });

/** Geländehöhen an den Punkten einer Strecke, in Metern. Lädt nur die Kacheln, die die Strecke berührt. */
export async function hoehen(p: PMTiles, punkte: Punkt[], abbruch: AbortSignal): Promise<number[]> {
  const m = await ladeModul(), stellen = [...new Map(punkte.map(q => { const { x, y } = kachel(q, STUFE_GELAENDE); return [`${x}/${y}`, { x, y }] as const; })).values()];
  const x = Math.min(...stellen.map(s => s.x)), y = Math.min(...stellen.map(s => s.y)), b = Math.max(...stellen.map(s => Math.max(s.x - x, s.y - y))) + 1;
  const kacheln = await Promise.all(stellen.map(async s => { const t = await p.getZxy(STUFE_GELAENDE, s.x, s.y, abbruch); if (!t) throw Error('Für diese Strecke liegt kein vollständiges Gelände vor.'); return { i: s.x - x, j: s.y - y, daten: t.data }; }));
  const f = new Faden(), weg = () => f.ende(); abbruch.throwIfAborted(); abbruch.addEventListener('abort', weg, { once: true });
  try { await f.frage({ art: 'modul', modul: m }); return await f.frage<number[]>({ art: 'hoehen', x, y, b, kacheln, punkte }, kacheln.map(k => k.daten)); } finally { abbruch.removeEventListener('abort', weg); weg(); }
}

interface Arbeit { a: Auftrag; ja: (r: ArrayBuffer) => void; nein: (e: unknown) => void }

/** Ein Standort, fertig zum Rechnen. Am Ende `ende()` aufrufen, sonst bleiben die Threads liegen. */
export class Rechnung {
  private schlange: Arbeit[] = []; private frei: Faden[]; private speicher = new Map<string, ArrayBuffer>();
  private constructor(private faeden: Faden[], readonly meter: number) { this.frei = [...faeden]; }

  static async neu(p: PMTiles, ort: Punkt & { antenne: number; grund?: number }, fortschritt: (anteil: number) => void, abbruch: AbortSignal): Promise<Rechnung> {
    const m = await ladeModul(), f = fenster(ort), stellen = Array.from({ length: f.b * f.b }, (_, n) => ({ i: n % f.b, j: Math.floor(n / f.b) })), kacheln: { i: number; j: number; daten: ArrayBuffer }[] = [];
    let nr = 0, da = 0;
    await Promise.all(Array.from({ length: 8 }, async () => { while (nr < stellen.length) { const s = stellen[nr++], t = await p.getZxy(STUFE_GELAENDE, f.x + s.i, f.y + s.j, abbruch); if (t) kacheln.push({ ...s, daten: t.data }); fortschritt(++da / stellen.length); } }));
    const mitte = kachel(ort, STUFE_GELAENDE); if (!kacheln.some(k => k.i + f.x === mitte.x && k.j + f.y === mitte.y)) throw Error('Hier liegt kein Gelände vor. Gerechnet werden kann in Österreich und bis 50 km hinter der Grenze.');
    const faeden: Faden[] = []; const weg = () => faeden.forEach(q => q.ende()); abbruch.addEventListener('abort', weg, { once: true });
    try {
      const o = { lat: ort.lat, lon: ort.lon, antenne: ort.antenne, grund: ort.grund ?? 0 }, erster = new Faden(); faeden.push(erster);
      await erster.frage({ art: 'modul', modul: m });
      const s = await erster.frage<{ meter: number; strahlen: ArrayBuffer }>({ art: 'strahlen', ...f, kacheln, ort: o, mass: MASS }, kacheln.map(k => k.daten));
      for (let i = 1; i < Math.max(1, Math.min(4, (navigator.hardwareConcurrency || 2) - 1)); i++) faeden.push(new Faden());
      await Promise.all(faeden.map(async (q, i) => { if (i) await q.frage({ art: 'modul', modul: m }); await q.frage({ art: 'standort', strahlen: s.strahlen, ort: o, mass: MASS }); }));
      abbruch.throwIfAborted(); return new Rechnung(faeden, Math.max(s.meter, o.grund));
    } catch (e) { weg(); throw e; } finally { abbruch.removeEventListener('abort', weg); }
  }

  private weiter() {
    while (this.frei.length && this.schlange.length) {
      const f = this.frei.pop()!, q = this.schlange.shift()!;
      f.frage<ArrayBuffer>(q.a).then(q.ja, q.nein).finally(() => { this.frei.push(f); this.weiter(); });
    }
  }
  /** Ebenenwerte (siehe abdeckung.ts) einer Kartenkachel. `raster` 4 = jeder vierte Punkt, für den schnellen ersten Eindruck. */
  async kachel(z: number, x: number, y: number, h: number, f: number, raster: number, abbruch: AbortSignal): Promise<Uint8Array> {
    const k = `${z}/${x}/${y}/${h}/${f}/`, da = this.speicher.get(k + 1) ?? this.speicher.get(k + raster); if (da) return new Uint8Array(da);
    abbruch.throwIfAborted();
    const r = await new Promise<ArrayBuffer>((ja, nein) => {
      const q: Arbeit = { a: { art: 'kachel', z, x, y, h, raster, f }, ja, nein };
      abbruch.addEventListener('abort', () => { const i = this.schlange.indexOf(q); if (i >= 0) { this.schlange.splice(i, 1); nein(new DOMException('nicht mehr gebraucht', 'AbortError')); } }, { once: true });
      this.schlange.push(q); this.weiter();
    });
    this.speicher.set(k + raster, r); if (this.speicher.size > 300) this.speicher.delete(this.speicher.keys().next().value!);
    return new Uint8Array(r);
  }
  /** Dämpfung in dB zu einem Punkt, `null` jenseits des Radius. */
  async punkt(p: Punkt & { hoehe?: number }, h: number, f: number): Promise<number | null> { const d = await this.faeden[0].frage<number>({ art: 'punkt', lat: p.lat, lon: p.lon, grund: p.hoehe ?? 0, h, f }); return Number.isNaN(d) ? null : d; }
  ende() { this.faeden.forEach(f => f.ende()); this.schlange.forEach(q => q.nein(new DOMException('beendet', 'AbortError'))); this.schlange = []; }
}
