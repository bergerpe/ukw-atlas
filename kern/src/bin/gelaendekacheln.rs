//! Gelände für die Rechnung in der App: Höhen in Metern als Kacheln der Stufe 10 mit 512 x 512 Punkten (etwa 51 m).
//! Aufruf: gelaendekacheln HOEHEN.npy WEST NORD PIXEL BEDARF.npy ZELLE ZIELDATEI
//! Außerhalb von BEDARF (uint8, siehe gelaende/umriss.py) steht die Wand `LEER`, Kacheln ganz ohne Bedarf fehlen.
//! Ziel wie bei packen: je Kachel z, x, y, Länge als u32, dann der Inhalt aus `hoehenkachel::packe`.

use funkkern::gelaende::{Gelaende, npy};
use funkkern::hoehenkachel::{M, packe};
use funkkern::laea::{Laea, grad, kachel};
use std::io::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

const STUFE: u32 = 10;
/// wie LEER_M in src/lib/rechner.worker.ts
const LEER: i16 = 4500;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [quelle, west, nord, px, bedarf, zelle, ziel] = &a[..] else { return Err("Aufruf: gelaendekacheln HOEHEN.npy WEST NORD PIXEL BEDARF.npy ZELLE ZIELDATEI".into()) };
    let zelle: f64 = zelle.parse()?;
    let (bz, bs, bedarf) = npy(bedarf.as_ref(), "|u1")?;
    let (west, nord, px): (f64, f64, f64) = (west.parse()?, nord.parse()?, px.parse()?);
    let (zeilen, breite, roh) = npy(quelle.as_ref(), "<i2")?;
    let g = Gelaende { west, nord, px, breite, zeilen, hoehe: roh.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b)).collect() };
    drop(roh);
    let (ost, sued, laea) = (west + px * breite as f64, nord - px * zeilen as f64, Laea::default());
    let ((x0, y1), (x1, y0)) = (kachel(STUFE, 45.7, 8.4), kachel(STUFE, 49.7, 18.3));
    let nummern: Vec<(u32, u32)> = (x0 as u32..=x1 as u32).flat_map(|x| (y0 as u32..=y1 as u32).map(move |y| (x, y))).collect();
    let (naechste, aus) = (AtomicUsize::new(0), Mutex::new((std::io::BufWriter::new(std::fs::File::create(ziel)?), 0usize)));
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
            s.spawn(|| {
                while let Some(&(x, y)) = nummern.get(naechste.fetch_add(1, Ordering::Relaxed)) {
                    let (mut m, mut innen) = (Vec::with_capacity(M * M), 0usize);
                    for i in 0..M * M {
                        // Mitte zwischen Mittel und Maximum aus 3 x 3 Stellen: So bleiben Grate erhalten (Vergleich: probe_standort)
                        let (mut summe, mut max, mut drin) = (0.0, f64::MIN, false);
                        for k in 0..9 {
                            let f = |p: usize, q: usize| (p as f64 + (2 * q + 1) as f64 / 6.0) / M as f64;
                            let (la, lo) = grad(STUFE, f64::from(x) + f(i % M, k % 3), f64::from(y) + f(i / M, k / 3));
                            let (e, n) = laea.von_grad(la, lo);
                            if e >= west && e < ost && n <= nord && n > sued {
                                let (s, z) = (((e - west) / zelle) as usize, ((nord - n) / zelle) as usize);
                                drin |= s < bs && z < bz && bedarf[z * bs + s] != 0;
                            }
                            let h = g.meter(e.max(west), n.min(nord));
                            summe += h;
                            max = max.max(h);
                        }
                        innen += usize::from(drin);
                        m.push(if drin { ((summe / 9.0 + max) / 2.0).round() as i16 } else { LEER });
                    }
                    if innen == 0 {
                        continue;
                    }
                    let inhalt = packe(&m);
                    let mut a = aus.lock().unwrap();
                    for n in [STUFE, x, y, inhalt.len() as u32] {
                        a.0.write_all(&n.to_le_bytes()).unwrap();
                    }
                    a.0.write_all(&inhalt).unwrap();
                    a.1 += 1;
                }
            });
        }
    });
    let (mut f, anzahl) = aus.into_inner()?;
    f.flush()?;
    println!("{anzahl} Geländekacheln");
    Ok(())
}
