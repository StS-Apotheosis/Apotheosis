"""The numpy reference of the ``paths`` table of schema 1.26, ``[8, 48] uint8`` (numpy only; no torch, no env).

Written from the spec (docs/research/2026-11-11-map-route-spec.md §2; columns 0-21 from
docs/research/2026-10-11-map-paths-spec.md §2.1 and §2.1b), not from the Rust pass: the Rust table is compared with this
one column by column. Three implementations of the same definitions, which check each other
(``tests/test_paths_ref.py``):

1. **The enumerator** (``enumerate_paths``, ``brute_row``, ``brute_table``): every path listed, every column computed
   literally from the list. Exponential; the ground truth on small cases.
2. **The reference proper** (``node_row``, ``paths_table``, ``paths_from_obs``): a per-node dynamic program over the states
   (node, charges left), any number of Wing Boots charges.
3. **The batch form** (``batch_root``, ``batch_nodes``, ``batch_all``): the same columns for N maps at once with 0 charges,
   plain numpy over arrays ``[N, 7]`` per map row (about a second per 100,000 Act 1 maps on one thread).

The inputs (the observation's own tables)
-----------------------------------------
- ``map [106, 3] uint8``, columns ``symbol, edges, dyn``: row ``y * 7 + x`` for y in 0..15, x in 0..7; row 105 is the boss.
  A cell is a **node** when its symbol is not 0 (the env writes only the nodes that have a room and edges). ``edges`` bit 0
  is a drawn edge to ``(x - 1, y + 1)``, bit 1 to ``(x, y + 1)``, bit 2 to ``(x + 1, y + 1)``. ``dyn`` bit 0 visited, bit 1
  current, bit 2 reachable next.
- Room symbols: 0 NONE, 1 MONSTER, 2 ELITE, 3 REST, 4 SHOP, 5 TREASURE, 6 EVENT, 7 BOSS, 8 EMERALD (the burning elite).
- ``options [32, 12] int16``: a MAP option has ``kind`` (column 0) = 1 and ``ref_row`` (column 10) = its destination's
  ``map`` row. ``check_schema`` asserts these codes and names against a schema object.
- The act's **last row** (0-based) is 14 in Acts 1-3 and 2 in TheEnding (``act == 4``); every node of it enters the boss.
  ``last=`` overrides it (the spec's worked example is a 4-row act).

Paths
-----
A **path** from a node r starts at r (**r is on its own path**), moves one row up per move and ends in the boss, which
every node of the act's last row enters. A move along a drawn edge is free; with Wing Boots a move may also go to **any
other node of the next row** and then spends one charge (a **flight**). The move from the last row into the boss and the
move from the root into the first row are never flights. With c charges left the paths of a node are the ones with at
most c flights; with 0 charges, the drawn paths. The boss's only path is itself.

The **root** (``ROOT``, the virtual ``map`` row 106) stands below the first row: its successors are the first row's nodes,
each a free move. It is not a room: it has no type, so it counts as nothing on its own path.

A node's **type** is its symbol in the ``map`` table: MONSTER; ELITE (the EMERALD symbol too); REST; SHOP; EVENT (an
unvisited ``?``, whatever it will roll; an entered ``?`` shows the room it resolved to, and that is its type). TREASURE,
BOSS and the root have no type. A **fight** is a MONSTER or an ELITE node. **After r** means strictly after it on the path.

The columns (``COLUMNS``; every count saturates at 255, none passes 16; "none" is written 0)
----------------------------------------------------------------------------------------------
Identity (never changed by the charges):
- 0 ``exists``: 1 when the row describes a node (the root included).
- 1 ``symbol``: the node's ``map`` symbol; 0 at the root.
- 2 ``row``: the node's row, 1-based (y + 1); 16 at the boss in every act; **0 at the root**.
- 3 ``to_boss``: the moves from the node to the boss: ``last + 1 - y``; 0 at the boss; ``last + 2`` at the root.

Counts over the node's paths (the paths with at most c flights, c the charges of the row: below):
- 4-13 ``end_<t>_min``, ``end_<t>_max``, t in MONSTER, ELITE, REST, SHOP, EVENT: the fewest and most nodes of type t on a
  path, r included.
- 14-17 ``rest_monster_min``, ``_max``, ``rest_elite_min``, ``_max``: over the paths that meet a REST after r, the MONSTER
  (ELITE) nodes on the path from r (included) up to its first REST after r (excluded).
- 18 ``rest_none``: 1 when no path meets a REST after r (14-17 are then 0).
- 22-25 ``next_<t>_min``, t in SHOP, REST, ELITE, EVENT: the fewest moves from r to a node of type t after r, over every
  path; 0 when no path meets one.
- 26-28 ``next_<t>_max``, t in ELITE, REST, SHOP: when **every** path from r meets a node of type t after r, the most
  moves any path takes to its first one; 0 when some path meets none.
- 29-30 ``shop_fights_min``, ``_max``: over the paths that meet a SHOP after r, the fights on the path from r (included
  when it is one) up to its first SHOP after r; 0 when there is no such path.
- 31-32 ``campfire_fights_min``, ``_max``: the same up to the first REST after r (the path set of 14-17).
- 33-36 ``early_elite_min``, ``_max``, ``early_rest_min``, ``_max``: over every path, its ELITE (REST) nodes in rows 1-8
  (1-based), r included when its row is one of them. TheEnding: always 0.
- 37-40 ``late_elite_min``, ``_max``, ``late_rest_min``, ``_max``: the same in rows 10-15. TheEnding: every row counts
  (the columns then equal ``end_elite_*`` and ``end_rest_*``).
- 41-43 ``elite<k>_rest_max``, k = 1, 2, 3: over the paths with at least k ELITE nodes (r included when it is one), the
  most REST nodes on one (r included); 0 when no path has k elites.
- 44-46 ``elite<k>_monster_min``, k = 1, 2, 3: over the same paths, the fewest MONSTER nodes on one (r included).
- 47 ``rested_elite_max``: over every path, the most ELITE nodes whose predecessor **on the path** is a REST (the REST
  may be r; an ELITE at r never counts; a flight from a REST to an ELITE counts as a drawn move does).

The green key and Wing Boots:
- 21 ``flights_to_burning``: the fewest flights on a path from the node to an EMERALD node (0 on it; at the root, the
  least of the first row's); 255 when no path reaches one (the boss always). Written 0 when the final act is off or the
  emerald key is held.
- 19 ``green_key``: 0 when the final act is off; 3 when the emerald key is held; else 1 when ``flights_to_burning`` is at
  most the row's charges, 2 when not.
- 20 ``needs_wing`` (rows 1+i): 1 when the move from the current node to that MAP option's destination is a flight (both
  grid nodes, the destination on the next row, no drawn edge between them); 0 in row 0, at the root's options and for the
  boss.

The table
---------
- Row 0: the current node's row, with the charges held now; the root's row (``exists`` 1, ``symbol`` 0, ``row`` 0) when no
  first room is chosen in this act and the map exists, with the charges held now; else zeros.
- Row 1 + i (i < 7): the destination of ``options`` row i when it is a MAP option, with the **charges after the move**
  (one fewer when ``needs_wing``); else zeros.

Maps the contract leaves out are refused (``check_map``: ``ValueError``): a drawn edge to a cell without a node, and a node
below the last row without a drawn successor. The generator makes neither.
"""

from __future__ import annotations

import numpy as np

WIDTH = 7
HEIGHT = 15
GRID = WIDTH * HEIGHT
MAP_ROWS = GRID + 1
#: The boss's ``map`` row.
BOSS = GRID
#: The virtual root: one past the ``map`` table's rows.
ROOT = MAP_ROWS
#: "No node" in ``batch_nodes``' ``nodes``.
NO_NODE = -1
BOSS_NODE_ROW = 16
THE_ENDING_ACT = 4
THE_ENDING_LAST_ROW = 2

SYM_NONE, SYM_MONSTER, SYM_ELITE, SYM_REST, SYM_SHOP, SYM_TREASURE, SYM_EVENT, SYM_BOSS, SYM_EMERALD = range(9)
ROOM_SYMBOLS = ("NONE", "MONSTER", "ELITE", "REST", "SHOP", "TREASURE", "EVENT", "BOSS", "EMERALD")
MAP_COLUMNS = ("symbol", "edges", "dyn")
DYN_VISITED, DYN_CURRENT, DYN_REACHABLE = 1, 2, 4
OPTION_KIND_MAP = 1
OPT_KIND, OPT_REF_ROW = 0, 10
PATH_ROWS = 8
GREEN_OFF, GREEN_REACHABLE, GREEN_UNREACHABLE, GREEN_HELD = 0, 1, 2, 3
UNREACHABLE = 255

COLUMNS = (
    "exists", "symbol", "row", "to_boss",
    "end_monster_min", "end_monster_max", "end_elite_min", "end_elite_max", "end_rest_min", "end_rest_max",
    "end_shop_min", "end_shop_max", "end_event_min", "end_event_max",
    "rest_monster_min", "rest_monster_max", "rest_elite_min", "rest_elite_max", "rest_none",
    "green_key", "needs_wing", "flights_to_burning",
    "next_shop_min", "next_rest_min", "next_elite_min", "next_event_min",
    "next_elite_max", "next_rest_max", "next_shop_max",
    "shop_fights_min", "shop_fights_max", "campfire_fights_min", "campfire_fights_max",
    "early_elite_min", "early_elite_max", "early_rest_min", "early_rest_max",
    "late_elite_min", "late_elite_max", "late_rest_min", "late_rest_max",
    "elite1_rest_max", "elite2_rest_max", "elite3_rest_max",
    "elite1_monster_min", "elite2_monster_min", "elite3_monster_min",
    "rested_elite_max",
)
PATH_COLS = len(COLUMNS)
assert PATH_COLS == 48
COL = {name: i for i, name in enumerate(COLUMNS)}
#: The columns schema 1.25 has (0-21) and the 26 new ones (22-47).
OLD_COLS = 22
NEW_COLUMNS = COLUMNS[OLD_COLS:]
#: The columns that are counts over a node's paths (4-18 and 22-47): the ones the charges change.
COUNT_COLUMNS = COLUMNS[4:19] + COLUMNS[22:]

# The five types of the `end_*` columns, in their order; a node's type letter (None: no type).
_TYPES = ("M", "E", "R", "S", "V")
_TYPE_NAME = {"M": "monster", "E": "elite", "R": "rest", "S": "shop", "V": "event"}
_TYPE_OF = {SYM_MONSTER: "M", SYM_ELITE: "E", SYM_EMERALD: "E", SYM_REST: "R", SYM_SHOP: "S", SYM_EVENT: "V"}
_NEXT_MIN = ("S", "R", "E", "V")  # columns 22-25
_NEXT_MAX = ("E", "R", "S")  # columns 26-28


def last_row_of(act: int) -> int:
    """The act's last row, 0-based: 2 in TheEnding (``act == 4``), else 14."""
    return THE_ENDING_LAST_ROW if act == THE_ENDING_ACT else HEIGHT - 1


def _early_late(act: int, y: int) -> tuple[bool, bool]:
    """Whether grid row ``y`` (0-based) is an "early" row (rows 1-8, 1-based) and a "late" one (rows 10-15) of act
    ``act``; in TheEnding no row is early and every row is late."""
    if act == THE_ENDING_ACT:
        return False, True
    return 1 <= y + 1 <= 8, 10 <= y + 1 <= 15


def check_schema(schema) -> None:
    """Asserts this module's names and codes against a schema object (``sts_env.VecEnv(...).schema()``): the ``paths``
    columns the schema has (22 at 1.25, all 48 from 1.26), the ``map`` and ``options`` columns read here, the room symbols
    and the MAP option kind."""
    names = tuple(c.name for c in schema["paths"].columns)
    assert names == COLUMNS[: len(names)] and len(names) in (OLD_COLS, PATH_COLS), names
    assert tuple(schema["paths"].shape) == (PATH_ROWS, len(names))
    assert tuple(c.name for c in schema["map"].columns) == MAP_COLUMNS and tuple(schema["map"].shape) == (MAP_ROWS, 3)
    assert tuple(schema.enums["room_symbol"]) == ROOM_SYMBOLS
    assert schema.code("option_kind", "MAP") == OPTION_KIND_MAP
    assert schema.col("options", "kind") == OPT_KIND and schema.col("options", "ref_row") == OPT_REF_ROW


# ---------------------------------------------------------------------------------------------------------------------
# The map's graph (shared reading of the `map` table; nothing here knows a column)
# ---------------------------------------------------------------------------------------------------------------------


def _sym_edges(map_) -> tuple[list[int], list[int]]:
    m = np.asarray(map_)
    if m.shape != (MAP_ROWS, 3):
        raise ValueError(f"map: shape {m.shape}, expected {(MAP_ROWS, 3)}")
    return [int(v) for v in m[:, 0]], [int(v) & 7 for v in m[:, 1]]


def _row_nodes(sym: list[int], y: int) -> list[int]:
    """The nodes of grid row ``y``, by x."""
    return [y * WIDTH + x for x in range(WIDTH) if sym[y * WIDTH + x] != 0]


def _drawn(edges: list[int], r: int) -> list[int]:
    """The cells on the next row that grid cell ``r``'s drawn edges name (off-grid bits dropped)."""
    y, x = divmod(r, WIDTH)
    return [(y + 1) * WIDTH + x - 1 + d for d in range(3) if edges[r] >> d & 1 and 0 <= x - 1 + d < WIDTH]


def check_map(map_, last: int) -> None:
    """Raises ``ValueError`` for a map outside the contract (module docs): a drawn edge of a node on rows ``0..last - 1``
    to a cell that is off the grid or holds no node, or such a node without a drawn successor."""
    sym, edges = _sym_edges(map_)
    for r in range(last * WIDTH):
        if sym[r] == 0:
            continue
        y, x = divmod(r, WIDTH)
        for d in range(3):
            if edges[r] >> d & 1 and not (0 <= x - 1 + d < WIDTH and sym[(y + 1) * WIDTH + x - 1 + d] != 0):
                raise ValueError(f"map node ({x}, {y}): a drawn edge to ({x - 1 + d}, {y + 1}), which is no node")
        if not edges[r]:
            raise ValueError(f"map node ({x}, {y}) below the last row {last} has no drawn successor")


def needs_wing(map_, current: int | None, dest: int) -> int:
    """1 when the move from the current node (a ``map`` row, or None before the act's first room) to the MAP option's
    destination ``dest`` spends a charge: both grid nodes, ``dest`` on the row after ``current``, no drawn edge from
    ``current`` to ``dest``. The first row's click and the boss's are never flights."""
    if current is None or current in (BOSS, ROOT) or dest in (BOSS, ROOT):
        return 0
    if dest // WIDTH != current // WIDTH + 1:
        return 0
    _, edges = _sym_edges(map_)
    return int(dest not in _drawn(edges, current))


def current_from_map(map_) -> tuple[int | None, bool]:
    """``(current, root)`` for ``paths_table`` from the ``map`` table's ``dyn`` bits alone:
    - a grid node with the current bit: that node;
    - else, a first-row node with the reachable bit: no first room is chosen in this act (the env marks the first row
      reachable exactly then), so ``(None, True)``, the root. This covers Neow and every act's start, Acts 3 and 4
      included, where the boss row still shows the previous act's boss as current;
    - else the boss row when it has the current bit (from the boss click until the next act's map exists);
    - else ``(None, False)``: no map, or no node to describe."""
    m = np.asarray(map_)
    cur = np.flatnonzero(m[:GRID, 2] & DYN_CURRENT)
    if len(cur):
        return int(cur[0]), False
    if ((m[:WIDTH, 0] != 0) & ((m[:WIDTH, 2] & DYN_REACHABLE) != 0)).any():
        return None, True
    if m[BOSS, 2] & DYN_CURRENT:
        return BOSS, False
    return None, False


def wing_charges(relics, wing_id: int, *, id_col: int = 0, counter_col: int = 1, used_up_col: int = 2) -> int:
    """Wing Boots' charges left from the observation's ``relics`` rows (``relic_id, counter, used_up, ...``): the counter
    of the row whose ``relic_id`` is ``wing_id`` (the relic's vocabulary index + 1) while it is above 0 and the relic is
    not used up; 0 otherwise and without the relic. Rows end at the first ``relic_id`` 0."""
    for row in np.asarray(relics):
        if row[id_col] == 0:
            break
        if row[id_col] == wing_id:
            return min(int(row[counter_col]), 255) if row[used_up_col] == 0 and row[counter_col] > 0 else 0
    return 0


# ---------------------------------------------------------------------------------------------------------------------
# 1. The enumerator: every path, every column literally from the list
# ---------------------------------------------------------------------------------------------------------------------


def enumerate_paths(map_, start: int, *, last: int, charges: int = 0) -> list[tuple[tuple[int, ...], tuple[int, ...]]]:
    """Every path from ``start`` (a grid node's ``map`` row, ``BOSS`` or ``ROOT``) with at most ``charges`` flights, as
    ``(nodes, flown)``: ``nodes`` the ``map`` rows from ``start`` to ``BOSS`` inclusive, ``flown[i]`` 1 when the move from
    ``nodes[i]`` to ``nodes[i + 1]`` is a flight. A move goes to **every** node of the next row: free when a drawn edge
    names it, else one charge; the root's move into the first row and the last row's into the boss are free."""
    sym, edges = _sym_edges(map_)
    check_map(map_, last)
    if start not in (BOSS, ROOT) and not (0 <= start < (last + 1) * WIDTH and sym[start] != 0):
        raise ValueError(f"map row {start} is no node on rows 0..{last}")
    out: list[tuple[tuple[int, ...], tuple[int, ...]]] = []
    nodes: list[int] = [start]
    flown: list[int] = []

    def walk(used: int) -> None:
        r = nodes[-1]
        if r == BOSS:
            out.append((tuple(nodes), tuple(flown)))
            return
        if r == ROOT:
            moves = [(n, 0) for n in _row_nodes(sym, 0)]
        elif r // WIDTH == last:
            moves = [(BOSS, 0)]
        else:
            drawn = _drawn(edges, r)
            moves = [(n, 0 if n in drawn else 1) for n in _row_nodes(sym, r // WIDTH + 1)]
        for n, cost in moves:
            if used + cost > charges:
                continue
            nodes.append(n)
            flown.append(cost)
            walk(used + cost)
            nodes.pop()
            flown.pop()

    walk(0)
    return out


def _counts_from_paths(paths: list[tuple[int, ...]], sym: list[int], act: int) -> dict[str, int]:
    """The count columns (4-18, 22-47) literally from the list of a node's paths (each a tuple of ``map`` rows from the
    node to ``BOSS``)."""

    def kind(n: int) -> str | None:
        return None if n in (BOSS, ROOT) else _TYPE_OF.get(sym[n])

    def first(kinds: list[str | None], t: str) -> int | None:
        """The index (= the moves from the start) of the path's first node of type ``t`` strictly after its start."""
        return next((i for i in range(1, len(kinds)) if kinds[i] == t), None)

    assert paths, "a node has at least one path"
    per = []  # one dict per path
    for p in paths:
        kinds = [kind(n) for n in p]
        gates = [(False, False) if n in (BOSS, ROOT) else _early_late(act, n // WIDTH) for n in p]
        d: dict[str, int | None] = {t: kinds.count(t) for t in _TYPES}
        for t in _TYPES:
            d["first_" + t] = first(kinds, t)
        fr, fs = d["first_R"], d["first_S"]
        if fr is not None:
            d["rest_monster"] = kinds[:fr].count("M")
            d["rest_elite"] = kinds[:fr].count("E")
            d["campfire_fights"] = sum(k in ("M", "E") for k in kinds[:fr])
        if fs is not None:
            d["shop_fights"] = sum(k in ("M", "E") for k in kinds[:fs])
        d["early_elite"] = sum(k == "E" and g[0] for k, g in zip(kinds, gates))
        d["early_rest"] = sum(k == "R" and g[0] for k, g in zip(kinds, gates))
        d["late_elite"] = sum(k == "E" and g[1] for k, g in zip(kinds, gates))
        d["late_rest"] = sum(k == "R" and g[1] for k, g in zip(kinds, gates))
        d["rested"] = sum(kinds[i] == "E" and kinds[i - 1] == "R" for i in range(1, len(kinds)))
        per.append(d)

    def over(key: str, pick=None) -> list[int]:
        return [d[key] for d in per if (pick is None or pick(d)) and d.get(key) is not None]

    c: dict[str, int] = {}
    for t in _TYPES:
        c[f"end_{_TYPE_NAME[t]}_min"] = min(over(t))
        c[f"end_{_TYPE_NAME[t]}_max"] = max(over(t))
    for name in ("rest_monster", "rest_elite", "campfire_fights", "shop_fights"):
        v = over(name)
        c[name + "_min"], c[name + "_max"] = (min(v), max(v)) if v else (0, 0)
    c["rest_none"] = int(not over("rest_monster"))
    for t in _NEXT_MIN:
        v = over("first_" + t)
        c[f"next_{_TYPE_NAME[t]}_min"] = min(v) if v else 0
    for t in _NEXT_MAX:
        v = over("first_" + t)
        c[f"next_{_TYPE_NAME[t]}_max"] = max(v) if len(v) == len(per) else 0
    for name in ("early_elite", "early_rest", "late_elite", "late_rest"):
        c[name + "_min"], c[name + "_max"] = min(over(name)), max(over(name))
    for k in (1, 2, 3):
        rests = over("R", lambda d: d["E"] >= k)
        monsters = over("M", lambda d: d["E"] >= k)
        c[f"elite{k}_rest_max"] = max(rests) if rests else 0
        c[f"elite{k}_monster_min"] = min(monsters) if monsters else 0
    c["rested_elite_max"] = max(over("rested"))
    assert set(c) == set(COUNT_COLUMNS)
    return c


def brute_flights_to_burning(map_, start: int, *, last: int, flight_cap: int = 1) -> int:
    """The fewest flights on a path from ``start`` to an EMERALD node, over the paths with at most ``flight_cap`` flights
    (255: none reaches one). One flight lands on any node of the next row, so no value is ever above 1 and the default cap
    is exact; a larger cap only costs time."""
    sym, _ = _sym_edges(map_)
    best = UNREACHABLE
    for nodes, flown in enumerate_paths(map_, start, last=last, charges=flight_cap):
        used = 0
        for i, n in enumerate(nodes):
            used += flown[i - 1] if i else 0
            if n not in (BOSS, ROOT) and sym[n] == SYM_EMERALD:
                best = min(best, used)
                break
    return best


def _identity(sym: list[int], node: int, last: int) -> tuple[int, int, int, int]:
    """``exists, symbol, row, to_boss`` of a node (module docs)."""
    if node == ROOT:
        return 1, SYM_NONE, 0, last + 2
    if node == BOSS:
        return 1, sym[BOSS], BOSS_NODE_ROW, 0
    y = node // WIDTH
    return 1, sym[node], y + 1, last + 1 - y


def brute_row(
    map_,
    node: int,
    *,
    act: int,
    charges: int = 0,
    final_act: bool = False,
    emerald_held: bool = False,
    needs_wing: int = 0,
    last: int | None = None,
    flight_cap: int | None = 1,
) -> np.ndarray:
    """The ``[48] uint8`` row of ``node`` (a grid node's ``map`` row, ``BOSS`` or ``ROOT``) by enumeration: its paths with
    at most ``charges`` flights (**the row's own charges**: for a MAP option, the charges after the move), each count
    column literally from that list. ``green_key`` is REACHABLE when one of those paths holds an EMERALD node.
    ``flights_to_burning`` comes from ``brute_flights_to_burning(flight_cap=...)``; ``flight_cap=None`` skips that second
    enumeration and writes 0 (for callers that leave column 21 out)."""
    last = last_row_of(act) if last is None else last
    sym, _ = _sym_edges(map_)
    paths = [nodes for nodes, _ in enumerate_paths(map_, node, last=last, charges=charges)]
    row = np.zeros(PATH_COLS, dtype=np.uint8)
    row[:4] = _identity(sym, node, last)
    for name, v in _counts_from_paths(paths, sym, act).items():
        row[COL[name]] = min(v, 255)
    row[COL["needs_wing"]] = needs_wing
    if not final_act:
        row[COL["green_key"]] = GREEN_OFF
    elif emerald_held:
        row[COL["green_key"]] = GREEN_HELD
    else:
        on_a_path = any(n not in (BOSS, ROOT) and sym[n] == SYM_EMERALD for p in paths for n in p)
        row[COL["green_key"]] = GREEN_REACHABLE if on_a_path else GREEN_UNREACHABLE
        if flight_cap is not None:
            row[COL["flights_to_burning"]] = brute_flights_to_burning(map_, node, last=last, flight_cap=flight_cap)
    return row


def _map_exists(map_) -> bool:
    return bool(np.asarray(map_)[:, 0].any())


def _option_dests(options) -> list[tuple[int, int]]:
    """``(i, ref_row)`` of the MAP options among ``options`` rows 0..6 (a MAP option past row 6 has no ``paths`` row)."""
    o = np.asarray(options)
    return [(i, int(o[i, OPT_REF_ROW])) for i in range(min(len(o), PATH_ROWS - 1)) if o[i, OPT_KIND] == OPTION_KIND_MAP]


def _table(row_fn, map_, options, current, root, charges) -> np.ndarray:
    """The ``[8, 48]`` table from a row function ``row_fn(node, charges, needs_wing)`` (module docs, "The table")."""
    out = np.zeros((PATH_ROWS, PATH_COLS), dtype=np.uint8)
    if not _map_exists(map_):
        return out
    if current is not None:
        out[0] = row_fn(current, charges, 0)
    elif root:
        out[0] = row_fn(ROOT, charges, 0)
    for i, dest in _option_dests(options):
        wing = needs_wing(map_, current, dest)
        out[1 + i] = row_fn(dest, max(charges - wing, 0), wing)
    return out


def brute_table(
    map_,
    options,
    *,
    act: int,
    current: int | None,
    root: bool,
    charges: int = 0,
    final_act: bool = False,
    emerald_held: bool = False,
    last: int | None = None,
    flight_cap: int | None = 1,
) -> np.ndarray:
    """``paths_table`` with every row from the enumerator (``brute_row``)."""

    def row(node: int, c: int, wing: int) -> np.ndarray:
        return brute_row(map_, node, act=act, charges=c, final_act=final_act, emerald_held=emerald_held, needs_wing=wing,
                         last=last, flight_cap=flight_cap)

    return _table(row, map_, options, current, root, charges)


# ---------------------------------------------------------------------------------------------------------------------
# 2. The reference proper: a dynamic program over the states (node, charges left)
# ---------------------------------------------------------------------------------------------------------------------


class _State:
    """What the paths of one state (a node with c charges left) hold. ``cols`` are the node's finished count columns.
    The other fields describe the paths **from the node on, the node included as a candidate** ("at or after"): what a
    predecessor needs.

    - ``lo[k]``, ``hi[k]``: the fewest and most nodes of counter k on a path (the 5 types, then early ELITE, early REST,
      late ELITE, late REST).
    - ``until[s]`` for s in ``_UNTIL``: None when no path has a stop node at or after the node, else ``(lo, hi)`` of the
      counted nodes before a path's first stop node at or after the node (0, 0 on a stop node).
    - ``near[t]``: the fewest moves to a node of type t at or after the node (0 on one), None when no path has one.
    - ``far[t]``: when every path has a node of type t at or after the node, the most moves to a path's first one (0 on
      one); None ("never") when some path has none.
    - ``with_elites[j]``, j = 0..3: None when no path has j ELITE nodes, else ``(most REST, fewest MONSTER)`` over the
      paths with at least j.
    - ``rested``: the most ELITE nodes entered from a REST, the node's own entry not counted.
    - ``elite``: the node is an ELITE (for its predecessor's ``rested``)."""

    __slots__ = ("cols", "elite", "far", "hi", "lo", "near", "rested", "until", "with_elites")


#: The "count until the first stop" lanes: name -> (the stop type, the counted types).
_UNTIL = {
    "rest_monster": ("R", ("M",)),
    "rest_elite": ("R", ("E",)),
    "campfire_fights": ("R", ("M", "E")),
    "shop_fights": ("S", ("M", "E")),
}
_GATED = ("early_elite", "early_rest", "late_elite", "late_rest")


def _state(kind: str | None, gate: tuple[bool, bool], kids: list[_State]) -> _State:
    """A state from its node's type (None: the root, the boss, a TREASURE node), its row's (early, late) and the states
    its moves lead to (``kids``; empty at the boss, whose one path ends there)."""
    s = _State()
    s.elite = kind == "E"
    cols: dict[str, int] = {}

    # Counters added along the whole path: the node's own plus the kids' fewest and most.
    own = [int(kind == t) for t in _TYPES]
    own += [int(kind == "E" and gate[0]), int(kind == "R" and gate[0]), int(kind == "E" and gate[1]), int(kind == "R" and gate[1])]
    s.lo = [o + (min(k.lo[i] for k in kids) if kids else 0) for i, o in enumerate(own)]
    s.hi = [o + (max(k.hi[i] for k in kids) if kids else 0) for i, o in enumerate(own)]
    for i, name in enumerate([f"end_{_TYPE_NAME[t]}" for t in _TYPES] + list(_GATED)):
        cols[name + "_min"], cols[name + "_max"] = s.lo[i], s.hi[i]

    # Counts until the first stop node strictly after the node: its own count plus the kids' at-or-after ones, over the
    # kids that have a stop at all.
    s.until = {}
    for name, (stop, counted) in _UNTIL.items():
        have = [k.until[name] for k in kids if k.until[name] is not None]
        mine = int(kind in counted)
        after = (mine + min(v[0] for v in have), mine + max(v[1] for v in have)) if have else None
        cols[name + "_min"], cols[name + "_max"] = after if after is not None else (0, 0)
        s.until[name] = (0, 0) if kind == stop else after
    cols["rest_none"] = int(all(k.until["rest_monster"] is None for k in kids))

    # The nearest node of a type after the node, and the farthest first one when no path avoids the type.
    s.near, s.far = {}, {}
    for t in _NEXT_MIN:
        have = [k.near[t] for k in kids if k.near[t] is not None]
        after = 1 + min(have) if have else None
        cols[f"next_{_TYPE_NAME[t]}_min"] = after or 0
        s.near[t] = 0 if kind == t else after
    for t in _NEXT_MAX:
        after = 1 + max(k.far[t] for k in kids) if kids and all(k.far[t] is not None for k in kids) else None
        cols[f"next_{_TYPE_NAME[t]}_max"] = after or 0
        s.far[t] = 0 if kind == t else after

    # The paths with at least j ELITE nodes: an ELITE node asks its kids for one fewer.
    s.with_elites = []
    for j in range(4):
        need = max(j - int(kind == "E"), 0)
        if not kids:
            got = (0, 0) if need == 0 else None
        else:
            have = [k.with_elites[need] for k in kids if k.with_elites[need] is not None]
            got = (max(v[0] for v in have), min(v[1] for v in have)) if have else None
        s.with_elites.append(None if got is None else (int(kind == "R") + got[0], int(kind == "M") + got[1]))
    for k in (1, 2, 3):
        cols[f"elite{k}_rest_max"], cols[f"elite{k}_monster_min"] = s.with_elites[k] or (0, 0)

    # ELITE nodes entered from a REST: a kid that is an ELITE counts when this node is a REST.
    s.rested = max((k.rested + int(kind == "R" and k.elite) for k in kids), default=0)
    cols["rested_elite_max"] = s.rested

    assert set(cols) == set(COUNT_COLUMNS)
    s.cols = cols
    return s


class _Dp:
    """The states of one map (its symbols and edges, the act and the last row), computed on demand and kept."""

    def __init__(self, map_, act: int, last: int):
        check_map(map_, last)
        self.sym, self.edges = _sym_edges(map_)
        self.act, self.last = act, last
        self.states: dict[tuple[int, int], _State] = {}
        self._flights: dict[int, int] | None = None

    def state(self, node: int, c: int) -> _State:
        """The state of ``node`` with ``c`` charges left: from the states one move away (a drawn successor keeps c, any
        other node of the next row has c - 1; the first row from the root and the boss from the last row keep c)."""
        got = self.states.get((node, c))
        if got is not None:
            return got
        sym, last = self.sym, self.last
        if node == BOSS:
            s = _state(None, (False, False), [])
        elif node == ROOT:
            s = _state(None, (False, False), [self.state(n, c) for n in _row_nodes(sym, 0)])
        else:
            if not (0 <= node < (last + 1) * WIDTH and sym[node] != 0):
                raise ValueError(f"map row {node} is no node on rows 0..{last}")
            y = node // WIDTH
            if y == last:
                kids = [self.state(BOSS, c)]
            else:
                drawn = _drawn(self.edges, node)
                kids = [self.state(n, c) for n in drawn]
                if c > 0:
                    kids += [self.state(n, c - 1) for n in _row_nodes(sym, y + 1) if n not in drawn]
            s = _state(_TYPE_OF.get(sym[node]), _early_late(self.act, y), kids)
        self.states[(node, c)] = s
        return s

    def flights(self, node: int) -> int:
        """``flights_to_burning`` of ``node``: 0 on an EMERALD node; else the least of its drawn successors' and one more
        than the least of the whole next row's; 255 where neither reaches one (the last row, the boss). The root: the
        least of the first row's."""
        if self._flights is None:
            f: dict[int, int] = {BOSS: UNREACHABLE}
            above = UNREACHABLE  # the least of the row above the one being filled
            for y in range(self.last, -1, -1):
                row = _row_nodes(self.sym, y)
                for n in row:
                    if self.sym[n] == SYM_EMERALD:
                        f[n] = 0
                    elif y == self.last:
                        f[n] = UNREACHABLE
                    else:
                        f[n] = min([min(above + 1, UNREACHABLE)] + [f[m] for m in _drawn(self.edges, n)])
                above = min((f[n] for n in row), default=UNREACHABLE)
            f[ROOT] = above
            self._flights = f
        return self._flights[node]


def _dp(map_, act: int, last: int, memo: dict | None) -> _Dp:
    if memo is None:
        return _Dp(map_, act, last)
    key = (np.asarray(map_)[:, :2].tobytes(), act, last)
    dp = memo.get(key)
    if dp is None:
        dp = memo[key] = _Dp(map_, act, last)
    return dp


def node_row(
    map_,
    node: int,
    *,
    act: int,
    charges: int = 0,
    final_act: bool = False,
    emerald_held: bool = False,
    needs_wing: int = 0,
    last: int | None = None,
    memo: dict | None = None,
) -> np.ndarray:
    """The ``[48] uint8`` row of ``node`` (a grid node's ``map`` row, ``BOSS`` or ``ROOT``) by the dynamic program, with
    ``charges`` flights allowed on its paths (**the row's own charges**: for a MAP option, the charges after the move) and
    ``needs_wing`` written as given. ``act`` is ``scalars.act`` (4: TheEnding); ``last`` overrides the act's last row.
    ``memo`` (a dict the caller keeps) reuses a map's states across calls."""
    last = last_row_of(act) if last is None else last
    dp = _dp(map_, act, last, memo)
    # More charges than moves between grid rows change nothing: cap them so the states stay few.
    st = dp.state(node, min(int(charges), last))
    row = np.zeros(PATH_COLS, dtype=np.uint8)
    row[:4] = _identity(dp.sym, node, last)
    for name, v in st.cols.items():
        row[COL[name]] = min(v, 255)
    row[COL["needs_wing"]] = needs_wing
    if not final_act:
        row[COL["green_key"]] = GREEN_OFF
    elif emerald_held:
        row[COL["green_key"]] = GREEN_HELD
    else:
        f = dp.flights(node)
        row[COL["green_key"]] = GREEN_REACHABLE if f <= charges else GREEN_UNREACHABLE
        row[COL["flights_to_burning"]] = f
    return row


def paths_table(
    map_,
    options,
    *,
    act: int,
    current: int | None,
    root: bool,
    charges: int = 0,
    final_act: bool = False,
    emerald_held: bool = False,
    last: int | None = None,
    memo: dict | None = None,
) -> np.ndarray:
    """The ``paths`` table ``[8, 48] uint8`` of one decision (module docs, "The table").

    - ``map_`` ``[106, 3]``, ``options`` ``[n, 12]`` (the observation's tables; only the options' ``kind`` and
      ``ref_row`` are read, rows 0..6). An all-zero ``map`` (no act built: a combat episode) gives an all-zero table.
    - ``act``: ``scalars.act`` (4 is TheEnding: last row 2, no early rows); ``last`` overrides the last row.
    - ``current``: the ``map`` row of the node the player stands on (``BOSS`` from the boss click until the next act's
      map), or None. ``root``: with ``current`` None, whether row 0 is the root (no first room chosen in this act); False
      leaves row 0 zero. ``current_from_map`` derives both from the ``map`` table.
    - ``charges``: Wing Boots' charges held now (``wing_charges``); row 0 counts over the paths they allow, a MAP option's
      row over the paths the charges after its move allow.
    - ``final_act``, ``emerald_held``: ``scalars.final_act`` and ``scalars.emerald_key``, for ``green_key`` and
      ``flights_to_burning``.
    - ``memo``: a dict kept by the caller to reuse a map's states across decisions."""
    memo = {} if memo is None else memo

    def row(node: int, c: int, wing: int) -> np.ndarray:
        return node_row(map_, node, act=act, charges=c, final_act=final_act, emerald_held=emerald_held, needs_wing=wing,
                        last=last, memo=memo)

    return _table(row, map_, options, current, root, charges)


def paths_from_obs(obs, schema, wing_id: int, i=None, *, memo: dict | None = None) -> np.ndarray:
    """``paths_table`` of one observation row from its own tables: ``obs`` maps ``"map"``, ``"options"``, ``"scalars"``
    and ``"relics"`` to arrays (``obs[name][i]`` is read when ``i`` is given). The current node and the root come from
    ``current_from_map``, the act and the green key's two flags from ``scalars``, the charges from ``relics``
    (``wing_id``: Wing Boots' ``relic_id``, ``sts_env.vocab_names()["relic"].index("WingedGreaves") + 1``)."""
    get = (lambda name: obs[name]) if i is None else (lambda name: obs[name][i])
    sc = get("scalars")
    rel = schema["relics"]
    current, root = current_from_map(get("map"))
    return paths_table(
        get("map"),
        get("options"),
        act=int(sc[schema.col("scalars", "act")]),
        current=current,
        root=root,
        charges=wing_charges(get("relics"), wing_id, id_col=rel.col("relic_id"), counter_col=rel.col("counter"),
                             used_up_col=rel.col("used_up")),
        final_act=bool(sc[schema.col("scalars", "final_act")]),
        emerald_held=bool(sc[schema.col("scalars", "emerald_key")]),
        memo=memo,
    )


# ---------------------------------------------------------------------------------------------------------------------
# 3. The batch form: N maps at once, 0 charges
# ---------------------------------------------------------------------------------------------------------------------

_INF = 100  # "no path" in a fewest lane; "never" in the `far` lanes (it absorbs their maximum)
_NEG = -100  # "no path" in a most lane

# The at-or-after lanes of `_State`, as two int8 stacks `[lanes, 7, N]` (x before the maps, so that a shift along x
# leaves long contiguous runs): the ones a node takes the fewest of over its successors and the ones it takes the most of.
_LO, _ULO, _NEAR, _WM = slice(0, 9), slice(9, 13), slice(13, 17), slice(17, 21)  # fewest: counters, until, near, monsters
_HI, _UHI, _FAR, _WR, _RE = slice(0, 9), slice(9, 13), slice(13, 16), slice(16, 20), slice(20, 22)  # most
# The boss's lanes: nothing counted; no stop, no type and (`far`) never one; no ELITE node; no ELITE entered from a REST.
_BOSS_MIN = [0] * 9 + [_INF] * 4 + [_INF] * 4 + [0, _INF, _INF, _INF]
_BOSS_MAX = [0] * 9 + [_NEG] * 4 + [_INF] * 3 + [0, _NEG, _NEG, _NEG] + [0, 0]


def _pull(v: np.ndarray, masks, fill: int, red) -> np.ndarray:
    """For every cell of a row, ``red`` (``np.minimum`` or ``np.maximum``) over its drawn successors of the next row's
    lanes ``v`` ``[L, 7, N]``; ``fill`` where a cell has none. ``masks``: the row's three edge bits (``_edge_masks``)."""
    left, up, right = masks
    f = v.dtype.type(fill)
    out = np.where(up, v, f)
    out[:, 1:] = red(out[:, 1:], np.where(left, v[:, :-1], f))  # a cell x >= 1 with an edge to x - 1
    out[:, :-1] = red(out[:, :-1], np.where(right, v[:, 1:], f))  # a cell x <= 5 with an edge to x + 1
    return out


def _edge_masks(e: np.ndarray):
    """A row's edges ``[7, N]`` as ``_pull``'s masks: bit 0 of cells 1..6, bit 1 of every cell, bit 2 of cells 0..5."""
    return (e[1:] & 1) != 0, (e & 2) != 0, (e[:-1] & 4) != 0


def _over_row(v: np.ndarray, ex: np.ndarray, fill: int, red) -> np.ndarray:
    """``red`` over the nodes of a row (``ex`` ``[7, N]``) of its lanes ``v`` ``[L, 7, N]``, as ``[L, 1, N]``: what the
    root, whose successors are the whole first row, pulls."""
    return red.reduce(np.where(ex, v, v.dtype.type(fill)), axis=1, keepdims=True)


def _check_maps(sym: np.ndarray, edg: np.ndarray, last: int) -> None:
    """``check_map`` for ``[N, 15, 7]`` symbols and edges."""
    for y in range(last):
        ex, e, nxt = sym[:, y] != 0, edg[:, y], sym[:, y + 1] != 0
        ok = (e & 7) != 0
        ok[:, 0] &= (e[:, 0] & 1) == 0
        ok[:, -1] &= (e[:, -1] & 4) == 0
        ok[:, 1:] &= ((e[:, 1:] & 1) == 0) | nxt[:, :-1]
        ok &= ((e & 2) == 0) | nxt
        ok[:, :-1] &= ((e[:, :-1] & 4) == 0) | nxt[:, 1:]
        bad = ex & ~ok
        if bad.any():
            n, x = np.argwhere(bad)[0]
            raise ValueError(f"{int(bad.any(axis=1).sum())} maps outside the contract on row {y} (first: map {n}, node ({x}, {y}): "
                             "a drawn edge to no node, or no drawn successor below the last row)")


def _node_step(pmin: np.ndarray, pmax: np.ndarray, is_: dict, gate: tuple[bool, bool], want_cols: bool):
    """A row of nodes (X = 7; or the root, X = 1) from what it pulls from its successors (``pmin`` ``[21, X, N]``,
    ``pmax`` ``[22, X, N]``; ``is_``: the nodes' types as bool ``[X, N]``; ``gate``: the row's (early, late)): its count
    columns ``[N, X, 48]`` (int16, the identity and green key columns left 0; None unless ``want_cols``) and its own
    at-or-after lanes ``(nmin, nmax)``. The same rules as ``_state``, written over arrays."""
    i8 = np.int8
    inf, neg, zero = i8(_INF), i8(_NEG), i8(0)
    m, e, r, s, v = (is_[t] for t in _TYPES)
    nmin, nmax = np.empty_like(pmin), np.empty_like(pmax)

    own = np.stack([m, e, r, s, v, e & gate[0], r & gate[0], e & gate[1], r & gate[1]]).astype(i8)
    nmin[_LO], nmax[_HI] = own + pmin[_LO], own + pmax[_HI]

    fight = m | e
    counted = np.stack([m, e, fight, fight]).astype(i8)  # `_UNTIL`'s order
    stop = np.stack([r, r, r, s])
    have_stop = pmin[_ULO] < inf
    after_lo = np.where(have_stop, counted + pmin[_ULO], inf)
    after_hi = np.where(have_stop, counted + pmax[_UHI], neg)
    nmin[_ULO], nmax[_UHI] = np.where(stop, zero, after_lo), np.where(stop, zero, after_hi)

    have_near = pmin[_NEAR] < inf
    after_near = np.where(have_near, pmin[_NEAR] + i8(1), inf)
    nmin[_NEAR] = np.where(np.stack([s, r, e, v]), zero, after_near)  # `_NEXT_MIN`'s order

    never = pmax[_FAR] >= inf
    after_far = np.where(never, inf, pmax[_FAR] + i8(1))
    nmax[_FAR] = np.where(np.stack([e, r, s]), zero, after_far)  # `_NEXT_MAX`'s order

    one_fewer = [0, 0, 1, 2]  # an ELITE node asks its successors for max(j - 1, 0) more
    got_r = np.where(e, pmax[_WR][one_fewer], pmax[_WR])
    got_m = np.where(e, pmin[_WM][one_fewer], pmin[_WM])
    n_wr = np.where(got_r >= 0, got_r + r.astype(i8), neg)
    n_wm = np.where(got_m < inf, got_m + m.astype(i8), inf)
    nmax[_WR], nmin[_WM] = n_wr, n_wm

    n_re = np.where(r, pmax[_RE][1], pmax[_RE][0])  # lane 1 is "plus one where the successor is an ELITE"
    nmax[_RE] = np.stack([n_re, n_re + e.astype(i8)])
    if not want_cols:
        return None, nmin, nmax

    cols = np.zeros((*m.shape[::-1], PATH_COLS), dtype=np.int16)

    def put(name: str, value: np.ndarray) -> None:  # value [X, N]
        cols[..., COL[name]] = value.T

    for k, name in enumerate([f"end_{_TYPE_NAME[t]}" for t in _TYPES] + list(_GATED)):
        put(name + "_min", nmin[_LO][k])
        put(name + "_max", nmax[_HI][k])
    for k, name in enumerate(_UNTIL):
        put(name + "_min", np.where(have_stop[k], after_lo[k], 0))
        put(name + "_max", np.where(have_stop[k], after_hi[k], 0))
    put("rest_none", ~have_stop[0])
    for k, t in enumerate(_NEXT_MIN):
        put(f"next_{_TYPE_NAME[t]}_min", np.where(have_near[k], after_near[k], 0))
    for k, t in enumerate(_NEXT_MAX):
        put(f"next_{_TYPE_NAME[t]}_max", np.where(never[k], 0, after_far[k]))
    for k in (1, 2, 3):
        put(f"elite{k}_rest_max", np.where(n_wr[k] >= 0, n_wr[k], 0))
        put(f"elite{k}_monster_min", np.where(n_wm[k] < inf, n_wm[k], 0))
    put("rested_elite_max", n_re)
    return cols, nmin, nmax


def _batch_pass(maps: np.ndarray, act: int, last: int, want_rows):
    """The backward pass over the rows of ``maps`` ``[N, 106, 3]``: yields ``(y, rec)`` for y = last .. 0 with ``rec``
    ``[N, 7, 48] uint8`` the rows of grid row y's cells (None when ``want_rows``, a set, does not hold y; None wants every
    row), then ``(-1, rec)`` with ``rec`` ``[N, 48]`` the root's. Columns 19 and 20 are left 0 and column 21 holds the raw
    ``flights_to_burning`` (``_finish`` applies the green key's rules); a cell without a node is all zero."""
    maps = np.asarray(maps)
    if maps.ndim != 3 or maps.shape[1:] != (MAP_ROWS, 3):
        raise ValueError(f"maps: shape {maps.shape}, expected [N, {MAP_ROWS}, 3]")
    n = len(maps)
    sym = maps[:, :GRID, 0].reshape(n, HEIGHT, WIDTH)
    edg = maps[:, :GRID, 1].reshape(n, HEIGHT, WIDTH)
    _check_maps(sym, edg, last)
    # Rows 0..last as [row, 7, N].
    sym = np.ascontiguousarray(sym[:, : last + 1].transpose(1, 2, 0))
    edg = np.ascontiguousarray(edg[:, : last + 1].transpose(1, 2, 0))

    def boss(values) -> np.ndarray:
        return np.broadcast_to(np.array(values, dtype=np.int8)[:, None, None], (len(values), WIDTH, n)).copy()

    smin, smax = boss(_BOSS_MIN), boss(_BOSS_MAX)  # the row above's lanes; above the last row, the boss's in every cell
    flights = np.full((1, WIDTH, n), UNREACHABLE, dtype=np.int16)
    above_min = np.full((1, n), UNREACHABLE, dtype=np.int16)  # the least flights of the row above
    into_boss = _edge_masks(np.full((WIDTH, n), 2, dtype=np.uint8))  # the last row: every node straight into the boss
    ex = np.zeros((WIDTH, n), dtype=bool)
    for y in range(last, -1, -1):
        s_y = sym[y]
        ex = s_y != 0
        masks = into_boss if y == last else _edge_masks(edg[y])
        is_ = {
            "M": s_y == SYM_MONSTER,
            "E": (s_y == SYM_ELITE) | (s_y == SYM_EMERALD),
            "R": s_y == SYM_REST,
            "S": s_y == SYM_SHOP,
            "V": s_y == SYM_EVENT,
        }
        want = want_rows is None or y in want_rows
        cols, smin, smax = _node_step(_pull(smin, masks, _INF, np.minimum), _pull(smax, masks, _NEG, np.maximum), is_,
                                      _early_late(act, y), want)
        # Flights to the burning elite: 0 on it; else a drawn successor's, or one more than the row above's least.
        if y == last:
            fl = np.full((WIDTH, n), UNREACHABLE, dtype=np.int16)
        else:
            fl = np.minimum(_pull(flights, masks, UNREACHABLE, np.minimum)[0], np.minimum(above_min + 1, UNREACHABLE))
        fl = np.where(ex, np.where(s_y == SYM_EMERALD, 0, fl), UNREACHABLE).astype(np.int16)
        flights, above_min = fl[None], fl.min(axis=0, keepdims=True)
        if want:
            cols[..., COL["exists"]] = 1
            cols[..., COL["symbol"]] = s_y.T
            cols[..., COL["row"]] = y + 1
            cols[..., COL["to_boss"]] = last + 1 - y
            cols[..., COL["flights_to_burning"]] = fl.T
            yield y, np.where(ex.T[..., None], np.minimum(cols, 255), 0).astype(np.uint8)
        else:
            yield y, None
    # The root: every first-row node is a successor; no type, no row.
    none = np.zeros((1, n), dtype=bool)
    cols, _, _ = _node_step(_over_row(smin, ex, _INF, np.minimum), _over_row(smax, ex, _NEG, np.maximum),
                            dict.fromkeys(_TYPES, none), (False, False), True)
    cols[..., COL["exists"]] = 1
    cols[..., COL["to_boss"]] = last + 2
    cols[..., COL["flights_to_burning"]] = above_min.T
    yield -1, np.minimum(cols[:, 0], 255).astype(np.uint8)


def _finish(rec: np.ndarray, final_act, emerald_held) -> np.ndarray:
    """Columns 19 and 21 of rows ``rec`` ``[N, ..., 48]`` (column 21 the raw flights) under the green key's rules with 0
    charges; ``final_act`` and ``emerald_held`` are scalars or ``[N]`` arrays. Rows that describe no node stay zero."""
    n = len(rec)
    shape = (n,) + (1,) * (rec.ndim - 2)
    final = np.broadcast_to(np.asarray(final_act, dtype=bool), (n,)).reshape(shape)
    held = np.broadcast_to(np.asarray(emerald_held, dtype=bool), (n,)).reshape(shape)
    raw = rec[..., COL["flights_to_burning"]]
    live = rec[..., COL["exists"]] != 0
    green = np.where(~final, GREEN_OFF, np.where(held, GREEN_HELD, np.where(raw == 0, GREEN_REACHABLE, GREEN_UNREACHABLE)))
    rec[..., COL["green_key"]] = np.where(live, green, 0)
    rec[..., COL["flights_to_burning"]] = np.where(live & final & ~held, raw, 0)
    return rec


def _boss_rows(maps: np.ndarray) -> np.ndarray:
    """The boss's rows ``[N, 48]`` before ``_finish``: nothing on its path, no rest after it, no burning elite."""
    rec = np.zeros((len(maps), PATH_COLS), dtype=np.uint8)
    rec[:, COL["exists"]] = 1
    rec[:, COL["symbol"]] = np.asarray(maps)[:, BOSS, 0]
    rec[:, COL["row"]] = BOSS_NODE_ROW
    rec[:, COL["rest_none"]] = 1
    rec[:, COL["flights_to_burning"]] = UNREACHABLE
    return rec


#: Maps per pass: the lanes of a chunk stay in the cache.
BATCH_CHUNK = 8192


def batch_nodes(maps, nodes, *, act: int = 1, final_act=False, emerald_held=False, last: int | None = None) -> np.ndarray:
    """The rows of given nodes of N maps with 0 charges: ``maps`` ``[N, 106, 3]``, ``nodes`` ``[N, K]`` ``map`` rows (a
    grid node, ``BOSS``, ``ROOT``; ``NO_NODE`` or a cell without a node on rows ``0..last`` gives a zero row) ->
    ``[N, K, 48] uint8``: ``node_row(maps[n], nodes[n, k], charges=0, ...)`` of each, ``needs_wing`` 0. One ``act`` (and
    ``last``) for the batch; ``final_act`` and ``emerald_held`` are scalars or ``[N]`` arrays."""
    last = last_row_of(act) if last is None else last
    maps = np.asarray(maps)
    nodes = np.asarray(nodes)
    if nodes.ndim != 2 or len(nodes) != len(maps):
        raise ValueError(f"nodes: shape {nodes.shape}, expected [{len(maps)}, K]")
    out = np.zeros((*nodes.shape, PATH_COLS), dtype=np.uint8)
    for a in range(0, len(maps), BATCH_CHUNK):
        m, nd, o = maps[a : a + BATCH_CHUNK], nodes[a : a + BATCH_CHUNK], out[a : a + BATCH_CHUNK]
        on_grid = (nd >= 0) & (nd < (last + 1) * WIDTH)
        want = set(np.unique(nd[on_grid] // WIDTH).tolist())
        for y, rec in _batch_pass(m, act, last, want_rows=want):
            if y == -1:
                i, k = np.nonzero(nd == ROOT)
                o[i, k] = rec[i]
            elif rec is not None:
                i, k = np.nonzero(on_grid & (nd // WIDTH == y))
                o[i, k] = rec[i, nd[i, k] % WIDTH]
        i, k = np.nonzero(nd == BOSS)
        o[i, k] = _boss_rows(m)[i]
    return _finish(out, final_act, emerald_held)


def batch_root(maps, *, act: int = 1, final_act=False, emerald_held=False, last: int | None = None) -> np.ndarray:
    """The root's row for each of N maps ``[N, 106, 3]`` with 0 charges: ``[N, 48] uint8`` (``node_row(map, ROOT, ...)``
    of each)."""
    nodes = np.full((len(maps), 1), ROOT)
    return batch_nodes(maps, nodes, act=act, final_act=final_act, emerald_held=emerald_held, last=last)[:, 0]


def batch_all(maps, *, act: int = 1, final_act=False, emerald_held=False, last: int | None = None) -> np.ndarray:
    """Every node's row for each of N maps with 0 charges: ``[N, 107, 48] uint8``, indexed by ``map`` row (grid cells
    0..104, zero where there is no node on rows ``0..last``; 105 the boss; 106 = ``ROOT``). For tests and small N: it
    holds 5 KB a map."""
    nodes = np.broadcast_to(np.arange(MAP_ROWS + 1), (len(maps), MAP_ROWS + 1))
    return batch_nodes(maps, nodes, act=act, final_act=final_act, emerald_held=emerald_held, last=last)
