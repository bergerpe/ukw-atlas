#!/usr/bin/env python3
"""Fertige Abdeckung auf ein größeres Gebiet oder einen größeren Radius erweitern, ohne alles neu zu rechnen.

    rand.py ALT NEU     ALT: fertiger Ordner (bleibt unverändert), NEU: wird angelegt und am Ende vollständig

Der Stand von ALT steht in den Konstanten ALT_*. Neu gerechnet wird, was dort fehlt; danach werden beide Teile vereint.
Unterbrechbar: Fertige Relais werden übersprungen.
"""
from __future__ import annotations

import argparse
import json
import shutil
import subprocess
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import abdeckung as ab  # noqa: E402
import laea  # noqa: E402

# Stand der Rechnung vom 26.12.2026
ALT_REGION = (4245000, 2545000, 4885000, 2915000)
ALT_RAHMEN = (45.9, 8.9, 49.5, 17.9)                   # Süd, West, Nord, Ost
ALT_RADIUS = {"2m": 130000, "70cm": 110000}
SATZ = np.dtype([("x", "<u4"), ("y", "<u4"), ("db", "u1", (256 * 256,))])


def zusammen(alt: np.ndarray, neu: np.ndarray) -> np.ndarray:
    """Kacheln zweier Teilgebiete vereinen; 255 heißt nicht gerechnet."""
    k = {(int(s["x"]), int(s["y"])): s["db"].copy() for s in alt}
    for s in neu:
        n = int(s["x"]), int(s["y"])
        k[n] = np.minimum(k[n], s["db"]) if n in k else s["db"]
    aus = np.zeros(len(k), SATZ)
    for i, n in enumerate(sorted(k)):
        aus[i] = (*n, k[n])
    return aus


def gebiet(alt: Path, neu: Path) -> np.ndarray:
    """1 = rechnen, 2 = in ALT schon gerechnet (bis zum früheren Radius)."""
    ganz, g = np.load(neu / "gebiet.npy") > 0, ab.GROB * ab.PX
    a = np.load(alt / "gebiet.npy") > 0
    s0, z0 = (ALT_REGION[0] - ab.REGION[0]) // g, (ab.REGION[3] - ALT_REGION[3]) // g
    frueher = np.zeros_like(ganz)
    # der letzte Streifen des alten Rasters war keine volle Zelle breit
    h, b = (ALT_REGION[3] - ALT_REGION[1]) // g, (ALT_REGION[2] - ALT_REGION[0]) // g
    frueher[z0:z0 + h, s0:s0 + b] = a[:h, :b]
    ost = ab.REGION[0] + (np.arange(ganz.shape[1]) + 0.5) * g
    nord = ab.REGION[3] - (np.arange(ganz.shape[0]) + 0.5) * g
    lat, lon = laea.von_3035(*np.meshgrid(ost, nord))
    m = 0.005
    frueher &= (lat > ALT_RAHMEN[0] + m) & (lon > ALT_RAHMEN[1] + m) & (lat < ALT_RAHMEN[2] - m) & (lon < ALT_RAHMEN[3] - m)
    return np.where(ganz, np.where(frueher, 2, 1), 0).astype(np.uint8)


def main():
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("alt", type=Path)
    p.add_argument("neu", type=Path)
    p.add_argument("--gelaende", type=Path, default=Path.home() / "archiv/gelaende")
    a = p.parse_args()
    alt, neu = a.alt.resolve(), a.neu.resolve()
    streifen = neu / "streifen"
    (streifen / "teil").mkdir(parents=True, exist_ok=True)
    (neu / "teil").mkdir(exist_ok=True)
    ab.raster(a.gelaende, neu)
    if not (neu / "relais.json").exists():
        shutil.copy(alt / "relais.json", neu / "relais.json")
        np.save(streifen / "gebiet.npy", gebiet(alt, neu))
        (streifen / "hoehen.npy").symlink_to(neu / "hoehen.npy")
    subprocess.run(["cargo", "build", "--release", "--quiet"], cwd=ab.KERN, check=True)
    liste = json.loads((neu / "relais.json").read_text())
    for art in ("unten", "dach"):
        (streifen / "liste.tsv").write_text("".join("\t".join(map(str, (
            f"{nr:03d}_{art}", x["lat"], x["lon"], x["antenne"] or ab.RELAIS_M, x["kanaele"][0]["frequency_tx"],
            ab.RADIUS[x["band"]], ab.NUTZER_M[art], ALT_RADIUS[x["band"]]))) + "\n" for nr, x in enumerate(liste)))
        subprocess.run([ab.KERN / "target/release/abdeckung", streifen, str(ab.STUFE[art]), str(ab.REGION[0]), str(ab.REGION[3]),
                        str(ab.PX), str(ab.GROB * ab.PX)], check=True)
    for f in sorted((alt / "teil").glob("*.abd")):
        if not (neu / "teil" / f.name).exists():
            zusammen(np.fromfile(f, SATZ), np.fromfile(streifen / "teil" / f.name, SATZ)).tofile(neu / "neu.tmp")
            (neu / "neu.tmp").rename(neu / "teil" / f.name)
    print("vereint", len(list((neu / "teil").glob("*.abd"))), flush=True)


if __name__ == "__main__":
    main()
