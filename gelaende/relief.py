#!/usr/bin/env python3
"""Reliefkarte als Web-Mercator-Kacheln (256 px, Stufen 6 bis 12) für die App.

Schummerung aus dem Laserscan-Gelände, darunter blass gefärbt Wald, Siedlung, Gewässer, Fels und Gletscher aus
ESA WorldCover. Geschrieben werden rohe RGB-Kacheln (relief/STUFE.bin mit Nummernliste), das Packen als WebP
und PMTiles macht werkzeug/karte.mjs.
"""
from __future__ import annotations

import argparse
import math
import os
import sys
from multiprocessing import Pool
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import abdeckung  # noqa: E402
import laea  # noqa: E402
import umriss  # noqa: E402

N, OBEN, UNTEN = 256, 12, 6
#             tief bis 500      1200             2000             ab 2800 m
GRUND_H = [400, 1200, 2000, 2800]
GRUND = np.array([[243, 240, 228], [237, 231, 215], [228, 221, 208], [226, 224, 221]], float)
#          Wald            bebaut           Wasser           Schnee/Eis       kahl
DECKE = {10: ((190, 209, 172), .75), 50: ((222, 205, 198), .85), 80: ((156, 198, 222), 1.0), 70: ((226, 240, 248), .95),
         60: ((214, 209, 203), .55), 20: ((214, 221, 190), .5), 90: ((186, 210, 200), .6)}
LEER = np.array([230, 227, 216])                       # Hintergrund der App (stil.ts, 'grund')
TAB = np.zeros((256, 4), np.float32)
for _k, (_f, _a) in DECKE.items():
    TAB[_k] = (*_f, _a)


def worldcover(quelle: Path, ziel: Path):
    """WorldCover auf 20 m ausgedünnt, damit ganze Kacheln schnell nachgeschlagen werden können."""
    import tifffile
    ziel.mkdir(parents=True, exist_ok=True)
    for f in sorted(quelle.glob("*.tif")):
        n = f.name.split("_")[5]
        if not (ziel / f"{n}.npy").exists():
            np.save(ziel / f"{n}.npy", tifffile.imread(f)[::2, ::2])
            print(n, flush=True)


def _start(oe, wc):
    global _H, _B, _WC
    _H, _B = np.load(oe / "hoehen.npy", mmap_mode="r"), np.load(oe / "weite.npy")
    _WC = {f.stem: np.load(f, mmap_mode="r") for f in wc.glob("*.npy")}


def _kachel(a):
    x, y = a
    s = (np.arange(-1, N + 1) + 0.5) / N
    n = 2**OBEN
    lon = (x + s) / n * 360 - 180
    lat = np.degrees(np.arctan(np.sinh(np.pi * (1 - 2 * (y + s) / n))))
    la, lo = np.meshgrid(lat, lon, indexing="ij")
    e, nn = laea.nach_3035(la, lo)
    w, _, _, nord = abdeckung.REGION
    c, z = (e - w) / abdeckung.PX - 0.5, (nord - nn) / abdeckung.PX - 0.5
    zelle = umriss.ZELLE_M // abdeckung.PX
    if _B[np.clip((z / zelle).astype(int), 0, _B.shape[0] - 1), np.clip((c / zelle).astype(int), 0, _B.shape[1] - 1)].min() > umriss.VERLAUF_KM[-1] + 1:
        return None
    c, z = np.clip(c, 0, _H.shape[1] - 2), np.clip(z, 0, _H.shape[0] - 2)
    ci, zi = c.astype(int), z.astype(int)
    fc, fz = c - ci, z - zi
    h = ((_H[zi, ci] * (1 - fc) + _H[zi, ci + 1] * fc) * (1 - fz) + (_H[zi + 1, ci] * (1 - fc) + _H[zi + 1, ci + 1] * fc) * fz) / 8
    px = 40075016.7 / n / N * math.cos(math.radians(lat[N // 2]))
    gy = (h[2:, 1:-1] - h[:-2, 1:-1]) / (2 * px)
    gx = (h[1:-1, 2:] - h[1:-1, :-2]) / (2 * px)
    h = h[1:-1, 1:-1]
    # Licht aus Nordwest, dazu etwas Steilheit; ebene Flächen bleiben unverändert
    nz = 1 / np.sqrt(1 + 1.7 * (gx**2 + gy**2))
    licht = (1.3 * (gx + gy) * 0.5 + 1.0) * nz
    f = np.stack([np.interp(h, GRUND_H, GRUND[:, k]) for k in range(3)], -1)
    la, lo = la[1:-1, 1:-1], lo[1:-1, 1:-1]
    k = np.zeros(la.shape, np.uint8)
    la0, lo0 = np.floor(la / 3).astype(int) * 3, np.floor(lo / 3).astype(int) * 3
    for a0, o0 in {(int(p), int(q)) for p, q in zip(la0.ravel()[::255], lo0.ravel()[::255])} | {(int(la0[-1, -1]), int(lo0[-1, -1]))}:
        t = _WC.get(f"N{a0:02d}E{o0:03d}")
        if t is not None:
            i = (la0 == a0) & (lo0 == o0)
            k[i] = t[np.clip(((a0 + 3 - la[i]) * 6000).astype(int), 0, 17999), np.clip(((lo[i] - o0) * 6000).astype(int), 0, 17999)]
    d = TAB[k]
    f = f * (1 - d[..., 3:]) + d[..., :3] * d[..., 3:]
    s = np.clip(licht, 0.35, 1.25)[..., None]
    f = np.where(s < 1, f * (0.30 + 0.70 * s) + np.array([12, 16, 30]) * (1 - s), f + (255 - f) * (s - 1) * 1.6)
    return x, y, np.clip(f, 0, 255).astype(np.uint8)


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--gelaende", type=Path, default=Path.home() / "archiv/gelaende")
    ap.add_argument("--ordner", default="oe", help="Ordner der Abdeckung unter GELAENDE/relais")
    a = ap.parse_args()
    oe, wc = a.gelaende / "relais" / a.ordner, a.gelaende / "relais/wc20"
    ziel = a.gelaende / "relais/relief"
    ziel.mkdir(parents=True, exist_ok=True)
    worldcover(a.gelaende / "worldcover", wc)
    # alle Kacheln bis 60 km um Österreich; den Verlauf am Rand zeichnet die App (rand.json)
    n = 2**OBEN
    k = lambda la, lo: (int((lo + 180) / 360 * n), int((1 - math.asinh(math.tan(math.radians(la))) / math.pi) / 2 * n))
    (x0, y1), (x1, y0) = k(45.7, 8.4), k(49.7, 18.3)
    with Pool(os.cpu_count(), _start, (oe, wc)) as pool:
        stufe = {(x, y): b for r in pool.imap_unordered(_kachel, [(x, y) for x in range(x0, x1 + 1) for y in range(y0, y1 + 1)], 8)
                 if r for x, y, b in [r]}
    leer = np.full((N, N, 3), LEER, np.uint8)
    for z in range(OBEN, UNTEN - 1, -1):
        nr = sorted(stufe)
        np.save(ziel / f"{z}.npy", np.array(nr, np.uint32))
        with open(ziel / f"{z}.bin", "wb") as f:
            for q in nr:
                f.write(stufe[q].tobytes())
        print(f"Stufe {z}: {len(nr)} Kacheln", flush=True)
        unten = {}
        for x, y in {(x // 2, y // 2) for x, y in nr}:
            g = np.vstack([np.hstack([stufe.get((2 * x + i, 2 * y + j), leer) for i in (0, 1)]) for j in (0, 1)])
            unten[x, y] = g.reshape(N, 2, N, 2, 3).mean((1, 3)).round().astype(np.uint8)
        stufe = unten


if __name__ == "__main__":
    main()
