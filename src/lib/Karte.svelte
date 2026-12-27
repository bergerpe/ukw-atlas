<script lang="ts">
  import * as maplibre from 'maplibre-gl';
  import 'maplibre-gl/dist/maplibre-gl.css';
  import arbeiter from 'maplibre-gl/dist/maplibre-gl-worker.mjs?worker&url';
  import type { PMTiles } from 'pmtiles';
  import { onMount } from 'svelte';
  import type { Datei } from './dateien';
  import type { Punkt, Sota, Ziel } from './orte';
  import { beschneide, lageKachel } from './rand';
  import type { Relais } from './relais';
  import { PUNKTE, stil } from './stil';

  interface Linie { von: Punkt; nach: Punkt; farbe: string }
  /** Farbbild einer Kachel der Abdeckung */
  export type Bildquelle = (z: number, x: number, y: number, abbruch: AbortSignal) => Promise<ImageData | null>;
  let { dateien, relais, aktiv, bild, punkt, gegen, zeiger, sota, linien, tippen, unten }: { dateien: Record<Datei, PMTiles>; relais: Relais[]; aktiv: Set<number>; bild: Bildquelle; punkt: Punkt | null; gegen: Punkt | null; zeiger: Punkt | null; sota: Sota[]; linien: Linie[]; tippen: (p: Ziel, r: Relais | null) => void; unten: number } = $props();
  let feld: HTMLDivElement, karte: maplibre.Map | undefined = $state(), lauf = 0;

  onMount(() => {
    maplibre.setWorkerUrl(arbeiter);
    maplibre.addProtocol('pm', async (a, abbruch) => {
      const [, d, z, x, y] = a.url.match(/^pm:\/\/(\w+)\/(\d+)\/(\d+)\/(\d+)/)!, t = await dateien[d as Datei].getZxy(+z, +x, +y, abbruch.signal);
      return { data: t ? t.data : d === 'karte' ? new ArrayBuffer(0) : await leer() };
    });
    maplibre.addProtocol('abd', async (a, abbruch) => {
      const [z, x, y] = a.url.split('/').slice(-3).map(Number), l = lageKachel(z, x, y), b = l === 'aussen' ? null : await bild(z, x, y, abbruch.signal);
      return { data: b ? await createImageBitmap(l === 'rand' ? beschneide(b, z, x, y) : b) : await leer() };
    });
    const m = new maplibre.Map({ container: feld, style: stil(new URL('./', document.baseURI).href), bounds: [[9.5, 46.35], [17.2, 49.05]], maxBounds: [[7.8, 45.4], [18.9, 49.9]], minZoom: 5.5, maxZoom: 15.5, attributionControl: false, dragRotate: false, pitchWithRotate: false, fadeDuration: 100 });
    m.touchZoomRotate.disableRotation(); m.addControl(new maplibre.AttributionControl({ compact: true }), 'top-left'); m.addControl(new maplibre.ScaleControl({ maxWidth: 90 }), 'top-left');
    const dreieck = (n: number, farbe: string) => {
      const c = document.createElement('canvas'); c.width = c.height = n; const g = c.getContext('2d')!, s = n / 24;
      g.beginPath(); g.moveTo(12 * s, 3 * s); g.lineTo(21 * s, 20 * s); g.lineTo(3 * s, 20 * s); g.closePath(); g.lineJoin = 'round'; g.lineWidth = 4 * s; g.strokeStyle = '#fff'; g.stroke(); g.fillStyle = farbe; g.fill(); return g.getImageData(0, 0, n, n);
    };
    m.on('style.load', () => { m.addImage('gipfel', dreieck(24, '#5d3d1e'), { pixelRatio: 2 }); m.addImage('sota', dreieck(40, '#0b63b0'), { pixelRatio: 2 }); });
    m.on('load', () => { karte = m; spaeter?.(); });
    m.once('idle', () => feld.querySelector('.maplibregl-ctrl-attrib')?.classList.remove('maplibregl-compact-show'));
    m.on('click', e => { 
      const f = m.queryRenderedFeatures([[e.point.x - 18, e.point.y - 18], [e.point.x + 18, e.point.y + 18]], { layers: ['relais-kreis', 'sota', 'gipfel'] });
      // Es zählt der Abstand zum Zeichen, nicht zur Beschriftung. Relais haben etwas Vorrang.
      const nah = (id: string) => f.filter(q => q.layer.id === id).map(q => { const [lon, lat] = (q.geometry as GeoJSON.Point).coordinates, p = m.project([lon, lat]); return { q, lat, lon, d: Math.hypot(p.x - e.point.x, p.y - e.point.y) }; }).filter(q => q.d <= (id === 'relais-kreis' ? 18 : 13)).sort((a, b) => a.d - b.d)[0];
      const r = nah('relais-kreis'), g = nah('sota') ?? nah('gipfel');
      if (r && (!g || r.d <= g.d + 5)) tippen({ lat: r.lat, lon: r.lon }, relais.find(q => q.nr === r.q.properties.nr) ?? null);
      else if (g) tippen({ lat: g.lat, lon: g.lon, name: g.q.properties.name, hoehe: g.q.properties.hoehe, sota: g.q.properties.sota }, null);
      else tippen({ lat: e.lngLat.lat, lon: e.lngLat.lng }, null);
    });
    return () => m.remove();
  });
  let leeresBild: Promise<ImageBitmap> | undefined;
  const leer = async () => (await createImageBitmap(await (leeresBild ??= createImageBitmap(new ImageData(256, 256)))));

  let spaeter: (() => void) | null = null;
  /** Karte dorthin bewegen, notfalls sobald sie geladen ist. Das Blatt verdeckt am Handy unten, am Schreibtisch links. */
  export function zu(p: Punkt, { von = 0, bis = 24 }: { von?: number; bis?: number } = {}) {
    if (!karte) { spaeter = () => zu(p, { von, bis }); return; }
    karte.easeTo({ center: [p.lon, p.lat], zoom: Math.min(bis, Math.max(karte.getZoom(), von)), padding: innerWidth < 800 ? { bottom: unten } : { left: 400 }, duration: 500 });
  }

  $effect(() => { void bild; (karte?.getSource('abdeckung') as maplibre.RasterTileSource | undefined)?.setTiles([`abd://${++lauf}/{z}/{x}/{y}`]); });
  $effect(() => {
    // ein Punkt je Standort, aktiv, wenn eines der Bänder gewählt ist
    const orte = new Map<string, { r: Relais; an: boolean }>(); for (const r of relais) { const k = r.ort, o = orte.get(k), an = aktiv.has(r.nr); if (!o || (an && !o.an)) orte.set(k, { r, an }); }
    (karte?.getSource('relais') as maplibre.GeoJSONSource | undefined)?.setData({ type: 'FeatureCollection', features: [...orte.values()].map(({ r, an }) => ({ type: 'Feature', properties: { nr: r.nr, name: r.ort, an }, geometry: { type: 'Point', coordinates: [r.lon, r.lat] } })) });
  });
  $effect(() => {
    (karte?.getSource('sota') as maplibre.GeoJSONSource | undefined)?.setData({ type: 'FeatureCollection', features: sota.map(s => ({ type: 'Feature', properties: { ref: s.ref, name: s.name, hoehe: s.hoehe, text: `${s.ref}, ${s.hoehe} m`, sota: `${s.ref}, ${s.punkte} ${s.punkte === 1 ? 'Punkt' : 'Punkte'}` }, geometry: { type: 'Point', coordinates: [s.lon, s.lat] } })) });
    karte?.setLayoutProperty('sota', 'visibility', sota.length ? 'visible' : 'none');
  });
  $effect(() => {
    const f: GeoJSON.Feature[] = linien.map(l => ({ type: 'Feature', properties: { farbe: l.farbe }, geometry: { type: 'LineString', coordinates: [[l.von.lon, l.von.lat], [l.nach.lon, l.nach.lat]] } }));
    // der gewählte Ort ist immer blau, der geprüfte Punkt orange
    for (const [p, farbe] of [[punkt, PUNKTE.ort], [gegen, PUNKTE.gegen], [zeiger, PUNKTE.zeiger]] as const) if (p) f.push({ type: 'Feature', properties: { farbe }, geometry: { type: 'Point', coordinates: [p.lon, p.lat] } });
    (karte?.getSource('punkt') as maplibre.GeoJSONSource | undefined)?.setData({ type: 'FeatureCollection', features: f });
  });
</script>

<div class="karte" bind:this={feld}></div>

<style>
  .karte { position: absolute; inset: 0; }
  .karte :global(.maplibregl-ctrl-top-left) { top: env(safe-area-inset-top); left: env(safe-area-inset-left); max-width: calc(100% - 76px); }
  @media (min-width: 800px) { .karte :global(.maplibregl-ctrl-top-left) { left: 408px; } }
  .karte :global(.maplibregl-ctrl-attrib) { color: #13242e; } .karte :global(.maplibregl-ctrl-attrib a) { color: #8a0a50; }
</style>
