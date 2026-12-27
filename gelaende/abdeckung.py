#!/usr/bin/env python3
"""Abdeckung aller österreichischen Sprachrelais (2 m, 70 cm) in etwa 50 m Auflösung, für die App.

Relaisdaten: ÖVSV, https://repeater.oevsv.at (CC BY 4.0), Dateien site.json und trx.json.
Bereitet Höhenraster, Gebiet und Relaisliste vor und startet den Rechenkern in Rust (kern/, abdeckung.rs).
Raster: Web-Mercator-Kacheln mit 256 x 256 Punkten, für Antennen in 1,5 m Höhe Stufe 11 (in Österreich etwa
51 m), für Dachantennen Stufe 10. Innerhalb Österreichs und bis 50 km jenseits der Grenze; gerechnet wird 1 km mehr, die App
schneidet genau (rand.json). Fertige Relais werden übersprungen, der Lauf lässt sich jederzeit fortsetzen.
"""
from __future__ import annotations

import argparse
import json
import subprocess
import sys
import time
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import als  # noqa: E402
import laea  # noqa: E402

KERN = Path(__file__).resolve().parent.parent / "kern"
STUFE = {"unten": 11, "dach": 10}               # Kachelstufe: etwa 51 m und 103 m
REGION = (4221000, 2531000, 4918920, 2955080)          # EPSG:3035 W S O N, rundum 64 km um Österreich
MOSAIK_M, NUTZER_M = 24, {"unten": 1.5, "dach": 10.0}
RELAIS_M = 10.0          # Antennenhöhe des Relais, wo die Datenbank keine nennt
PX, GROB = MOSAIK_M, 10
RADIUS = {"2m": 160000, "70cm": 160000}
RAND_M = 51000


def standorte(relais: Path) -> dict[str, dict]:
    """Relaisstandorte des ÖVSV, mit unseren Korrekturen (relais_korrektur.json)."""
    orte = {s["site_name"]: s for s in json.loads((relais / "site.json").read_text())}
    for name, neu in json.loads(Path(__file__).with_name("relais_korrektur.json").read_text()).items():
        if name in orte:
            orte[name] = {**orte[name], **neu}
    return orte


def mosaik(H: als.AlsHoehen, ziel: Path, e0, n0, e1, n1) -> None:
    """Zeile 0 im Norden. Dazu eine Maske, wo Laserscan vorliegt (= Österreich)."""
    nx, ny = (e1 - e0) // MOSAIK_M, (n1 - n0) // MOSAIK_M
    hoehe = np.lib.format.open_memmap(ziel, "w+", np.float32, (ny, nx))
    maske = np.lib.format.open_memmap(ziel.with_name("maske.npy"), "w+", bool, (ny, nx))
    ost = e0 + (np.arange(nx) + 0.5) * MOSAIK_M
    B = 512
    for z in range(0, ny, B):
        nord = n1 - (np.arange(z, min(z + B, ny)) + 0.5) * MOSAIK_M
        o, n = np.meshgrid(ost, nord)
        f = o.shape
        o, n = o.ravel(), n.ravel()
        teile = [H._lies("DTM", o + dx, n + dy) for dx in (-8, 0, 8) for dy in (-8, 0, 8)]
        g = np.mean(teile, axis=0)
        fehlt = np.isnan(g)
        if fehlt.any():
            g[fehlt] = np.nan_to_num(H.glo.hoehe(*laea.von_3035(o[fehlt], n[fehlt])), nan=0.0)
        hoehe[z:z + B], maske[z:z + B] = g.reshape(f), ~fehlt.reshape(f)
    hoehe.flush()
    maske.flush()


def aufweiten(m: np.ndarray, r: int) -> np.ndarray:
    """Maske kreisförmig um r Punkte vergrößern."""
    out = m.copy()
    for dy in range(-r, r + 1):
        b = int((r * r - dy * dy) ** 0.5)
        c = np.cumsum(np.pad(m, ((0, 0), (b + 1, b))), axis=1)
        zeile = c[:, 2 * b + 1:] > c[:, :-(2 * b + 1)]
        out[max(0, dy):m.shape[0] + min(0, dy)] |= zeile[max(0, -dy):m.shape[0] - max(0, dy)]
    return out


def raster(gelaende: Path, ziel: Path):
    """hoehen.npy (int16, 1/8 m) und gebiet.npy (Österreich mit Rand)."""
    if (ziel / "hoehen.npy").exists() and (ziel / "gebiet.npy").exists():
        return
    t = time.time()
    mosaik(als.AlsHoehen(gelaende / "als", gelaende / "glo30"), ziel / "mosaik.npy", *REGION)
    m = np.load(ziel / "mosaik.npy", mmap_mode="r")
    h = np.lib.format.open_memmap(ziel / "hoehen.npy", "w+", np.int16, m.shape)
    for z in range(0, m.shape[0], 512):
        h[z:z + 512] = np.clip(np.round(m[z:z + 512] * 8), -32000, 32000)
    h.flush()
    land = np.load(ziel / "maske.npy", mmap_mode="r")[GROB // 2::GROB, GROB // 2::GROB].copy()
    np.save(ziel / "land.npy", land)
    np.save(ziel / "gebiet.npy", aufweiten(land, int(RAND_M / (GROB * PX))).astype(np.uint8))
    (ziel / "mosaik.npy").unlink()
    (ziel / "maske.npy").unlink()
    print(f"Höhenraster {time.time() - t:.0f} s", flush=True)


def relaisliste(relais: Path) -> list[dict]:
    orte = standorte(relais)
    liste = {}
    for g in json.loads((relais / "trx.json").read_text()):
        if g["type_of_station"] != "repeater_voice" or g["status"] != "active" or g["band"] not in RADIUS:
            continue
        s = orte.get(g["site_name"])
        if not s or s["latitude"] is None:
            continue
        x = liste.setdefault((g["callsign"], g["site_name"], g["band"]), {
            "call": g["callsign"], "ort": g["site_name"], "band": g["band"], "lat": s["latitude"], "lon": s["longitude"],
            "hoehe": s["sea_level"], "antenne": None, "kanaele": []})
        x["antenne"] = x["antenne"] or g["antenna_heigth"]
        x["kanaele"].append({k: g[k] for k in ("frequency_tx", "frequency_rx", "ctcss_rx", "ctcss_tx", "fm", "dmr", "c4fm",
                                               "dstar", "tetra", "echolink", "cc") if g.get(k) not in (None, "", False)})
    return [liste[k] for k in sorted(liste)]


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--gelaende", type=Path, default=Path.home() / "archiv/gelaende")
    ap.add_argument("--ziel", type=Path, default=Path.home() / "archiv/gelaende/relais/oe")
    ap.add_argument("--calls", nargs="*", help="nur diese Relais")
    ap.add_argument("--art", nargs="+", default=["unten", "dach"], choices=["unten", "dach"])
    a = ap.parse_args()
    (a.ziel / "teil").mkdir(parents=True, exist_ok=True)
    raster(a.gelaende, a.ziel)
    liste = relaisliste(a.gelaende / "relais")
    (a.ziel / "relais.json").write_text(json.dumps(liste, ensure_ascii=False, indent=1))
    subprocess.run(["cargo", "build", "--release", "--quiet"], cwd=KERN, check=True)
    for art in a.art:
        zeilen = []
        for nr, x in enumerate(liste):
            if a.calls and x["call"] not in a.calls:
                continue
            zeilen.append("\t".join(map(str, (f"{nr:03d}_{art}", x["lat"], x["lon"], x["antenne"] or RELAIS_M,
                                              x["kanaele"][0]["frequency_tx"], RADIUS[x["band"]], NUTZER_M[art], 0))))
        (a.ziel / "liste.tsv").write_text("\n".join(zeilen) + "\n")
        print(f"{art}: {len(zeilen)} von {len(liste)} Relais", flush=True)
        subprocess.run([KERN / "target/release/abdeckung", a.ziel, str(STUFE[art]), str(REGION[0]), str(REGION[3]), str(PX), str(GROB * PX)],
                       check=True)


if __name__ == "__main__":
    main()
