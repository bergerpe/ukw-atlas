<script lang="ts">
  import type { PMTiles } from 'pmtiles';
  import type { Punkt } from './orte';
  import { profil, strecke, teilung, type Ende, type Profil } from './profil';
  import { hoehen } from './rechner';

  let { gelaende, von, nach, mhz, namen, farben, zeiger = $bindable(null) }: { gelaende: PMTiles; von: Ende; nach: Ende; mhz: number; namen: [string, string]; farben: [string, string]; zeiger?: Punkt | null } = $props();
  let p = $state.raw<Profil | null>(null), fehler = $state(''), stelle = $state<number | null>(null), b = $state(320);
  const H = 132, OBEN = 12, SEITE = 10; // seitlich Platz für die Endpunkte

  $effect(() => {
    const a = von, z = nach, f = mhz, ab = new AbortController(), punkte = strecke(a, z); p = null; fehler = ''; stelle = null; zeiger = null;
    hoehen(gelaende, punkte, ab.signal).then(h => { if (!ab.signal.aborted) p = profil(punkte, h, a, z, f); }, (e: Error) => { if (!ab.signal.aborted) fehler = e.message; });
    return () => { ab.abort(); zeiger = null; };
  });
  const bild = $derived.by(() => {
    if (!p) return null; const n = p.boden.length - 1, unten = p.boden.reduce((a, m) => Math.min(a, m), Infinity), oben = Math.max(p.boden.reduce((a, m) => Math.max(a, m), -Infinity), p.linie[0], p.linie[n]);
    const luft = Math.max(20, (oben - unten) * .08), lo = unten - luft, hi = oben + luft / 2, x = (i: number) => +(SEITE + i / n * (b - 2 * SEITE)).toFixed(1), y = (m: number) => +(OBEN + (hi - m) / (hi - lo) * (H - OBEN)).toFixed(1);
    const zug = (w: number[]) => w.map((m, i) => `${x(i)} ${y(m)}`), hin = zug(p.linie.map((m, i) => m + p!.fresnel[i])), her = zug(p.linie.map((m, i) => m - p!.fresnel[i])).reverse();
    return { x, y, n, boden: `M0 ${H}L0 ${y(p.boden[0])}L${zug(p.boden).join('L')}L${b} ${y(p.boden[n])}L${b} ${H}Z`, linie: `M${zug(p.linie).join('L')}`, zone: `M${[...hin, ...her].join('L')}Z`, achse: teilung(lo, hi).filter(m => y(m) > OBEN + 4 && y(m) < H - 4) };
  });
  /** Beschriftung links, wo dort der Endpunkt sitzt rechts, sonst in der Mitte */
  const platz = (h: number) => { const eng = (i: number) => Math.abs(bild!.y(h) - 7 - bild!.y(p!.linie[i])) < 18; return !eng(0) ? { x: 3, a: 'start' as const } : !eng(bild!.n) ? { x: b - 3, a: 'end' as const } : { x: b / 2, a: 'middle' as const }; };
  const m = (n: number) => `${Math.round(n).toLocaleString('de-AT')} m`, k = (i: number) => `${(p!.km * i / (p!.boden.length - 1)).toLocaleString('de-AT', { maximumFractionDigits: p!.km < 20 ? 1 : 0 })} km`;
  const abstand = (i: number) => { const d = p!.linie[i] - p!.boden[i]; return d < 0 ? `${m(-d)} über der Sichtlinie` : `${m(d)} unter der Sichtlinie`; };
  const urteil = $derived(!p ? '' : p.sicht === 'verdeckt' ? `Keine Sicht: Das Gelände bei ${k(p.engste)} (${m(p.boden[p.engste])}) steht ${abstand(p.engste)}.` : p.sicht === 'knapp' ? `Freie Sicht, aber knapp: Bei ${k(p.engste)} liegt das Gelände nur ${abstand(p.engste)}.` : 'Freie Sicht.');
  const ort = $derived(p && stelle !== null ? `${k(stelle)}: Gelände ${m(p.boden[stelle])}, ${abstand(stelle)}` : '');
  function fahre(i: number) { stelle = i; zeiger = p!.punkte[i]; }
</script>

<section aria-label="Link-Profil">
  {#if fehler}<p class="klein">{fehler}</p>
  {:else}
    <p class="klein text" aria-live="polite">{p ? ort || urteil : 'Profil wird geladen …'}</p>
    <div class="feld" bind:clientWidth={b}>
      {#if p && bild}
        <svg width={b} height={H} aria-hidden="true">
          {#each bild.achse as h (h)}<line class="gitter" x1="0" x2={b} y1={bild.y(h)} y2={bild.y(h)} />{/each}
          <path class="zone" d={bild.zone} /><path class="boden" d={bild.boden} />
          {#each bild.achse.map(h => ({ h, ...platz(h) })) as l (l.h)}<text x={l.x} text-anchor={l.a} y={bild.y(l.h) - 3}>{m(l.h)}</text>{/each}
          <path class="linie" d={bild.linie} />
          {#if p.sicht !== 'frei'}<circle class="eng" cx={bild.x(p.engste)} cy={bild.y(p.boden[p.engste])} r="4.5" />{/if}
          {#each [0, bild.n] as i, e (e)}<circle class="ende" cx={bild.x(i)} cy={bild.y(p.linie[i])} r="7" fill={farben[e]} />{/each}
          {#if stelle !== null}<line class="lot" x1={bild.x(stelle)} x2={bild.x(stelle)} y1="0" y2={H} /><circle class="lotpunkt" cx={bild.x(stelle)} cy={bild.y(p.boden[stelle])} r="4.5" />{/if}
        </svg>
        <input type="range" min="0" max={bild.n} value={stelle ?? 0} aria-label="Stelle im Profil" aria-valuetext={ort || urteil} oninput={e => fahre(+e.currentTarget.value)} onpointerdown={e => { const r = e.currentTarget.getBoundingClientRect(); fahre(Math.round(Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)) * bild!.n)); }} />
      {/if}
    </div>
    <div class="enden klein"><span>{namen[0]}</span><span>{p ? k(p.boden.length - 1) : ''}</span><span>{namen[1]}</span></div>
  {/if}
</section>

<style>
  section { margin: 4px 0 12px; } p { margin: 0; } .text { min-height: 2.9em; }
  .feld { position: relative; height: 132px; } svg { display: block; border-radius: 8px; background: var(--feld); }
  .boden { fill: light-dark(#a9a48f, #5d6a62); stroke: light-dark(#5f5b49, #a3afa6); stroke-width: 1; }
  .zone { fill: var(--akzent); opacity: .16; } .linie { fill: none; stroke: var(--akzent); stroke-width: 2; }
  .gitter { stroke: var(--linie); stroke-width: 1; } text { font-size: 11px; fill: var(--ink); paint-order: stroke; stroke: var(--feld); stroke-width: 3px; }
  .eng { fill: none; stroke: var(--ink); stroke-width: 2; } .ende, .lotpunkt { stroke: #fff; stroke-width: 2.5; } .lot { stroke: var(--ink); stroke-width: 1; } .lotpunkt { fill: #13242e; }
  input { position: absolute; inset: 0 10px; width: calc(100% - 20px); height: 100%; margin: 0; padding: 0; opacity: 0; cursor: crosshair; touch-action: pan-y; appearance: none; }
  input::-webkit-slider-thumb { appearance: none; width: 1px; height: 132px; } input::-moz-range-thumb { width: 1px; height: 132px; border: 0; }
  .feld:has(input:focus-visible) { outline: 3px solid var(--akzent); outline-offset: 2px; border-radius: 8px; }
  .enden { display: flex; justify-content: space-between; gap: 10px; margin-top: 4px; } .enden span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; } .enden span:nth-child(2) { flex: none; }
</style>
