"""Höhendaten (Copernicus GLO-30) lesen.

Die GLO-30-Kacheln (1° x 1°, 3600 x 3600 Werte, float32) sind GeoTIFFs mit DEFLATE und dem
Gleitkomma-Prädiktor (TIFF Predictor 3). tifffile liest Kopf und Kachelverzeichnis; Entpacken und
Prädiktor erledigt dieser Code selbst (zlib + numpy), damit kein weiteres Paket nötig ist.

Einmal umwandeln:  python3 gelaende/dem.py --umwandeln ~/archiv/gelaende/glo30
Das legt je Kachel eine .npy-Datei (int16, Meter) daneben, die schnell per mmap geladen wird.
"""
from __future__ import annotations

import argparse
import math
import re
import zlib
from functools import lru_cache
from pathlib import Path

import numpy as np

N = 3600                      # Werte je Kachel und Richtung (Breiten unter 50°: auch in der Länge 1")
SCHRITT = 1 / N
NAME = re.compile(r"N(\d\d)_00_E(\d\d\d)_00")


def praediktor3(roh: np.ndarray, breite: int) -> np.ndarray:
    """TIFF-Gleitkomma-Prädiktor rückrechnen: zuerst die Byte-Differenzen je Zeile aufsummieren,
    dann liegen die Bytes als Ebenen vor (höchstwertiges Byte aller Werte zuerst, big endian)."""
    roh = np.cumsum(roh, axis=1, dtype=np.uint8)
    return roh.reshape(roh.shape[0], 4, breite).transpose(0, 2, 1).copy().view(">f4")[..., 0]


def lies_geotiff(pfad: Path) -> np.ndarray:
    import tifffile
    with tifffile.TiffFile(pfad) as t:
        p = t.pages[0]
        if p.compression != 8 or p.predictor != 3 or p.dtype != np.float32:
            raise ValueError(f"{pfad.name}: unerwartetes Format {p.compression} {p.predictor} {p.dtype}")
        th, tw = p.tilelength, p.tilewidth
        h, w = p.shape
        out = np.empty((h, w), np.float32)
        nx = math.ceil(w / tw)
        with open(pfad, "rb") as f:
            for i, (off, n) in enumerate(zip(p.dataoffsets, p.databytecounts)):
                f.seek(off)
                roh = np.frombuffer(zlib.decompress(f.read(n)), np.uint8).reshape(th, 4 * tw)
                werte = praediktor3(roh, tw)
                y, x = divmod(i, nx)
                y0, x0 = y * th, x * tw
                out[y0:y0 + th, x0:x0 + tw] = werte[: min(th, h - y0), : min(tw, w - x0)]
    return out


def umwandeln(ordner: Path) -> None:
    for tif in sorted(ordner.glob("*.tif")):
        ziel = tif.with_suffix(".npy")
        if ziel.exists():
            continue
        h = lies_geotiff(tif)
        np.save(ziel, np.round(h).astype(np.int16))
        print(ziel.name, int(h.min()), int(h.max()))


class Hoehen:
    """Höhe über Meer (m) an beliebigen Punkten, bilinear interpoliert."""

    def __init__(self, ordner: Path):
        self.ordner = Path(ordner)

    @lru_cache(maxsize=64)
    def kachel(self, lat0: int, lon0: int) -> np.ndarray | None:
        f = self.ordner / f"Copernicus_DSM_COG_10_N{lat0:02d}_00_E{lon0:03d}_00_DEM.npy"
        return np.load(f, mmap_mode="r") if f.exists() else None

    def hoehe(self, lat: np.ndarray, lon: np.ndarray) -> np.ndarray:
        lat = np.atleast_1d(np.asarray(lat, float))
        lon = np.atleast_1d(np.asarray(lon, float))
        out = np.full(lat.shape, np.nan)
        lat0 = np.floor(lat).astype(int)
        lon0 = np.floor(lon).astype(int)
        for a, b in set(zip(lat0.tolist(), lon0.tolist())):
            k = self.kachel(a, b)
            if k is None:
                continue
            m = (lat0 == a) & (lon0 == b)
            # Zeile 0 ist der Nordrand (Breite a+1), die Pixelmitte liegt bei Index + 0,5
            zeile = (a + 1 - lat[m]) * N - 0.5
            spalte = (lon[m] - b) * N - 0.5
            z0 = np.clip(np.floor(zeile).astype(int), 0, N - 2)
            s0 = np.clip(np.floor(spalte).astype(int), 0, N - 2)
            fz = np.clip(zeile - z0, 0, 1)
            fs = np.clip(spalte - s0, 0, 1)
            h00 = k[z0, s0]; h01 = k[z0, s0 + 1]; h10 = k[z0 + 1, s0]; h11 = k[z0 + 1, s0 + 1]
            out[m] = (h00 * (1 - fz) * (1 - fs) + h01 * (1 - fz) * fs + h10 * fz * (1 - fs) + h11 * fz * fs)
        return out


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--umwandeln", type=Path, help="Ordner mit GLO-30-GeoTIFFs")
    a = ap.parse_args()
    if a.umwandeln:
        umwandeln(a.umwandeln)
