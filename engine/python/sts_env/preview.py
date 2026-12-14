"""The preview's spec (``PREVIEW``): the S tokens' contract as the Rust side exports it
(``sts_env::preview::spec_value``; docs/research/2026-10-31-s-build-brief.md §A), parsed once at import. Python
reads the names here and never copies them: the ``preview`` array's columns, the 33 kinds in enum order and their
priority groups, the subject types, the flag bits, the sub-enums of the slots, the pool tally's columns and the
selection facts' layout.

::

    from sts_env import PREVIEW
    PREVIEW["p_max"], PREVIEW["pcols"], PREVIEW["s_max"]      # 640, 14, 16
    PREVIEW["columns"]                                          # ["action", "kind", ...]
    KIND["HP"], COL["new"], SUBJ["CREATURE"], FLAG["VARIES"]   # the codes by name
    PREVIEW["enums"]["moved_to"]                               # the sub-enums' names in code order
    PREVIEW["tally"]                                            # the pool tally's column names
    det_seeds(ring["hashes"][t, envs], k)                       # the k worlds' determinization seeds per root
"""

from __future__ import annotations

import json

import numpy as np

from . import _native

PREVIEW: dict = json.loads(_native.preview_spec())

#: Kind codes by name (the enum's order).
KIND: dict[str, int] = {k: i for i, k in enumerate(PREVIEW["kinds"])}
#: Column indices by name.
COL: dict[str, int] = {c: i for i, c in enumerate(PREVIEW["columns"])}
#: Subject type codes by name.
SUBJ: dict[str, int] = {s: i for i, s in enumerate(PREVIEW["subj_types"])}
#: Flag bits by name.
FLAG: dict[str, int] = {f: 1 << i for i, f in enumerate(PREVIEW["flags"])}
#: The pool tally's column indices by name.
TALLY: dict[str, int] = {t: i for i, t in enumerate(PREVIEW["tally"])}
#: The selection facts' indices by name.
SEL: dict[str, int] = {s: i for i, s in enumerate(PREVIEW["select_meta"])}


def enum_code(name: str, value: str) -> int:
    """The code of ``value`` in the sub-enum ``name`` (``PREVIEW["enums"]``)."""
    return PREVIEW["enums"][name].index(value)


#: The world stride of the determinization seeds (the golden ratio, odd; the search's ``WORLD_STRIDE``).
GOLDEN = np.uint64(0x9E3779B97F4A7C15)
#: The tables the row hash covers (``schema.rs``: ``HASHED_TABLES``; 16 from schema 1.23, 17 since 2.0 (``orbs``), 18
#: since 2.1, whose ``intents`` is the last of them; ``test_preview.py`` checks it against the schema's table list).
HASHED_TABLES = 18


def splitmix64(x: np.ndarray) -> np.ndarray:
    """splitmix64 over a uint64 array (``sts_env.splitmix64`` is the scalar twin): the increment, then the mixer."""
    x = np.asarray(x, dtype=np.uint64).copy()
    x += GOLDEN
    x ^= x >> np.uint64(30)
    x *= np.uint64(0xBF58476D1CE4E5B9)
    x ^= x >> np.uint64(27)
    x *= np.uint64(0x94D049BB133111EB)
    x ^= x >> np.uint64(31)
    return x


def det_seeds(hashes: np.ndarray, k: int) -> np.ndarray:
    """The ``k`` worlds' determinization seeds ``uint64 [B, k]`` of root rows from their ``hashes`` table (``[B, 24, 2]``
    int32: per public table its 64-bit hash as two halves, `schema.rs` 1.23): the tables' hashes folded with splitmix64
    (``acc = splitmix64(acc ^ word)`` over the hashed tables), then one seed per world (``splitmix64(acc + (w + 1) x
    GOLDEN)``). A public function of the row: identical public rows give identical seeds, so identical rows get identical
    S (the user's ruling, 2026-10-31)."""
    h = np.asarray(hashes)
    if h.ndim != 3 or h.shape[2] != 2:
        raise ValueError(f"hashes must be [B, rows, 2], not {h.shape}")
    lo = h[:, :HASHED_TABLES, 0].astype(np.int64).astype(np.uint64) & np.uint64(0xFFFFFFFF)
    hi = h[:, :HASHED_TABLES, 1].astype(np.int64).astype(np.uint64) & np.uint64(0xFFFFFFFF)
    words = lo | (hi << np.uint64(32))
    acc = np.zeros(h.shape[0], dtype=np.uint64)
    for i in range(words.shape[1]):
        acc = splitmix64(acc ^ words[:, i])
    w = (np.arange(1, k + 1, dtype=np.uint64) * GOLDEN)[None, :]
    return splitmix64(acc[:, None] + w)
