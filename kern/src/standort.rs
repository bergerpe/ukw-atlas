//! Ausbreitung von einem frei gewählten Standort auf dem Gerät des Nutzers (WebAssembly).
//! Das Gelände kommt als Fenster aus Web-Mercator-Kacheln, gerechnet wird je Kachel auf Abruf.

use crate::itm::{Umstaende, verlust};
use crate::kacheln::{N, wert};
use crate::laea::{grad, kachel};
use std::f64::consts::TAU;

const ERDE_M: f64 = 6_371_000.0;

/// Höhen in ganzen Metern: `b` × `h` Kacheln der Stufe `z` ab Kachel (`x`, `y`).
pub struct Fenster {
    pub z: u32,
    pub x: u32,
    pub y: u32,
    pub b: usize,
    pub h: usize,
    pub meter: Vec<i16>,
}

impl Fenster {
    /// Bildpunkt (auch gebrochen) im Fenster
    fn stelle(&self, lat: f64, lon: f64) -> [f64; 2] {
        let (x, y) = kachel(self.z, lat, lon);
        [(x - f64::from(self.x)) * N as f64, (y - f64::from(self.y)) * N as f64]
    }

    fn bei(&self, [x, y]: [f64; 2]) -> i16 {
        self.meter[(y as usize).min(self.h * N - 1) * self.b * N + (x as usize).min(self.b * N - 1)]
    }

    pub fn meter(&self, lat: f64, lon: f64) -> i16 {
        self.bei(self.stelle(lat, lon))
    }
}

/// So viele Punkte eines Strahls werden zwischen zwei genau gerechneten Stellen geradlinig gesetzt.
const GERADE: usize = 32;

/// Höhenprofile vom Standort in alle Richtungen.
pub struct Standort {
    lat: f64,
    lon: f64,
    antenne: f64,
    schritt: f64,
    laenge: usize,
    pub strahlen: Vec<i16>,
}

impl Standort {
    /// `grund`: bekannte Höhe des Standorts. Sie zählt nur, wenn sie über dem geglätteten Gelände liegt (Gipfel).
    pub fn neu(f: &Fenster, [lat, lon]: [f64; 2], antenne: f64, grund: f64, radius: f64, schritt: f64, quer: f64) -> Self {
        let laenge = (radius / schritt) as usize + 2;
        let anzahl = (TAU * radius / quer).ceil() as usize;
        let mut strahlen = Vec::with_capacity(laenge * anzahl);
        let (s1, c1) = lat.to_radians().sin_cos();
        for i in 0..anzahl {
            let (sa, ca) = (i as f64 / anzahl as f64 * TAU).sin_cos();
            let stelle = |j: usize| {
                let (sd, cd) = (j as f64 * schritt / ERDE_M).sin_cos();
                let sl = s1 * cd + c1 * sd * ca;
                f.stelle(sl.asin().to_degrees(), lon + (sa * sd * c1).atan2(cd - s1 * sl).to_degrees())
            };
            let mut von = stelle(0);
            for j in (0..laenge).step_by(GERADE) {
                let bis = stelle(j + GERADE);
                let d = [0, 1].map(|k| (bis[k] - von[k]) / GERADE as f64);
                strahlen.extend((0..GERADE.min(laenge - j)).map(|i| f.bei([0, 1].map(|k| von[k] + d[k] * i as f64))));
                von = bis;
            }
            let start = strahlen.len() - laenge;
            strahlen[start] = strahlen[start].max(grund as i16);
        }
        Self { lat, lon, antenne, schritt, laenge, strahlen }
    }

    pub fn aus_strahlen([lat, lon]: [f64; 2], antenne: f64, radius: f64, schritt: f64, strahlen: Vec<i16>) -> Self {
        Self { lat, lon, antenne, schritt, laenge: (radius / schritt) as usize + 2, strahlen }
    }

    /// Dämpfung in dB zur Antenne in `h` Metern über Grund, `None` außerhalb des Radius.
    pub fn daempfung(&self, lat: f64, lon: f64, h: f64, u: &Umstaende, profil: &mut Vec<f64>) -> Option<f64> {
        self.daempfung_auf(lat, lon, 0.0, h, u, profil)
    }

    /// Wie `daempfung`; `grund` ist die bekannte Höhe des Ziels und zählt nur, wenn sie über dem Gelände liegt.
    pub fn daempfung_auf(&self, lat: f64, lon: f64, grund: f64, h: f64, u: &Umstaende, profil: &mut Vec<f64>) -> Option<f64> {
        let ((s1, c1), (s2, c2)) = (self.lat.to_radians().sin_cos(), lat.to_radians().sin_cos());
        let (sl, cl) = (lon - self.lon).to_radians().sin_cos();
        let (y, x) = (sl * c2, c1 * s2 - s1 * c2 * cl);
        let d = y.hypot(x).atan2(s1 * s2 + c1 * c2 * cl) * ERDE_M;
        let k = ((d / self.schritt).round() as usize + 1).max(3);
        if k > self.laenge {
            return None;
        }
        let anzahl = self.strahlen.len() / self.laenge;
        let i = (y.atan2(x).rem_euclid(TAU) / TAU * anzahl as f64).round() as usize % anzahl;
        profil.clear();
        profil.extend(self.strahlen[i * self.laenge..][..k].iter().map(|m| f64::from(*m)));
        profil[k - 1] = profil[k - 1].max(grund);
        verlust([self.antenne, h], self.schritt, profil, u).ok().map(|r| r.0).filter(|v| v.is_finite())
    }

    /// Eine Kachel im Format der Abdeckung (Ebenenwerte aus `kacheln::wert`), nur jeder `raster`-te Punkt gerechnet.
    pub fn kachel(&self, [z, x, y]: [u32; 3], h: f64, raster: usize, u: &Umstaende, aus: &mut [u8]) {
        let mut profil = vec![];
        for j in (0..N).step_by(raster) {
            for i in (0..N).step_by(raster) {
                let mitte = |q: usize| (q as f64 + raster as f64 / 2.0) / N as f64;
                let (lat, lon) = grad(z, f64::from(x) + mitte(i), f64::from(y) + mitte(j));
                let w = self.daempfung(lat, lon, h, u, &mut profil).map_or(0, |db| wert(db.round().clamp(0.0, 254.0) as u8));
                for zeile in aus.as_chunks_mut::<N>().0.iter_mut().skip(j).take(raster) {
                    zeile[i..(i + raster).min(N)].fill(w);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fenster() -> Fenster {
        Fenster { z: 11, x: 1096, y: 711, b: 5, h: 5, meter: vec![500; 25 * N * N] }
    }

    #[test]
    fn flach_wie_freie_rechnung_und_grat_daempft() {
        let (o, u, mut p) = ([47.8, 13.1], Umstaende::neu(145.0), vec![]);
        let mut f = fenster();
        let s = Standort::neu(&f, o, 10.0, 0.0, 20_000.0, 50.0, 100.0);
        let frei = s.daempfung(47.8, 13.25, 10.0, &u, &mut p).unwrap();
        let direkt = verlust([10.0, 10.0], 50.0, &[500.0; 225], &u).unwrap().0;
        assert!((frei - direkt).abs() < 0.3, "{frei} {direkt}");
        let (kx, _) = kachel(11, 47.8, 13.18);
        let sp = ((kx - 1096.0) * N as f64) as usize;
        for z in 0..5 * N {
            f.meter[z * 5 * N + sp..][..3].fill(1300);
        }
        let s = Standort::neu(&f, o, 10.0, 0.0, 20_000.0, 50.0, 100.0);
        assert!(s.daempfung(47.8, 13.25, 10.0, &u, &mut p).unwrap() > frei + 15.0);
        assert!((s.daempfung(47.8, 12.95, 10.0, &u, &mut p).unwrap() - frei).abs() < 0.3);
        assert!(s.daempfung(47.8, 13.6, 10.0, &u, &mut p).is_none());
    }

    #[test]
    fn grobe_kachel_trifft_die_feine() {
        let u = Umstaende::neu(145.0);
        let s = Standort::neu(&fenster(), [47.8, 13.1], 10.0, 0.0, 20_000.0, 50.0, 100.0);
        let (mut fein, mut grob) = (vec![9; N * N], vec![9; N * N]);
        s.kachel([11, 1099, 713], 1.5, 1, &u, &mut fein);
        s.kachel([11, 1099, 713], 1.5, 4, &u, &mut grob);
        // Abweichungen nur am Rand des Radius
        assert!(fein.iter().zip(&grob).filter(|(a, b)| a.abs_diff(**b) > 1).count() < N * N / 50);
        assert!(fein.iter().any(|w| *w > 0));
    }
}
