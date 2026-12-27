import { describe, expect, it } from 'vitest';
import { anPunkt, dbVon, entpacke } from './abdeckung';
import { himmel, kachel, km, locator, richtung } from './orte';
import { profil, strecke, teilung } from './profil';
import { drin, lageKachel, verlauf } from './rand';
import { fenster } from './rechner';
import { stufe, sWert } from './relais';
import { abschnitte, TEIL, teilnamen } from './teile';

const GAISBERG = { lat: 47.804, lon: 13.10983 }, WIEN = { lat: 48.2082, lon: 16.3738 };
describe('Orte', () => {
  it('Kachel wie im Rechenkern', () => { const k = kachel(GAISBERG); expect([k.x, k.y]).toEqual([1098, 713]); });
  it('Locator', () => { expect(locator(GAISBERG)).toBe('JN67nt'); expect(locator(WIEN)).toBe('JN88ee'); });
  it('Entfernung und Richtung', () => { expect(km(GAISBERG, WIEN)).toBeCloseTo(248, -1); expect(himmel(richtung(GAISBERG, WIEN))).toBe('O'); expect(himmel(359)).toBe('N'); });
});
describe('Abdeckung', () => {
  it('Kachel entpacken', () => { const b = new Uint8Array(3 + 65536); b.set([1, 44, 1, 4, 6]); const k = entpacke(b.buffer); expect([...k.nr]).toEqual([300]); expect([...k.ebenen.subarray(0, 3)]).toEqual([4, 6, 0]); expect(() => entpacke(b.slice(0, 100).buffer)).toThrow(); });
  it('am Gipfel zählt der beste Platz daneben, auch über die Kachelgrenze', async () => {
    const roh = (stelle: number, w: number) => { const b = new Uint8Array(3 + 65536); b.set([1, 7, 0]); b[3 + stelle] = w; return b.buffer; };
    // Punkt am linken Rand von Kachel 1098/713; der gute Platz liegt zwei Punkte weiter links in 1097/713
    const lon = (1098 + .5 / 256) / 2048 * 360 - 180, m = kachel({ lat: 47.804, lon }), p = { getZxy: async (_z: number, x: number, y: number) => y !== m.y ? undefined : { data: x === 1098 ? roh(9, 1) : roh(m.py * 256 + 254, 5) } } as never;
    expect([m.x, m.px]).toEqual([1098, 0]);
    expect((await anPunkt(p, { lat: 47.804, lon }, 'hand'))!.size).toBe(0); expect((await anPunkt(p, { lat: 47.804, lon }, 'hand', true))!.get(7)).toBe(105);
  });
  it('Stufen an den Grenzen', () => {
    expect([stufe(115, 'auto'), stufe(116, 'auto'), stufe(130, 'auto'), stufe(145, 'auto'), stufe(146, 'auto')]).toEqual([3, 2, 2, 1, 0]);
    expect(stufe(135, 'hand')).toBe(1); 
    // S-Wert und Stufe passen an den Grenzen zusammen
    expect([145, 131, 130, 116, 115, 85].map(d => sWert(d, 'auto'))).toEqual(['S5', 'S7', 'S8', 'S9', 'S9+10', 'S9+40']); expect(sWert(105, 'hand')).toBe('S9+10'); expect(sWert(115.3, 'auto')).toBe('S9');
    expect(stufe(dbVon(13), 'auto')).toBe(1); expect(stufe(dbVon(0), 'dach')).toBe(0);
  });
});
describe('Eigener Standort', () => {
  it('Geländefenster umschließt den Radius', () => {
    for (const p of [GAISBERG, WIEN]) { const f = fenster(p), m = kachel(p, 10); expect(f.b).toBeLessThanOrEqual(10); expect(f.x).toBeLessThan(m.x); expect(f.y).toBeLessThan(m.y); expect(f.x + f.b).toBeGreaterThan(m.x + 1); expect(f.y + f.b).toBeGreaterThan(m.y + 1);
      const s = kachel({ lat: p.lat - 100 / 111.2, lon: p.lon }, 10); expect(s.y).toBeLessThan(f.y + f.b); }
  });
});
describe('Link-Profil', () => {
  const a = { ...GAISBERG, antenne: 10 }, b = { lat: 47.804, lon: 13.5, antenne: 10 }, punkte = strecke(a, b), n = punkte.length - 1, mitte = Math.round(n / 2), flach = (m: number) => punkte.map(() => m);
  it('Strecke mit gleichen Schritten', () => { expect(punkte[0]).toEqual(GAISBERG); expect(punkte[n].lon).toBe(13.5); expect(km(punkte[0], punkte[1])).toBeCloseTo(km(punkte[mitte], punkte[mitte + 1]), 4); expect(km(a, b) / n).toBeCloseTo(.05, 3); });
  it('Erdkrümmung und Fresnelzone', () => { const p = profil(punkte, flach(0), a, b, 145.5), d = km(a, b); expect(10 - p.linie[mitte]).toBeCloseTo((d / 2) ** 2 / (2 * 4 / 3 * 6.371), 1); expect(p.fresnel[mitte]).toBeCloseTo(Math.sqrt(299.792458 / 145.5 * d * 1000 / 4), 0); });
  it('frei, knapp, verdeckt', () => {
    const h = flach(0); expect(profil(punkte, h, { ...a, hoehe: 1000 }, { ...b, hoehe: 1000 }, 145.5).sicht).toBe('frei');
    h[mitte] = 950; expect(profil(punkte, h, { ...a, hoehe: 1000 }, { ...b, hoehe: 1000 }, 145.5)).toMatchObject({ sicht: 'knapp', engste: mitte });
    h[mitte] = 1200; expect(profil(punkte, h, { ...a, hoehe: 1000 }, { ...b, hoehe: 1000 }, 145.5)).toMatchObject({ sicht: 'verdeckt', engste: mitte });
  });
  it('runde Achse', () => { expect(teilung(420, 1830)).toEqual([500, 1000, 1500]); });
});
describe('Rand', () => {
  it('50 km um Österreich', () => { const p = (lat: number, lon: number) => drin({ lat, lon }); expect([p(47.8, 13.05), p(48.57, 13.43), p(47.38, 10.95), p(48.14, 17.1)]).toEqual([true, true, true, true]); expect([p(48.37, 10.9), p(49.2, 16.6), p(45.44, 12.33), p(50.08, 14.43)]).toEqual([false, true, false, false]); });
  it('Kacheln innen, außen, am Rand', () => { expect(lageKachel(11, 1098, 713)).toBe('innen'); expect(lageKachel(11, 1060, 713)).toBe('aussen'); expect(lageKachel(6, 34, 22)).toBe('rand'); });
  it('Verlauf deckt außen ganz und steigt gleichmäßig', () => { let frei = 1; const f = verlauf().features, stufen = f.map(q => { frei *= 1 - q.properties!.deckung; return 1 - frei; }); expect(stufen.at(-1)).toBe(1); expect(stufen[0]).toBeCloseTo(1 / f.length); expect(stufen[5]).toBeCloseTo(6 / f.length); });
});
describe('Geteilte Kartendateien', () => {
  it('Namen', () => { expect(teilnamen('karte', TEIL)).toEqual(['karte.pmtiles']); expect(teilnamen('abdeckung', TEIL + 1)).toEqual(['abdeckung.1.pmtiles', 'abdeckung.2.pmtiles']); });
  it('Abschnitt über die Teilgrenze und am Dateiende', () => {
    expect(abschnitte(100, 50, 2 * TEIL)).toEqual([{ teil: 0, ab: 100, laenge: 50 }]);
    expect(abschnitte(TEIL - 10, 30, 2 * TEIL)).toEqual([{ teil: 0, ab: TEIL - 10, laenge: 10 }, { teil: 1, ab: 0, laenge: 20 }]);
    expect(abschnitte(TEIL, 5, 2 * TEIL)).toEqual([{ teil: 1, ab: 0, laenge: 5 }]);
    expect(abschnitte(TEIL + 5, 100, TEIL + 20)).toEqual([{ teil: 1, ab: 5, laenge: 15 }]);
  });
});
