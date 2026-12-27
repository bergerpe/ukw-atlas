// Gipfel mit Name und Höhe aus OpenStreetMap (Overpass). Jeder Gipfel bekommt die Entfernung zum nächsten
// höheren Gipfel: Je weiter, desto früher erscheint er beim Hineinzoomen.
// Aufruf: node werkzeug/gipfel.mjs ZIEL.json
import { writeFileSync } from 'node:fs';
const frage = '[out:json][timeout:180];node["natural"="peak"]["name"]["ele"](45.8,8.65,49.6,18.05);out;';
const r = await fetch('https://overpass-api.de/api/interpreter', { method: 'POST', headers: { 'User-Agent': 'kartenwerkzeug/1.0', 'Content-Type': 'application/x-www-form-urlencoded' }, body: 'data=' + encodeURIComponent(frage) });
if (!r.ok) throw Error('Overpass ' + r.status);
const p = (await r.json()).elements.map(e => ({ name: e.tags.name, hoehe: parseFloat(e.tags.ele.replace(',', '.')), lat: e.lat, lon: e.lon, sota: e.tags['communication:amateur_radio:sota'], punkte: +e.tags['communication:amateur_radio:sota:points'] || undefined }))
  .filter(e => e.hoehe > 100 && e.hoehe < 4100).sort((a, b) => b.hoehe - a.hoehe);
p.forEach((e, i) => { let m = 200; for (let j = 0; j < i; j++) { const q = p[j]; if (q.hoehe === e.hoehe) continue; const d = Math.hypot((q.lat - e.lat) * 111.3, (q.lon - e.lon) * 75.5); if (d < m) m = d; } e.frei = +m.toFixed(1); });
writeFileSync(process.argv[2], JSON.stringify(p)); console.log(p.length, 'Gipfel, mit SOTA-Nummer', p.filter(e => e.sota).length, p.slice(0, 3), 'frei über 5 km:', p.filter(e => e.frei > 5).length);
