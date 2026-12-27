"""Umrechnung WGS84/ETRS89 (Breite, Länge) nach EPSG:3035 (LAEA Europa), ellipsoidisch, vektorisiert."""
from __future__ import annotations

import numpy as np

_A, _F = 6378137.0, 1 / 298.257222101
_E = np.sqrt(2 * _F - _F * _F)
_LAT0, _LON0, _FE, _FN = np.radians(52.0), np.radians(10.0), 4321000.0, 3210000.0


def _q(phi):
    s = np.sin(phi)
    return (1 - _E**2) * (s / (1 - _E**2 * s * s) - np.log((1 - _E * s) / (1 + _E * s)) / (2 * _E))


_QP = _q(np.pi / 2)
_RQ = _A * np.sqrt(_QP / 2)
_B0 = np.arcsin(_q(_LAT0) / _QP)
_D = _A * np.cos(_LAT0) / np.sqrt(1 - _E**2 * np.sin(_LAT0) ** 2) / (_RQ * np.cos(_B0))


def nach_3035(lat, lon):
    """(Ost, Nord) in Metern."""
    b = np.arcsin(_q(np.radians(lat)) / _QP)
    dl = np.radians(lon) - _LON0
    k = _RQ * np.sqrt(2 / (1 + np.sin(_B0) * np.sin(b) + np.cos(_B0) * np.cos(b) * np.cos(dl)))
    return (_FE + k * _D * np.cos(b) * np.sin(dl),
            _FN + k / _D * (np.cos(_B0) * np.sin(b) - np.sin(_B0) * np.cos(b) * np.cos(dl)))


def von_3035(ost, nord):
    """Umkehrung: (Breite, Länge) in Grad."""
    x, y = (np.asarray(ost, float) - _FE) / _D, (np.asarray(nord, float) - _FN) * _D
    rho = np.maximum(np.hypot(x, y), 1e-9)
    c = 2 * np.arcsin(rho / (2 * _RQ))
    b = np.arcsin(np.cos(c) * np.sin(_B0) + y * np.sin(c) * np.cos(_B0) / rho)
    lon = _LON0 + np.arctan2(x * np.sin(c), rho * np.cos(_B0) * np.cos(c) - y * np.sin(_B0) * np.sin(c))
    e2, e4, e6 = _E**2, _E**4, _E**6
    lat = (b + (e2 / 3 + 31 * e4 / 180 + 517 * e6 / 5040) * np.sin(2 * b)
           + (23 * e4 / 360 + 251 * e6 / 3780) * np.sin(4 * b) + 761 * e6 / 45360 * np.sin(6 * b))
    return np.degrees(lat), np.degrees(lon)
