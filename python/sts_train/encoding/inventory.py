"""The learned tables of the encoding spec (§8), derived from `spec_data.py`, and the row space
the featurizer indexes. Standard library only (the Mac runs it too).

A token is a sum of rows (spec §2.4). Every summand except the two fractions is a row of one
table: a categorical row, a flag row, or, for a number, the row ``N_k(v)`` of the key's value
table (``N_k(v)`` for every integer ``v`` in the key's knot range; the model computes those from
the key's knot table each forward pass). `RowSpace` lays all of them out in one index space with
row 0 the zero vector, so a token is a bag of row indices, and a missing feature is index 0.

Every function takes ``meta``: with it the inventory also holds draft 7's out-of-combat tables,
keys and flags (`spec_data.META_FEATURES`, the encoding config's ``meta`` switch); without it the
inventory is draft 6's to the row, so a combat checkpoint's tables keep their shapes. ``history``
(draft 8, on top of ``meta``) adds GLOBAL's five history keys (`spec_data.HISTORY_FEATURES`)
after draft 7's keys; without it the inventory is draft 7's to the row. ``acts`` (draft 9, on top
of any of them; schema 1.13) adds its categorical table ``E_act`` after every other table and its
number key ``power.card_upgrades`` after every other key (`spec_data.ACTS_FEATURES`; its POWER
card reuses ``E_card``); without it the inventory is the lower drafts' to the row. ``final``
(draft 10, on top of any of them; schema 1.16) adds flags alone, after every other flag (so after
every other row of the row space): GLOBAL's four and PLAYER's one, and with ``meta`` the MAPNODE
and OPTION ones (`spec_data.FINAL_FEATURES`); without it the inventory is the lower drafts' to the
row. ``paths`` (draft 11, on top of ``meta`` and ``final``; schema 1.19) adds the token type ROOM
after every other type (its row of ``E_type`` last), the table ``E_greenkey`` after every other
table, the path keys ``path.*`` after every other key and the flags ``room.burning`` and
``path.rest_none`` after every other flag (`spec_data.PATHS_FEATURES`; the ROOM token's four bag
maps are parameters of the encoder, outside the row space); without it the inventory is the lower
drafts' to the row. ``wing`` (on top of ``paths``; schema 1.20, Wing Boots) adds the table
``E_flights`` after every other table and the flag ``action.needs_wing`` after every other flag
(`spec_data.WING_FEATURES`); without it the inventory is draft 11's at schema 1.19 to the row.
``draw`` (draft 12, on top of any of them; schema 1.21) adds number keys alone, after every other
key: CARD's three draw odds (class O) and PLAYER's next-turn numbers (`spec_data.DRAW_FEATURES`);
without it the inventory is the lower drafts' to the row. ``gold`` (draft 13, on top of any of them;
schema 1.24) adds number keys alone, after every other key (draft 12's included): MONSTER's
``stolen_gold`` and ``gold_at_risk`` (class G, `spec_data.GOLD_FEATURES`); without it the inventory
is the lower drafts' to the row. ``s`` (draft 14, on top of ``paths``; no schema change) adds the token
type S after every other type (its row of ``E_type`` last, so the type codes stay contiguous: the reason
it needs ``paths``), its tables ``E_skind``, ``E_ssubj``, ``E_sclass``, ``E_saux``, ``E_ssub`` and ``E_sext``
after every other table, its number keys ``s.*`` after every other key and its flags ``s.*`` and
``action.s_overflow`` after every other flag (`spec_data.S_FEATURES`; the S token's subjects reuse
``E_card``, ``E_relic``, ``E_potion``, ``E_loc``, ``E_power`` and ``E_intent``); without it the inventory is
the lower drafts' to the row. ``route`` (draft 15, on top of ``paths``; schema 1.26) adds number keys
alone, after every other key (draft 14's included): P(r)'s 26 route columns, ``path.next_shop_min`` to
``path.rested_elite_max`` (class M, `spec_data.ROUTE_FEATURES`; the root's map ``room_root`` is a parameter
of the encoder, outside the row space, as the bag maps are); without it the inventory is the lower drafts'
to the row.

Draft 16 (the switch: schema 2.0, the other characters) has no switch and takes no argument here: its
token type ORB is the tenth combat type (code 9, a row of ``E_type`` in every configuration, so OPTION,
MAPNODE, ROOM and S each moved up by one), and its features are `spec_data.FEATURES`' last. So the tables
``E_lasttype``, ``E_char``, ``E_stance`` and ``E_orb`` follow the combat tables, the keys
``global.mantra_gained``, ``global.frost_channeled``, ``global.lightning_channeled``, ``player.orb_slots``,
``orb.slot``, ``orb.passive`` and ``orb.evoke`` follow the combat features' keys, and the twelve new effect
keys and ten new effect flags follow today's: all of them before every draft layer's rows. Every row index
past ``E_type``'s first nine therefore moved; no checkpoint stores a row index (a table is a parameter by
name), and a checkpoint of before is migrated once, by name (`sts_train.migrate_switch`), never grown.

Draft 17 (the INTENT tokens; schema 2.1's ``intents`` table) follows draft 16's pattern: no switch and no argument here.
Its token type INTENT is the eleventh combat type (code 10, a row of ``E_type`` in every configuration: OPTION, MAPNODE,
ROOM and S each moved up by one again), and its features are `spec_data.FEATURES`' last, after draft 16's. So the tables
``E_imove`` and ``E_when`` follow ``E_orb``; the keys ``player.incoming_exp`` to ``player.incoming_next_max``,
``intent.p`` and the twelve ``intent.i_*`` follow ``orb.evoke`` and come before the effect keys; the flags
``intent.i_split`` to ``intent.i_to_draw`` follow the combat features' flags and come before the effect flags. A feature
of kind ``SHARED`` (INTENT's ``dmg``, ``hits`` and ``total``) reads another token's number key and adds none. `draft17_keys`
and `draft17_flags` name what is new (the rows a model built from scratch starts at zero, as the migration
`sts_train.migrate_intents` does); every row index past ``E_type``'s first ten moved again.

Draft 18 (Orange Pellets' state; schema 2.2's three ``relics`` columns) adds flags alone, with no switch, no argument and no
gate: ``relic.need_attack``, ``relic.need_skill`` and ``relic.need_power`` are `spec_data.FEATURES`' last, so their rows
follow ``intent.i_to_draw`` and come before the effect flags (every flag row past them moved by three). `draft18_flags`
names them: each starts at zero in a model built from scratch and in a migrated one (`sts_train.migrate_pellets`).

Draft 19 (the held card's cost; schema 2.3's two ``powers`` columns) is part of the ``acts`` switch, with no argument of its
own: with ``acts`` on, `spec_data.HELD_FEATURES` follows draft 9's features in the acts layer (`_layers`), so its key
``power.card_cost`` (class C) follows ``power.card_upgrades`` and its flag ``power.card_free_once`` is the acts layer's first
flag (draft 9 has none): every later layer's key and flag rows move by them (no checkpoint stores a row index), and each
later draft still adds its rows after every other row of the drafts below it. With ``acts`` off the inventory is draft
18's to the row.
`draft19_keys` and `draft19_flags` name them: each starts at zero in a model built from scratch and in a migrated one
(`sts_train.migrate_held_cost`).
"""

from __future__ import annotations

from dataclasses import dataclass, field

from . import spec_data as S

# Categorical tables in which index 0 is a real value, so every row is learned. In every other
# table index 0 means "none" (an id column's 0, an enum's NONE) and is the zero vector (spec §2.1).
# Draft 7 adds E_evlabel: an event option's label index 0 is a label.
# Draft 14 adds E_skind (kind 0 is WIN) and the S token's aux and sub enumerations (0 is a value in each).
FULL_TABLES = ("E_type", "E_verb", "E_side", "E_costkind", "E_evlabel", "E_skind", "E_saux", "E_ssub")

# The two number keys that are not integers: encoded from their knots directly, not by row.
FRACTION_CLASS = "F"


def token_types(meta: bool = False, paths: bool = False, s: bool = False) -> list[str]:
    """The token types, draft 7's two after the eleven of combat when ``meta``, then draft 11's ROOM
    when ``paths`` (MAPNODE keeps its code and its rows under draft 11, which makes no MAPNODE
    token: a draft-10 checkpoint's ``E_type`` and mixers grow, none shrinks), then draft 14's S when
    ``s``. Draft 16's ORB is the tenth combat type (code 9, in every configuration: no switch), so
    ``E_type`` had 10, 12, 13 or 14 rows (no switch, ``meta``, ``paths``, ``s``) where draft 15 had
    9, 11, 12 or 13, and OPTION, MAPNODE, ROOM and S each moved up by one. Draft 17's INTENT is the eleventh
    (code 10, likewise in every configuration): 11, 13, 14 or 15 rows, and the four move up by one again."""
    return (list(S.TOKEN_TYPES) + (list(S.META_TOKEN_TYPES) if meta else []) + (list(S.PATHS_TOKEN_TYPES) if paths else [])
            + (list(S.S_TOKEN_TYPES) if s else []))


def _check(meta: bool, history: bool, final: bool = False, paths: bool = False, wing: bool = False, s: bool = False,
           route: bool = False) -> None:
    if history and not meta:
        raise ValueError("the history switch (draft 8) needs meta: its scalars are read beside draft 7's")
    if paths and not (meta and final):
        raise ValueError("the paths switch (draft 11) needs meta and final: its MAP actions carry O(r), its symbols read EMERALD as draft 10 does")
    if wing and not paths:
        raise ValueError("the Wing Boots columns (schema 1.20) are draft 11's: wing needs paths")
    if s and not paths:
        raise ValueError("the S tokens (draft 14) need paths: the S type's code follows ROOM's, so the type codes stay contiguous")
    if route and not paths:
        raise ValueError("the route switch (draft 15) needs paths: its columns are P(r)'s, and the root is the ROOM token's")


def final_features(meta: bool = False) -> list[tuple]:
    """Draft 10's feature rows in force: all of them with ``meta``; without it GLOBAL's and
    PLAYER's alone (the MAPNODE and OPTION tokens are draft 7's)."""
    return [f for f in S.FINAL_FEATURES if meta or f[0] not in S.META_TOKEN_TYPES]


def _layers(meta: bool, history: bool, acts: bool, final: bool, paths: bool = False, wing: bool = False,
            draw: bool = False, gold: bool = False, s: bool = False, route: bool = False) -> list[tuple[bool, list[tuple]]]:
    """``(on, feature rows)`` of the layers above the combat encoding, in order."""
    return [(meta, S.META_FEATURES), (history, S.HISTORY_FEATURES), (acts, S.ACTS_FEATURES + S.HELD_FEATURES), (final, final_features(meta)),
            (paths, S.PATHS_FEATURES), (wing, S.WING_FEATURES), (draw, S.DRAW_FEATURES), (gold, S.GOLD_FEATURES), (s, S.S_FEATURES),
            (route, S.ROUTE_FEATURES)]


def features(meta: bool = False, history: bool = False, acts: bool = False, final: bool = False, paths: bool = False,
             wing: bool = False, draw: bool = False, gold: bool = False, s: bool = False, route: bool = False) -> list[tuple]:
    """The feature rows in force: the combat features, then draft 7's when ``meta``, then draft
    8's when ``history``, then draft 9's when ``acts``, then draft 10's when ``final``, then draft
    11's when ``paths``, then its Wing Boots columns' when ``wing``, then draft 12's when ``draw``,
    then draft 13's when ``gold``, then draft 14's when ``s``, then draft 15's when ``route``."""
    _check(meta, history, final, paths, wing, s, route)
    return list(S.FEATURES) + [f for on, layer in _layers(meta, history, acts, final, paths, wing, draw, gold, s, route) if on
                               for f in layer]


def cat_tables(meta: bool = False, history: bool = False, acts: bool = False, final: bool = False, paths: bool = False,
               wing: bool = False, draw: bool = False, gold: bool = False, s: bool = False, route: bool = False) -> dict[str, int]:
    """Categorical table -> rows, in the spec's inventory order (§8, Table "embeddings"); with
    ``meta``, draft 7's tables follow the combat ones (draft 8 adds none); with ``acts``, draft
    9's ``E_act`` follows them all (draft 10 adds none); with ``paths``, draft 11's ``E_greenkey``
    follows every other (and ``E_type`` gains ROOM's row); with ``wing``, ``E_flights`` after it (drafts 12
    and 13 add none); with ``s``, draft 14's six tables last (and ``E_type`` gains S's row); draft 15 (``route``) adds none."""
    out = {"E_type": len(token_types(meta, paths, s))}
    for _token, _name, _source, kind, arg, _note in features(meta, history, acts, final, paths, wing, draw, gold, s, route):
        if kind in ("CAT", "ID") and arg[0].startswith(("E_", "Delta_")) and "/" not in arg[0] and "+" not in arg[0]:
            out[arg[0]] = max(out.get(arg[0], 0), arg[1])
    return out


def num_keys(meta: bool = False, history: bool = False, acts: bool = False, final: bool = False,
             paths: bool = False, wing: bool = False, draw: bool = False, gold: bool = False, s: bool = False,
             route: bool = False) -> list[tuple[str, str, bool]]:
    """``(key, knot class, signed)`` for every number key, in the spec's order: the features'
    keys ``<token>.<name>``, then the effect keys ``effect.<name>``, then (``meta``) draft 7's,
    then (``history``) draft 8's, then (``acts``) draft 9's (draft 10 adds none), then
    (``paths``) draft 11's ``path.*`` (``wing`` adds none), then (``draw``) draft 12's, then
    (``gold``) draft 13's, then (``s``) draft 14's ``s.*``, then (``route``) draft 15's ``path.*`` (the 26 route columns)."""
    _check(meta, history, final, paths, wing, s, route)
    out = []
    for token, name, _source, kind, arg, _note in S.FEATURES:
        if kind.startswith("NUM") and arg != "per key":
            out.append((f"{token.lower()}.{name}", arg, kind == "NUM±"))
    for k, (cls, _) in S.EFFECT_KEYS.items():
        out.append((f"effect.{k}", cls, False))
    for on, layer in _layers(meta, history, acts, final, paths, wing, draw, gold, s, route):
        if on:
            for token, name, _source, kind, arg, _note in layer:
                if kind.startswith("NUM"):
                    out.append((f"{token.lower()}.{name}", arg, kind == "NUM±"))
    return out


def flags(meta: bool = False, history: bool = False, acts: bool = False, final: bool = False, paths: bool = False,
          wing: bool = False, draw: bool = False, gold: bool = False, s: bool = False, route: bool = False) -> list[str]:
    """Flag names ``<token>.<name>``, then ``effect.<name>``, then (``meta``) draft 7's, then
    (``history``) draft 8's, then (``acts``) draft 9's (none), then (``final``) draft 10's, then
    (``paths``) draft 11's, then (``wing``) its Wing Boots flag, in the spec's order (drafts 12 and
    13 add none), then (``s``) draft 14's (draft 15, ``route``, adds none)."""
    _check(meta, history, final, paths, wing, s, route)
    out = [f"{token.lower()}.{name}" for token, name, _s, kind, _a, _n in S.FEATURES if kind == "FLAG"]
    out += [f"effect.{k}" for k in S.EFFECT_FLAGS]
    for on, layer in _layers(meta, history, acts, final, paths, wing, draw, gold, s, route):
        if on:
            out += [f"{token.lower()}.{name}" for token, name, _s, kind, _a, _n in layer if kind == "FLAG"]
    return out


def draft17_keys() -> list[str]:
    """The number keys draft 17 adds (PLAYER's four and INTENT's own, in the spec's order): each starts at zero."""
    return [f"player.{name}" for name in S.INCOMING_SCALARS] + [
        f"intent.{name}" for token, name, _s, kind, _a, _n in S.FEATURES if token == "INTENT" and kind.startswith("NUM")]


def draft17_flags() -> list[str]:
    """The flags draft 17 adds (INTENT's four): each starts at zero."""
    return [f"intent.{name}" for token, name, _s, kind, _a, _n in S.FEATURES if token == "INTENT" and kind == "FLAG"]


def draft18_flags() -> list[str]:
    """The flags draft 18 adds (RELIC's three: Orange Pellets' legs still owed): each starts at zero."""
    return [f"relic.{name}" for name in S.DRAFT18_RELIC_FLAGS]


def draft19_keys() -> list[str]:
    """The number key draft 19 adds (POWER's held card's cost; under the acts switch): it starts at zero."""
    return [f"power.{name}" for name in S.DRAFT19_POWER_KEYS]


def draft19_flags() -> list[str]:
    """The flag draft 19 adds (POWER's held card's free flag; under the acts switch): it starts at zero."""
    return [f"power.{name}" for name in S.DRAFT19_POWER_FLAGS]


@dataclass
class NumRows:
    """The value rows of one number table: row ``base + (v - lo - 1)`` is ``N(v)`` for an integer
    ``lo < v <= hi``; ``v <= lo`` is the zero row and ``v > hi`` equals ``hi`` (spec §2.2)."""

    key: str  # the key, with a trailing "-" for the negative table of a signed key
    cls: str
    base: int
    lo: int
    hi: int

    @property
    def rows(self) -> int:
        return self.hi - self.lo


@dataclass
class RowSpace:
    """One index space over every row a token can sum (module docs). ``extra_cat`` adds tables a
    variant needs (the separate upgraded identity, the creature tags)."""

    knots: dict[str, list] = field(default_factory=lambda: dict(S.KNOTS))
    extra_cat: dict[str, int] = field(default_factory=dict)
    meta: bool = False  # draft 7's out-of-combat tables, keys and flags
    history: bool = False  # draft 8's history keys (needs meta)
    acts: bool = False  # draft 9's act table and held-card key (schema 1.13)
    final: bool = False  # draft 10's flags (schema 1.16)
    paths: bool = False  # draft 11's ROOM type row, E_greenkey, path keys and flags (schema 1.19; needs meta and final)
    wing: bool = False  # draft 11's Wing Boots columns: E_flights, action.needs_wing (schema 1.20; needs paths)
    draw: bool = False  # draft 12's draw odds and next-turn numbers (schema 1.21): number keys alone
    gold: bool = False  # draft 13's thieves' escrow on MONSTER (schema 1.24): number keys alone
    s: bool = False  # draft 14's S tokens (needs paths): the S type row, six tables, the s.* keys and flags
    route: bool = False  # draft 15's route columns of P(r) (schema 1.26; needs paths): number keys alone

    def __post_init__(self) -> None:
        self.cat: dict[str, int] = {**cat_tables(self.meta, self.history, self.acts, self.final, self.paths, self.wing, self.draw,
                                                 self.gold, self.s, self.route),
                                    **self.extra_cat}
        self.cat_base: dict[str, int] = {}
        self.num: dict[str, NumRows] = {}
        self.signed: set[str] = set()
        self.fraction_keys: list[str] = []
        self.flag_row: dict[str, int] = {}
        n = 1  # row 0 is the zero vector
        for name, rows in self.cat.items():
            self.cat_base[name] = n
            n += rows
        for key, cls, signed in num_keys(self.meta, self.history, self.acts, self.final, self.paths, self.wing, self.draw, self.gold,
                                         self.s, self.route):
            if cls == FRACTION_CLASS:
                self.fraction_keys.append(key)
                continue
            ks = self.knots[cls]
            lo, hi = ks[0], ks[-1]
            if not all(isinstance(k, int) for k in ks):
                raise ValueError(f"knot class {cls} of {key} is not integral")
            self.num[key] = NumRows(key, cls, n, lo, hi)
            n += hi - lo
            if signed:
                self.signed.add(key)
                self.num[key + "-"] = NumRows(key + "-", cls, n, lo, hi)
                n += hi - lo
        for name in flags(self.meta, self.history, self.acts, self.final, self.paths, self.wing, self.draw, self.gold, self.s,
                          self.route):
            self.flag_row[name] = n
            n += 1
        self.size = n
        self._describe: list[tuple] | None = None

    # ---- symbolic view (tests, debugging) -----------------------------------------------------
    def describe(self, row: int) -> tuple | None:
        """The summand a row stands for, in `symbolic`'s form (None for row 0)."""
        if self._describe is None:
            d: list[tuple | None] = [None] * self.size
            for name, rows in self.cat.items():
                for i in range(rows):
                    d[self.cat_base[name] + i] = ("cat", name, i)
            for key, nr in self.num.items():
                neg = key.endswith("-")
                for j in range(nr.rows):
                    v = nr.lo + 1 + j
                    d[nr.base + j] = ("num", key[:-1], -v) if neg else ("num", key, v)
            for name, r in self.flag_row.items():
                d[r] = ("flag", name)
            self._describe = d
        return self._describe[row]
