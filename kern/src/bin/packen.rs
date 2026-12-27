//! Fertige Raster (teil/*.abd) zu Kacheln der App zusammenfassen: packen ORDNER ZIELDATEI
//! Ziel: je Kachel z, x, y, Länge als u32, dann der Inhalt (siehe kacheln.rs). Gepackt wird später.

use funkkern::kacheln::{DACH, N, groeber, packe, wert};
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::io::Write;
use std::path::PathBuf;

const UNTEN: u32 = 7;
const SATZ: usize = 8 + N * N;
type Nummer = (u32, u32);
type Ebenen = BTreeMap<Nummer, Vec<u8>>;
/// Ebenen aller Relais einer Kachel, mit Kennung
type Kacheln = BTreeMap<Nummer, Vec<(u16, Vec<u8>)>>;

fn main() -> Result<(), Box<dyn Error>> {
    let mut a = std::env::args().skip(1).map(PathBuf::from);
    let (ordner, ziel) = (a.next().ok_or("Ordner fehlt")?, a.next().ok_or("Ziel fehlt")?);
    // je Stufe und Kachel die Ebenen aller Relais
    let mut stufen: BTreeMap<u32, Kacheln> = BTreeMap::new();
    let mut dateien: Vec<_> = std::fs::read_dir(ordner.join("teil"))?.filter_map(|e| Some(e.ok()?.path())).collect();
    dateien.sort();
    let mut anzahl = 0;
    for d in dateien.iter().filter(|d| d.extension().is_some_and(|e| e == "abd")) {
        let name = d.file_stem().and_then(|n| n.to_str()).ok_or("Dateiname")?;
        let (nr, art) = name.split_once('_').ok_or("Dateiname ohne Art")?;
        let (z_max, kennung) = match art {
            "unten" => (11, nr.parse::<u16>()?),
            "dach" => (10, nr.parse::<u16>()? | DACH),
            _ => return Err(format!("unbekannte Art {art}").into()),
        };
        let roh = std::fs::read(d)?;
        if roh.len() % SATZ != 0 {
            return Err(format!("{name}: unvollständig").into());
        }
        let mut ebenen: Ebenen = roh
            .as_chunks::<SATZ>()
            .0
            .iter()
            .filter_map(|s| {
                let zahl = |i: usize| u32::from_le_bytes([s[i], s[i + 1], s[i + 2], s[i + 3]]);
                let e: Vec<u8> = s[8..].iter().map(|db| wert(*db)).collect();
                e.iter().any(|w| *w != 0).then_some(((zahl(0), zahl(4)), e))
            })
            .collect();
        for z in (UNTEN..=z_max).rev() {
            let eltern: BTreeSet<Nummer> = ebenen.keys().map(|(x, y)| (x / 2, y / 2)).collect();
            let naechste: Ebenen = eltern
                .into_iter()
                .filter_map(|(x, y)| {
                    let k = |i: u32, j: u32| ebenen.get(&(2 * x + i, 2 * y + j)).map(Vec::as_slice);
                    Some(((x, y), groeber([k(0, 0), k(1, 0), k(0, 1), k(1, 1)])?))
                })
                .collect();
            let stufe = stufen.entry(z).or_default();
            for (k, e) in std::mem::replace(&mut ebenen, naechste) {
                stufe.entry(k).or_default().push((kennung, e));
            }
        }
        anzahl += 1;
    }
    let mut f = std::io::BufWriter::new(std::fs::File::create(&ziel)?);
    for (z, kacheln) in &stufen {
        let mut ebenen = 0;
        for ((x, y), e) in kacheln {
            let inhalt = packe(&e.iter().map(|(n, d)| (*n, d.as_slice())).collect::<Vec<_>>());
            for n in [*z, *x, *y, u32::try_from(inhalt.len())?] {
                f.write_all(&n.to_le_bytes())?;
            }
            f.write_all(&inhalt)?;
            ebenen += e.len();
        }
        println!("Stufe {z}: {} Kacheln, {:.1} Relais je Kachel", kacheln.len(), ebenen as f64 / kacheln.len() as f64);
    }
    f.flush()?;
    println!("{anzahl} Raster");
    Ok(())
}
