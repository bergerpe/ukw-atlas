// Relaisdaten und Einstufung
import { himmel, km, richtung, type Punkt } from './orte';

export interface Kanal { frequency_tx: number; frequency_rx?: number; ctcss_rx?: number; ctcss_tx?: number; fm?: boolean; dmr?: boolean; c4fm?: boolean; dstar?: boolean; tetra?: boolean; echolink?: boolean; cc?: number }
export interface Relais extends Punkt { nr: number; call: string; ort: string; band: '2m' | '70cm'; hoehe: number | null; antenne: number | null; kanaele: Kanal[] }
export type Geraet = 'hand' | 'auto' | 'dach';
export type Art = 'fm' | 'dmr' | 'c4fm' | 'dstar';
export const ARTEN: Record<Art, string> = { fm: 'FM', dmr: 'DMR', c4fm: 'C4FM', dstar: 'D-STAR' };
export const GERAETE: Record<Geraet, string> = { hand: 'Portabel', auto: 'Mobil', dach: 'Station' };
export const BAND: Record<Relais['band'], string> = { '2m': '2 m', '70cm': '70 cm' };

/** 0 kein Empfang, 1 schwach, 2 mittel, 3 stark */
export type Stufe = 0 | 1 | 2 | 3;
export const STUFEN = ['kein Empfang', 'schwach', 'mittel', 'stark'] as const;
/** Höchste Dämpfung in dB für stark, mittel, schwach. Herkunft: docs/technik.md */
const GRENZEN: Record<Geraet, [number, number, number]> = { hand: [105, 120, 135], auto: [115, 130, 145], dach: [115, 130, 145] };
export function stufe(db: number, g: Geraet): Stufe { const [a, b, c] = GRENZEN[g]; return db <= a ? 3 : db <= b ? 2 : db <= c ? 1 : 0; }

/** Eigene Station am gerechneten Standort. `abzug` in dB gegenüber einer Relaisantenne, geschätzt. */
export const STATIONEN = {
  hand: { name: 'Portabel', abzug: 10, antenne: 1.5 },
  portabel: { name: 'Portabel+', abzug: 5, antenne: 3 },
  auto: { name: 'Mobil', abzug: 0, antenne: 1.5 },
  dach: { name: 'Station', abzug: 0, antenne: 10 },
} as const;
export type Station = keyof typeof STATIONEN;
export const NUTZER_M: Record<Geraet, number> = { hand: 1.5, auto: 1.5, dach: 10 };
export const MHZ: Record<Relais['band'], number> = { '2m': 145.5, '70cm': 433.5 };
/** Ungefährer S-Wert (IARU über 30 MHz: S9 = -93 dBm, 6 dB je Stufe). Angenommen ist, dass die Grenze des Empfangs
 *  bei -117 dBm (S5) liegt. Damit ist schwach S5 bis S7, mittel S8 bis S9 und stark ab S9+10. */
export function sWert(db: number, g: Geraet) {
  const dbm = -117 + GRENZEN[g][2] - db;
  return dbm >= -87 ? `S9+${Math.min(6, Math.round((dbm + 93) / 10)) * 10}` : `S${Math.min(9, Math.round(9 + (dbm + 93) / 6))}`;
}

const zahl = (n: number, min = 0) => n.toLocaleString('de-AT', { minimumFractionDigits: min, maximumFractionDigits: 4 });
export const arten = (r: Relais) => (Object.keys(ARTEN) as Art[]).filter(a => r.kanaele.some(k => k[a]));
export function kanaltext(k: Kanal) {
  const t = [`${zahl(k.frequency_tx, 3)} MHz`];
  if (k.frequency_rx) t.push(`Ablage ${(k.frequency_rx - k.frequency_tx).toLocaleString('de-AT', { maximumFractionDigits: 3, signDisplay: 'always' })}`);
  if (k.ctcss_rx) t.push(`Ton ${zahl(k.ctcss_rx, 1)} Hz`);
  if (k.dmr && k.cc) t.push(`CC ${k.cc}`);
  const a = (Object.keys(ARTEN) as Art[]).filter(q => k[q]).map(q => ARTEN[q]); if (k.tetra) a.push('TETRA'); if (k.echolink) a.push('EchoLink');
  if (a.length) t.push(a.join('/'));
  return t.join(' · ');
}
export function lage(von: Punkt, r: Punkt) { const d = km(von, r), g = richtung(von, r); return `${d < 10 ? zahl(+d.toFixed(1)) : Math.round(d)} km, ${himmel(g)} (${Math.round(g)}°)`; }
