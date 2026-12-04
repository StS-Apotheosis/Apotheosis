"""The observation schema (DESIGN §7.4, §8), parsed from the native ``schema()`` JSON.

Every table has a per-env ``shape``, a numpy ``dtype`` and a typed column list naming its
last axis (``kind`` is ``id``/``int``/``bool``/``enum``/``bits``/``reserved``). Models should
be written against this description, never against hard-coded offsets, so columns can be
appended under ``schema_version`` without breaking them.
"""

from __future__ import annotations

import json
from dataclasses import dataclass, field
from typing import Any

import numpy as np


@dataclass(frozen=True)
class Column:
    name: str
    kind: str
    offset: int
    size: int | None = None  # vocabulary / enum size for id and enum columns
    vocab: str | None = None
    enum: str | None = None


@dataclass(frozen=True)
class Table:
    name: str
    shape: tuple[int, ...]  # per env (whole table for static tables)
    dtype: np.dtype
    role: str  # obs | ring | final | static
    columns: tuple[Column, ...] = field(default=())

    @property
    def nbytes(self) -> int:
        return int(np.prod(self.shape, dtype=np.int64)) * self.dtype.itemsize

    def col(self, name: str) -> int:
        """Offset of column ``name`` in the last axis."""
        for c in self.columns:
            if c.name == name:
                return c.offset
        raise KeyError(f"table {self.name!r} has no column {name!r}")

    def cols_of_kind(self, kind: str) -> list[Column]:
        return [c for c in self.columns if c.kind == kind]


def static_digest(tables: dict[str, np.ndarray], schema: "Schema") -> str:
    """FNV-1a 64 over the static tables in schema order, every row, little-endian int16 values:
    the ``static_digest`` the native schema reports (crates/sts-env/src/schema.rs). (From the
    multi-character port's start to schema 2.0 the rows past the pre-port ids were read as zero;
    the switch ended that rule.)"""
    h = 0xCBF29CE484222325
    for name, t in schema.static_tables.items():
        a = np.array(tables[name], dtype="<i2").reshape(t.shape[0], -1)
        for b in a.tobytes():
            h = ((h ^ b) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return f"{h:016x}"


def _table(d: dict[str, Any]) -> Table:
    cols = tuple(
        Column(
            name=c["name"],
            kind=c["kind"],
            offset=c["offset"],
            size=c.get("size"),
            vocab=c.get("vocab"),
            enum=c.get("enum"),
        )
        for c in d["columns"]
    )
    return Table(d["name"], tuple(d["shape"]), np.dtype(d["dtype"]), d["role"], cols)


class Schema:
    """Parsed ``env.schema()``."""

    def __init__(self, raw: dict[str, Any] | str):
        if isinstance(raw, str):
            raw = json.loads(raw)
        self.raw: dict[str, Any] = raw
        self.version: tuple[int, int] = tuple(raw["schema_version"])  # type: ignore[assignment]
        self.version_i32: int = raw["schema_version_i32"]
        self.layout_version: int = raw["layout_version"]
        self.action_count: int = raw["action_count"]
        self.bytes_per_step: int = raw["bytes_per_step"]
        self.bytes_per_final_slot: int = raw["bytes_per_final_slot"]
        self.budget_bytes: int = raw["budget_bytes"]
        self.default_kf: int = raw["default_kf"]
        self.schema_hash: str = raw["schema_hash"]
        # FNV-1a 64 of the static tables (``env.static_tables()``), which ``schema_hash`` leaves
        # out; ``static_digest(env.static_tables(), schema)`` recomputes it.
        self.static_digest: str = raw["static_digest"]
        self.game: str = raw["game"]
        self.tables: dict[str, Table] = {t["name"]: _table(t) for t in raw["tables"]}
        self.static_tables: dict[str, Table] = {t["name"]: _table(t) for t in raw["static_tables"]}
        self.obs_tables: list[str] = list(raw["obs_tables"])
        self.ring_tables: list[str] = list(raw["ring_tables"])
        self.vocabs: dict[str, int] = dict(raw["vocabs"])
        self.enums: dict[str, list[str]] = {k: list(v["values"]) for k, v in raw["enums"].items()}
        self.enum_sizes: dict[str, int] = {k: v["size"] for k, v in raw["enums"].items()}

    def __getitem__(self, table: str) -> Table:
        return self.tables[table]

    def col(self, table: str, column: str) -> int:
        return self.tables[table].col(column)

    def code(self, enum: str, value: str) -> int:
        """Code of ``value`` in enum ``enum`` (e.g. ``code("outcome", "DEATH")``)."""
        return self.enums[enum].index(value)

    def alloc_ring(self, T: int, N: int) -> dict[str, np.ndarray]:
        """Zeroed ring buffers ``[T, N, ...]`` for every obs and ring table."""
        return {
            name: np.zeros((T, N, *self.tables[name].shape), dtype=self.tables[name].dtype)
            for name in self.obs_tables + self.ring_tables
        }

    def alloc_rows(self, R: int, tables=None) -> dict[str, np.ndarray]:
        """Zeroed rows ``[R, ...]`` for each obs table of ``tables`` (default: all), e.g. the output
        of ``replay_games``. Refuses a name that is not an obs table (a ring table such as ``events``
        included)."""
        bad = [t for t in tables or () if t not in self.obs_tables]
        if bad:
            raise ValueError(f"not observation tables: {bad} (have: {self.obs_tables})")
        return {
            name: np.zeros((R, *self.tables[name].shape), dtype=self.tables[name].dtype)
            for name in (self.obs_tables if tables is None else tables)
        }

    def alloc_final_pool(self, N: int, Kf: int) -> dict[str, np.ndarray]:
        """Zeroed final pool ``[N, Kf, ...]`` for every obs table, plus ``final_gen``."""
        d = {
            name: np.zeros((N, Kf, *self.tables[name].shape), dtype=self.tables[name].dtype)
            for name in self.obs_tables
        }
        d["final_gen"] = np.zeros((N, Kf), dtype=self.tables["final_gen"].dtype)
        return d
