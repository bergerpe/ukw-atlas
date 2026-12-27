// Kacheln in eine PMTiles-Datei (Version 3) schreiben. Kacheln: [{ z, x, y, daten: Uint8Array }]
import { zxyToTileId } from 'pmtiles';
import { gzip, gzipSync } from 'node:zlib';
import { promisify } from 'node:util';
import { createHash } from 'node:crypto';
import { closeSync, openSync, readSync, statSync, writeFileSync } from 'node:fs';

export const TYP = { unbekannt: 0, mvt: 1, png: 2, jpg: 3, webp: 4 };
const BLATT = 4096;

function varint(aus, n) { while (n > 127) { aus.push(n % 128 + 128); n = Math.floor(n / 128); } aus.push(n); }
function verzeichnis(e) {
  const a = []; varint(a, e.length); let id = 0;
  for (const x of e) { varint(a, x.id - id); id = x.id; }
  for (const x of e) varint(a, x.lauf);
  for (const x of e) varint(a, x.laenge);
  e.forEach((x, i) => varint(a, i && x.ab === e[i - 1].ab + e[i - 1].laenge ? 0 : x.ab + 1));
  return gzipSync(Uint8Array.from(a));
}

/** Rohdatei des Rechenkerns (je Kachel z, x, y, Länge als u32, dann der Inhalt) lesen und gzip-komprimieren. */
export async function ausRohdatei(roh) {
  const packe = promisify(gzip), f = openSync(roh), ende = statSync(roh).size, k = [];
  for (let o = 0; o < ende;) { const h = Buffer.alloc(16); readSync(f, h, 0, 16, o); const [z, x, y, n] = [0, 4, 8, 12].map(i => h.readUInt32LE(i)); k.push({ z, x, y, ab: o + 16, n }); o += 16 + n; }
  let i = 0;
  await Promise.all(Array.from({ length: 6 }, async () => { while (i < k.length) { const q = k[i++], b = Buffer.alloc(q.n); readSync(f, b, 0, q.n, q.ab); q.daten = await packe(b, { level: 9 }); } }));
  closeSync(f); return k;
}

/** `gepackt`: Kacheldaten sind bereits gzip-komprimiert. Gleiche Kacheln werden nur einmal gespeichert. */
export function schreibe(datei, kacheln, { typ, gepackt, metadaten, rahmen, mitte }) {
  const k = kacheln.map(q => ({ ...q, id: zxyToTileId(q.z, q.x, q.y) })).sort((a, b) => a.id - b.id);
  const teile = [], bekannt = new Map(), e = []; let ab = 0;
  for (const q of k) {
    const h = createHash('sha1').update(q.daten).digest('hex'); let ort = bekannt.get(h);
    if (!ort) { ort = { ab, laenge: q.daten.length }; bekannt.set(h, ort); teile.push(q.daten); ab += q.daten.length; }
    const v = e.at(-1);
    if (v && v.ab === ort.ab && v.id + v.lauf === q.id) v.lauf++; else e.push({ id: q.id, lauf: 1, ...ort });
  }
  let wurzel = verzeichnis(e), blaetter = Buffer.alloc(0);
  if (wurzel.length > 16384 - 127) {
    const z = [], stuecke = []; let o = 0;
    for (let i = 0; i < e.length; i += BLATT) { const b = verzeichnis(e.slice(i, i + BLATT)); z.push({ id: e[i].id, lauf: 0, ab: o, laenge: b.length }); stuecke.push(b); o += b.length; }
    wurzel = verzeichnis(z); blaetter = Buffer.concat(stuecke);
  }
  const meta = gzipSync(JSON.stringify(metadaten)), kopf = Buffer.alloc(127), zs = k.map(q => q.z);
  kopf.write('PMTiles'); kopf[7] = 3;
  const lang = (o, n) => kopf.writeBigUInt64LE(BigInt(n), o), grad = (o, g) => kopf.writeInt32LE(Math.round(g * 1e7), o);
  const oMeta = 127 + wurzel.length, oBlatt = oMeta + meta.length, oDaten = oBlatt + blaetter.length;
  [127, wurzel.length, oMeta, meta.length, oBlatt, blaetter.length, oDaten, ab, k.length, e.length, teile.length].forEach((n, i) => lang(8 + 8 * i, n));
  kopf[96] = 1; kopf[97] = 2; kopf[98] = gepackt ? 2 : 1; kopf[99] = typ; kopf[100] = Math.min(...zs); kopf[101] = Math.max(...zs);
  rahmen.forEach((g, i) => grad(102 + 4 * i, g)); kopf[118] = mitte[2]; grad(119, mitte[0]); grad(123, mitte[1]);
  writeFileSync(datei, Buffer.concat([kopf, wurzel, meta, blaetter, ...teile]));
  return { kacheln: k.length, bytes: oDaten + ab };
}
