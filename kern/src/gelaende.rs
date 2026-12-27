//! Höhenraster und Gebietsmaske (von gelaende/abdeckung.py als .npy geschrieben) und Dämpfung darauf.

use crate::itm::{Umstaende, verlust};
use std::io::{self, Read};
use std::path::Path;

/// Höhen in 1/8 m in EPSG:3035, Zeile 0 im Norden.
pub struct Gelaende {
    pub west: f64,
    pub nord: f64,
    pub px: f64,
    pub breite: usize,
    pub zeilen: usize,
    pub hoehe: Vec<i16>,
}

impl Gelaende {
    pub fn meter(&self, ost: f64, nord: f64) -> f64 {
        let s = (((ost - self.west) / self.px) as usize).min(self.breite - 1);
        let z = (((self.nord - nord) / self.px) as usize).min(self.zeilen - 1);
        f64::from(self.hoehe[z * self.breite + s]) * 0.125
    }

    /// Dämpfung von `a` nach `b` (Ost, Nord, Antennenhöhe über Grund). `schritt` sollte nicht größer als `px`
    /// sein, sonst fallen schmale Grate durch. `profil` wird wiederverwendet.
    pub fn daempfung(&self, a: [f64; 3], b: [f64; 3], schritt: f64, u: &Umstaende, profil: &mut Vec<f64>) -> Option<f64> {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let d = dx.hypot(dy).max(1.0);
        let k = ((d / schritt) as usize + 1).max(3);
        profil.clear();
        profil.extend((0..k).map(|i| {
            let t = i as f64 / (k - 1) as f64;
            self.meter(a[0] + dx * t, a[1] + dy * t)
        }));
        verlust([a[2], b[2]], d / (k - 1) as f64, profil, u).ok().map(|r| r.0).filter(|v| v.is_finite())
    }
}

/// Höhenprofile von einem Sender in alle Richtungen, einmal gelesen und für alle Ziele verwendet.
/// Der Strahl trifft ein Ziel auf höchstens den halben seitlichen Abstand (`quer`) genau.
pub struct Strahlen {
    sender: [f64; 3],
    schritt: f64,
    laenge: usize,
    anzahl: usize,
    hoehe: Vec<i16>,
}

impl Strahlen {
    pub fn neu(g: &Gelaende, sender: [f64; 3], radius: f64, quer: f64) -> Self {
        let schritt = g.px;
        let laenge = (radius / schritt) as usize + 2;
        let anzahl = (std::f64::consts::TAU * radius / quer).ceil() as usize;
        let mut hoehe = Vec::with_capacity(laenge * anzahl);
        for i in 0..anzahl {
            let (s, c) = (i as f64 / anzahl as f64 * std::f64::consts::TAU).sin_cos();
            for j in 0..laenge {
                let d = j as f64 * schritt;
                let sp = (((sender[0] + s * d - g.west) / g.px) as usize).min(g.breite - 1);
                let ze = (((g.nord - sender[1] - c * d) / g.px) as usize).min(g.zeilen - 1);
                hoehe.push(g.hoehe[ze * g.breite + sp]);
            }
        }
        Self { sender, schritt, laenge, anzahl, hoehe }
    }

    /// Dämpfung zum Ziel (Ost, Nord, Antennenhöhe über Grund). `None` außerhalb des Radius.
    pub fn daempfung(&self, ziel: [f64; 3], u: &Umstaende, profil: &mut Vec<f64>) -> Option<f64> {
        let (dx, dy) = (ziel[0] - self.sender[0], ziel[1] - self.sender[1]);
        let k = ((dx.hypot(dy) / self.schritt).round() as usize + 1).max(3);
        if k > self.laenge {
            return None;
        }
        let winkel = dx.atan2(dy).rem_euclid(std::f64::consts::TAU) / std::f64::consts::TAU;
        let i = (winkel * self.anzahl as f64).round() as usize % self.anzahl;
        profil.clear();
        profil.extend(self.hoehe[i * self.laenge..][..k].iter().map(|h| f64::from(*h) * 0.125));
        verlust([self.sender[2], ziel[2]], self.schritt, profil, u).ok().map(|r| r.0).filter(|v| v.is_finite())
    }
}

/// Zweidimensionales .npy mit Elementen fester Größe lesen: (Zeilen, Spalten, Rohdaten).
pub fn npy(datei: &Path, typ: &str) -> io::Result<(usize, usize, Vec<u8>)> {
    let fehler = |t: &str| io::Error::new(io::ErrorKind::InvalidData, format!("{}: {t}", datei.display()));
    let mut f = std::fs::File::open(datei)?;
    let mut kopf = [0u8; 10];
    f.read_exact(&mut kopf)?;
    if &kopf[..7] != b"\x93NUMPY\x01" {
        return Err(fehler("kein .npy der Version 1"));
    }
    let mut text = vec![0; u16::from_le_bytes([kopf[8], kopf[9]]) as usize];
    f.read_exact(&mut text)?;
    let text = String::from_utf8_lossy(&text);
    if !text.contains(&format!("'descr': '{typ}'")) || !text.contains("'fortran_order': False") {
        return Err(fehler(&format!("erwartet {typ}, zeilenweise")));
    }
    let form = text.split("'shape': (").nth(1).and_then(|t| t.split(')').next()).ok_or_else(|| fehler("ohne Form"))?;
    let form: Vec<usize> = form.split(',').filter_map(|t| t.trim().parse().ok()).collect();
    let mut daten = Vec::new();
    f.read_to_end(&mut daten)?;
    match form[..] {
        [z, s] if z * s > 0 && daten.len() % (z * s) == 0 => Ok((z, s, daten)),
        _ => Err(fehler("Form passt nicht zu den Daten")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn berg_daempft_in_beide_richtungen_gleich() {
        let mut g = Gelaende { west: 0.0, nord: 10000.0, px: 25.0, breite: 800, zeilen: 400, hoehe: vec![4000; 320_000] };
        let (u, mut p) = (Umstaende::neu(145.0), vec![]);
        let (a, b) = ([1012.5, 5012.5, 10.0], [18987.5, 5012.5, 10.0]);
        let frei = g.daempfung(a, b, 24.0, &u, &mut p).unwrap();
        for z in 0..400 {
            g.hoehe[z * 800 + 400] = 4000 + 800 * 8;
        }
        let berg = g.daempfung(a, b, 24.0, &u, &mut p).unwrap();
        let zurueck = g.daempfung(b, a, 24.0, &u, &mut p).unwrap();
        assert!(berg > frei + 15.0, "{frei} {berg}");
        assert!((berg - zurueck).abs() < 1.5, "{berg} {zurueck}");
        let strahlen = Strahlen::neu(&g, a, 19000.0, 50.0);
        let s = strahlen.daempfung(b, &u, &mut p).unwrap();
        assert!((berg - s).abs() < 0.5, "{berg} {s}");
        assert!(strahlen.daempfung([22000.0, 5012.5, 10.0], &u, &mut p).is_none());
    }
}
