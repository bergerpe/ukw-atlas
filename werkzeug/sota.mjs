// SOTA-Gipfel aus der öffentlichen Gipfelliste (https://storage.sota.org.uk/summitslist.csv), in Österreich und bis 50 km dahinter.
// Aufruf: node werkzeug/sota.mjs LISTE.csv ZIEL
import { readFileSync, writeFileSync } from 'node:fs';
import { drin, RECHNUNG } from './rand.mjs';

const [liste, ziel] = process.argv.slice(2);
const zeile = z => [...z.matchAll(/(?:^|,)(?:"((?:[^"]|"")*)"|([^,]*))/g)].map(m => m[1]?.replaceAll('""', '"') ?? m[2]);
const tag = s => s.split('/').reverse().join('-');
const [kopf, felder, ...z] = readFileSync(liste, 'utf8').split(/\r?\n/).filter(Boolean), nr = Object.fromEntries(zeile(felder).map((n, i) => [n, i]));
for (const n of ['SummitCode', 'SummitName', 'AltM', 'Longitude', 'Latitude', 'Points', 'ValidFrom', 'ValidTo']) if (!(n in nr)) throw Error(`Spalte ${n} fehlt`);
const stand = tag(kopf.match(/Date=(\d\d\/\d\d\/\d{4})/)[1]), aus = [];
for (const t of z) {
  const g = zeile(t), w = n => g[nr[n]], lat = +w('Latitude'), lon = +w('Longitude');
  if (!drin(RECHNUNG, lon, lat) || tag(w('ValidFrom')) > stand || tag(w('ValidTo')) < stand) continue;
  aus.push({ ref: w('SummitCode'), name: w('SummitName'), hoehe: +w('AltM'), punkte: +w('Points'), lat, lon });
}
writeFileSync(`${ziel}/sota.json`, JSON.stringify({ stand, gipfel: aus.sort((a, b) => a.ref.localeCompare(b.ref)) }));
const land = {}; for (const g of aus) { const l = g.ref.split('/')[0]; land[l] = (land[l] ?? 0) + 1; }
console.log(stand, aus.length, 'Gipfel', land);
