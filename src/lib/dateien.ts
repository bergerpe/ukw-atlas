// Die großen Kartendateien (PMTiles): online per Teilanfrage, offline aus dem Speicher des Geräts (OPFS).
import { FetchSource, PMTiles, type RangeResponse, type Source } from 'pmtiles';
import { abschnitte, teilnamen } from './teile';

export const DATEIEN = ['karte', 'relief', 'abdeckung', 'gelaende'] as const;
export type Datei = (typeof DATEIEN)[number];
export interface Stand { stand: string; dateien: Record<Datei, number> }

const url = (name: string) => new URL(`./daten/${name}`, document.baseURI).href;
/** Adressen aller Teile. Der Stand steht dabei, damit der Browser nie alte und neue Teile mischt. */
const adressen = (d: Datei, s: Stand) => teilnamen(d, s.dateien[d]).map(n => url(`${n}?stand=${s.stand}`));

class Geraetedatei implements Source {
  constructor(private name: string, private datei: File) {}
  getKey() { return `geraet:${this.name}`; }
  async getBytes(ab: number, laenge: number): Promise<RangeResponse> { return { data: await this.datei.slice(ab, ab + laenge).arrayBuffer() }; }
}

class Serverdatei implements Source {
  private teile: FetchSource[];
  constructor(private name: string, adressen: string[], private groesse: number) { this.teile = adressen.map(a => new FetchSource(a)); }
  getKey() { return `server:${this.name}`; }
  async getBytes(ab: number, laenge: number, signal?: AbortSignal): Promise<RangeResponse> {
    const t = await Promise.all(abschnitte(ab, laenge, this.groesse).map(a => this.teile[a.teil].getBytes(a.ab, a.laenge, signal)));
    return { data: t.length === 1 ? t[0].data : await new Blob(t.map(x => x.data)).arrayBuffer() };
  }
}

async function ordner(): Promise<FileSystemDirectoryHandle | null> {
  try { return await (await navigator.storage.getDirectory()).getDirectoryHandle('karten', { create: true }); } catch { return null; }
}
async function lies(o: FileSystemDirectoryHandle, name: string): Promise<File | null> { try { return await (await o.getFileHandle(name)).getFile(); } catch { return null; } }

/** Stand der Daten auf dem Server, offline aus dem Service-Worker-Cache. */
export async function serverstand(): Promise<Stand | null> { try { const r = await fetch(url('stand.json')); return r.ok ? await r.json() : null; } catch { return null; } }

/** Welcher Stand liegt vollständig auf dem Gerät? */
export async function geraetestand(): Promise<Stand | null> {
  const o = await ordner(), f = o && await lies(o, 'stand.json'); if (!o || !f) return null;
  try { const s: Stand = JSON.parse(await f.text()); for (const d of DATEIEN) if ((await lies(o, `${d}.pmtiles`))?.size !== s.dateien[d]) return null; return s; } catch { return null; }
}

export async function oeffne(): Promise<Record<Datei, PMTiles>> {
  const o = await ordner(), da = await geraetestand(), s = da ?? await serverstand(); if (!s) throw Error('Die Karten sind gerade nicht erreichbar.');
  const einzeln = await Promise.all(DATEIEN.map(async d => { const f = da && o ? await lies(o, `${d}.pmtiles`) : null; return [d, new PMTiles(f ? new Geraetedatei(d, f) : new Serverdatei(d, adressen(d, s), s.dateien[d]))] as const; }));
  return Object.fromEntries(einzeln) as Record<Datei, PMTiles>;
}

/** Alles aufs Gerät laden. `fortschritt` bekommt geladene und gesamte Bytes. */
export async function ladeAlles(s: Stand, fortschritt: (da: number, alle: number) => void, abbruch: AbortSignal): Promise<void> {
  const o = await ordner(); if (!o) throw Error('Dieser Browser kann keine großen Dateien speichern.');
  await navigator.storage.persist?.();
  const alle = DATEIEN.reduce((n, d) => n + s.dateien[d], 0); let da = 0;
  await o.removeEntry('stand.json').catch(() => {});
  for (const d of DATEIEN) {
    const w = await (await o.getFileHandle(`${d}.pmtiles`, { create: true })).createWritable(); let n = 0;
    try {
      for (const a of adressen(d, s)) {
        const r = await fetch(a, { signal: abbruch, cache: 'no-store' }); if (!r.ok || !r.body) throw Error(`Die Datei ${d} ist gerade nicht erreichbar (${r.status}).`);
        for await (const t of r.body as unknown as AsyncIterable<Uint8Array<ArrayBuffer>>) { await w.write(t); n += t.length; da += t.length; fortschritt(da, alle); }
      }
      await w.close();
    } catch (e) { await w.abort().catch(() => {}); throw e; }
    if (n !== s.dateien[d]) throw Error(`Die Datei ${d} kam unvollständig an.`);
  }
  const w = await (await o.getFileHandle('stand.json', { create: true })).createWritable(); await w.write(JSON.stringify(s)); await w.close();
}
export async function loesche(): Promise<void> { const o = await ordner(); if (o) for (const n of ['stand.json', ...DATEIEN.map(d => `${d}.pmtiles`)]) await o.removeEntry(n).catch(() => {}); }
