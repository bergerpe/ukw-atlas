// Umriss Österreichs aus OpenStreetMap (Overpass) als Liste von Strecken [lon, lat, lon, lat]: trennt in karte.mjs die
// österreichischen Bundesländergrenzen von denen der Nachbarländer.
// Aufruf: node werkzeug/grenze.mjs ZIEL.json
import { writeFileSync } from 'node:fs';
const frage = '[out:json][timeout:180];rel["ISO3166-1"="AT"]["admin_level"="2"]["boundary"="administrative"];way(r);out geom;';
const r = await fetch('https://overpass-api.de/api/interpreter', { method: 'POST', headers: { 'User-Agent': 'kartenwerkzeug/1.0', 'Content-Type': 'application/x-www-form-urlencoded' }, body: 'data=' + encodeURIComponent(frage) });
if (!r.ok) throw Error('Overpass ' + r.status);
const s = (await r.json()).elements.flatMap(w => w.geometry.slice(1).map((b, i) => [w.geometry[i].lon, w.geometry[i].lat, b.lon, b.lat]));
if (s.length < 1000) throw Error('Umriss unvollständig');
writeFileSync(process.argv[2], JSON.stringify(s)); console.log(s.length, 'Strecken');
