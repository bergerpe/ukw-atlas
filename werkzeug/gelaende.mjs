// Ausgabe von kern/gelaendekacheln als public/daten/gelaende.pmtiles schreiben (Höhen für die Rechnung am Gerät).
// Aufruf: node werkzeug/gelaende.mjs ROHDATEI ZIEL
import { ausRohdatei, schreibe, TYP } from './pmtiles-schreiben.mjs';

const [roh, ziel] = process.argv.slice(2);
const r = schreibe(`${ziel}/gelaende.pmtiles`, await ausRohdatei(roh), { typ: TYP.unbekannt, gepackt: true, rahmen: [8.65, 45.8, 18.05, 49.6], mitte: [13.3, 47.6, 10], metadaten: { name: 'Höhen', format: 'kern/src/hoehenkachel.rs', attribution: '© BEV, Copernicus' } });
console.log('Gelände', r.kacheln, 'Kacheln', (r.bytes / 1e6).toFixed(1), 'MB');
