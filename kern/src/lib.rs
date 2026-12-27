//! Funkausbreitung im Gelände für den UKW Atlas OE.
pub mod gelaende;
pub mod hoehenkachel;
pub mod itm;
pub mod kacheln;
pub mod laea;
pub mod standort;

/// Schnittstelle für andere Sprachen: Profil im PFL-Format des Originals ([n-1, Schritt, Höhen …]).
/// Rückgabe: Dämpfung in dB, NaN bei Fehler oder unbrauchbaren Eingaben.
///
/// # Safety
/// `pfl` muss auf mindestens `pfl[0] + 3` Werte zeigen.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn itm_verlust(h_tx: f64, h_rx: f64, pfl: *const f64, u: *const [f64; 10]) -> f64 {
    let (n, schritt, u) = unsafe { (*pfl as usize + 1, *pfl.add(1), *u) };
    let hoehen = unsafe { std::slice::from_raw_parts(pfl.add(2), n) };
    let u = itm::Umstaende {
        f_mhz: u[0],
        klima: u[1] as usize,
        n_0: u[2],
        polarisation: if u[3] == 0.0 { itm::Polarisation::Horizontal } else { itm::Polarisation::Vertikal },
        epsilon: u[4],
        sigma: u[5],
        mdvar: u[6] as i32,
        zeit: u[7],
        ort: u[8],
        situation: u[9],
    };
    itm::verlust([h_tx, h_rx], schritt, hoehen, &u).map_or(f64::NAN, |(a, _)| a)
}

#[cfg(target_arch = "wasm32")]
mod wasm;
