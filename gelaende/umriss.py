#!/usr/bin/env python3
"""Randlinien um Österreich für die App: Ende der Rechnung bei 50 km, Verlauf der Karte von 54 bis 60 km.

    umriss.py ORDNER ZIEL.json      liest ORDNER/land.npy, schreibt ZIEL.json, ORDNER/bedarf.npy und ORDNER/weite.npy (km zum Land)

ZIEL.json: {"rechnung": [[lon, lat], ...], "verlauf": [[[lon, lat], ...], ...]}, die Verlaufslinien von innen nach außen.
bedarf.npy: Gelände, das eine Strecke bis STRECKE_M zwischen zwei Punkten im 50-km-Gebiet berühren kann.
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import abdeckung as ab  # noqa: E402
import laea  # noqa: E402

RECHNUNG_KM, VERLAUF_KM = 50, np.linspace(54, 60, 13)
ZELLE_M, STRECKE_M = 960, 160000


def entfernung(land: np.ndarray, west: float, nord: float, zelle: float, fein: float) -> np.ndarray:
    """Abstand jeder groben Zelle zum Land in km (innen 0)."""
    innen = land[1:-1, 1:-1] & land[:-2, 1:-1] & land[2:, 1:-1] & land[1:-1, :-2] & land[1:-1, 2:]
    kante = land.copy()
    kante[1:-1, 1:-1] &= ~innen
    z, s = np.nonzero(kante)
    px, py = (west + (s + .5) * fein).astype(np.float32), (nord - (z + .5) * fein).astype(np.float32)
    k = int(zelle / fein)
    aus = np.zeros((land.shape[0] // k, land.shape[1] // k), np.float32)
    x = (west + (np.arange(aus.shape[1]) + .5) * zelle).astype(np.float32)
    for j in range(aus.shape[0]):
        y = np.float32(nord - (j + .5) * zelle)
        nah = np.abs(py - y) < 75000
        for i in range(0, len(x), 64):
            aus[j, i:i + 64] = np.sqrt(((x[i:i + 64, None] - px[nah]) ** 2 + (y - py[nah]) ** 2).min(1, initial=1e12))
    aus[land[k // 2::k, k // 2::k][:aus.shape[0], :aus.shape[1]]] = 0
    return aus / 1000


def hoehenlinie(d: np.ndarray, wert: float) -> np.ndarray:
    """Längste geschlossene Linie d = wert als (Spalte, Zeile) in Zellmitten, Marching Squares."""
    innen, nach = d < wert, {}

    def schnitt(a, b):
        t = (wert - d[a]) / (d[b] - d[a])
        return (a[1] + (b[1] - a[1]) * t, a[0] + (b[0] - a[0]) * t)
    misch = innen[:-1, :-1].astype(int) + innen[:-1, 1:] + innen[1:, 1:] + innen[1:, :-1]
    for z, s in zip(*np.nonzero((misch > 0) & (misch < 4))):
        e = [(z, s), (z, s + 1), (z + 1, s + 1), (z + 1, s)]
        rein, raus = [], []
        for a, b in zip(e, e[1:] + e[:1]):
            if innen[a] != innen[b]:
                (raus if innen[a] else rein).append(tuple(sorted((a, b))))
        for r, q in zip(rein, raus):
            nach[r] = q
    linien = []
    while nach:
        start, k = next(iter(nach.items()))
        linie = [start]
        del nach[start]
        while k != start and k in nach:
            linie.append(k)
            k = nach.pop(k)
        if k == start:
            linien.append(linie)
    return np.array([schnitt(*q) for q in max(linien, key=len)])


def vereinfacht(p: np.ndarray, tol: float) -> np.ndarray:
    """Douglas-Peucker auf einer geschlossenen Linie."""
    mitte = len(p) // 2
    behalten = np.zeros(len(p) + 1, bool)
    q = np.vstack([p, p[:1]])
    behalten[[0, mitte, len(p)]] = True
    stapel = [(0, mitte), (mitte, len(p))]
    while stapel:
        a, b = stapel.pop()
        if b - a < 2:
            continue
        v, w = q[b] - q[a], q[a + 1:b] - q[a]
        l = np.hypot(*v)
        ab_ = np.abs(v[0] * w[:, 1] - v[1] * w[:, 0]) / l if l else np.hypot(*w.T)
        i = int(ab_.argmax())
        if ab_[i] > tol:
            behalten[a + 1 + i] = True
            stapel += [(a, a + 1 + i), (a + 1 + i, b)]
    return q[behalten]


def bedarf(gebiet: np.ndarray, laenge: int) -> np.ndarray:
    """Zellen auf Strecken bis `laenge` Zellen, deren beide Enden im Gebiet liegen."""
    aus = gebiet.copy()
    h, b = gebiet.shape
    zz, ss = np.nonzero(~gebiet)
    for w in np.linspace(0, np.pi, 72, endpoint=False):
        dz, ds = np.sin(w), np.cos(w)
        weite = []
        for v in (1, -1):
            r = np.full(len(zz), np.inf)
            for t in range(1, laenge):
                z, s = np.round(zz + v * t * dz).astype(int), np.round(ss + v * t * ds).astype(int)
                gut = (z >= 0) & (z < h) & (s >= 0) & (s < b) & np.isinf(r)
                gut[gut] = gebiet[z[gut], s[gut]]
                r[gut] = t
            weite.append(r)
        t = weite[0] + weite[1] <= laenge
        aus[zz[t], ss[t]] = True
    return ab.aufweiten(aus, 2)


def main():
    ordner, ziel = Path(sys.argv[1]), Path(sys.argv[2])
    west, _, _, nord = ab.REGION
    d = entfernung(np.load(ordner / "land.npy"), west, nord, ZELLE_M, ab.GROB * ab.PX)

    def linie(km):
        p = hoehenlinie(d, km)
        m = vereinfacht(np.column_stack([west + (p[:, 0] + .5) * ZELLE_M, nord - (p[:, 1] + .5) * ZELLE_M]), 60)
        lat, lon = laea.von_3035(m[:, 0], m[:, 1])
        return [[round(float(x), 4), round(float(y), 4)] for x, y in zip(lon, lat)]
    aus = {"rechnung": linie(RECHNUNG_KM), "verlauf": [linie(k) for k in VERLAUF_KM]}
    ziel.write_text(json.dumps(aus, separators=(",", ":")) + "\n")
    g = d <= RECHNUNG_KM + 1
    b = bedarf(g, STRECKE_M // ZELLE_M)
    np.save(ordner / "bedarf.npy", b.astype(np.uint8))
    np.save(ordner / "weite.npy", d)
    print(f"Rechnung {len(aus['rechnung'])} Punkte, Gebiet {g.sum() * .9216:.0f} km², Gelände {b.sum() * .9216:.0f} km², am Rasterrand: "
          f"{bool(b[0].any() or b[-1].any() or b[:, 0].any() or b[:, -1].any())}")


if __name__ == "__main__":
    main()
