#!/usr/bin/env python3
"""BEV-Laserscan-Höhenraster (ALS DTM = Gelände, DSM = Oberfläche) für ganz Österreich laden.

Die Originale haben 1 m und bis 12 GB je 50-km-Kachel. Geladen wird nur eine verkleinerte Stufe
aus der Datei (Standard: etwa 8 m), per HTTP-Teilanfrage. Ganz Österreich in 8 m: etwa 10 GB
Download. Ergebnis je Kachel und Modell: .npy (float32, Meter, NaN = keine Daten) und .json mit
Lage (EPSG:3035, linke obere Ecke, Pixelgröße).

Lizenz der Daten: CC BY 4.0, Quelle: BEV – Bundesamt für Eich- und Vermessungswesen.

    python3 gelaende/bev_als.py --ziel ~/archiv/gelaende/als --stand 20250915
"""
from __future__ import annotations

import argparse
import json
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fern_tiff as ft  # noqa: E402

URL = "https://data.bev.gv.at/download/ALS/{t}/{stand}/ALS_{t}_CRS3035RES50000mN{n}E{e}.tif"
# Österreich in EPSG:3035, großzügig: Nord 2.55–2.90 Mio, Ost 4.25–4.90 Mio
NORD = range(2550000, 2900000, 50000)
OST = range(4250000, 4900000, 50000)


def vorhanden(url: str) -> bool:
    req = urllib.request.Request(url, method="HEAD", headers={"User-Agent": "kartenwerkzeug/1.0"})
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
            return r.status == 200
    except urllib.error.HTTPError as e:
        if e.code == 404:
            return False
        raise


def lade(url: str, ziel: Path, pixel_soll: float) -> str:
    q = ft.Quelle(url)
    seiten = ft.seiten(q)
    voll = seiten[0]
    # Stufe, deren Pixelgröße am nächsten an pixel_soll liegt
    s = min(seiten, key=lambda p: abs(voll.breite / p.breite - pixel_soll))
    a = ft.ganze_seite(q, s)
    a[a < -9000] = np.nan
    np.save(ziel.with_suffix(".npy"), a.astype(np.float32))
    tie = voll.tags[33922]
    meta = {"crs": "EPSG:3035", "x0": tie[3] - 0.5, "y0": tie[4] + 0.5, "pixel": 50001 / s.breite,
            "shape": list(a.shape), "quelle": url, "lizenz": "CC BY 4.0, BEV"}
    ziel.with_suffix(".json").write_text(json.dumps(meta))
    return f"{a.shape[0]} px, {meta['pixel']:.2f} m, gültig {np.isfinite(a).mean():.0%}, {q.geladen / 1e6:.0f} MB"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--ziel", type=Path, required=True)
    ap.add_argument("--stand", default="20250915")
    ap.add_argument("--pixel", type=float, default=8.0)
    a = ap.parse_args()
    a.ziel.mkdir(parents=True, exist_ok=True)
    for n in NORD:
        for e in OST:
            for t in ("DTM", "DSM"):
                ziel = a.ziel / f"{t}_N{n}E{e}_{int(a.pixel)}m_{a.stand}"
                if ziel.with_suffix(".npy").exists():
                    continue
                url = URL.format(t=t, stand=a.stand, n=n, e=e)
                for versuch in range(3):
                    try:
                        if not vorhanden(url):
                            break
                        t0 = time.time()
                        info = lade(url, ziel, a.pixel)
                        print(f"{ziel.name}: {info}, {time.time() - t0:.0f} s", flush=True)
                        break
                    except (OSError, ValueError) as err:
                        print(f"{ziel.name}: Fehler {err}, Versuch {versuch + 1}", flush=True)
                        time.sleep(30)


if __name__ == "__main__":
    main()
