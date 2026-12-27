"""Höhen aus dem BEV-Laserscan (8 m), außerhalb Österreichs GLO-30 (Oberfläche mit Wald und Gebäuden)."""
from __future__ import annotations

import json
import re
from pathlib import Path

import numpy as np

import dem

KACHEL = 50000


class AlsHoehen:
    def __init__(self, als: Path, glo30: Path):
        self.glo = dem.Hoehen(glo30)
        self._dateien = {}
        for j in Path(als).glob("*.json"):
            t, n, e = re.match(r"(DTM|DSM)_N(\d+)E(\d+)_", j.name).groups()
            self._dateien[t, int(n), int(e)] = j
        self._offen = {}

    def _kachel(self, t: str, n: int, e: int):
        k = (t, n, e)
        if k not in self._offen:
            j = self._dateien.get(k)
            self._offen[k] = None if j is None else (
                np.load(j.with_suffix(".npy"), mmap_mode="r"), json.loads(j.read_text()))
        return self._offen[k]

    def _lies(self, t: str, ost, nord) -> np.ndarray:
        """Wert des nächstgelegenen 8-m-Pixels, NaN ohne Daten."""
        out = np.full(ost.shape, np.nan)
        e0 = (ost // KACHEL * KACHEL).astype(int)
        n0 = (nord // KACHEL * KACHEL).astype(int)
        for n, e in set(zip(n0.tolist(), e0.tolist())):
            k = self._kachel(t, n, e)
            if k is None:
                continue
            a, m = k
            i = (n0 == n) & (e0 == e)
            z = np.clip(((m["y0"] - nord[i]) / m["pixel"]).astype(int), 0, a.shape[0] - 1)
            s = np.clip(((ost[i] - m["x0"]) / m["pixel"]).astype(int), 0, a.shape[1] - 1)
            out[i] = a[z, s]
        return out
