//! Dämpfungsraster aller Relais. Aufruf durch gelaende/abdeckung.py:
//!   abdeckung ORDNER STUFE WEST NORD PIXEL GEBIETSPIXEL
//! ORDNER enthält hoehen.npy (int16, 1/8 m), gebiet.npy (uint8: 0 außerhalb, 1 rechnen, 2 früher schon gerechnet)
//! und liste.tsv (Name, Breite, Länge, Antennenhöhe, MHz, Radius in m, Antennenhöhe des Nutzers, früherer Radius).
//! Punkte im Gebiet 2 werden nur jenseits des früheren Radius gerechnet.
//! Je Zeile entsteht teil/NAME.abd: je Kachel x und y als u32, dann 256 x 256 Byte Dämpfung in dB
//! (255 = nicht gerechnet). Vorhandene Dateien werden übersprungen.

use funkkern::gelaende::{Gelaende, Strahlen, npy};
use funkkern::itm::Umstaende;
use funkkern::laea::{Laea, grad, kachel};
use std::error::Error;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

const N: usize = 256;
/// Seitlicher Abstand der Strahlen am Rand, etwa ein Punkt der Abdeckung.
const QUER_M: f64 = 50.0;
/// Österreich mit Rand: Breite und Länge
const RAHMEN: [f64; 4] = [45.8, 8.6, 49.6, 18.1];

/// Eine Kachel im Gebiet: Nummer, darin die Punkte (Stelle, Ost, Nord, früher schon gerechnet).
struct Kachel {
    x: u32,
    y: u32,
    punkte: Vec<(u16, bool, f32, f32)>,
}

fn parallel<T: Sync, R: Send>(auftraege: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let naechster = AtomicUsize::new(0);
    let aus = Mutex::new(Vec::with_capacity(auftraege.len()));
    let kerne = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::thread::scope(|s| {
        for _ in 0..kerne {
            s.spawn(|| {
                while let Some((i, a)) = {
                    let i = naechster.fetch_add(1, Ordering::Relaxed);
                    auftraege.get(i).map(|a| (i, a))
                } {
                    let r = f(a);
                    aus.lock().unwrap().push((i, r));
                }
            });
        }
    });
    let mut aus = aus.into_inner().unwrap();
    aus.sort_by_key(|(i, _)| *i);
    aus.into_iter().map(|(_, r)| r).collect()
}

fn main() -> Result<(), Box<dyn Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [ordner, stufe, west, nord, px, gebiet_px] = &a[..] else {
        return Err("Aufruf: abdeckung ORDNER STUFE WEST NORD PIXEL GEBIETSPIXEL".into());
    };
    let ordner = PathBuf::from(ordner);
    let stufe: u32 = stufe.parse()?;
    let (west, nord, px, gpx): (f64, f64, f64, f64) = (west.parse()?, nord.parse()?, px.parse()?, gebiet_px.parse()?);
    let (zeilen, breite, roh) = npy(&ordner.join("hoehen.npy"), "<i2")?;
    let hoehe = roh.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b)).collect();
    drop(roh);
    let gelaende = Gelaende { west, nord, px, breite, zeilen, hoehe };
    let (gz, gs, gebiet) = npy(&ordner.join("gebiet.npy"), "|u1")?;
    let laea = Laea::default();

    let (x0, y1) = kachel(stufe, RAHMEN[0], RAHMEN[1]);
    let (x1, y0) = kachel(stufe, RAHMEN[2], RAHMEN[3]);
    let nummern: Vec<(u32, u32)> = (x0 as u32..=x1 as u32).flat_map(|x| (y0 as u32..=y1 as u32).map(move |y| (x, y))).collect();
    let kacheln: Vec<Kachel> = parallel(&nummern, |&(x, y)| {
        let mut punkte = vec![];
        for i in 0..N * N {
            let (sx, sy) = ((i % N) as f64 + 0.5, (i / N) as f64 + 0.5);
            let (lat, lon) = grad(stufe, f64::from(x) + sx / N as f64, f64::from(y) + sy / N as f64);
            let (e, n) = laea.von_grad(lat, lon);
            let (s, z) = ((e - west) / gpx, (nord - n) / gpx);
            if s >= 0.0 && z >= 0.0 && (s as usize) < gs && (z as usize) < gz {
                let art = gebiet[z as usize * gs + s as usize];
                if art != 0 {
                    punkte.push((i as u16, art == 2, (e - west) as f32, (nord - n) as f32));
                }
            }
        }
        Kachel { x, y, punkte }
    })
    .into_iter()
    .filter(|k| !k.punkte.is_empty())
    .collect();
    println!("{} Kacheln, {:.1} Mio. Punkte", kacheln.len(), kacheln.iter().map(|k| k.punkte.len()).sum::<usize>() as f64 / 1e6);

    let liste = std::fs::read_to_string(ordner.join("liste.tsv"))?;
    for zeile in liste.lines() {
        let f: Vec<&str> = zeile.split('\t').collect();
        let zahl = |i: usize| -> Result<f64, Box<dyn Error>> { Ok(f.get(i).ok_or("Spalte fehlt")?.parse::<f64>()?) };
        let ziel = ordner.join("teil").join(format!("{}.abd", f[0]));
        if ziel.exists() {
            continue;
        }
        let beginn = Instant::now();
        let (e, n) = laea.von_grad(zahl(1)?, zahl(2)?);
        let (sender, u, radius, h_nutzer, frueher) = ([e, n, zahl(3)?], Umstaende::neu(zahl(4)?), zahl(5)?, zahl(6)?, zahl(7)?);
        let strahlen = Strahlen::neu(&gelaende, sender, radius, QUER_M);
        let erg = parallel(&kacheln, |k| {
            let mut aus = vec![255u8; N * N];
            let (mut profil, mut anzahl) = (vec![], 0usize);
            for &(i, alt, de, dn) in &k.punkte {
                let (pe, pn) = (west + f64::from(de), nord - f64::from(dn));
                let d = (pe - e).hypot(pn - n);
                if d > radius || (alt && d <= frueher) {
                    continue;
                }
                if let Some(db) = strahlen.daempfung([pe, pn, h_nutzer], &u, &mut profil) {
                    aus[i as usize] = db.round().clamp(0.0, 254.0) as u8;
                    anzahl += 1;
                }
            }
            (anzahl > 0).then_some((k.x, k.y, anzahl, aus))
        });
        let tmp = ziel.with_extension("tmp");
        let mut d = std::io::BufWriter::new(std::fs::File::create(&tmp)?);
        let mut punkte = 0;
        for (x, y, anzahl, aus) in erg.into_iter().flatten() {
            d.write_all(&x.to_le_bytes())?;
            d.write_all(&y.to_le_bytes())?;
            d.write_all(&aus)?;
            punkte += anzahl;
        }
        d.flush()?;
        std::fs::rename(&tmp, &ziel)?;
        println!("{}: {:.1} Mio. Punkte, {:.0} s", f[0], punkte as f64 / 1e6, beginn.elapsed().as_secs_f64());
    }
    Ok(())
}
