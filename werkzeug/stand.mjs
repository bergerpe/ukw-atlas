// Kartendateien für den Server fertig machen: große in Teile schneiden, Größen und Datum nach stand.json.
// Aufruf: node werkzeug/stand.mjs ZIEL STAND
import { closeSync, existsSync, openSync, readdirSync, readFileSync, readSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { TEIL, teilnamen } from '../src/lib/teile.js';

const [ziel, stand] = process.argv.slice(2), alt = existsSync(`${ziel}/stand.json`) ? JSON.parse(readFileSync(`${ziel}/stand.json`)).dateien : {}, dateien = {};
if (!/^\d{4}-\d\d-\d\d$/.test(stand ?? '')) throw Error('STAND fehlt (JJJJ-MM-TT)');
for (const d of ['karte', 'relief', 'abdeckung', 'gelaende']) {
  const ganz = `${ziel}/${d}.pmtiles`;
  if (!existsSync(ganz)) { // schon geteilt
    const n = teilnamen(d, alt[d]).reduce((s, t) => s + statSync(`${ziel}/${t}`).size, 0); if (n !== alt[d]) throw Error(`${d}: Teile unvollständig`);
    dateien[d] = n; continue;
  }
  dateien[d] = statSync(ganz).size;
  for (const f of readdirSync(ziel)) if (new RegExp(`^${d}\\.\\d+\\.pmtiles$`).test(f)) rmSync(`${ziel}/${f}`);
  const namen = teilnamen(d, dateien[d]); if (namen.length === 1) continue;
  const f = openSync(ganz);
  namen.forEach((n, i) => { const b = Buffer.alloc(Math.min(TEIL, dateien[d] - i * TEIL)); readSync(f, b, 0, b.length, i * TEIL); writeFileSync(`${ziel}/${n}`, b); });
  closeSync(f); rmSync(ganz);
}
writeFileSync(`${ziel}/stand.json`, JSON.stringify({ stand, dateien })); console.log(stand, dateien);
