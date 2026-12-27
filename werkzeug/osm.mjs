// Österreich aus der Protomaps-Tagesdatei (OpenStreetMap, weltweit) ausschneiden.
// Aufruf: node werkzeug/osm.mjs JJJJMMTT ZIELORDNER [maxzoom]
// Geladen wird per Teilanfrage in 1-MB-Blöcken; benachbarte Kacheln liegen in der Datei nebeneinander.
import { PMTiles } from 'pmtiles';
import { mkdir, writeFile, access } from 'node:fs/promises';

const [tag, ziel, max = '12'] = process.argv.slice(2);
const URL_ = `https://build.protomaps.com/${tag}.pmtiles`, BLOCK = 1 << 20;
export const RAHMEN = [8.65, 45.8, 18.05, 49.6];            // West, Süd, Ost, Nord

const bloecke = new Map(); let geladen = 0;
async function block(i) {
  if (bloecke.has(i)) { const b = bloecke.get(i); bloecke.delete(i); bloecke.set(i, b); return b; }
  const p = (async () => {
    for (let v = 0; ; v++) {
      try {
        const r = await fetch(URL_, { headers: { Range: `bytes=${i * BLOCK}-${(i + 1) * BLOCK - 1}`, 'User-Agent': 'kartenwerkzeug/1.0' } });
        if (r.status !== 206) throw Error('HTTP ' + r.status);
        const b = new Uint8Array(await r.arrayBuffer()); geladen += b.length; return b;
      } catch (e) { if (v >= 4) throw e; await new Promise(f => setTimeout(f, 2000 * (v + 1))); }
    }
  })();
  bloecke.set(i, p); if (bloecke.size > 200) bloecke.delete(bloecke.keys().next().value);
  return p;
}
const quelle = {
  getKey: () => URL_,
  async getBytes(von, laenge) {
    const aus = new Uint8Array(laenge), a = Math.floor(von / BLOCK), b = Math.floor((von + laenge - 1) / BLOCK);
    for (let i = a; i <= b; i++) { const d = await block(i), s = i * BLOCK, l = Math.max(von, s), r = Math.min(von + laenge, s + d.length); aus.set(d.subarray(l - s, r - s), l - von); }
    return { data: aus.buffer };
  },
};
const kachel = (z, lon, lat) => { const n = 2 ** z, f = lat * Math.PI / 180; return [Math.floor((lon + 180) / 360 * n), Math.floor((1 - Math.asinh(Math.tan(f)) / Math.PI) / 2 * n)]; };

const p = new PMTiles(quelle), liste = [];
for (let z = 0; z <= +max; z++) {
  const [x0, y1] = kachel(z, RAHMEN[0], RAHMEN[1]), [x1, y0] = kachel(z, RAHMEN[2], RAHMEN[3]);
  for (let x = x0; x <= x1; x++) for (let y = y0; y <= y1; y++) liste.push([z, x, y]);
}
console.log(liste.length, 'Kacheln'); const summe = {}; let nr = 0;
await Promise.all(Array.from({ length: 6 }, async () => {
  while (nr < liste.length) {
    const [z, x, y] = liste[nr++], f = `${ziel}/${z}/${x}`;
    if (await access(`${f}/${y}.mvt`).then(() => true, () => false)) continue;
    const t = await p.getZxy(z, x, y); if (!t) continue;
    await mkdir(f, { recursive: true }); await writeFile(`${f}/${y}.mvt`, new Uint8Array(t.data));
    (summe[z] ??= [0, 0])[0]++; summe[z][1] += t.data.byteLength;
  }
}));
await writeFile(`${ziel}/quelle.json`, JSON.stringify({ tag, metadaten: await p.getMetadata() }));
console.log('geladen', (geladen / 1e6).toFixed(0), 'MB'); for (const [z, [n, b]] of Object.entries(summe)) console.log(`z${z}: ${n} Kacheln, ${(b / 1e6).toFixed(1)} MB unkomprimiert`);
