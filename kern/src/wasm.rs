//! Schnittstelle zum Browser. Gegenstück: src/lib/rechner.worker.ts.
//! Zeiger stammen immer aus `speicher` oder `strahlen_bauen`, die Längen gibt der Aufrufer unverändert zurück.

use crate::hoehenkachel::{M, entpacke};
use crate::itm::Umstaende;
use crate::kacheln::N;
use crate::standort::{Fenster, Standort};

#[unsafe(no_mangle)]
pub extern "C" fn speicher(bytes: usize) -> *mut u8 {
    // u64, damit der Speicher auch für i16 und f64 passend ausgerichtet ist
    Box::into_raw(vec![0u64; bytes.div_ceil(8)].into_boxed_slice()).cast()
}

/// # Safety
/// `p` aus `speicher(bytes)`, danach nicht mehr verwenden.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn freigeben(p: *mut u8, bytes: usize) {
    drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(p.cast::<u64>(), bytes.div_ceil(8))) });
}

/// Fenster aus `b` × `b` Höhenkacheln der Stufe 10, anfangs überall `leer` Meter hoch.
#[unsafe(no_mangle)]
pub extern "C" fn fenster_neu(x: u32, y: u32, b: usize, leer: i16) -> *mut Fenster {
    let k = M / N;
    Box::into_raw(Box::new(Fenster { z: 11, x: x * 2, y: y * 2, b: b * k, h: b * k, meter: vec![leer; b * b * M * M] }))
}

/// Gepackte Kachel an Stelle (`i`, `j`) einsetzen. 0 = in Ordnung.
///
/// # Safety
/// Gültiges Fenster, `p` zeigt auf `n` Byte.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fenster_kachel(f: *mut Fenster, i: usize, j: usize, p: *const u8, n: usize) -> i32 {
    let (f, roh) = unsafe { (&mut *f, std::slice::from_raw_parts(p, n)) };
    let Some(m) = entpacke(roh) else { return 1 };
    let breite = f.b * N;
    for (z, zeile) in m.as_chunks::<M>().0.iter().enumerate() {
        f.meter[(j * M + z) * breite + i * M..][..M].copy_from_slice(zeile);
    }
    0
}

/// # Safety
/// Gültiges Fenster.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fenster_meter(f: *const Fenster, lat: f64, lon: f64) -> f64 {
    f64::from(unsafe { &*f }.meter(lat, lon))
}

/// # Safety
/// Gültiges Fenster.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn standort_aus_fenster(f: *const Fenster, lat: f64, lon: f64, antenne: f64, grund: f64, radius: f64, schritt: f64, quer: f64) -> *mut Standort {
    Box::into_raw(Box::new(Standort::neu(unsafe { &*f }, [lat, lon], antenne, grund, radius, schritt, quer)))
}

/// # Safety
/// Gültiger Standort.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn strahlen_zeiger(s: *const Standort) -> *const i16 {
    unsafe { &*s }.strahlen.as_ptr()
}

/// # Safety
/// Gültiger Standort.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn strahlen_anzahl(s: *const Standort) -> usize {
    unsafe { &*s }.strahlen.len()
}

/// # Safety
/// `p` aus `speicher(2 * n)`; der Inhalt wird kopiert.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn standort_aus_strahlen(p: *const i16, n: usize, lat: f64, lon: f64, antenne: f64, radius: f64, schritt: f64) -> *mut Standort {
    let strahlen = unsafe { std::slice::from_raw_parts(p, n) }.to_vec();
    Box::into_raw(Box::new(Standort::aus_strahlen([lat, lon], antenne, radius, schritt, strahlen)))
}

/// Eine Kachel (256 × 256 Byte) nach `aus` rechnen.
///
/// # Safety
/// Gültiger Standort, `aus` zeigt auf 65536 Byte.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn standort_kachel(s: *const Standort, z: u32, x: u32, y: u32, h: f64, raster: usize, f_mhz: f64, aus: *mut u8) {
    let (s, aus) = unsafe { (&*s, std::slice::from_raw_parts_mut(aus, N * N)) };
    s.kachel([z, x, y], h, raster, &Umstaende::neu(f_mhz), aus);
}

/// Dämpfung zu einem Punkt in dB, NaN außerhalb des Radius.
///
/// # Safety
/// Gültiger Standort.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn standort_punkt(s: *const Standort, lat: f64, lon: f64, grund: f64, h: f64, f_mhz: f64) -> f64 {
    unsafe { &*s }.daempfung_auf(lat, lon, grund, h, &Umstaende::neu(f_mhz), &mut vec![]).unwrap_or(f64::NAN)
}
