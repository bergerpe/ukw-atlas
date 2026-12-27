"""(Big)TIFF über HTTP-Teilanfragen lesen: nur Verzeichnisse und die gebrauchten Kacheln.

Für die Laserscan-Höhenraster des BEV (50-km-Kacheln, 1 m, bis 12 GB je Datei). Die verkleinerten
Stufen (Overviews) liegen am Dateiende. Wer nur 8 m braucht, lädt so einen Bruchteil.
Unterstützt: BigTIFF und klassisches TIFF, kachelweise Ablage, LZW (5) und DEFLATE (8),
Prädiktor 1, 2 (horizontal) und 3 (Gleitkomma), Datentypen float32/int16/uint8. LZW ist hier selbst
geschrieben (nur Standardbibliothek + numpy).
"""
from __future__ import annotations

import struct
import urllib.request
import zlib
from dataclasses import dataclass, field

import numpy as np

TYPEN = {1: ("B", 1), 2: ("s", 1), 3: ("H", 2), 4: ("I", 4), 5: ("II", 8), 6: ("b", 1), 7: ("B", 1),
         8: ("h", 2), 9: ("i", 4), 11: ("f", 4), 12: ("d", 8), 16: ("Q", 8), 17: ("q", 8), 18: ("Q", 8)}
DTYPE = {(3, 32): np.float32, (2, 16): np.int16, (1, 16): np.uint16, (1, 8): np.uint8, (3, 64): np.float64}


class Quelle:
    """Byte-Zugriff auf eine URL (Teilanfragen) oder eine lokale Datei."""

    def __init__(self, ort: str):
        self.ort = ort
        self.geladen = 0

    def lies(self, start: int, laenge: int) -> bytes:
        self.geladen += laenge
        if not self.ort.startswith("http"):
            with open(self.ort, "rb") as f:
                f.seek(start)
                return f.read(laenge)
        req = urllib.request.Request(self.ort, headers={"Range": f"bytes={start}-{start + laenge - 1}",
                                                        "User-Agent": "kartenwerkzeug/1.0"})
        with urllib.request.urlopen(req, timeout=120) as r:
            if r.status != 206:
                raise IOError(f"Server liefert keine Teilanfrage (HTTP {r.status})")
            return r.read()


@dataclass
class Seite:
    breite: int
    hoehe: int
    kachel_b: int
    kachel_h: int
    kompression: int
    praediktor: int
    dtype: type
    offsets: list = field(repr=False)
    laengen: list = field(repr=False)
    tags: dict = field(repr=False)


def _werte(q: Quelle, bo: str, typ: int, n: int, inline: bytes, big: bool):
    fmt, size = TYPEN[typ]
    gesamt = size * n
    platz = 8 if big else 4
    if gesamt <= platz:
        roh = inline[:gesamt]
    else:
        off = struct.unpack(bo + ("Q" if big else "I"), inline[:platz])[0]
        roh = q.lies(off, gesamt)
    if typ == 2:
        return roh.rstrip(b"\0").decode("latin-1")
    werte = struct.unpack(bo + fmt[0] * (n * len(fmt)), roh)
    return list(werte)


def seiten(q: Quelle) -> list[Seite]:
    kopf = q.lies(0, 16)
    bo = "<" if kopf[:2] == b"II" else ">"
    big = struct.unpack(bo + "H", kopf[2:4])[0] == 43
    off = struct.unpack(bo + "Q", kopf[8:16])[0] if big else struct.unpack(bo + "I", kopf[4:8])[0]
    out = []
    while off:
        if big:
            n = struct.unpack(bo + "Q", q.lies(off, 8))[0]
            eintrag, start = 20, off + 8
        else:
            n = struct.unpack(bo + "H", q.lies(off, 2))[0]
            eintrag, start = 12, off + 2
        roh = q.lies(start, n * eintrag + (8 if big else 4))
        tags = {}
        for i in range(n):
            e = roh[i * eintrag:(i + 1) * eintrag]
            if big:
                tag, typ, anz = struct.unpack(bo + "HHQ", e[:12])
                inline = e[12:20]
            else:
                tag, typ, anz = struct.unpack(bo + "HHI", e[:8])
                inline = e[8:12]
            if typ in TYPEN and tag in (256, 257, 259, 317, 322, 323, 324, 325, 339, 258, 33550, 33922, 42113):
                tags[tag] = _werte(q, bo, typ, anz, inline, big)
        nxt = roh[n * eintrag:]
        off = struct.unpack(bo + ("Q" if big else "I"), nxt)[0]
        fmt = tags.get(339, [1])[0]
        bits = tags.get(258, [8])[0]
        out.append(Seite(tags[256][0], tags[257][0], tags[322][0], tags[323][0], tags.get(259, [1])[0],
                         tags.get(317, [1])[0], DTYPE[(fmt, bits)], tags[324], tags[325], tags))
    return out


def lzw(daten: bytes) -> bytes:
    """TIFF-LZW (MSB zuerst, 9–12 Bit, 'early change')."""
    tabelle = [bytes([i]) for i in range(256)] + [b"", b""]
    out = bytearray()
    bitpos, breite, vorher = 0, 9, None
    gesamt = len(daten) * 8
    while bitpos + breite <= gesamt:
        byte = bitpos >> 3
        stueck = int.from_bytes(daten[byte:byte + 3].ljust(3, b"\0"), "big")
        code = (stueck >> (24 - (bitpos & 7) - breite)) & ((1 << breite) - 1)
        bitpos += breite
        if code == 256:
            tabelle = tabelle[:258]
            breite, vorher = 9, None
            continue
        if code == 257:
            break
        if vorher is None:
            eintrag = tabelle[code]
        elif code < len(tabelle):
            eintrag = tabelle[code]
            tabelle.append(vorher + eintrag[:1])
        else:
            eintrag = vorher + vorher[:1]
            tabelle.append(eintrag)
        out += eintrag
        vorher = eintrag
        if len(tabelle) + 1 >= (1 << breite) and breite < 12:
            breite += 1
    return bytes(out)


def kachel(q: Quelle, s: Seite, i: int) -> np.ndarray:
    n = s.laengen[i]
    leer = np.full((s.kachel_h, s.kachel_b), np.nan if s.dtype in (np.float32, np.float64) else 0, s.dtype)
    if n == 0:
        return leer
    roh = q.lies(s.offsets[i], n)
    if s.kompression == 5:
        roh = lzw(roh)
    elif s.kompression in (8, 32946):
        roh = zlib.decompress(roh)
    elif s.kompression != 1:
        raise ValueError(f"Kompression {s.kompression} nicht unterstützt")
    if s.praediktor == 3:
        # Gleitkomma-Prädiktor: Byte-Differenzen je Zeile, Bytes als Ebenen (höchstwertiges zuerst)
        groesse = np.dtype(s.dtype).itemsize
        b = np.frombuffer(roh, np.uint8)[: s.kachel_h * s.kachel_b * groesse].reshape(s.kachel_h, groesse * s.kachel_b)
        b = np.cumsum(b, axis=1, dtype=np.uint8)
        return b.reshape(s.kachel_h, groesse, s.kachel_b).transpose(0, 2, 1).copy().view(
            np.dtype(s.dtype).newbyteorder(">"))[..., 0].astype(s.dtype)
    a = np.frombuffer(roh, np.dtype(s.dtype).newbyteorder("<"))[: s.kachel_h * s.kachel_b].reshape(s.kachel_h, s.kachel_b)
    if s.praediktor == 2:
        a = np.cumsum(a, axis=1, dtype=a.dtype)
    elif s.praediktor not in (1, None):
        raise ValueError(f"Prädiktor {s.praediktor} nicht unterstützt")
    return a


def ganze_seite(q: Quelle, s: Seite) -> np.ndarray:
    nx = -(-s.breite // s.kachel_b)
    ny = -(-s.hoehe // s.kachel_h)
    out = np.empty((ny * s.kachel_h, nx * s.kachel_b), s.dtype)
    for i in range(nx * ny):
        y, x = divmod(i, nx)
        out[y * s.kachel_h:(y + 1) * s.kachel_h, x * s.kachel_b:(x + 1) * s.kachel_b] = kachel(q, s, i)
    return out[: s.hoehe, : s.breite]


if __name__ == "__main__":
    import sys
    q = Quelle(sys.argv[1])
    for k, s in enumerate(seiten(q)):
        print(k, s.breite, s.hoehe, s.kachel_b, s.kompression, s.praediktor, s.dtype.__name__, len(s.offsets),
              f"{sum(s.laengen) / 1e6:.0f} MB")
    print(f"geladen: {q.geladen / 1e6:.1f} MB", file=sys.stderr)
