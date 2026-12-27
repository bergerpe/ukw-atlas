//! Wie genau rechnet das gröbere Gelände der App? Vergleich mit dem 24-m-Raster an zufälligen Punkten.
//! Aufruf: probe_standort HOEHEN.npy WEST NORD PIXEL
use funkkern::gelaende::{Gelaende, npy};
use funkkern::itm::Umstaende;
use funkkern::kacheln::N;
use funkkern::laea::{Laea, grad, kachel};
use funkkern::standort::{Fenster, Standort};

const ORTE: [(&str, f64, f64, f64); 8] = [
    ("Gaisberg", 47.804, 13.10983, 4.0), ("Schafberg", 47.7764, 13.4339, 1.5), ("Salzburg Stadt", 47.8, 13.045, 10.0), ("Hochkönig", 47.4203, 13.0628, 1.5),
    ("Patscherkofel", 47.2087, 11.4606, 1.5), ("Wien", 48.2082, 16.3738, 10.0), ("Schöckl", 47.1986, 15.4664, 1.5), ("Zell am See", 47.3233, 12.7969, 10.0)];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (west, nord, px): (f64, f64, f64) = (a[1].parse()?, a[2].parse()?, a[3].parse()?);
    let (zeilen, breite, roh) = npy(a[0].as_ref(), "<i2")?;
    let g = Gelaende { west, nord, px, breite, zeilen, hoehe: roh.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b)).collect() };
    drop(roh);
    let (l, u, radius) = (Laea::default(), Umstaende::neu(145.0), 100_000.0);
    let summe = std::sync::Mutex::new(std::collections::BTreeMap::<String, Vec<(f64, f64)>>::new());
    let naechster = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|faden| for _ in 0..3 { faden.spawn(|| while let Some(&(name, lat, lon, h)) = ORTE.get(naechster.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
        // Gipfel: beide Rechnungen vom höchsten Rasterpunkt der Umgebung aus
        let gipfel = h < 5.0;
        let weite = if gipfel { 5 } else { 0 };
        let (lat, lon) = (-weite..=weite).flat_map(|i| (-weite..=weite).map(move |j| (i, j))).map(|(i, j)| (lat + f64::from(i) * 0.0002, lon + f64::from(j) * 0.0003))
            .max_by(|a, b| { let m = |p: &(f64, f64)| { let (e, n) = l.von_grad(p.0, p.1); g.meter(e, n) }; m(a).total_cmp(&m(b)) }).unwrap();
        let (e, n) = l.von_grad(lat, lon);
        let grund = g.meter(e, n);
        for z in [11u32] {
            let q = f64::from(1u32 << z) / 2048.0;
            let r = (radius / 13_000.0 * q) as u32 + 2;
            let (kx, ky) = kachel(z, lat, lon);
            let (x, y, b) = (kx as u32 - r, ky as u32 - r, 2 * r as usize + 1);
            for art in ["mittel", "max", "misch"] {
                let mut m = Vec::with_capacity(b * b * N * N);
                for j in 0..b * N {
                    for i in 0..b * N {
                        let mut v = [0.0; 9];
                        for (k, w) in v.iter_mut().enumerate() {
                            let (la, lo) = grad(z, f64::from(x) + (i as f64 + (k % 3 * 2 + 1) as f64 / 6.0) / N as f64, f64::from(y) + (j as f64 + (k / 3 * 2 + 1) as f64 / 6.0) / N as f64);
                            let (e, n) = l.von_grad(la, lo);
                            *w = g.meter(e, n);
                        }
                        let (mittel, max) = (v.iter().sum::<f64>() / 9.0, v.iter().copied().fold(0.0, f64::max));
                        m.push((match art { "mittel" => mittel, "max" => max, _ => (mittel + max) / 2.0 }).round() as i16);
                    }
                }
                let f = Fenster { z, x, y, b, h: b, meter: m };
                for (schritt, quer) in if z == 11 { vec![(50.0, 100.0)] } else { vec![(25.0, 100.0)] } {
                    let t = std::time::Instant::now();
                    let s = Standort::neu(&f, [lat, lon], h, if gipfel { grund } else { 0.0 }, radius, schritt, quer);
                    let bau = t.elapsed().as_secs_f64();
                    let (mut zz, mut p, mut paare) = (7u64, vec![], vec![]);
                    let mut zufall = || { zz = zz.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (zz >> 33) as f64 / (1u64 << 31) as f64 };
                    while paare.len() < 4000 {
                        let (d, w) = (radius * zufall().sqrt(), zufall() * std::f64::consts::TAU);
                        let (la, lo) = (lat + d * w.cos() / 111_200.0, lon + d * w.sin() / (111_200.0 * lat.to_radians().cos()));
                        let (e2, n2) = l.von_grad(la, lo);
                        if let (Some(x), Some(y)) = (g.daempfung([e, n, h], [e2, n2, 1.5], 24.0, &u, &mut p), s.daempfung(la, lo, 1.5, &u, &mut p)) { paare.push((x, y)); }
                    }
                    if art == "mittel" && z == 11 && name == "Wien" { println!("Strahlen {schritt}/{quer}: {bau:.2} s, {} MB", s.strahlen.len() * 2 / 1_000_000); }
                    for wer in ["alle", name] { summe.lock().unwrap().entry(format!("{art:6} {schritt}/{quer} {wer}")).or_default().extend(&paare); }
                }
            }
        }
        eprintln!("{name}");
    }); });
    for (k, v) in summe.into_inner()? {
        let mut d: Vec<f64> = v.iter().map(|(a, b)| b - a).collect();
        d.sort_by(f64::total_cmp);
        let s = |x: f64| if x <= 115.0 { 3 } else if x <= 130.0 { 2 } else { i32::from(x <= 145.0) };
        let n = v.len() as f64;
        println!("{k}: Median {:+.1}, 80 % {:+.1}..{:+.1}, gleiche Stufe {:.1} %, erreichbar {:.2} statt {:.2} %", d[d.len() / 2], d[d.len() / 10], d[d.len() * 9 / 10],
            100.0 * v.iter().filter(|(a, b)| s(*a) == s(*b)).count() as f64 / n, 100.0 * v.iter().filter(|x| x.1 <= 145.0).count() as f64 / n, 100.0 * v.iter().filter(|x| x.0 <= 145.0).count() as f64 / n);
    }
    Ok(())
}
