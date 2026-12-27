// Programmteile für offline. Die großen Karten (.pmtiles) liegen nicht hier, sondern im Dateispeicher (dateien.ts).
// Version und Dateiliste trägt der Build ein (vite.config.ts).
const NAME = 'ukw-atlas-' + 'ENTWICKLUNG', FEST = [/* DATEIEN */];
self.addEventListener('install', e => e.waitUntil((async () => { const c = await caches.open(NAME); await c.addAll(['./', './daten/relais.json', './daten/sota.json', './daten/stand.json', ...FEST].map(u => new Request(u, { cache: 'reload' }))); await self.skipWaiting(); })()));
self.addEventListener('activate', e => e.waitUntil((async () => { for (const n of await caches.keys()) if (n.startsWith('ukw-atlas-') && n !== NAME) await caches.delete(n); await self.clients.claim(); })()));
self.addEventListener('fetch', e => {
  const u = new URL(e.request.url); if (e.request.method !== 'GET' || u.origin !== location.origin || u.pathname.endsWith('.pmtiles')) return;
  e.respondWith((async () => {
    const c = await caches.open(NAME), da = await c.match(e.request, { ignoreSearch: true, ignoreVary: true });
    // Dateien mit Prüfsumme im Namen und Schriften ändern sich nie, der Rest kommt wenn möglich frisch
    if (da && /\/(assets|schrift)\//.test(u.pathname)) return da;
    try { const r = await fetch(e.request, { signal: AbortSignal.timeout(da ? 4000 : 30000) }); if (r.ok) await c.put(e.request, r.clone()); return r.ok || !da ? r : da; } catch (f) { if (da) return da; throw f; }
  })());
});
