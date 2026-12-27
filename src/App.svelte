<script lang="ts">
  import type { PMTiles } from 'pmtiles';
  import { tick, untrack } from 'svelte';
  import { anPunkt, faerbe, fuersBild, male } from './lib/abdeckung';
  import { geraetestand, ladeAlles, loesche, oeffne, serverstand, type Datei, type Stand } from './lib/dateien';
  import Karte, { type Bildquelle } from './lib/Karte.svelte';
  import { locator, type Sotaliste, type Ziel } from './lib/orte';
  import Profil from './lib/Profil.svelte';
  import type { Ende } from './lib/profil';
  import { Rechnung, RADIUS_KM } from './lib/rechner';
  import { drin } from './lib/rand';
  import { arten, ARTEN, BAND, GERAETE, kanaltext, lage, MHZ, NUTZER_M, STATIONEN, stufe, STUFEN, sWert, type Art, type Geraet, type Relais, type Station } from './lib/relais';
  import { FARBEN, FARBTABELLE, PUNKTE } from './lib/stil';

  type Filter = 'alle' | Relais['band'];
  interface Zeile { r: Relais; db: number; s: 0 | 1 | 2 | 3 }
  const gemerkt = (() => { try { return JSON.parse(localStorage.getItem('ukw-atlas.wahl') ?? '{}'); } catch { return {}; } })();

  let relais = $state.raw<Relais[]>([]), dateien = $state.raw<Record<Datei, PMTiles> | null>(null), fehler = $state('');
  let geraet = $state<Geraet>(gemerkt.geraet in GERAETE ? gemerkt.geraet : 'hand'), band = $state<Filter>(['2m', '70cm'].includes(gemerkt.band) ? gemerkt.band : 'alle');
  let art = $state<Art | 'alle'>(gemerkt.art in ARTEN ? gemerkt.art : 'alle'), einzeln = $state<Relais | null>(null);
  let punkt = $state.raw<Ziel | null>(gemerkt.punkt?.lat ? gemerkt.punkt : null), gemessen = $state.raw<Map<number, number> | null>(null), ausserhalb = $state(false);
  let ansicht = $state<'karte' | 'orte' | 'wahl' | 'info'>('karte'), offen = $state(true), sucht = $state(false), hinweis = $state('');
  let server = $state.raw<Stand | null>(null), hier = $state.raw<Stand | null>(null), laden = $state<{ da: number; alle: number } | null>(null), abbruch: AbortController | null = null;
  let karte = $state<ReturnType<typeof Karte>>(), blatt = $state(0);

  // Bedienung: Ein Tipp wählt den Ort. Ist die Abdeckung einer einzelnen Quelle zu sehen (ein Relais oder der eigene
  // Sender), fragt ein Tipp stattdessen „Wie geht es dort?“ (gegen). Der Ort bleibt dabei immer stehen.
  // Ein gewählter Ort hat zwei Reiter: Relais, die dort gehen, und die Ausbreitung von dort (sender).
  // Der Sender bleibt beim Wechsel der Reiter fertig gerechnet und fällt erst weg, wenn der Ort wechselt.
  interface Eigen { ort: Ziel; station: Station; antenne: number }
  let sender = $state.raw<Eigen | null>(null), rechnung = $state.raw<Rechnung | null>(null), anteil = $state(0), rechenfehler = $state(''), gegen = $state.raw<Ziel | null>(null), gegenDb = $state<number | null | undefined>(); // undefined: wird noch gerechnet
  let reiter = $state<'relais' | 'ausbreitung'>('relais'), gegenGeraet = $state<Geraet>(gemerkt.gegen in GERAETE ? gemerkt.gegen : 'auto'), merkt = $state(false);
  let eigenBand = $state<Relais['band']>('2m'), station = $state<Station>(gemerkt.station in STATIONEN ? gemerkt.station : 'portabel'), offeneKacheln = $state(0), raster = $state(4);
  let sota = $state.raw<Sotaliste | null>(null), zeigeSota = $state(gemerkt.sota === true), orte = $state.raw<Eigen[]>(Array.isArray(gemerkt.orte) ? gemerkt.orte.filter((o: Eigen) => o?.ort?.lat && o.station in STATIONEN) : []), name = $state('');

  const passt = (r: Relais) => (band === 'alle' || r.band === band) && (art === 'alle' || arten(r).includes(art));
  const gewaehlt = $derived(relais.filter(passt)), aktiv = $derived(new Set((einzeln ? gewaehlt.filter(r => r.ort === einzeln!.ort) : gewaehlt).map(r => r.nr)));
  const zeilen = $derived<Zeile[]>(!gemessen ? [] : gewaehlt.flatMap(r => { const db = gemessen!.get(r.nr); return db === undefined ? [] : [{ r, db, s: stufe(db, geraet) }]; }).filter(z => z.s).sort((a, b) => a.db - b.db));
  const farbe = (s: 1 | 2 | 3) => `rgb(${FARBEN[s].slice(0, 3).join(' ')})`;
  /** erreichbare Relais nach Standort, der beste zuerst */
  const standorte = $derived.by(() => { const m = new Map<string, Zeile[]>(); for (const z of zeilen) m.set(z.r.ort, [...m.get(z.r.ort) ?? [], z]); return [...m.values()]; });
  const strahlen = $derived(standorte.slice(0, 12).map(([z]) => ({ ziel: z.r, farbe: farbe(z.s as 1 | 2 | 3) })));
  const aus = $derived(reiter === 'ausbreitung' && sender !== null), gemerktHier = $derived(punkt && orte.find(o => gleich(o.ort, punkt!)));
  const anzahl = (n: number) => n === 1 ? '1 Relaisstandort' : `${n} Relaisstandorte`;
  // Dämpfung samt Abzug und Gerät am geprüften Punkt; bei einem Relais das bessere Band
  const gegenWert = $derived<{ db: number; g: Geraet } | null>(gegenDb == null ? null : aus && sender ? { db: gegenDb + STATIONEN[sender.station].abzug, g: gegen?.antenne ? 'dach' : gegenGeraet } : { db: gegenDb, g: geraet });
  const gegenStufe = $derived(gegenWert ? stufe(gegenWert.db, gegenWert.g) : 0);
  const quelle = $derived<{ lat: number; lon: number } | null>(einzeln ?? (aus && sender ? sender.ort : null));
  /** Link-Profil: links du, rechts die Gegenstelle. Bei einem Relais zählt der geprüfte Punkt, sonst der gewählte Ort. */
  const link = $derived.by<{ von: Ende; nach: Ende; mhz: number; namen: [string, string]; farben: [string, string] } | null>(() => {
    if (einzeln) {
      const du = gegen ?? punkt, r = gewaehlt.find(q => q.ort === einzeln!.ort && q.band === '2m') ?? einzeln; if (!du) return null;
      return { von: { lat: du.lat, lon: du.lon, hoehe: du.hoehe, antenne: NUTZER_M[geraet] }, nach: { lat: r.lat, lon: r.lon, hoehe: r.hoehe, antenne: r.antenne ?? 10 }, mhz: MHZ[r.band], namen: [gegen ? titel(gegen) : ortsname(du), r.ort], farben: [gegen ? PUNKTE.gegen : PUNKTE.ort, PUNKTE.relais] };
    }
    if (!aus || !sender || !gegen) return null;
    return { von: { lat: sender.ort.lat, lon: sender.ort.lon, hoehe: sender.ort.hoehe, antenne: sender.antenne }, nach: { lat: gegen.lat, lon: gegen.lon, hoehe: gegen.hoehe, antenne: gegen.antenne ?? NUTZER_M[gegenGeraet] }, mhz: MHZ[eigenBand], namen: [ortsname(sender.ort), titel(gegen)], farben: [PUNKTE.ort, PUNKTE.gegen] };
  });
  let zeiger = $state.raw<{ lat: number; lon: number } | null>(null);
  const ortsname = (z: Ziel) => gemerktHier?.ort.name ?? titel(z);
  /** Stufe des gewählten Orts beim gezeigten Relais, für die Linie auf der Karte */
  const hierStufe = $derived(einzeln ? Math.max(0, ...zeilen.filter(z => z.r.ort === einzeln!.ort).map(z => z.s)) as Zeile['s'] : 0);
  const linien = $derived(quelle && (gegen ?? (einzeln && punkt)) ? [{ von: quelle, nach: (gegen ?? punkt)!, farbe: (s => s ? farbe(s) : '#5f6b70')(gegen ? gegenStufe : hierStufe) }] : punkt && !quelle ? strahlen.map(q => ({ von: punkt!, nach: q.ziel, farbe: q.farbe })) : []);
  const titel = (z: Ziel) => z.name ?? locator(z), dazu = (z: Ziel) => [z.sota, z.hoehe && `${z.hoehe} m`, z.name && locator(z)].filter(Boolean).join(' · ');
  const mb = (n: number) => `${Math.round(n / 1e6)} MB`;

  $effect(() => { try { localStorage.setItem('ukw-atlas.wahl', JSON.stringify({ geraet, band, art, punkt, station, gegen: gegenGeraet, sota: zeigeSota, orte })); } catch { /* ohne Speicher geht es auch */ } });
  $effect(() => {
    const p = punkt, g = geraet, d = dateien; if (!p || !d) return; let gilt = true; if (!drin(p)) { gemessen = null; ausserhalb = true; return; }
    anPunkt(d.abdeckung, p, g, p.hoehe !== undefined).then(m => { if (gilt) { gemessen = m; ausserhalb = !m; } }, () => { if (gilt) { gemessen = null; hinweis = 'Die Abdeckung konnte hier nicht gelesen werden. Ohne Netz brauchst du die Offline-Karten.'; } });
    return () => { gilt = false; };
  });
  // beim Öffnen zum zuletzt gewählten Ort
  let gezeigt = false;
  $effect(() => { if (karte && !gezeigt) { gezeigt = true; if (punkt) karte.zu(punkt, { von: 9 }); } });
  // Gelände laden und Strahlen rechnen, sobald sich Ort oder Antennenhöhe ändern
  $effect(() => {
    const s = sender, d = dateien; rechnung = null; rechenfehler = ''; anteil = 0; if (!s || !d) return; const ab = new AbortController(); let r: Rechnung | null = null;
    const warten = setTimeout(() => Rechnung.neu(d.gelaende, { lat: s.ort.lat, lon: s.ort.lon, antenne: s.antenne, grund: s.ort.hoehe }, a => { anteil = a; }, ab.signal).then(n => { r = n; if (ab.signal.aborted) n.ende(); else rechnung = n; }, (e: Error) => { if (!ab.signal.aborted) rechenfehler = e.message; }), 250);
    return () => { clearTimeout(warten); ab.abort(); r?.ende(); };
  });
  const bild = $derived.by<Bildquelle>(() => {
    const d = dateien!, a = aktiv, s = aus ? sender : null, g = s ? gegenGeraet : geraet, r = rechnung, b = eigenBand, fein = raster;
    if (!s) return async (z, x, y) => { const k = await fuersBild(d.abdeckung, z, x, y, g); return k && male(k, n => a.has(n), g, FARBTABELLE); };
    if (!r) return async () => null;
    return async (z, x, y, abbruch) => { offeneKacheln++; try { return faerbe(await r.kachel(z, x, y, NUTZER_M[g], MHZ[b], fein, abbruch), g, FARBTABELLE, STATIONEN[s.station].abzug); } finally { offeneKacheln--; } };
  });
  // erst grob, und wenn das steht, fein
  $effect(() => { void rechnung; void eigenBand; void gegenGeraet; raster = 4; });
  $effect(() => { if (!rechnung || raster === 1 || offeneKacheln) return; const t = setTimeout(() => { raster = 1; }, 400); return () => clearTimeout(t); });
  $effect(() => {
    const z = gegen, e = einzeln, r = rechnung, d = dateien; gegenDb = undefined; if (!z || !d) return; let gilt = true;
    const frage = e ? anPunkt(d.abdeckung, z, geraet, z.hoehe !== undefined).then(m => { const w = gewaehlt.filter(q => q.ort === e.ort).flatMap(q => m?.get(q.nr) ?? []); return w.length ? Math.min(...w) : null; })
      : r && r.punkt(z, z.antenne ?? NUTZER_M[gegenGeraet], MHZ[eigenBand]);
    frage?.then(db => { if (gilt) gegenDb = db; }, () => {}); return () => { gilt = false; };
  });
  const gleich = (a: Ziel, b: Ziel) => Math.abs(a.lat - b.lat) < 1e-4 && Math.abs(a.lon - b.lon) < 1e-4;
  function waehle(ort: Ziel | null) { if (!punkt) offen = true; punkt = ort; gemessen = null; ausserhalb = false; sender = null; gegen = null; einzeln = null; reiter = 'relais'; merkt = false; ansicht = 'karte'; hinweis = ''; }
  function zeigeRelais(r: Relais | null) { const vorher = stelleVorher; stelleVorher = r && !einzeln ? feld.scrollTop : r ? vorher : 0; if (!r) listenstelle = vorher; einzeln = r; gegen = null; merkt = false; ansicht = 'karte'; }
  let stelleVorher = 0;
  /** geprüften Punkt zum gewählten Ort machen, der Reiter bleibt */
  function wechsle() { const p = gegen!, weiter = aus; waehle({ ...p, antenne: undefined }); if (weiter) zeigeAusbreitung(); }
  function zeigeAusbreitung() {
    if (!punkt) return; if (!drin(punkt)) { hinweis = ENDE; offen = true; return; } zeigeRelais(null); reiter = 'ausbreitung'; if (sender) return;
    const o = gemerktHier, st: Station = o?.station ?? (geraet !== 'hand' ? geraet : station === 'hand' ? 'hand' : 'portabel');
    sender = { ort: punkt, station: st, antenne: o?.antenne ?? STATIONEN[st].antenne }; station = st; karte?.zu(punkt, { bis: 8.3 });
  }
  /** Station oder Antenne ändern; gemerkte Orte merken sich das mit */
  function stelle(st: Station, antenne: number) {
    if (!sender) return; sender = { ...sender, station: st, antenne }; station = st; geraet = st === 'portabel' ? 'hand' : st; const hier = sender;
    orte = orte.map(o => gleich(o.ort, hier.ort) ? { ...o, station: st, antenne } : o);
  }
  function merke() {
    if (!punkt || !name.trim()) return; const st: Station = sender?.station ?? gemerktHier?.station ?? geraet, p = punkt;
    orte = [...orte.filter(q => !gleich(q.ort, p)), { ort: { ...p, name: name.trim() }, station: st, antenne: sender?.antenne ?? gemerktHier?.antenne ?? STATIONEN[st].antenne }]; merkt = false;
  }
  function oeffneOrt(o: Eigen) { waehle(o.ort); station = o.station; geraet = o.station === 'portabel' ? 'hand' : o.station; karte?.zu(o.ort, { von: 9 }); }
  const zeige = (a: typeof ansicht) => { ansicht = ansicht === a ? 'karte' : a; };

  // jede neue Ansicht beginnt oben, die Relaisliste merkt sich ihre Stelle
  let feld: HTMLElement, listenstelle = 0;
  $effect(() => { void ansicht; void reiter; void punkt; const inListe = !einzeln; untrack(() => { feld.scrollTop = inListe ? listenstelle : 0; listenstelle = 0; }); });

  // Zurück-Taste des Handys: schließt die oberste Ebene statt der App
  const tief = $derived(ansicht !== 'karte' || merkt || einzeln !== null || aus);
  $effect(() => { if (tief && !history.state?.tief) history.pushState({ tief: true }, ''); else if (!tief && history.state?.tief) history.back(); });
  async function zurueck() {
    if (history.state?.tief || !tief) return;
    if (ansicht !== 'karte') ansicht = 'karte'; else if (merkt) merkt = false; else if (gegen) gegen = null; else if (einzeln) zeigeRelais(null); else reiter = 'relais';
    await tick(); if (tief) history.pushState({ tief: true }, '');
  }

  // Blatt am Handy mit dem Finger auf und zu ziehen
  let hoch = $state(false), zug = $state<number | null>(null), gezogen = false;
  function ziehe(e: PointerEvent) {
    if (innerWidth >= 800) return;
    const el = e.currentTarget as HTMLElement, y0 = e.clientY, h0 = blatt, war = offen || ansicht !== 'karte', ab = new AbortController(); let y = y0, t = e.timeStamp, tempo = 0;
    el.addEventListener('pointermove', m => {
      if (!gezogen) { if (Math.abs(m.clientY - y0) < 8) return; gezogen = true; el.setPointerCapture(m.pointerId); }
      tempo = (y - m.clientY) / Math.max(1, m.timeStamp - t); y = m.clientY; t = m.timeStamp; zug = Math.min(innerHeight * .92, Math.max(el.offsetHeight, h0 + y0 - y));
    }, { signal: ab.signal });
    const los = (u: PointerEvent) => {
      ab.abort(); if (!gezogen) return; setTimeout(() => { gezogen = false; }, 50);
      const weg = y0 - y + (u.timeStamp - t < 60 ? tempo * 150 : 0), ende = h0 + weg; zug = null; // Schwung zählt mit
      if (war ? weg < -40 && ende < innerHeight * .3 : weg < 40) { offen = false; hoch = false; ansicht = 'karte'; } else { offen = true; hoch = ende > innerHeight * .68; }
    };
    el.addEventListener('pointerup', los, { signal: ab.signal }); el.addEventListener('pointercancel', los, { signal: ab.signal });
  }

  async function start() {
    fetch('./daten/sota.json').then(r => r.ok ? r.json() : null).then(s => { sota = s; }, () => {});
    const [r, d, h, s] = await Promise.all([fetch('./daten/relais.json').then(x => { if (!x.ok) throw Error('relais.json ' + x.status); return x.json(); }), oeffne(), geraetestand(), serverstand()]);
    relais = r; dateien = d; hier = h; server = s;
  }
  start().catch(e => { fehler = `Die Karte konnte nicht geladen werden (${e.message}).`; });

  const ENDE = 'Hier wird nicht mehr gerechnet. Die Karte reicht bis 50 km hinter die österreichische Grenze.';
  function tippen(p: Ziel, r: Relais | null) {
    const war = quelle !== null; ansicht = 'karte'; merkt = false; hinweis = ''; hoch = false;
    if (!drin(p)) { hinweis = ENDE; offen = true; return; }
    if (r && !aus) { if (einzeln?.ort !== r.ort) zeigeRelais(r); }
    else if (war) gegen = r ? { ...p, name: r.ort, hoehe: r.hoehe ?? undefined, antenne: r.antenne ?? 10 } : p;
    else waehle(p);
  }
  function orten() {
    sucht = true; hinweis = '';
    navigator.geolocation.getCurrentPosition(p => { const weiter = aus; sucht = false; waehle({ lat: p.coords.latitude, lon: p.coords.longitude }); if (weiter) zeigeAusbreitung(); else karte?.zu(punkt!, { von: 11 }); },
      e => { sucht = false; offen = true; hinweis = !isSecureContext ? 'Den Standort gibt der Browser nur über eine sichere Adresse (https) frei. Tippe stattdessen auf die Karte.' : e.code === 1 ? 'Der Standort ist für diese Seite gesperrt. Du kannst stattdessen auf die Karte tippen.' : 'Kein Standort gefunden. Du kannst stattdessen auf die Karte tippen.'; }, { enableHighAccuracy: true, timeout: 20000, maximumAge: 30000 });
  }
  async function offline() {
    if (!server) return; abbruch = new AbortController(); laden = { da: 0, alle: 1 }; hinweis = '';
    try { await ladeAlles(server, (da, alle) => { laden = { da, alle }; }, abbruch.signal); hier = await geraetestand(); dateien = await oeffne(); }
    catch (e) { hinweis = abbruch.signal.aborted ? 'Abgebrochen.' : `Laden fehlgeschlagen: ${(e as Error).message}`; hier = null; } finally { laden = null; }
  }
  async function weg() { await loesche(); hier = null; dateien = await oeffne(); }
</script>

<svelte:window onpopstate={zurueck} />

{#snippet stern(voll: boolean)}<svg viewBox="0 0 24 24" width="24" height="24" aria-hidden="true"><path d="m12 3 2.8 5.8 6.2.9-4.5 4.4 1.1 6.3L12 17.4l-5.6 3 1.1-6.3L3 9.7l6.2-.9z" fill={voll ? 'currentColor' : 'none'} stroke="currentColor" stroke-width="2" stroke-linejoin="round" /></svg>{/snippet}
{#snippet kreuz()}<svg viewBox="0 0 24 24" width="22" height="22" aria-hidden="true"><path d="m6 6 12 12M18 6 6 18" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" /></svg>{/snippet}
{#snippet pille(s: Zeile['s'], w: { db: number; g: Geraet } | null)}{#if s && w}<span class={['stufe', { hell: s === 1 }]} style:background={farbe(s)}>{STUFEN[s]} · {sWert(w.db, w.g)}</span>{/if}{/snippet}

{#if fehler}<p class="fehler" role="alert">{fehler}</p>{/if}
{#if dateien && relais.length}
  {#key dateien}<Karte bind:this={karte} {dateien} {relais} aktiv={aus ? new Set() : aktiv} {bild} sota={zeigeSota ? sota?.gipfel ?? [] : []} {punkt} {gegen} {zeiger} {linien} {tippen} unten={blatt} />{/key}
{:else if !fehler}<p class="fehler">Karte wird geladen …</p>{/if}

<div class="knoepfe">
  <button onclick={orten} aria-label="Meinen Standort zeigen" title="Mein Standort">{#if sucht}…{:else}<svg viewBox="0 0 24 24" width="24" height="24" aria-hidden="true"><circle cx="12" cy="12" r="6" fill="none" stroke="currentColor" stroke-width="2" /><circle cx="12" cy="12" r="2" fill="currentColor" /><path d="M12 1v4M12 19v4M1 12h4M19 12h4" stroke="currentColor" stroke-width="2" /></svg>{/if}</button>
  <button onclick={() => zeige('orte')} aria-pressed={ansicht === 'orte'} aria-label="Meine Orte" title="Meine Orte">{@render stern(false)}</button>
  <button onclick={() => zeige('wahl')} aria-pressed={ansicht === 'wahl'} aria-label="Auswahl: Gerät, Band, Betriebsart" title="Auswahl"><svg viewBox="0 0 24 24" width="24" height="24" aria-hidden="true"><path d="M3 6h18M6 12h12M10 18h4" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" /></svg></button>
  <button onclick={() => zeige('info')} aria-pressed={ansicht === 'info'} aria-label="Offline-Karten und Hinweise" title="Offline und Info"><svg viewBox="0 0 24 24" width="24" height="24" aria-hidden="true"><path d="M12 3v11m0 0 4-4m-4 4-4-4M4 17v3h16v-3" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" /></svg></button>
</div>

<main bind:this={feld} bind:clientHeight={blatt} class={{ zu: !offen && zug === null && ansicht === 'karte', hoch, zieht: zug !== null }} style:max-height={zug === null ? null : `${zug}px`}>
  {#if ansicht === 'orte'}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <header onpointerdown={ziehe}><h1>Meine Orte</h1><button onclick={() => (ansicht = 'karte')}>Fertig</button></header>
    {#if orte.length}<ul>{#each orte as o (o.ort.lat + '/' + o.ort.lon)}<li><button class="zeile" onclick={() => oeffneOrt(o)}><h3>{o.ort.name}</h3><span class="klein">{[STATIONEN[o.station].name, `Antenne ${o.antenne.toLocaleString('de-AT')} m`, locator(o.ort)].join(' · ')}</span></button></li>{/each}</ul>
    {:else}<p>Hier sammelst du Orte wie dein QTH oder deine Lieblingsgipfel. Tippe auf die Karte und dann auf den Stern neben dem Ort.</p>{/if}
    <p class="klein">Deine Orte bleiben auf diesem Gerät.</p>
  {:else if ansicht === 'wahl'}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <header onpointerdown={ziehe}><h1>Auswahl</h1><button onclick={() => (ansicht = 'karte')}>Fertig</button></header>
    <h2>Du bist</h2>
    <div class="reihe">{#each Object.entries(GERAETE) as [k, t] (k)}<button aria-pressed={geraet === k} onclick={() => (geraet = k as Geraet)}>{t}</button>{/each}</div>
    <h2>Band</h2>
    <div class="reihe">{#each [['alle', 'beide'], ['2m', '2 m'], ['70cm', '70 cm']] as [k, t] (k)}<button aria-pressed={band === k} onclick={() => (band = k as Filter)}>{t}</button>{/each}</div>
    <h2>Betriebsart</h2>
    <div class="reihe"><button aria-pressed={art === 'alle'} onclick={() => (art = 'alle')}>alle</button>{#each Object.entries(ARTEN) as [k, t] (k)}<button aria-pressed={art === k} onclick={() => (art = k as Art)}>{t}</button>{/each}</div>
    <p class="klein">{anzahl(new Set(gewaehlt.map(r => r.ort)).size)} von {new Set(relais.map(r => r.ort)).size} {new Set(gewaehlt.map(r => r.ort)).size === 1 ? 'passt' : 'passen'} dazu.</p>
    <h2>Gipfel</h2>
    <label class="schalter"><input type="checkbox" bind:checked={zeigeSota} /> SOTA-Gipfel hervorheben</label>
    {#if sota}<p class="klein">{sota.gipfel.length.toLocaleString('de-AT')} Gipfel in Österreich und bis 50 km dahinter, Stand {sota.stand}.</p>{/if}
  {:else if ansicht === 'info'}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <header onpointerdown={ziehe}><h1>Offline und Info</h1><button onclick={() => (ansicht = 'karte')}>Fertig</button></header>
    {#if laden}
      <p>Karten werden geladen: {mb(laden.da)} von {mb(laden.alle)}</p><progress max={laden.alle} value={laden.da}></progress><button onclick={() => abbruch?.abort()}>Abbrechen</button>
    {:else if hier}
      <p>Ganz Österreich liegt auf diesem Gerät (Stand {hier.stand}). Die Karte funktioniert ohne Netz.</p>
      <div class="reihe">{#if server && server.stand !== hier.stand}<button onclick={offline}>Auf {server.stand} aktualisieren</button>{/if}<button onclick={weg}>Vom Gerät löschen</button></div>
    {:else if !isSecureContext}
      <p>Offline-Karten, Standort und Installation gehen nur über eine sichere Adresse (https). Diese Testadresse ist keine.</p>
    {:else if server}
      <p>Lade ganz Österreich aufs Gerät, am besten im WLAN. Danach brauchst du kein Netz mehr.</p><button class="haupt" onclick={offline}>Karten laden ({mb(Object.values(server.dateien).reduce((a, b) => a + b, 0))})</button>
    {:else}<p>Zum Laden der Offline-Karten brauchst du einmal Netz.</p>{/if}
    {#if hinweis}<p role="status">{hinweis}</p>{/if}
    <h2>Was die Stationen bedeuten</h2>
    <dl><dt>Portabel</dt><dd>Handfunkgerät mit Aufsteckantenne, etwa 5 W, 1,5 m über Grund</dd><dt>Portabel+</dt><dd>Handfunkgerät mit besserer Antenne, zum Beispiel einem Draht am Mast, 3 m über Grund</dd><dt>Mobil</dt><dd>Funkgerät und Antenne am Auto, 1,5 m über Grund</dd><dt>Station</dt><dd>Feste Antenne auf dem Dach, 10 m über Grund</dd></dl>
    <h2>Stark, mittel, schwach</h2>
    <dl>{#each [[3, 'etwa ab S9+10'], [2, 'etwa S8 bis S9'], [1, 'etwa S5 bis S7, oft nur an der richtigen Stelle']] as const as [s, t] (s)}<dt class="legende"><span><i style:background={farbe(s)}></i>{STUFEN[s]}</span></dt><dd>{t}</dd>{/each}</dl>
    <p>Der S-Wert ist aus der Streckendämpfung geschätzt, nicht gemessen. Bei allen Relais ist dieselbe Leistung angenommen. S9 entspricht −93 dBm, eine S-Stufe 6 dB. Dein Funkgerät kann anders anzeigen, gerade Handfunkgeräte weichen oft stark ab. In einer Messung mit APRS-Paketen an einer Station kamen bei starkem Signal die meisten an, bei mittlerem rund zwei Drittel, bei schwachem höchstens ein Drittel.</p>
    <h2>So verlässlich ist die Karte</h2>
    <p>Gerechnet mit dem Ausbreitungsmodell ITM auf Laserscan-Gelände, im Freien, mit einem Punkt alle 50 Meter. Die Stufen beruhen auf Messungen mit APRS auf 2 m. 70 cm ist nur gerechnet, der Abzug für „Portabel“ geschätzt.</p>
    <p>Bei eigenen Standorten rechnet dein Gerät selbst, bis {RADIUS_KM} km weit. Alle Rechnungen enden 50 km hinter der österreichischen Grenze. Direktverbindungen sind noch an keiner Messung geprüft.</p>
    <p>Wald und Häuser stecken nicht in der Rechnung: Bei Funkstationen unterwegs war im Winter kein Unterschied messbar. Mitten im Wald, in Gebäuden und im Sommer kann es deutlich schlechter gehen. Auch Reflexionen und Störungen fehlen. Verlass dich im Notfall nicht darauf, dass ein Relais erreichbar ist.</p>
    <h2>Link-Profil</h2>
    <p>Das Profil zeigt das Gelände zwischen dir und der Gegenstelle. Fahr mit dem Finger darüber, dann siehst du die Stelle auf der Karte. Die Sichtlinie hängt durch, weil die Erde gekrümmt ist. Die helle Fläche um sie herum ist die erste Fresnelzone: Ragt Gelände hinein, wird das Signal schwächer. Auch ohne Sicht geht oft etwas, weil sich Funkwellen über Kanten beugen. Das ist in der Stufe schon eingerechnet.</p>
    <h2>Über den UKW Atlas OE</h2>
    <p>Ein Projekt von Peter Berger, OE2PDR: kostenlos, ohne Werbung, ohne Anmeldung. Fehler gefunden oder ein Relais fehlt? Schreib an <a href="mailto:peter@oe2pdr.org">peter@oe2pdr.org</a>.</p>
    <p>Dein Standort, deine Orte und deine Auswahl bleiben auf diesem Gerät. Beim Laden der Seite und der Karten sieht der Anbieter GitHub Pages wie bei jeder Website deine Verbindungsdaten, also auch die IP-Adresse, und welche Kartenteile du abrufst. Mit den Offline-Karten fallen die Kartenabrufe weg.</p>
    <p><a href="https://www.oe2pdr.org/impressum/">Impressum</a> · <a href="https://www.oe2pdr.org/datenschutz/">Datenschutz</a> · <a href="https://github.com/bergerpe/ukw-atlas">Quellcode und Lizenz</a></p>
    <h2>Quellen</h2>
    <p class="klein">Relais: ÖVSV, <a href="https://repeater.oevsv.at">repeater.oevsv.at</a>, CC BY 4.0, einzelne Standorte korrigiert. Gelände: BEV, Airborne Laserscanning, CC BY 4.0. Straßen, Orte, Gipfel: © OpenStreetMap-Mitwirkende, ODbL, aufbereitet von Protomaps. SOTA-Gipfel: Summit database © Summits on the Air, <a href="https://www.sota.org.uk">sota.org.uk</a>{sota ? `, Stand ${sota.stand}` : ''}. Summits on the Air und SOTA sind Marken des SOTA-Programms, diese App ist kein Angebot davon. Bodenbedeckung: © ESA WorldCover 2021, enthält veränderte Copernicus-Sentinel-Daten, CC BY 4.0. Außerhalb Österreichs: Copernicus DEM GLO-30, © DLR e.V. 2010–2014 und © Airbus Defence and Space GmbH 2014–2018, bereitgestellt durch COPERNICUS, EU und ESA. Ausbreitungsmodell: NTIA/ITS. Schrift: Noto Sans, OFL.</p>
  {:else}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <header class="ort" onpointerdown={ziehe}>
      <div class="titel">
        {#if einzeln}<button class="rund" onclick={() => zeigeRelais(null)} aria-label="Zurück zu allen Relais"><svg viewBox="0 0 24 24" width="24" height="24" aria-hidden="true"><path d="m15 5-7 7 7 7" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" /></svg></button>{/if}
        <button class="griff" onclick={() => { if (!gezogen) { offen = !offen; hoch = false; } }} aria-expanded={offen}>
          {#if einzeln}<strong>{einzeln.ort}</strong><span class="klein">Abdeckung für {GERAETE[geraet]}</span>
          {:else if punkt}<strong>{gemerktHier?.ort.name ?? titel(punkt)}</strong><span class="klein">{dazu(punkt) || (gemerktHier ? locator(punkt) : 'gewählter Punkt')}</span>
          {:else}<strong>Welche Relais gehen hier?</strong><span class="klein">Tippe auf die Karte oder nutze deinen Standort</span>{/if}
        </button>
        {#if punkt && !einzeln}<button class="rund" onclick={() => { merkt = !merkt; name = gemerktHier?.ort.name ?? punkt?.name ?? ''; offen = true; }} aria-pressed={merkt} aria-label={gemerktHier ? 'Gemerkten Ort bearbeiten' : 'Ort merken'}>{@render stern(!!gemerktHier)}</button><button class="rund" onclick={() => waehle(null)} aria-label="Ort abwählen">{@render kreuz()}</button>{/if}
      </div>
      {#if punkt && !einzeln}<div class="reiter" role="tablist">
        <button role="tab" aria-selected={!aus} onclick={() => { reiter = 'relais'; gegen = null; }}>{ausserhalb || !gemessen ? 'Relais' : anzahl(standorte.length)}</button>
        <button role="tab" aria-selected={aus} onclick={zeigeAusbreitung}>Ausbreitung</button>
      </div>{/if}
      {#if gegen && quelle}<div class="gegen"><span><b>{titel(gegen)}</b><span class="klein">{lage(quelle, gegen)}{#if gegenDb === undefined}, wird gerechnet …{:else if gegenDb === null}, {aus ? `weiter als ${RADIUS_KM} km` : 'kein Empfang'}{:else if !gegenStufe}, kein Empfang{/if}</span></span>{@render pille(gegenStufe, gegenWert)}<button class="rund" onclick={() => (gegen = null)} aria-label="Punkt entfernen">{@render kreuz()}</button></div>{/if}
    </header>
    {#if offen || zug !== null}
      {#if hinweis}<p role="status">{hinweis}</p>{/if}
      {#if merkt && punkt && !einzeln}
        <form class="reihe merken" onsubmit={e => { e.preventDefault(); merke(); }}><input bind:value={name} placeholder="Name, z. B. QTH" aria-label="Name des Ortes" maxlength="40" /><button class="haupt" disabled={!name.trim()}>{gemerktHier ? 'Umbenennen' : 'Merken'}</button>{#if gemerktHier}<button type="button" onclick={() => { const p = punkt!; orte = orte.filter(q => !gleich(q.ort, p)); merkt = false; }}>Entfernen</button>{/if}</form>
      {/if}
      {#if link && dateien}<Profil gelaende={dateien.gelaende} {...link} bind:zeiger />{/if}
      {#if einzeln}
        {#if gegen}<button onclick={wechsle}>Diesen Ort wählen</button>{:else}<p>Tippe auf die Karte, um zu sehen, wie es dort geht.</p>{/if}
        <ul>{#each gewaehlt.filter(r => r.ort === einzeln!.ort) as r (r.nr)}<li><div class="kopf"><h3>{r.call} auf {BAND[r.band]}</h3></div>{#if punkt}<p class="klein">{lage(punkt, r)}, {punkt.name ?? 'dein Ort'}: {STUFEN[gemessen?.has(r.nr) ? stufe(gemessen.get(r.nr)!, geraet) : 0]}</p>{/if}{#each r.kanaele as k, i (i)}<p class="klein">{kanaltext(k)}</p>{/each}</li>{/each}</ul>
      {:else if aus && sender}
        {#if rechenfehler}<p role="alert">{rechenfehler}</p>
        {:else if !rechnung}<p role="status">Gelände im Umkreis von {RADIUS_KM} km wird vorbereitet …</p><progress max="1" value={anteil}></progress>
        {:else if gegen}<button onclick={wechsle}>Diesen Ort wählen</button>
        {:else}<p>Tippe auf die Karte, um zu sehen, wie es dort geht.{#if offeneKacheln}&nbsp;Es wird gerechnet …{:else if raster > 1}&nbsp;Wird verfeinert …{/if}</p>{/if}
        <h2>Du bist</h2>
        <div class="reihe">{#each Object.entries(STATIONEN) as [k, s] (k)}<button aria-pressed={sender.station === k} onclick={() => stelle(k as Station, s.antenne)}>{s.name}</button>{/each}</div>
        <label class="schalter">Antenne über Grund <input type="number" min="1" max="100" step="0.5" inputmode="decimal" value={sender.antenne} onchange={e => { const m = Math.min(100, Math.max(1, +e.currentTarget.value || 1)); e.currentTarget.value = String(m); if (sender) stelle(sender.station, m); }} /> m</label>
        <h2>Gegenstation</h2>
        <div class="reihe">{#each Object.entries(GERAETE) as [k, t] (k)}<button aria-pressed={gegenGeraet === k} onclick={() => (gegenGeraet = k as Geraet)}>{t}</button>{/each}</div>
        <h2>Band (FM direkt)</h2>
        <div class="reihe">{#each Object.entries(BAND) as [k, t] (k)}<button aria-pressed={eigenBand === k} onclick={() => (eigenBand = k as Relais['band'])}>{t}</button>{/each}</div>
      {:else if punkt}
        <div class="reihe" role="group" aria-label="Du bist">{#each Object.entries(GERAETE) as [k, t] (k)}<button aria-pressed={geraet === k} onclick={() => (geraet = k as Geraet)}>{t}</button>{/each}</div>
        {#if punkt.hoehe !== undefined}<p class="klein">Es zählt der beste Platz bis etwa 100 m um den Gipfel.</p>{/if}
        <ul>{#each standorte as g (g[0].r.ort)}<li><button class="zeile" onclick={() => zeigeRelais(g[0].r)}><h3>{g[0].r.ort}</h3><span class="klein">{lage(punkt, g[0].r)}</span>{#each g as { r, s, db } (r.nr)}<span class="kopf band"><span><b>{BAND[r.band]}</b> {r.call}</span>{@render pille(s, { db, g: geraet })}</span>{#each r.kanaele as k, i (i)}<span class="klein">{kanaltext(k)}</span>{/each}{/each}</button></li>{/each}</ul>
        {#if !zeilen.length && gemessen}<p>Für „{GERAETE[geraet]}“ ist hier laut Modell kein passendes Relais erreichbar. Oft hilft ein Punkt weiter oben am Hang.</p>{/if}
        {#if ausserhalb}<p>{ENDE}</p>{/if}
      {/if}
    {/if}
  {/if}
</main>

<style>
  .fehler { position: absolute; inset: 40% 24px auto; text-align: center; }
  .knoepfe { position: absolute; z-index: 2; right: calc(12px + env(safe-area-inset-right)); top: calc(12px + env(safe-area-inset-top)); display: grid; gap: 8px; }
  .knoepfe button { width: 48px; height: 48px; padding: 0; display: grid; place-items: center; box-shadow: 0 2px 8px rgb(0 0 0 / .25); }
  /* opacity: Ohne sie hält Chromium den abgeschnittenen Inhalt für deckend und lässt die Karte dahinter weg. */
  main { opacity: .999; position: absolute; z-index: 2; inset: auto 0 0; max-height: 52%; overflow-y: auto; padding: 0 16px calc(16px + env(safe-area-inset-bottom)); background: var(--bg); border-radius: 18px 18px 0 0; box-shadow: 0 -3px 16px rgb(0 0 0 / .25); }
  main.zu { overflow: hidden; padding-bottom: env(safe-area-inset-bottom); }
  main.hoch { max-height: 92%; } main:not(.zieht) { transition: max-height .2s; }
  dl { margin: 0; } dt { font-weight: 600; } dd { margin: 0 0 8px; color: var(--weich); }
  header { position: sticky; top: 0; z-index: 1; display: flex; justify-content: space-between; align-items: center; padding: 18px 0 12px; background: var(--bg); }
  h1 { font-size: 22px; } h2 { font-size: 16px; margin: 18px 0 8px; } h3 { font-size: 17px; }
  p + p, .reihe + p { margin-top: 10px; } ul + p, button + ul, p + ul { margin-top: 10px; }
  header.ort { display: block; padding: 14px 0 10px; } .titel { display: flex; align-items: center; gap: 6px; }
  .griff { flex: 1; display: grid; justify-items: start; text-align: left; border: 0; border-radius: 0; padding: 4px 0; background: none; } .griff strong { max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .rund { flex: none; width: 44px; height: 44px; padding: 0; display: grid; place-items: center; border-radius: 50%; } .rund:first-child { margin-right: 4px; }
  .reiter { display: grid; grid-template-columns: 1fr 1fr; gap: 4px; margin-top: 8px; padding: 4px; border-radius: 14px; background: var(--linie); }
  .reiter button { border: 0; background: none; padding: 8px 6px; } .reiter button[aria-selected='true'] { background: var(--akzent); color: var(--bg); }
  .merken { margin-bottom: 12px; } .merken .haupt { margin: 0; } .merken input { flex: 1 1 150px; }
  .gegen { display: flex; align-items: center; gap: 8px; margin-top: 8px; padding: 6px 0 0 4px; } .gegen > span:first-child { flex: 1; display: grid; }
  .legende { display: flex; flex-wrap: wrap; gap: 4px 16px; margin: 10px 0; } .legende span { display: inline-flex; align-items: center; gap: 6px; } .legende i { width: 14px; height: 14px; border-radius: 4px; } dt.legende { margin: 0; }
  header { touch-action: none; user-select: none; }
  header::before { content: ''; position: absolute; top: 8px; left: calc(50% - 20px); width: 40px; height: 4px; border-radius: 2px; background: var(--linie); }
  .griff strong { font-size: 20px; } .griff .klein { font-weight: 400; }
  ul { list-style: none; margin: 0; padding: 0; } li { border-top: 1px solid var(--linie); padding: 10px 0; }
  .zeile { width: 100%; display: grid; gap: 1px; padding: 0; border: 0; background: none; text-align: left; } .zeile .klein, .band { font-weight: 400; } .band { margin-top: 6px; }
  .kopf { display: flex; justify-content: space-between; align-items: center; gap: 10px; }
  .stufe { flex: none; padding: 2px 10px; border-radius: 99px; color: #fff; font-size: 14px; } .stufe.hell { color: #3a0a26; }
  .haupt { background: var(--akzent); color: var(--bg); border-color: var(--akzent); margin-top: 10px; }
  .schalter { display: flex; align-items: center; gap: 8px; min-height: 44px; margin-top: 6px; } .schalter input[type='checkbox'] { width: 22px; height: 22px; accent-color: var(--akzent); }
  input:not([type='checkbox']) { min-height: 44px; padding: 8px 10px; border: 1px solid var(--linie); border-radius: 10px; background: var(--feld); } input[type='number'] { width: 84px; }
  progress { width: 100%; height: 12px; margin: 10px 0; accent-color: var(--akzent); }
  @media (min-width: 800px) { header::before { display: none; } main { inset: 16px auto auto 16px; width: 380px; max-height: calc(100% - 32px) !important; border-radius: 16px; } }
</style>
