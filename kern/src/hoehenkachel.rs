//! Höhenkachel der App: M × M Höhen in ganzen Metern. Gespeichert ist der Unterschied zur Vorhersage aus den
//! Nachbarn (links + oben − links oben), im Zickzack, als Byte; 255 leitet einen vollen Wert (i16) ein.

pub const M: usize = 512;

fn vorhersage(m: &[i16], i: usize) -> i32 {
    let h = |k: usize| i32::from(m[k]);
    match (i % M, i / M) {
        (0, 0) => 0,
        (0, _) => h(i - M),
        (_, 0) => h(i - 1),
        _ => h(i - 1) + h(i - M) - h(i - M - 1),
    }
}

pub fn packe(m: &[i16]) -> Vec<u8> {
    let mut aus = Vec::with_capacity(M * M + 1024);
    for i in 0..M * M {
        let d = i32::from(m[i]) - vorhersage(m, i);
        let z = (d << 1) ^ (d >> 31);
        if z < 255 {
            aus.push(z as u8);
        } else {
            aus.push(255);
            aus.extend(m[i].to_le_bytes());
        }
    }
    aus
}

/// `None`, wenn die Kachel beschädigt ist.
pub fn entpacke(roh: &[u8]) -> Option<Vec<i16>> {
    let (mut m, mut b) = (vec![0i16; M * M], roh.iter().copied());
    for i in 0..M * M {
        let z = i32::from(b.next()?);
        m[i] = if z == 255 {
            i16::from_le_bytes([b.next()?, b.next()?])
        } else {
            i16::try_from(vorhersage(&m, i) + ((z >> 1) ^ -(z & 1))).ok()?
        };
    }
    b.next().is_none().then_some(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hin_und_zurueck() {
        let m: Vec<i16> = (0..M * M).map(|i| ((i % M * 7 + i / M * 3) % 900 + if i % 997 == 0 { 2500 } else { 100 }) as i16).collect();
        let p = packe(&m);
        assert_eq!(entpacke(&p).unwrap(), m);
        assert!(entpacke(&p[..p.len() - 1]).is_none());
    }
}
