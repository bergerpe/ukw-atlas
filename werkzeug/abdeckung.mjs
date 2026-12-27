// Ausgabe von kern/packen gzip-komprimiert als public/daten/abdeckung.pmtiles schreiben, dazu relais.json.
// Aufruf: node werkzeug/abdeckung.mjs ROHDATEI RELAIS.json ZIEL STAND
import { readFileSync, writeFileSync } from 'node:fs';
import { ausRohdatei, schreibe, TYP } from './pmtiles-schreiben.mjs';

const [roh, relais, ziel, stand] = process.argv.slice(2);
const r = schreibe(`${ziel}/abdeckung.pmtiles`, await ausRohdatei(roh), { typ: TYP.unbekannt, gepackt: true, rahmen: [8.65, 45.8, 18.05, 49.6], mitte: [13.3, 47.6, 7], metadaten: { name: 'UKW Atlas OE Abdeckung', stand, format: 'kern/src/kacheln.rs' } });
const liste = JSON.parse(readFileSync(relais)); writeFileSync(`${ziel}/relais.json`, JSON.stringify(liste.map((x, nr) => ({ nr, ...x }))));
console.log('Abdeckung', r.kacheln, 'Kacheln', (r.bytes / 1e6).toFixed(1), 'MB');
