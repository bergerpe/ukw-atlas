//! Irregular Terrain Model (Longley-Rice), Punkt zu Punkt.
//!
//! Nach Rust übertragen aus der C++-Fassung der NTIA/ITS (<https://github.com/NTIA/itm>), 25.12.2026.
//! Geändert: nur der Punkt-zu-Punkt-Modus, Fehler als `Result`, keine Zwischenwerte. Die Formeln sind
//! unverändert, die Quellenangaben ([TN101], [Algorithm], [ERL 79-ITS 67]) stehen im Original.
//! `max` und `min` statt `clamp`, damit NaN wie im Original auf die Grenze fällt.
//! Die Software der NTIA ist gemeinfrei (17 U.S.C. § 105) und kommt ohne Gewähr.

#![allow(clippy::manual_clamp)]

use std::f64::consts::{FRAC_PI_2, PI, SQRT_2};

const DRITTEL: f64 = 1.0 / 3.0;
const A_0: f64 = 6370e3;
const A_9000: f64 = 9000e3;

/// Warnungen als Bitmaske, dieselben Werte wie im Original (Warnings.h).
pub type Warnungen = u32;
/// Fehlernummern wie im Original (Errors.h).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fehler(pub i32);

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Polarisation {
    Horizontal,
    Vertikal,
}

/// Alles außer Gelände und Antennenhöhen. Voreinstellung: Mitteleuropa, Median.
#[derive(Debug, Clone, Copy)]
pub struct Umstaende {
    pub f_mhz: f64,
    pub klima: usize,
    pub n_0: f64,
    pub polarisation: Polarisation,
    pub epsilon: f64,
    pub sigma: f64,
    pub mdvar: i32,
    pub zeit: f64,
    pub ort: f64,
    pub situation: f64,
}

impl Umstaende {
    pub fn neu(f_mhz: f64) -> Self {
        Self {
            f_mhz,
            klima: 5,
            n_0: 301.0,
            polarisation: Polarisation::Vertikal,
            epsilon: 15.0,
            sigma: 0.005,
            mdvar: 12,
            zeit: 50.0,
            ort: 50.0,
            situation: 50.0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Komplex {
    re: f64,
    im: f64,
}

impl Komplex {
    fn betrag(self) -> f64 {
        self.re.hypot(self.im)
    }
    fn mal(self, k: f64) -> Self {
        Self { re: self.re * k, im: self.im * k }
    }
    fn durch(self, o: Self) -> Self {
        let n = o.re * o.re + o.im * o.im;
        Self { re: (self.re * o.re + self.im * o.im) / n, im: (self.im * o.re - self.re * o.im) / n }
    }
    fn wurzel(self) -> Self {
        let r = self.betrag();
        let im = ((r - self.re) / 2.0).max(0.0).sqrt();
        Self { re: ((r + self.re) / 2.0).max(0.0).sqrt(), im: if self.im < 0.0 { -im } else { im } }
    }
}

/// Positive Differenz wie C `fdim`.
fn fdim(a: f64, b: f64) -> f64 {
    if a > b { a - b } else { 0.0 }
}

/// Grundübertragungsdämpfung in dB.
///
/// `hoehen`: Gelände in Metern in gleichem Abstand `schritt` (m), vom Sender zum Empfänger.
/// `h`: Antennenhöhen über Grund, Sender und Empfänger.
pub fn verlust(h: [f64; 2], schritt: f64, hoehen: &[f64], u: &Umstaende) -> Result<(f64, Warnungen), Fehler> {
    let mut w: Warnungen = 0;
    pruefe(h, u, &mut w)?;
    if hoehen.len() < 2 {
        return Err(Fehler(1017));
    }
    let np = hoehen.len() - 1;
    let p10 = (0.1 * np as f64) as usize;
    let h_sys = hoehen[p10..=np - p10].iter().sum::<f64>() / (np - 2 * p10 + 1) as f64;

    let n_s = if h_sys == 0.0 { u.n_0 } else { u.n_0 * (-h_sys / 9460.0).exp() };
    let gamma_e = 157e-9 * (1.0 - 0.04665 * (n_s / 179.3).exp());
    let ep_r = Komplex { re: u.epsilon, im: 18000.0 * u.sigma / u.f_mhz };
    let mut z_g = Komplex { re: ep_r.re - 1.0, im: ep_r.im }.wurzel();
    if u.polarisation == Polarisation::Vertikal {
        z_g = z_g.durch(ep_r);
    }
    let p = profil(hoehen, schritt, gamma_e, h);
    let strecke = Strecke { h, f: u.f_mhz, z_g, a_e: 1.0 / gamma_e, n_s, p };
    let a_ref = strecke.longley_rice(&mut w)?;
    let frei = freiraum(strecke.p.d, u.f_mhz);
    Ok((variabilitaet(u, &strecke, a_ref, &mut w) + frei, w))
}

pub fn freiraum(d_m: f64, f_mhz: f64) -> f64 {
    32.45 + 20.0 * f_mhz.log10() + 20.0 * (d_m / 1000.0).log10()
}

fn pruefe(h: [f64; 2], u: &Umstaende, w: &mut Warnungen) -> Result<(), Fehler> {
    for (i, h) in h.into_iter().enumerate() {
        if !(1.0..=1000.0).contains(&h) {
            *w |= 1 << i;
        }
        if !(0.5..=3000.0).contains(&h) {
            return Err(Fehler(1000 + i as i32));
        }
    }
    let regeln = [
        ((1..=7).contains(&u.klima), 1002),
        ((250.0..=400.0).contains(&u.n_0), 1008),
        ((20.0..=20000.0).contains(&u.f_mhz), 1009),
        (u.epsilon >= 1.0, 1011),
        (u.sigma > 0.0, 1012),
        ((0..=33).contains(&u.mdvar) && u.mdvar % 10 <= 3, 1014),
        (u.situation > 0.0 && u.situation < 100.0, 1005),
        (u.zeit > 0.0 && u.zeit < 100.0, 1003),
        (u.ort > 0.0 && u.ort < 100.0, 1004),
    ];
    if let Some((_, nr)) = regeln.iter().find(|(gut, _)| !gut) {
        return Err(Fehler(*nr));
    }
    if !(40.0..=10000.0).contains(&u.f_mhz) {
        *w |= 0x0004;
    }
    Ok(())
}

/// Aus dem Höhenprofil abgeleitete Größen.
#[derive(Debug, Clone, Copy)]
struct Profil {
    d: f64,
    theta_hzn: [f64; 2],
    d_hzn: [f64; 2],
    h_e: [f64; 2],
    delta_h: f64,
}

fn profil(z: &[f64], xi: f64, gamma_e: f64, h: [f64; 2]) -> Profil {
    let np = z.len() - 1;
    let d = np as f64 * xi;
    let a_e = 1.0 / gamma_e;
    let (mut theta_hzn, mut d_hzn) = horizonte(z, xi, a_e, h);
    let start = (15.0 * h[0]).min(0.1 * d_hzn[0]);
    let ende = d - (15.0 * h[1]).min(0.1 * d_hzn[1]);
    let delta_h = rauigkeit(z, xi, start, ende);
    let mut h_e = [0.0; 2];
    if d_hzn[0] + d_hzn[1] > 1.5 * d {
        let (tx, rx) = ausgleichsgerade(z, xi, start, ende);
        h_e = [h[0] + fdim(z[0], tx), h[1] + fdim(z[np], rx)];
        let hzn = |h_e: f64| (2.0 * h_e * a_e).sqrt() * (-0.07 * (delta_h / h_e.max(5.0)).sqrt()).exp();
        d_hzn = h_e.map(hzn);
        let summe = d_hzn[0] + d_hzn[1];
        if summe <= d {
            let q = (d / summe).powi(2);
            h_e = h_e.map(|h| h * q);
            d_hzn = h_e.map(hzn);
        }
        for i in 0..2 {
            let q = (2.0 * h_e[i] * a_e).sqrt();
            theta_hzn[i] = (0.65 * delta_h * (q / d_hzn[i] - 1.0) - 2.0 * h_e[i]) / q;
        }
    } else {
        h_e[0] = h[0] + fdim(z[0], ausgleichsgerade(z, xi, start, 0.9 * d_hzn[0]).0);
        h_e[1] = h[1] + fdim(z[np], ausgleichsgerade(z, xi, d - 0.9 * d_hzn[1], ende).1);
    }
    Profil { d, theta_hzn, d_hzn, h_e, delta_h }
}

fn horizonte(z: &[f64], xi: f64, a_e: f64, h: [f64; 2]) -> ([f64; 2], [f64; 2]) {
    let np = z.len() - 1;
    let d = np as f64 * xi;
    let (z_tx, z_rx) = (z[0] + h[0], z[np] + h[1]);
    let mut theta = [(z_rx - z_tx) / d - d / (2.0 * a_e), -(z_rx - z_tx) / d - d / (2.0 * a_e)];
    let mut d_hzn = [d; 2];
    let (mut d_tx, mut d_rx) = (0.0, d);
    for &hoehe in &z[1..np] {
        d_tx += xi;
        d_rx -= xi;
        let t = (hoehe - z_tx) / d_tx - d_tx / (2.0 * a_e);
        let r = -(z_rx - hoehe) / d_rx - d_rx / (2.0 * a_e);
        if t > theta[0] {
            theta[0] = t;
            d_hzn[0] = d_tx;
        }
        if r > theta[1] {
            theta[1] = r;
            d_hzn[1] = d_rx;
        }
    }
    (theta, d_hzn)
}

/// Geländerauigkeit Delta h: Spanne zwischen 10 % und 90 % der Höhen um die Ausgleichsgerade.
fn rauigkeit(z: &[f64], xi: f64, start: f64, ende: f64) -> f64 {
    let np = z.len() - 1;
    let mut x_start = start / xi;
    let mut x_ende = ende / xi;
    if x_ende - x_start < 2.0 {
        return 0.0;
    }
    let p10 = ((0.1 * (x_ende - x_start + 8.0)) as usize).clamp(4, 25);
    let n = 10 * p10 - 5;
    let p90 = n - p10;
    let np_s = (n - 1) as f64;
    let mut s = [0.0; 245];
    x_ende = (x_ende - x_start) / np_s;
    let mut i = x_start as usize;
    x_start -= (i as f64 + 1.0) as f32 as f64;
    for wert in &mut s[..n] {
        while x_start > 0.0 && i + 1 < np {
            x_start -= 1.0;
            i += 1;
        }
        *wert = z[i + 1] + (z[i + 1] - z[i]) * x_start;
        x_start += x_ende;
    }
    let s = &mut s[..n];
    let (mut y, y2) = ausgleichsgerade(s, 1.0, 0.0, np_s);
    let steigung = (y2 - y) / np_s;
    for wert in s.iter_mut() {
        *wert -= y;
        y += steigung;
    }
    let absteigend = |a: &f64, b: &f64| b.total_cmp(a);
    let q10 = *s.select_nth_unstable_by(p10 - 1, absteigend).1;
    let q90 = *s.select_nth_unstable_by(p90, absteigend).1;
    (q10 - q90) / (1.0 - 0.8 * (-(ende - start) / 50e3).exp())
}

/// Ausgleichsgerade durch das Profil zwischen `start` und `ende`: Höhen an Anfang und Ende des ganzen Profils.
fn ausgleichsgerade(z: &[f64], xi: f64, start: f64, ende: f64) -> (f64, f64) {
    let np = (z.len() - 1) as i64;
    let mut i_start = fdim(start / xi, 0.0) as i64;
    let mut i_ende = np - fdim(np as f64, ende / xi) as i64;
    if i_ende <= i_start {
        i_start = fdim(i_start as f64, 1.0) as i64;
        i_ende = np - fdim(np as f64, i_ende as f64 + 1.0) as i64;
    }
    let laenge = (i_ende - i_start) as f64;
    let mut mitte = -0.5 * laenge;
    let mitte_ende = i_ende as f64 + mitte;
    let (a, b) = (z[i_start as usize], z[i_ende as usize]);
    let mut summe = 0.5 * (a + b);
    let mut gewichtet = 0.5 * (a - b) * mitte;
    for wert in z.iter().take(i_ende as usize).skip(i_start as usize + 1) {
        mitte += 1.0;
        summe += wert;
        gewichtet += wert * mitte;
    }
    summe /= laenge;
    gewichtet *= 12.0 / ((laenge * laenge + 2.0) * laenge);
    (summe - gewichtet * mitte_ende, summe + gewichtet * (np as f64 - mitte_ende))
}

fn rauigkeit_bei(d: f64, delta_h: f64) -> f64 {
    delta_h * (1.0 - 0.8 * (-d / 50e3).exp())
}

fn sigma_h(delta_h: f64) -> f64 {
    0.78 * delta_h * (-0.5 * delta_h.powf(0.25)).exp()
}

struct Strecke {
    h: [f64; 2],
    f: f64,
    z_g: Komplex,
    a_e: f64,
    n_s: f64,
    p: Profil,
}

impl Strecke {
    fn longley_rice(&self, w: &mut Warnungen) -> Result<f64, Fehler> {
        let Profil { d, theta_hzn, d_hzn, h_e, .. } = self.p;
        let a_e = self.a_e;
        let d_hzn_s = h_e.map(|h| (2.0 * h * a_e).sqrt());
        let d_sml = d_hzn_s[0] + d_hzn_s[1];
        let d_ml = d_hzn[0] + d_hzn[1];
        let theta_los = -(theta_hzn[0] + theta_hzn[1]).max(-d_ml / a_e);
        for i in 0..2 {
            if theta_hzn[i].abs() > 200e-3 {
                *w |= 0x0080 << i;
            }
            if d_hzn[i] < 0.1 * d_hzn_s[i] {
                *w |= 0x0200 << i;
            }
            if d_hzn[i] > 3.0 * d_hzn_s[i] {
                *w |= 0x0800 << i;
            }
        }
        if self.n_s < 150.0 {
            return Err(Fehler(1021));
        }
        if self.n_s > 400.0 {
            return Err(Fehler(1022));
        }
        if self.n_s < 250.0 {
            *w |= 0x4000;
        }
        if !(4_000_000.0..=13_333_333.0).contains(&a_e) {
            return Err(Fehler(1016));
        }
        if self.z_g.re <= self.z_g.im.abs() {
            return Err(Fehler(1013));
        }

        let x_ae = (a_e * a_e / self.f).powf(DRITTEL);
        let d_3 = d_sml.max(d_ml + 5.0 * x_ae);
        let d_4 = d_3 + 10.0 * x_ae;
        let a_3 = self.beugung(d_3, theta_los, d_sml);
        let a_4 = self.beugung(d_4, theta_los, d_sml);
        let m_d = (a_4 - a_3) / (d_4 - d_3);
        let a_d0 = a_3 - m_d * d_3;

        if d < (h_e[0] - h_e[1]).abs() / 200e-3 {
            *w |= 0x0020;
        }
        if d < 1e3 {
            *w |= 0x0040;
        }
        if d > 1000e3 {
            *w |= 0x0008;
        }
        if d > 2000e3 {
            *w |= 0x0010;
        }

        let a_ref = if d < d_sml {
            self.sichtweite(d, d_sml, d_ml, m_d, a_d0)
        } else {
            let (d_5, d_6) = (d_ml + 200e3, d_ml + 400e3);
            let mut h0 = -1.0;
            let a_6 = self.troposcatter(d_6, theta_los, &mut h0);
            let a_5 = self.troposcatter(d_5, theta_los, &mut h0);
            let (m_s, a_s0, d_x) = if a_5 < 1000.0 {
                let m_s = (a_6 - a_5) / 200e3;
                let d_x = d_sml.max(d_ml + 1.088 * x_ae * self.f.ln()).max((a_5 - a_d0 - m_s * d_5) / (m_d - m_s));
                (m_s, (m_d - m_s) * d_x + a_d0, d_x)
            } else {
                (m_d, a_d0, 10e6)
            };
            if d > d_x { m_s * d + a_s0 } else { m_d * d + a_d0 }
        };
        Ok(if a_ref > 0.0 { a_ref } else { 0.0 })
    }

    fn sichtweite(&self, d: f64, d_sml: f64, d_ml: f64, m_d: f64, a_d0: f64) -> f64 {
        let h_e = self.p.h_e;
        let a_sml = d_sml * m_d + a_d0;
        let mut d_0 = 0.04 * self.f * h_e[0] * h_e[1];
        let d_1 = if a_d0 >= 0.0 {
            d_0 = d_0.min(0.5 * d_ml);
            d_0 + 0.25 * (d_ml - d_0)
        } else {
            (-a_d0 / m_d).max(0.25 * d_ml)
        };
        let a_1 = self.sichtverlust(d_1, m_d, a_d0, d_sml);
        let (mut k_1, mut k_2) = (0.0, 0.0);
        let mut gefunden = false;
        if d_0 < d_1 {
            let a_0 = self.sichtverlust(d_0, m_d, a_d0, d_sml);
            let q = (d_sml / d_0).ln();
            let k = ((d_sml - d_0) * (a_1 - a_0) - (d_1 - d_0) * (a_sml - a_0))
                / ((d_sml - d_0) * (d_1 / d_0).ln() - (d_1 - d_0) * q);
            k_2 = if k < 0.0 { 0.0 } else { k };
            gefunden = a_d0 > 0.0 || k_2 > 0.0;
            if gefunden {
                k_1 = (a_sml - a_0 - k_2 * q) / (d_sml - d_0);
                if k_1 < 0.0 {
                    k_1 = 0.0;
                    k_2 = fdim(a_sml, a_0) / q;
                    if k_2 == 0.0 {
                        k_1 = m_d;
                    }
                }
            }
        }
        if !gefunden {
            k_1 = fdim(a_sml, a_1) / (d_sml - d_1);
            k_2 = 0.0;
            if k_1 == 0.0 {
                k_1 = m_d;
            }
        }
        let a_o = a_sml - k_1 * d_sml - k_2 * d_sml.ln();
        a_o + k_1 * d + k_2 * d.ln()
    }

    fn sichtverlust(&self, d: f64, m_d: f64, a_d0: f64, d_sml: f64) -> f64 {
        let h_e = self.p.h_e;
        let rau = sigma_h(rauigkeit_bei(d, self.p.delta_h));
        let wn = self.f / 47.7;
        let hh = h_e[0] + h_e[1];
        let sin_psi = hh / (d * d + hh * hh).sqrt();
        let mut r_e = Komplex { re: sin_psi - self.z_g.re, im: -self.z_g.im }
            .durch(Komplex { re: sin_psi + self.z_g.re, im: self.z_g.im })
            .mal((-(wn * rau * sin_psi).min(10.0)).exp());
        let q = r_e.re * r_e.re + r_e.im * r_e.im;
        if q < 0.25 || q < sin_psi {
            r_e = r_e.mal((sin_psi / q).sqrt());
        }
        let mut phi = wn * 2.0 * h_e[0] * h_e[1] / d;
        if phi > FRAC_PI_2 {
            phi = PI - FRAC_PI_2 * FRAC_PI_2 / phi;
        }
        let (re, im) = (phi.cos() + r_e.re, -phi.sin() + r_e.im);
        let a_t = -10.0 * (re * re + im * im).log10();
        let a_d = m_d * d + a_d0;
        let g = 1.0 / (1.0 + self.f * self.p.delta_h / d_sml.max(10e3));
        g * a_t + (1.0 - g) * a_d
    }

    fn beugung(&self, d: f64, theta_los: f64, d_sml: f64) -> f64 {
        let Profil { d_hzn, h_e, delta_h, .. } = self.p;
        let d_ml = d_hzn[0] + d_hzn[1];
        let a_k = self.messerkante(d, theta_los, d_ml);
        let a_se = self.glatte_erde(d, theta_los, d_ml);
        let rau = sigma_h(rauigkeit_bei(d_sml, delta_h));
        let hh = self.h[0] * self.h[1];
        let a_fo = (5.0 * (1.0 + 1e-5 * hh * self.f * rau).log10()).min(15.0);
        let term = (1.0 + (h_e[0] * h_e[1] - hh) / (hh + 10.0)).sqrt();
        let q = (term + (-theta_los * self.a_e + d_ml) / d) * (rauigkeit_bei(d, delta_h) * self.f / 47.7).min(6283.2);
        let g = 25.1 / (25.1 + q.sqrt());
        g * a_se + (1.0 - g) * a_k + a_fo
    }

    fn messerkante(&self, d: f64, theta_los: f64, d_ml: f64) -> f64 {
        let theta = d / self.a_e - theta_los;
        let d_nlos = d - d_ml;
        self.p.d_hzn.map(|h| fresnel(0.0795775 * (self.f / 47.7) * theta * theta * h * d_nlos / (d_nlos + h))).iter().sum()
    }

    fn glatte_erde(&self, d: f64, theta_los: f64, d_ml: f64) -> f64 {
        let Profil { d_hzn, h_e, .. } = self.p;
        let theta = d / self.a_e - theta_los;
        let a = [(d - d_ml) / theta, 0.5 * d_hzn[0] * d_hzn[0] / h_e[0], 0.5 * d_hzn[1] * d_hzn[1] / h_e[1]];
        let d_km = [a[0] * theta / 1000.0, d_hzn[0] / 1000.0, d_hzn[1] / 1000.0];
        let f_3 = self.f.powf(DRITTEL);
        let z = self.z_g.betrag();
        let mut k = [0.0; 3];
        let mut x = [0.0; 3];
        for i in 0..3 {
            let c = ((4.0 / 3.0) * A_0 / a[i]).powf(DRITTEL);
            k[i] = 0.017778 * c / f_3 / z;
            x[i] = (1.607 - k[i]) * c * c * f_3 * d_km[i];
        }
        x[0] += x[1] + x[2];
        0.05751 * x[0] - 10.0 * x[0].log10() - hoehenfunktion(x[1], k[1]) - hoehenfunktion(x[2], k[2]) - 20.0
    }

    fn troposcatter(&self, d: f64, theta_los: f64, h0: &mut f64) -> f64 {
        let Profil { theta_hzn, d_hzn, h_e, .. } = self.p;
        let wn = self.f / 47.7;
        let h_0 = if *h0 > 15.0 {
            *h0
        } else {
            let mut ad = d_hzn[0] - d_hzn[1];
            let mut rr = h_e[1] / h_e[0];
            if ad < 0.0 {
                ad = -ad;
                rr = 1.0 / rr;
            }
            let theta = theta_hzn[0] + theta_hzn[1] + d / self.a_e;
            let r = h_e.map(|h| 2.0 * wn * theta * h);
            if r[0] < 0.2 && r[1] < 0.2 {
                return 1001.0;
            }
            let s = (d - ad) / (d + ad);
            let q = (rr / s).max(0.1).min(10.0);
            let s = s.max(0.1);
            let kreuz = (d - ad) * (d + ad) * theta * 0.25 / d;
            let eta = (kreuz / 1.7556e3)
                * (1.0
                    + (0.031 - self.n_s * 2.32e-3 + self.n_s * self.n_s * 5.67e-6) * (-(kreuz / 8.0e3).min(1.7).powi(6)).exp());
            let h_00 = (h0_funktion(r[0], eta) + h0_funktion(r[1], eta)) / 2.0;
            let delta = h_00.min(6.0 * (0.6 - eta.max(1.0).log10()) * s.log10() * q.log10());
            let mut h_0 = (h_00 + delta).max(0.0);
            if eta < 1.0 {
                let p = (1.0 + SQRT_2 / r[0]) * (1.0 + SQRT_2 / r[1]);
                h_0 = eta * h_0 + (1.0 - eta) * 10.0 * (p * p * (r[0] + r[1]) / (r[0] + r[1] + 2.0 * SQRT_2)).log10();
            }
            if h_0 > 15.0 && *h0 >= 0.0 {
                h_0 = *h0;
            }
            h_0
        };
        *h0 = h_0;
        let th = d / self.a_e - theta_los;
        f_funktion(th * d) + 10.0 * (wn * 47.7 * th.powi(4)).log10() - 0.1 * (self.n_s - 301.0) * (-th * d / 40e3).exp() + h_0
    }
}

fn fresnel(v2: f64) -> f64 {
    if v2 < 5.76 { 6.02 + 9.11 * v2.sqrt() - 1.27 * v2 } else { 12.953 + 10.0 * v2.log10() }
}

fn hoehenfunktion(x: f64, k: f64) -> f64 {
    if x < 200.0 {
        let w = -k.ln();
        if k < 1e-5 || x * w.powi(3) > 5495.0 {
            if x > 1.0 { 17.372 * x.ln() - 117.0 } else { -117.0 }
        } else {
            2.5e-5 * x * x / k - 8.686 * w - 15.0
        }
    } else {
        let e = 0.05751 * x - 4.343 * x.ln();
        if x < 2000.0 {
            let w = 0.0134 * x * (-0.005 * x).exp();
            (1.0 - w) * e + w * (17.372 * x.ln() - 117.0)
        } else {
            e
        }
    }
}

fn f_funktion(td: f64) -> f64 {
    let (a, b, c) = if td <= 10e3 {
        (133.4, 0.332e-3, -10.0)
    } else if td <= 70e3 {
        (104.6, 0.212e-3, -2.5)
    } else {
        (71.8, 0.157e-3, 5.0)
    };
    a + b * td + c * td.log10()
}

fn h0_funktion(r: f64, eta: f64) -> f64 {
    const A: [f64; 5] = [25.0, 80.0, 177.0, 395.0, 705.0];
    const B: [f64; 5] = [24.0, 45.0, 68.0, 80.0, 105.0];
    let kurve = |j: usize| 10.0 * (1.0 + A[j] * (1.0 / r).powi(4) + B[j] * (1.0 / r).powi(2)).log10();
    let eta = eta.max(1.0).min(5.0);
    let i = eta as usize;
    let q = eta - i as f64;
    if q != 0.0 { (1.0 - q) * kurve(i - 1) + q * kurve(i) } else { kurve(i - 1) }
}

/// Umkehrung der komplementären Normalverteilung, `q` zwischen 0 und 1.
fn quantil(q: f64) -> f64 {
    let x = if q > 0.5 { 1.0 - q } else { q };
    let t = (-2.0 * x.ln()).sqrt();
    let z = t - ((0.010328 * t + 0.802853) * t + 2.515516) / (((0.001308 * t + 0.189269) * t + 1.432788) * t + 1.0);
    if q > 0.5 { -z } else { z }
}

fn variabilitaet(u: &Umstaende, s: &Strecke, a_ref: f64, warn: &mut Warnungen) -> f64 {
    // Klimazonen 1 bis 7 in den Spalten
    const JAHR: [[f64; 7]; 5] = [
        [-9.67, -0.62, 1.26, -9.21, -0.62, -0.39, 3.15],
        [12.7, 9.19, 15.5, 9.05, 9.19, 2.86, 857.9],
        [144.9e3, 228.9e3, 262.6e3, 84.1e3, 228.9e3, 141.7e3, 2222.0e3],
        [190.3e3, 205.2e3, 185.2e3, 101.1e3, 205.2e3, 315.9e3, 164.8e3],
        [133.8e3, 143.6e3, 99.8e3, 98.6e3, 143.6e3, 167.4e3, 116.3e3],
    ];
    const MINUS: [[f64; 7]; 5] = [
        [2.13, 2.66, 6.11, 1.98, 2.68, 6.86, 8.51],
        [159.5, 7.67, 6.65, 13.11, 7.16, 10.38, 169.8],
        [762.2e3, 100.4e3, 138.2e3, 139.1e3, 93.7e3, 187.8e3, 609.8e3],
        [123.6e3, 172.5e3, 242.2e3, 132.7e3, 186.8e3, 169.6e3, 119.9e3],
        [94.5e3, 136.4e3, 178.6e3, 193.5e3, 133.5e3, 108.9e3, 106.6e3],
    ];
    const PLUS: [[f64; 7]; 5] = [
        [2.11, 6.87, 10.08, 3.68, 4.75, 8.58, 8.43],
        [102.3, 15.53, 9.60, 159.3, 8.12, 13.97, 8.19],
        [636.9e3, 138.7e3, 165.3e3, 464.4e3, 93.2e3, 216.0e3, 136.2e3],
        [134.8e3, 143.7e3, 225.7e3, 93.1e3, 135.9e3, 152.0e3, 188.5e3],
        [95.6e3, 98.6e3, 129.7e3, 94.2e3, 113.4e3, 122.7e3, 122.9e3],
    ];
    const C_D: [f64; 7] = [1.224, 0.801, 1.380, 1.000, 1.224, 1.518, 1.518];
    const Z_D: [f64; 7] = [1.282, 2.161, 1.282, 20.0, 1.282, 1.282, 1.282];
    const G_MINUS: [[f64; 7]; 3] =
        [[1.0, 1.0, 1.0, 1.0, 0.92, 1.0, 1.0], [0.0, 0.0, 0.0, 0.0, 0.25, 0.0, 0.0], [0.0, 0.0, 0.0, 0.0, 1.77, 0.0, 0.0]];
    const G_PLUS: [[f64; 7]; 3] =
        [[1.0, 0.93, 1.0, 0.93, 0.93, 1.0, 1.0], [0.0, 0.31, 0.0, 0.19, 0.31, 0.0, 0.0], [0.0, 2.00, 0.0, 1.79, 2.00, 0.0, 0.0]];
    let k = u.klima - 1;
    let (mut z_t, mut z_l, z_s) = (quantil(u.zeit / 100.0), quantil(u.ort / 100.0), quantil(u.situation / 100.0));
    let wn = u.f_mhz / 47.7;
    let d = s.p.d;
    let d_ex = (2.0 * A_9000 * s.p.h_e[0]).sqrt() + (2.0 * A_9000 * s.p.h_e[1]).sqrt() + (575.7e12 / wn).powf(DRITTEL);
    let d_e = if d < d_ex { 130e3 * d / d_ex } else { 130e3 + d - d_ex };
    let kurve = |t: &[[f64; 7]; 5]| {
        let q = (d_e / t[2][k]).powi(2);
        (t[0][k] + t[1][k] / (1.0 + ((d_e - t[3][k]) / t[4][k]).powi(2))) * q / (1.0 + q)
    };
    let mut modus = u.mdvar;
    let sigma_s = if modus >= 20 {
        modus -= 20;
        0.0
    } else {
        5.0 + 3.0 * (-d_e / 100e3).exp()
    };
    let ohne_ort = modus >= 10;
    if ohne_ort {
        modus -= 10;
    }
    match modus {
        0 => (z_t, z_l) = (z_s, z_s),
        1 => z_l = z_s,
        2 => z_l = z_t,
        _ => {}
    }
    if z_t.abs() > 3.10 || z_l.abs() > 3.10 || z_s.abs() > 3.10 {
        *warn |= 0x2000;
    }
    let sigma_l = if ohne_ort {
        0.0
    } else {
        let r = wn * rauigkeit_bei(d, s.p.delta_h);
        10.0 * r / (r + 13.0)
    };
    let y_l = sigma_l * z_l;
    let q = (0.133 * wn).ln();
    let g = |t: &[[f64; 7]; 3]| t[0][k] + t[1][k] / ((t[2][k] * q).powi(2) + 1.0);
    let t_plus = kurve(&PLUS) * g(&G_PLUS);
    let sigma_td = C_D[k] * t_plus;
    let sigma_t = if z_t < 0.0 {
        kurve(&MINUS) * g(&G_MINUS)
    } else if z_t <= Z_D[k] {
        t_plus
    } else {
        sigma_td + (t_plus - sigma_td) * Z_D[k] / z_t
    };
    let y_t = sigma_t * z_t;
    let rest = sigma_s * sigma_s + y_t * y_t / (7.8 + z_s * z_s) + y_l * y_l / (24.0 + z_s * z_s);
    let (y_r, y_s) = match modus {
        0 => (0.0, (sigma_t * sigma_t + sigma_l * sigma_l + rest).sqrt() * z_s),
        1 => (y_t, (sigma_l * sigma_l + rest).sqrt() * z_s),
        2 => ((sigma_t * sigma_t + sigma_l * sigma_l).sqrt() * z_t, rest.sqrt() * z_s),
        _ => (y_t + y_l, rest.sqrt() * z_s),
    };
    let e = a_ref - kurve(&JAHR) - y_r - y_s;
    if e < 0.0 { e * (29.0 - e) / (29.0 - 10.0 * e) } else { e }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fehler_wie_im_original() {
        let z = [0.0; 10];
        let u = Umstaende::neu(145.0);
        assert_eq!(verlust([0.1, 10.0], 100.0, &z, &u), Err(Fehler(1000)));
        assert_eq!(verlust([10.0, 10.0], 100.0, &z, &Umstaende { f_mhz: 5.0, ..u }), Err(Fehler(1009)));
        assert_eq!(verlust([10.0, 10.0], 100.0, &z, &Umstaende { mdvar: 15, ..u }), Err(Fehler(1014)));
    }

    #[test]
    fn freie_sicht_ist_freiraum() {
        // zwei hohe Türme über tiefem Tal, 5 km
        let mut z = vec![0.0; 101];
        (z[0], z[100]) = (800.0, 800.0);
        let (db, _) = verlust([10.0, 10.0], 50.0, &z, &Umstaende::neu(145.0)).unwrap();
        assert!((db - freiraum(5000.0, 145.0)).abs() < 3.0, "{db}");
    }
}
