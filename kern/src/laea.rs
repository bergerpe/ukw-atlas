//! Breite/Länge (ETRS89, praktisch WGS84) nach EPSG:3035 und Web-Mercator-Kacheln.

const A: f64 = 6378137.0;
const F: f64 = 1.0 / 298.257222101;
const FE: f64 = 4321000.0;
const FN: f64 = 3210000.0;

pub struct Laea {
    e: f64,
    qp: f64,
    rq: f64,
    b0: (f64, f64),
    d: f64,
    lon0: f64,
}

impl Default for Laea {
    fn default() -> Self {
        let e = (2.0 * F - F * F).sqrt();
        let lat0 = 52f64.to_radians();
        let qp = q(e, 1.0);
        let rq = A * (qp / 2.0).sqrt();
        let sb = q(e, lat0.sin()) / qp;
        let cb = (1.0 - sb * sb).sqrt();
        let d = A * lat0.cos() / (1.0 - (e * lat0.sin()).powi(2)).sqrt() / (rq * cb);
        Self { e, qp, rq, b0: (sb, cb), d, lon0: 10f64.to_radians() }
    }
}

fn q(e: f64, s: f64) -> f64 {
    (1.0 - e * e) * (s / (1.0 - e * e * s * s) - ((1.0 - e * s) / (1.0 + e * s)).ln() / (2.0 * e))
}

impl Laea {
    /// (Ost, Nord) in Metern
    pub fn von_grad(&self, lat: f64, lon: f64) -> (f64, f64) {
        let sb = q(self.e, lat.to_radians().sin()) / self.qp;
        let cb = (1.0 - sb * sb).max(0.0).sqrt();
        let (sl, cl) = (lon.to_radians() - self.lon0).sin_cos();
        let (s0, c0) = self.b0;
        let k = self.rq * (2.0 / (1.0 + s0 * sb + c0 * cb * cl)).sqrt();
        (FE + k * self.d * cb * sl, FN + k / self.d * (c0 * sb - s0 * cb * cl))
    }
}

/// Kachel (auch gebrochen) der Stufe `z` zu Breite/Länge.
pub fn kachel(z: u32, lat: f64, lon: f64) -> (f64, f64) {
    let n = f64::from(1u32 << z);
    let y = (1.0 - lat.to_radians().tan().asinh() / std::f64::consts::PI) / 2.0;
    ((lon + 180.0) / 360.0 * n, y * n)
}

/// Umkehrung von [`kachel`]: (Breite, Länge)
pub fn grad(z: u32, x: f64, y: f64) -> (f64, f64) {
    let n = f64::from(1u32 << z);
    ((std::f64::consts::PI * (1.0 - 2.0 * y / n)).sinh().atan().to_degrees(), x / n * 360.0 - 180.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epsg_pruefpunkt() {
        let (e, n) = Laea::default().von_grad(50.0, 5.0); // EPSG Guidance Note 7-2
        assert!((e - 3962799.45).abs() < 0.01 && (n - 2999718.85).abs() < 0.01, "{e} {n}");
    }

    #[test]
    fn kacheln_hin_und_zurueck() {
        let (x, y) = kachel(11, 47.804, 13.10983);
        let (lat, lon) = grad(11, x, y);
        assert!((lat - 47.804).abs() < 1e-9 && (lon - 13.10983).abs() < 1e-9);
        assert_eq!((x as u32, y as u32), (1098, 713));
    }
}
