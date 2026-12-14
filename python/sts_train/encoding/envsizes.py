"""The env's derived tables on the host (schema 1.23: ``counts`` and ``hashes``, crates/sts-env/src/derive.rs; the
trainer's ``--search-sizes env``): a leaf pass's sizes and identical-row groups from the block the search already
holds, in numpy, instead of a compiled set-up on the device and one host sync per pass (`graphs.StaticRunner.
_from_host`; docs/research/2026-10-17-graph-keys.md §4).

**The sizes** (`HostSizes`): the token counts per variable type are the env's columns (the featurizer's `exists`
rules, which the env applies row by row: ``monster``, ``intent`` (schema 2.1; read for a network whose INTENT gate is open alone),
``card``, ``power``, ``relic``, ``potion``, ``orb`` (schema 2.0), ``option``,
``room`` or ``mapnode``/``mapnode_map`` by the encoding's switches, ``action``), a row's tokens their sum plus the fixed types; the
per-option cross-attention block's counts (``--xattn``, `xattn.counts`) come from the env's per-row bounds tightened
by the block's kinds (``xrows`` anded with ``scalars.decision_kind`` in the list; every other bound is 0 off a
candidate row, so the and is a multiply) and scaled by its statistics (XY: (``xopt`` + ``xbase``) x min(``xenc``,
``max_enc``) + ``xfight``, times the Y tokens per encounter; XTOK: the row's tokens): the device's counts but XUNIT,
which the env bounds from above (the unit library deduplicates its units across the batch, which no per-row count
can). The device set-up's
widths reduce by their maximum, the counts by their sum, as `graphs.size_parts` does. The deck evaluator's units
(``--gauntlet``) have no env column: the runner keeps the device set-up then.

**The groups** (`groups`): a row's key is its tables' env hashes folded in the agent's table order (`row_keys`:
`mix` over the 64-bit values, as the env folds its lanes), ``np.unique`` the equality classes. The device set-up
verified each group's rows byte for byte against a hash collision; here the key is 64 bits over a chunk of at most
``--search-chunk`` rows (8,192: about 2e-12 per pass that two distinct rows share a key, 1e-4 over a 1e8-pass run;
a collision would give one leaf its representative's value, never garbage), so the check is dropped and ``ok`` is
always True.

**The hash** (`table_hash`): the reference of the env's `derive::table_hash`, vectorized over rows: a table's bytes
(little-endian, as the ring stores them) in 32-byte chunks of four 8-byte words, one per lane; lane ``l`` of table
``t`` starts at ``finalize(K1 * (4 t + l + 1))`` and folds a word by ``h = (h ^ w) * K2; h ^= h >> 29`` (mod 2^64); the
last chunk zero-padded; the lanes folded into lane 0 by the same step, the byte count xored in, splitmix64's
finalizer last. ``hashes`` row ``i`` is table ``i``'s (the schema's ``obs_tables`` order) as ``(lo, hi)`` int32 halves
(`stored`). `tests/test_row_counts.py` checks rows against the env and pins fixed vectors on both sides."""

from __future__ import annotations

import numpy as np

K1 = np.uint64(0x9E3779B97F4A7C15)
K2 = np.uint64(0xBF58476D1CE4E5B9)
K3 = np.uint64(0x94D049BB133111EB)
LANES, CHUNK = 4, 32
# The counts table's columns (schema 1.23, `cn` in schema.rs), by name; the token types' columns by the featurizer's
# names, the block's by `xattn.NAMES` (XTOK and XY recomputed here).
TOKEN_COLUMNS = {"MONSTER": "monster", "INTENT": "intent", "CARD": "card", "POWER": "power", "RELIC": "relic", "POTION": "potion",
                 "ORB": "orb", "OPTION": "option", "ROOM": "room", "ACTION": "action"}
BOUND_COLUMNS = {"XROWS": "xrows", "XUNIT": "xunit", "XOPT": "xopt", "XBASE": "xbase", "XWCARD": "xwcard", "XWRELIC": "xwrelic"}
AUX_TABLES = ("counts", "hashes")
# The groups' byte check in the native call (`HostSizes.sizes`): 0 none, 1 serial, 2 parallel (rayon's global pool). Off:
# the check reads every copy's bytes (~10 KB), 4-6 ms a pass of 8,192 rows serially or over a loaded box's global
# pool (measured on xxxxxx), more than the set-up it replaces; a collision is ~2e-12 per such pass (64-bit keys over
# 8,192 rows), gives one leaf its representative's value, and the pass runs on. Tests use 1 and 2.
VERIFY = 0

_U = np.uint64


def finalize(z: np.ndarray) -> np.ndarray:
    """splitmix64's finalizer (uint64 arrays: numpy's integer arithmetic wraps)."""
    z = (z ^ (z >> _U(30))) * K2
    z = (z ^ (z >> _U(27))) * K3
    return z ^ (z >> _U(31))


def mix(h: np.ndarray, w: np.ndarray) -> np.ndarray:
    """One lane's step: the word folded in."""
    h = (h ^ w) * K2
    return h ^ (h >> _U(29))


def lane_seeds(table: int) -> np.ndarray:
    """``[LANES]``: the lanes' starts for table ``table``."""
    return finalize(K1 * np.arange(table * LANES + 1, table * LANES + LANES + 1, dtype=np.uint64))


def table_hash(rows: np.ndarray, table: int) -> np.ndarray:
    """``[B]`` uint64: the env's hash of each row of ``rows [B, ...]`` (an integer array: its bytes, little-endian) as
    table ``table``'s (the index in the schema's ``obs_tables``)."""
    rows = np.ascontiguousarray(rows)
    if rows.dtype.byteorder not in ("=", "|", "<"):
        rows = rows.astype(rows.dtype.newbyteorder("<"))
    B = rows.shape[0]
    b = rows.reshape(B, -1).view(np.uint8)
    nbytes = b.shape[1]
    pad = -nbytes % CHUNK
    if pad:
        b = np.concatenate([b, np.zeros((B, pad), np.uint8)], 1)
    words = np.ascontiguousarray(b).view(np.uint64).reshape(B, -1, LANES)
    h = np.broadcast_to(lane_seeds(table), (B, LANES)).copy()
    for j in range(words.shape[1]):
        h = mix(h, words[:, j, :])
    out = h[:, 0]
    for l in range(1, LANES):
        out = mix(out, h[:, l])
    return finalize(out ^ _U(nbytes))


def table_hash_bytes(data: bytes, table: int) -> int:
    """`table_hash` of one byte string (the pinned vectors)."""
    return int(table_hash(np.frombuffer(data, np.uint8).reshape(1, -1), table)[0]) if data else int(table_hash(np.zeros((1, 0), np.uint8), table)[0])


def stored(hashes: np.ndarray) -> np.ndarray:
    """``[B, rows]`` uint64: the env's ``hashes`` table (``[B, rows, 2]`` int32: lo, hi) as 64-bit values."""
    h = np.asarray(hashes)
    lo = h[..., 0].astype(np.int64).astype(np.uint64) & _U(0xFFFFFFFF)
    hi = h[..., 1].astype(np.int64).astype(np.uint64) & _U(0xFFFFFFFF)
    return (hi << _U(32)) | lo


def row_keys(hashes: np.ndarray, tables: list[int]) -> np.ndarray:
    """``[B]`` uint64: one key per row from the tables ``tables`` (indices into the ``hashes`` rows, in the agent's
    table order), folded by `mix`."""
    h = stored(hashes)
    key = h[:, tables[0]].copy()
    for t in tables[1:]:
        key = mix(key, h[:, t])
    return key


def groups(keys: np.ndarray):
    """The rows' equality classes by key: ``(rep [B], is_rep [B], distinct, order [B], inv [B])`` as `graphs.row_groups`
    and `graphs.group_order` give them (a group's first row in batch order its representative; ``order`` the
    representatives in batch order then the copies in batch order; ``inv`` each row's place among the
    representatives)."""
    B = keys.shape[0]
    _, first, inverse = np.unique(keys, return_index=True, return_inverse=True)
    inverse = inverse.reshape(-1)
    rep = first[inverse]
    idx = np.arange(B)
    is_rep = rep == idx
    rank = np.empty(len(first), np.int64)
    rank[np.argsort(first, kind="stable")] = np.arange(len(first))
    inv = rank[inverse]
    order = np.concatenate([idx[is_rep], idx[~is_rep]])
    return rep, is_rep, int(len(first)), order, inv


class HostSizes:
    """A featurizer's pass sizes from the env's ``counts`` table (module docs). ``feat``: the agent's `Featurizer`
    (its switches, columns and enums; its cross-attention config when the block is on)."""

    def __init__(self, feat, schema_cols: dict[str, int]):
        self.feat = feat
        self.col = dict(schema_cols)  # the counts table's columns by name
        cfg = feat.cfg
        # (ORB: draft 16, schema 2.0's `counts.orb`; INTENT: draft 17, schema 2.1's `counts.intent`, counted for a featurizer
        # that builds the tokens alone: `Featurizer.intents`, an open INTENT gate's)
        names = ["MONSTER"] + (["INTENT"] if feat.intents else []) + ["CARD", "POWER", "RELIC", "POTION", "ORB"]
        cols = [self.col[TOKEN_COLUMNS[n]] for n in names]
        if cfg.meta:
            names.append("OPTION")
            cols.append(self.col["option"])
            if cfg.paths:
                names.append("ROOM")
                cols.append(self.col["room"])
            else:
                names.append("MAPNODE")
                cols.append(self.col["mapnode_map" if cfg.map_tokens == "map" else "mapnode"])
        names.append("ACTION")
        cols.append(self.col["action"])
        self.types = names  # the variable token types, in the featurizer's `exists` order
        self.type_cols = np.asarray(cols, np.int64)
        self.fixed = len(feat.fixed_types)
        xc = feat.xattn_cfg
        self.xc = xc
        self.kind_codes = None
        if xc is not None:
            self.kind_codes = np.asarray([feat.enum["decision_kind"][k] for k in xc.kinds], np.int64)
            self.bound_cols = {n: self.col[c] for n, c in BOUND_COLUMNS.items()}
            self.xfight = self.col["xfight"]
            self.xenc = self.col["xenc"]
            self.col_kind = feat.col["scalars"]["decision_kind"]
        self.col_turn = feat.col["scalars"]["turn"]

    @property
    def names(self) -> list[str]:
        """The counts' names, in the device set-up's order (the key's)."""
        from . import xattn

        return self.types + (list(xattn.NAMES) if self.xc is not None else [])

    @property
    def name_cols(self) -> list[tuple[str, int]]:
        """Each name with its ``counts`` column (the block's XY and XTOK columns hold the env's nominal values; the
        native call recomputes them before reducing)."""
        from . import xattn

        cols = list(zip(self.types, self.type_cols.tolist()))
        if self.xc is not None:
            raw = {**BOUND_COLUMNS, "XY": "xy", "XTOK": "xtok"}
            cols += [(n, self.col[raw[n]]) for n in xattn.NAMES]
        return cols

    def sizes(self, counts: np.ndarray, hashes: np.ndarray, scalars: np.ndarray, verify: list, tables: list[int], routed: bool,
              groups: bool, check: int | None = None):
        """The pass's numbers in one native call (`sts_env._native.row_sizes`, crates/sts-env/src/sizes.rs: the derived
        counts tightened and reduced, the tokens, the groups verified byte for byte over ``verify`` (``check``: 0 not at
        all, 1 serially, 2 over rayon's global pool; `VERIFY` when None), the combat rows):
        ``(total, totals, lengths [B] int64, distinct, split, out)`` as `graphs.StaticRunner._read_sizes` shapes the
        first five (``distinct`` None without ``groups``, ``split`` None without ``routed``), ``out`` the call's dict
        (``order``, ``inv``, ``on``, ...)."""
        from sts_env._native import row_sizes

        from . import xattn

        if check is None:
            check = VERIFY
        xc = self.xc
        out = row_sizes(counts, hashes, scalars, verify, tables, self.type_cols.tolist(), self.fixed,
                        [] if xc is None else self.kind_codes.tolist(), 0 if xc is None else xc.max_enc,
                        1 if xc is None else xc.per_encounter, routed, groups, check)
        sums, maxes, rows, tokens = out["sums"], out["maxes"], out["rows"], out["tokens"]
        cols = self.name_cols
        widths = set(xattn.WIDTHS)

        def tot(s: int) -> dict[str, int]:
            m, u = maxes[s], sums[s]
            return {n: int(m[c] if n in widths else u[c]) for n, c in cols}

        total, totals = int(tokens[0]), tot(0)
        distinct = (int(out["distinct"]), bool(out["ok"]), int(tokens[1]), tot(1)) if groups else None
        split = None
        if routed:
            split = ((int(rows[2]), int(tokens[2]), tot(2)), (int(rows[3]), int(tokens[3]), tot(3)) if groups else None)
        return total, totals, out["lengths"], distinct, split, out

    def counts(self, counts: np.ndarray, scalars: np.ndarray) -> tuple[np.ndarray, dict[str, np.ndarray]]:
        """``(lengths [B], {name: [B]})`` int64 from the rows' ``counts [B, 32]`` and ``scalars [B, 64]``."""
        from . import xattn

        c = counts.astype(np.int64, copy=False)
        tok = c[:, self.type_cols]
        lengths = tok.sum(1) + self.fixed
        out = dict(zip(self.types, tok.T))
        xc = self.xc
        if xc is not None:
            kind = scalars[:, self.col_kind].astype(np.int64, copy=False)
            cand = (c[:, self.bound_cols["XROWS"]] != 0) & np.isin(kind, self.kind_codes)
            on = cand.astype(np.int64)
            b = {n: on * c[:, k] for n, k in self.bound_cols.items() if n != "XROWS"}
            enc = np.minimum(c[:, self.xenc], xc.max_enc)
            xy = on * ((c[:, self.bound_cols["XOPT"]] + c[:, self.bound_cols["XBASE"]]) * enc + c[:, self.xfight]) * xc.per_encounter
            for n in xattn.NAMES:
                if n == "XROWS":
                    out[n] = on
                elif n == "XY":
                    out[n] = xy
                elif n == "XTOK":
                    out[n] = on * lengths
                else:
                    out[n] = b[n]
        return lengths, out

    def totals(self, lengths: np.ndarray, counts: dict[str, np.ndarray], sel: np.ndarray | None = None) -> tuple[int, dict[str, int]]:
        """``(tokens, {name: total})`` of the rows ``sel`` (all when None): the sums, a width's maximum (`xattn.reduce`)."""
        from . import xattn

        tot = {}
        for n, v in counts.items():
            x = v if sel is None else v[sel]
            tot[n] = int(x.max(initial=0)) if n in xattn.WIDTHS else int(x.sum())
        return int((lengths if sel is None else lengths[sel]).sum()), tot
