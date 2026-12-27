import { svelte } from '@sveltejs/vite-plugin-svelte';
import { createHash } from 'node:crypto';
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { defineConfig, type Plugin } from 'vite';

/** Trägt alle Programmdateien und eine Versionsnummer in den Service Worker ein. */
const offline = (): Plugin => ({
  name: 'offline-liste', apply: 'build',
  closeBundle() {
    const d = 'dist/', liste = (readdirSync(d, { recursive: true, withFileTypes: true })).filter(f => f.isFile()).map(f => `${f.parentPath}/${f.name}`.replace(/\/+/g, '/').slice(d.length))
      .filter(f => f !== 'sw.js' && f !== 'CNAME' && !f.startsWith('daten/')).sort();
    const h = createHash('sha256'); for (const f of liste) h.update(f).update(readFileSync(d + f));
    const sw = readFileSync(d + 'sw.js', 'utf8').replace("'ENTWICKLUNG'", `'${h.digest('hex').slice(0, 12)}'`).replace('/* DATEIEN */', liste.map(f => JSON.stringify('./' + f)).join(', '));
    if (sw.includes('ENTWICKLUNG') || sw.includes('/* DATEIEN */')) this.error('Platzhalter im Service Worker nicht ersetzt');
    writeFileSync(d + 'sw.js', sw);
  },
});

export default defineConfig({ base: './', plugins: [svelte(), offline()], build: { target: 'es2022', chunkSizeWarningLimit: 1500 } });
