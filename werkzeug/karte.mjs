// Baut public/daten/karte.pmtiles (Straßen, Orte, Gewässer, Grenzen, Gipfel) und relief.pmtiles.
// Aufruf: node werkzeug/karte.mjs OSM-ORDNER RELIEF-ORDNER ZIEL [nur karte|relief]
import { VectorTile } from '@mapbox/vector-tile';
import { PbfReader } from 'pbf';
import vtpbf from 'vt-pbf';
import sharp from 'sharp';
import { readFileSync, readdirSync, mkdirSync, openSync, readSync, closeSync } from 'node:fs';
import { gzipSync } from 'node:zlib';
import { schreibe, TYP } from './pmtiles-schreiben.mjs';
import { beruehrt, KARTE } from './rand.mjs';

const [osm, relief, ziel, nur] = process.argv.slice(2);
const RAHMEN = [8.65, 45.8, 18.05, 49.6], MITTE = [13.3, 47.6, 7];
mkdirSync(ziel, { recursive: true });

// Was bleibt, mit welchen Feldern
const EBENEN = {
  roads: { gut: (p, z) => ['highway', 'major_road', 'rail', 'aerialway'].includes(p.kind) || (z >= 12 && p.kind === 'minor_road'), felder: ['kind', 'kind_detail', 'ref', 'is_tunnel'] },
  places: { gut: p => p.kind === 'locality' && p.name, felder: ['name', 'kind_detail', 'population_rank', 'min_zoom', 'capital'] },
  water: { gut: (p, z) => p.kind !== 'swimming_pool' && p.kind !== 'canal' && (z >= 9 || p.kind !== 'river' || p.name), felder: ['name', 'kind'] },
  boundaries: { gut: p => p.kind === 'country' || p.kind === 'region', felder: ['kind'] },
};
const ab = frei => frei >= 40 ? 7 : frei >= 20 ? 8 : frei >= 10 ? 9 : frei >= 5 ? 10 : frei >= 2 ? 11 : frei >= .8 ? 12 : 99;

/** Liegt ein Punkt in Österreich? Strahlentest gegen den Umriss, nach Breite vorsortiert. */
function inOesterreich() {
  const reihen = new Map(), k = lat => Math.floor(lat * 200);
  for (const s of JSON.parse(readFileSync(`${osm}/umriss.json`))) for (let i = k(Math.min(s[1], s[3])); i <= k(Math.max(s[1], s[3])); i++) { if (!reihen.has(i)) reihen.set(i, []); reihen.get(i).push(s); }
  return (lon, lat) => { let drin = false; for (const [a, b, c, d] of reihen.get(k(lat)) ?? []) if ((b > lat) !== (d > lat) && lon < a + (lat - b) / (d - b) * (c - a)) drin = !drin; return drin; };
}
/** Nur die Abschnitte einer Grenze behalten, die in Österreich liegen. */
function heimisch(linien, z, x, y, extent, drin) {
  const n = 2 ** z, aus = [];
  for (const l of linien) {
    let teil = [];
    for (let i = 1; i < l.length; i++) {
      const mx = (l[i - 1].x + l[i].x) / 2, my = (l[i - 1].y + l[i].y) / 2, lon = (x + mx / extent) / n * 360 - 180, lat = Math.atan(Math.sinh(Math.PI * (1 - 2 * (y + my / extent) / n))) * 180 / Math.PI;
      if (drin(lon, lat)) { if (!teil.length) teil.push(l[i - 1]); teil.push(l[i]); } else if (teil.length) { aus.push(teil); teil = []; }
    }
    if (teil.length) aus.push(teil);
  }
  return aus;
}

function karte() {
  const drin = inOesterreich();
  const gipfel = JSON.parse(readFileSync(`${osm}/gipfel.json`)), q = JSON.parse(readFileSync(`${osm}/quelle.json`)), aus = [], groesse = {};
  for (const z of readdirSync(osm).filter(n => /^\d+$/.test(n)).map(Number)) {
    const je = new Map();
    for (const g of gipfel) if (ab(g.frei) <= z || (z === 12 && g.sota)) {
      const n = 2 ** z, f = g.lat * Math.PI / 180, x = (g.lon + 180) / 360 * n, y = (1 - Math.asinh(Math.tan(f)) / Math.PI) / 2 * n, k = `${Math.floor(x)}/${Math.floor(y)}`;
      if (!je.has(k)) je.set(k, []); je.get(k).push({ properties: { name: g.name, hoehe: Math.round(g.hoehe), frei: g.frei, ...(g.sota ? { sota: g.sota } : {}) }, p: [{ x: Math.round(x % 1 * 4096), y: Math.round(y % 1 * 4096) }] });
    }
    for (const x of readdirSync(`${osm}/${z}`)) for (const datei of readdirSync(`${osm}/${z}/${x}`)) {
      const y = parseInt(datei); if (z > 7 && !beruehrt(KARTE, z, +x, y)) continue; const v = new VectorTile(new PbfReader(readFileSync(`${osm}/${z}/${x}/${datei}`))), layers = {};
      for (const [name, r] of Object.entries(EBENEN)) {
        const l = v.layers[name]; if (!l) continue; const f = [];
        for (let i = 0; i < l.length; i++) { const e = l.feature(i); if (!r.gut(e.properties, z)) continue;
          let linien = null; if (name === 'boundaries' && e.properties.kind === 'region') { linien = heimisch(e.loadGeometry(), z, +x, y, l.extent, drin); if (!linien.length) continue; }
          f.push({ id: undefined, type: e.type, properties: Object.fromEntries(r.felder.filter(k => e.properties[k] !== undefined).map(k => [k, e.properties[k]])), loadGeometry: () => linien ?? e.loadGeometry() }); }
        if (f.length) layers[name] = { version: 2, name, extent: l.extent, length: f.length, feature: i => f[i] };
      }
      const g = je.get(`${x}/${y}`); if (g) layers.gipfel = { version: 2, name: 'gipfel', extent: 4096, length: g.length, feature: i => ({ type: 1, properties: g[i].properties, loadGeometry: () => [g[i].p] }) };
      if (!Object.keys(layers).length) continue;
      const daten = gzipSync(vtpbf({ layers }), { level: 9 }); aus.push({ z, x: +x, y, daten }); groesse[z] = (groesse[z] ?? 0) + daten.length;
    }
  }
  const r = schreibe(`${ziel}/karte.pmtiles`, aus, { typ: TYP.mvt, gepackt: true, rahmen: RAHMEN, mitte: MITTE, metadaten: { name: 'UKW Atlas OE Karte', stand: q.tag, attribution: '© OpenStreetMap', vector_layers: [...Object.entries(EBENEN).map(([id, e]) => ({ id, fields: Object.fromEntries(e.felder.map(f => [f, 'String'])) })), { id: 'gipfel', fields: { name: 'String', hoehe: 'Number', frei: 'Number', sota: 'String' } }] } });
  console.log('Karte', r.kacheln, 'Kacheln', (r.bytes / 1e6).toFixed(1), 'MB', Object.entries(groesse).map(([z, b]) => `z${z} ${(b / 1e6).toFixed(1)}`).join(', '));
}

async function bilder() {
  const N = 256 * 256 * 3, aus = [];
  for (const d of readdirSync(relief).filter(n => /^\d+\.npy$/.test(n))) {
    const z = parseInt(d), roh = readFileSync(`${relief}/${d}`), kopf = 10 + roh.readUInt16LE(8), nr = new Uint32Array(roh.buffer.slice(roh.byteOffset + kopf, roh.byteOffset + roh.length));
    const f = openSync(`${relief}/${z}.bin`); let i = 0;
    await Promise.all(Array.from({ length: 8 }, async () => {
      while (i < nr.length / 2) { const k = i++, b = Buffer.alloc(N); readSync(f, b, 0, N, k * N); aus.push({ z, x: nr[2 * k], y: nr[2 * k + 1], daten: await sharp(b, { raw: { width: 256, height: 256, channels: 3 } }).webp({ quality: 62, effort: 5 }).toBuffer() }); }
    }));
    closeSync(f);
  }
  const r = schreibe(`${ziel}/relief.pmtiles`, aus, { typ: TYP.webp, gepackt: false, rahmen: RAHMEN, mitte: MITTE, metadaten: { name: 'UKW Atlas OE Relief', attribution: '© BEV, ESA WorldCover, Copernicus' } });
  console.log('Relief', r.kacheln, 'Kacheln', (r.bytes / 1e6).toFixed(1), 'MB');
}
if (nur !== 'relief') karte();
if (nur !== 'karte') await bilder();
