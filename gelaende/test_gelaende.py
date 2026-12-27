import json
import sys
import tempfile
import unittest
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import abdeckung  # noqa: E402
import dem  # noqa: E402
import laea  # noqa: E402
import umriss  # noqa: E402

class Praediktor(unittest.TestCase):
    """Rückrechnung des TIFF-Gleitkomma-Prädiktors an selbst kodierten Daten."""

    def test_rueckrechnung(self):
        werte = np.array([[1.5, -2.25, 3000.0, 0.0], [7.0, 8.0, 9.5, -1.0]], np.float32)
        h, w = werte.shape
        planes = werte.astype(">f4").view(np.uint8).reshape(h, w, 4).transpose(0, 2, 1).reshape(h, 4 * w)
        kodiert = np.diff(planes, axis=1, prepend=0).astype(np.uint8)
        zurueck = dem.praediktor3(kodiert, w)
        np.testing.assert_array_equal(zurueck, werte)


class Lambert(unittest.TestCase):
    def test_epsg_pruefpunkt(self):
        e, n = laea.nach_3035(50.0, 5.0)      # EPSG Guidance Note 7-2
        self.assertAlmostEqual(float(e), 3962799.45, places=2)
        self.assertAlmostEqual(float(n), 2999718.85, places=2)
        lat, lon = laea.von_3035(*laea.nach_3035(np.array([47.8, 46.5]), np.array([13.1, 16.9])))
        np.testing.assert_allclose(lat, [47.8, 46.5], atol=1e-6)
        np.testing.assert_allclose(lon, [13.1, 16.9], atol=1e-6)


class Relaisstandorte(unittest.TestCase):
    def test_korrektur(self):
        with tempfile.TemporaryDirectory() as d:
            orte = [{"site_name": n, "latitude": 47.0, "longitude": 13.0, "sea_level": 1, "city": "x"} for n in ("Gaisberg", "Anderswo")]
            (Path(d) / "site.json").write_text(json.dumps(orte))
            o = abdeckung.standorte(Path(d))
        self.assertEqual((o["Gaisberg"]["latitude"], o["Gaisberg"]["longitude"], o["Gaisberg"]["city"]), (47.804, 13.10983, "x"))
        self.assertEqual(o["Anderswo"]["latitude"], 47.0)


class Umriss(unittest.TestCase):
    def test_linie_um_einen_kreis(self):
        y, x = np.mgrid[:80, :90]
        p = umriss.hoehenlinie(np.maximum(0, np.hypot(x - 40, y - 40) - 10), 12.5)
        r = np.hypot(*(p - 40).T)
        self.assertTrue(22.4 < r.min() and r.max() < 22.6)
        self.assertLess(len(umriss.vereinfacht(p, .1)), len(p) / 2)

    def test_bedarf_schliesst_buchten(self):
        g = np.zeros((40, 60), bool)
        g[5:35, 5:15] = g[5:35, 30:40] = True
        b = umriss.bedarf(g, 20)
        self.assertTrue(b[20, 20])
        self.assertFalse(b[20, 50])


if __name__ == "__main__":
    unittest.main()
