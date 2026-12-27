// GitHub nimmt keine Dateien über 100 MB. Größere Kartendateien liegen deshalb in Teilen NAME.1.pmtiles, NAME.2.pmtiles … auf dem Server.
// JavaScript, weil auch werkzeug/stand.mjs diese Datei benutzt.
export const TEIL = 90_000_000;
/** @param {string} name @param {number} groesse @returns {string[]} */
export const teilnamen = (name, groesse) =>
  groesse <= TEIL ? [`${name}.pmtiles`] : Array.from({ length: Math.ceil(groesse / TEIL) }, (_, i) => `${name}.${i + 1}.pmtiles`);
/**
 * Welche Bytes welcher Teile ergeben den Abschnitt [ab, ab + laenge)? Hinter dem Dateiende gibt es nichts.
 * @param {number} ab @param {number} laenge @param {number} groesse @returns {{ teil: number, ab: number, laenge: number }[]}
 */
export function abschnitte(ab, laenge, groesse) {
  const aus = [], ende = Math.min(ab + laenge, groesse);
  for (let i = Math.floor(ab / TEIL); i * TEIL < ende; i++) { const a = Math.max(ab, i * TEIL), e = Math.min(ende, (i + 1) * TEIL); aus.push({ teil: i, ab: a - i * TEIL, laenge: e - a }); }
  return aus;
}
