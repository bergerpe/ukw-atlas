//! Kachelformat der App: 1 Byte Anzahl n, n × u16 Kennung (Bit 15 = Dachantenne), n Ebenen zu 256 × 256 Byte.
//! Ebenenwert 0 = kein Empfang, sonst Dämpfung höchstens 80 + 5 · Wert dB.
//! Gegenstück in der App: src/lib/abdeckung.ts.

pub const N: usize = 256;
pub const DACH: u16 = 0x8000;
/// Größte Dämpfung, die noch gespeichert wird: Obergrenze von „grenzwertig“ mit Auto und Dachantenne.
pub const GRENZE_DB: u8 = 145;

/// dB nach Ebenenwert, aufgerundet auf 5 dB. Alle Grenzen der Stufen sind Vielfache von 5 und bleiben exakt.
pub fn wert(db: u8) -> u8 {
    if db > GRENZE_DB { 0 } else { db.saturating_sub(80).div_ceil(5).max(1) }
}

/// Vier Kacheln (links oben, rechts oben, links unten, rechts unten) auf eine der nächstgröberen Stufe.
/// Es zählt der zweitbeste von vier Punkten: Einzelne Ausreißer blähen die Übersicht nicht auf.
pub fn groeber(vier: [Option<&[u8]>; 4]) -> Option<Vec<u8>> {
    let mut aus = vec![0u8; N * N];
    for (q, teil) in vier.into_iter().enumerate() {
        let Some(t) = teil else { continue };
        let (ox, oy) = (q % 2 * N / 2, q / 2 * N / 2);
        for y in 0..N / 2 {
            for x in 0..N / 2 {
                let i = 2 * y * N + 2 * x;
                let mut v = [t[i], t[i + 1], t[i + N], t[i + N + 1]].map(|w| if w == 0 { 255 } else { w });
                v.sort_unstable();
                aus[(oy + y) * N + ox + x] = if v[1] == 255 { 0 } else { v[1] };
            }
        }
    }
    aus.iter().any(|w| *w != 0).then_some(aus)
}

pub fn packe(ebenen: &[(u16, &[u8])]) -> Vec<u8> {
    let mut aus = Vec::with_capacity(1 + ebenen.len() * (2 + N * N));
    aus.push(u8::try_from(ebenen.len()).expect("höchstens 255 Ebenen je Kachel"));
    for (nr, _) in ebenen {
        aus.extend(nr.to_le_bytes());
    }
    for (_, e) in ebenen {
        aus.extend_from_slice(e);
    }
    aus
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grenzen_bleiben_exakt() {
        let zurueck = |w: u8| 80 + 5 * u16::from(w);
        for g in [105u8, 115, 120, 130, 135, 145] {
            for db in 60..=160u8 {
                let w = wert(db);
                assert_eq!(w != 0 && zurueck(w) <= u16::from(g), db <= g, "{db} {g}");
            }
        }
    }

    #[test]
    fn uebersicht_nimmt_den_zweitbesten() {
        let mut t = vec![0u8; N * N];
        (t[0], t[1], t[N]) = (5, 9, 7);
        t[2] = 3; // einzelner Punkt fällt weg
        let g = groeber([None, Some(&t), None, None]).unwrap();
        assert_eq!((g[N / 2], g[N / 2 + 1]), (7, 0));
        assert!(groeber([None; 4]).is_none());
    }

    #[test]
    fn packen() {
        let mut e = vec![0u8; N * N];
        (e[0], e[1], e[2]) = (4, 6, 5);
        let p = packe(&[(300, &e)]);
        assert_eq!(&p[..7], &[1, 44, 1, 4, 6, 5, 0]);
        assert_eq!(p.len(), 3 + N * N);
    }
}
