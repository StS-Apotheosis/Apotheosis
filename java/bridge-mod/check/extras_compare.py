#!/usr/bin/env python3
"""Holds the bridge mod's side values (`selfsts.canon.Extras`, read from the real game's objects) against the
engine's own (`sts_engine::canonical::load::extras`), key by key, at the same decision of the same episode.

One lockstep campaign writes both: the oracle's probe writes the Java side values at every decision
(`STS_ORACLE_DUMPABLE_PROBE=DIR_J`, `STS_ORACLE_DUMPABLE_PROBE_EXTRAS=1`), the driver the engine's
(`STS_DIFF_ENGINE_EXTRAS=DIR_E`):

    rm -rf runs/probe/xj runs/probe/xe && mkdir -p runs/probe/xj runs/probe/xe && \
        STS_ORACLE_DUMPABLE_PROBE=$PWD/runs/probe/xj STS_ORACLE_DUMPABLE_PROBE_EXTRAS=1 \
        STS_DIFF_ENGINE_EXTRAS=$PWD/runs/probe/xe cargo run --profile opt -p sts-oracle --bin sts-diff -- \
        --preset survival --runs 48 --stop none --final-act --base-seed 7 --workers 16 -q --no-corpus
    python3 java/bridge-mod/check/extras_compare.py runs/probe/xj runs/probe/xe

A decision is the pair (seed, step). The two values are compared recursively: an object's key absent on one side
equals null on the other (the reader takes the two alike), a list's entries one by one, every scalar by type and
value. `courier_counter` is the engine's own (the mod leaves it out) and is not compared. One tolerance, counted:
`campfire_hide_timer` once both sides are below zero. The campfire hides when the timer first goes below zero, and
from then on the game keeps subtracting every frame it spends in the room, frames the engine does not count: past
zero the value is a frame count that nothing reads (canonical_state.md §6 `campfire`).

**One episode per oracle JVM.** The screens are static objects of the game's process, and what a run leaves in them
the next run finds (the boss relic screen's cancel button, shown since the last act's end): the mod's value is then
the game's own, where the engine's is a new process's. The comparison is exact only where no earlier episode ran in
the JVM: play at most as many episodes per campaign as workers (`--runs 48 --only 0,...,15`, then `16,...,31`, ...);
the first line printed says how many episodes each JVM played. Scenario fights (`--combats`) have no map on the
engine's side: `--ignore map_rooms` there. Prints, per decision kind,
the decisions compared and how many were equal, what the compared values held (so "equal" is not "both empty"),
and every path that differed with examples; exits 1 on any difference, on a Java line with no engine line, on an
engine line no Java line matched (but each episode's last, the run's end, where the mod writes no side values),
on a (seed, step) written twice on either side (an episode played again: its lines cannot be told apart), or when a
kind of `--need` was not compared. Standard library only.
"""

import argparse
import collections
import json
import pathlib
import re
import sys

KINDS = [
    "COMBAT_TURN", "HAND_SELECT", "GRID_SELECT", "CARD_CHOICE", "CARD_REWARD", "COMBAT_REWARD", "MAP", "BOSS_RELIC",
    "SHOP", "CAMPFIRE", "CHEST", "NEOW", "EVENT", "MATCH_GAME",
]
DEFAULT_NEED = [k for k in KINDS if k != "MATCH_GAME"]
ENGINE_ONLY = {"courier_counter"}
TAIL = re.compile(r'"seed":(-?\d+),"step":(\d+)\}\s*$')


def files(path):
    p = pathlib.Path(path)
    return sorted(p.glob("*.ndjson")) if p.is_dir() else [p]


def engine_index(path):
    """(seed, step) -> (file, offset) of the engine's lines (serde writes an object's keys sorted: seed and step last),
    and the keys written more than once."""
    index = {}
    repeated = []
    for f in files(path):
        with open(f, "rb") as fh:
            while True:
                at = fh.tell()
                line = fh.readline()
                if not line:
                    break
                m = TAIL.search(line[-80:].decode("utf-8", "replace"))
                if m is None:
                    raise SystemExit(f"{f}: a line without seed and step at byte {at}")
                key = (int(m.group(1)), int(m.group(2)))
                if key in index:
                    repeated.append(key)
                index[key] = (f, at)
    return index, repeated


def diffs(a, b, path, out, skip=()):
    """The paths at which the mod's value `a` and the engine's `b` differ (`skip`: top-level keys left out)."""
    if isinstance(a, dict) and isinstance(b, dict):
        for k in sorted(set(a) | set(b)):
            if not path and k in skip:
                continue
            diffs(a.get(k), b.get(k), f"{path}.{k}" if path else k, out)
    elif isinstance(a, list) and isinstance(b, list):
        if len(a) != len(b):
            out.append((path + "[len]", len(a), len(b)))
            return
        for i, (x, y) in enumerate(zip(a, b)):
            diffs(x, y, f"{path}[{i}]", out)
    elif type(a) is not type(b) or a != b:
        if path == "campfire_hide_timer" and past_zero(a) and past_zero(b):
            out.append((path, None, None))  # tolerated (module docs): counted by the caller, not a difference
        else:
            out.append((path, a, b))


def past_zero(bits):
    """Whether an f32 bit string (`"0x%08x"`) is a float below zero."""
    try:
        v = int(bits, 16)
    except (TypeError, ValueError):
        return False
    return v > 0x80000000


def held(x, kind, what):
    """What a decision's (Java) side values hold, counted per kind."""
    s = x.get("screens") or {}
    cr = s.get("combat_reward") or {}
    rewards = cr.get("rewards") or []
    marks = {
        "ui.proceed shown": (x.get("ui") or {}).get("proceed_hidden") is False,
        "ui.cancel shown": (x.get("ui") or {}).get("cancel_hidden") is False,
        "shop": "shop" in s and s["shop"] is not None,
        "shop_seen true": x.get("shop_seen") is True,
        "shop_seen false": x.get("shop_seen") is False,
        "rewards non-empty": bool(rewards),
        "room slot null": any(v is None for v in cr.get("room_slots") or []),
        "relic_link set": any(isinstance(it, dict) and it.get("relic_link") is not None for it in rewards),
        "side cards": bool(s.get("cards")),
        "r_item set": (s.get("card_reward") or {}).get("r_item") is not None,
        "grid.hovered set": (s.get("grid") or {}).get("hovered") is not None,
        "grid.selected_count > 0": ((s.get("grid") or {}).get("selected_count") or 0) > 0,
        "campfire timer": x.get("campfire_hide_timer") is not None,
    }
    for name, yes in marks.items():
        if yes:
            what[name][kind] += 1


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("java", help="the probe's directory or file (the mod's side values)")
    ap.add_argument("engine", help="the driver's directory or file (the engine's side values)")
    ap.add_argument("--need", default=",".join(DEFAULT_NEED), help="kinds that must be compared, comma-separated")
    ap.add_argument("--show", type=int, default=3, help="examples printed per differing path")
    ap.add_argument("--ignore", default="", help="top-level keys left out of the comparison, comma-separated (said in the output)")
    a = ap.parse_args()

    index, engine_repeated = engine_index(a.engine)
    java_keys = set()
    java_repeated = []
    matched = set()
    terminal = set()
    ignored = [k for k in a.ignore.split(",") if k]
    skip = ENGINE_ONLY | set(ignored)
    per_jvm = []
    handles = {}
    compared = collections.Counter()
    equal = collections.Counter()
    what = collections.defaultdict(collections.Counter)
    by_path = collections.defaultdict(list)
    path_kinds = collections.defaultdict(collections.Counter)
    tolerated = collections.Counter()
    unmatched = []
    errors = []
    for f in files(a.java):
        per_jvm.append(set())
        with open(f, encoding="utf-8") as fh:
            for line in fh:
                if not line.strip():
                    continue
                m = json.loads(line)
                per_jvm[-1].add(m.get("seed"))
                kind = m.get("kind")
                if kind == "BETWEEN":
                    continue
                key = (m["seed"], m["step"])
                if key in java_keys:
                    java_repeated.append(key)
                    continue
                java_keys.add(key)
                if kind == "TERMINAL":  # the run's end: no side values on the mod's side, the engine's line not compared
                    terminal.add(key)
                    if key not in index:
                        unmatched.append(key)
                    continue
                if "extras" not in m:
                    errors.append({k: m.get(k) for k in ("seed", "step", "kind", "extras_error", "probe_error")})
                    continue
                if key not in index:
                    unmatched.append(key)
                    continue
                matched.add(key)
                ef, at = index[key]
                if ef not in handles:
                    handles[ef] = open(ef, "rb")
                handles[ef].seek(at)
                e = json.loads(handles[ef].readline())
                compared[kind] += 1
                held(m["extras"], kind, what)
                out = []
                diffs(m["extras"], e["extras"], "", out, skip)
                if any(d == ("campfire_hide_timer", None, None) for d in out):
                    tolerated[kind] += 1
                    out = [d for d in out if d != ("campfire_hide_timer", None, None)]
                timer = m["extras"].get("campfire_hide_timer")
                if timer is not None and not past_zero(timer):
                    what["campfire timer not past zero"][kind] += 1
                if not out:
                    equal[kind] += 1
                seen = set()
                for path, mod, engine in out:
                    generic = re.sub(r"\[\d+\]", "[]", path)
                    if generic not in seen:
                        seen.add(generic)
                        path_kinds[generic][kind] += 1
                    if len(by_path[generic]) < a.show:
                        by_path[generic].append({"seed": m["seed"], "step": m["step"], "kind": kind, "screen": m.get("screen"),
                                                 "room": m.get("room"), "path": path, "mod": mod, "engine": engine})

    total = sum(compared.values())
    print(f"{len(per_jvm)} oracle JVMs, {sum(len(s) for s in per_jvm)} episodes, at most {max((len(s) for s in per_jvm), default=0)} in one JVM"
          + (f"; NOT COMPARED by --ignore: {', '.join(ignored)}" if ignored else ""))
    print(f"{total} decisions compared (the mod's side values against the engine's), {sum(equal.values())} equal")
    print(f"{'kind':<14} {'compared':>9} {'equal':>9}")
    for k in KINDS + sorted(set(compared) - set(KINDS)):
        print(f"{k:<14} {compared[k]:>9} {equal[k]:>9}")
    if tolerated:
        print(f"tolerated: campfire_hide_timer past zero on both sides at {sum(tolerated.values())} decisions ("
              + ", ".join(f"{k} {n}" for k, n in sorted(tolerated.items())) + ")")
    print("what the compared values held (decisions per kind):")
    for name in sorted(what):
        print(f"  {name}: " + ", ".join(f"{k} {n}" for k, n in sorted(what[name].items())))
    for path in sorted(by_path):
        n = sum(path_kinds[path].values())
        print(f"DIFFERENCE at {path}: {n} decisions (" + ", ".join(f"{k} {c}" for k, c in sorted(path_kinds[path].items())) + ")")
        for ex in by_path[path]:
            print("  " + json.dumps(ex, sort_keys=True)[:700])
    engine_only = sorted(set(index) - matched - terminal)
    print(f"engine lines: {len(index)}; {len(matched)} compared, {len(terminal & set(index))} at a run's end (not compared), "
          f"{len(engine_only)} never matched")
    if engine_only:
        print(f"ENGINE LINES NO JAVA LINE MATCHED: {len(engine_only)}, e.g. {engine_only[:5]}")
    repeated = len(engine_repeated) + len(java_repeated)
    if repeated:
        print(f"REPEATED (seed, step): {len(java_repeated)} on the Java side, {len(engine_repeated)} on the engine's, "
              f"e.g. {(java_repeated + engine_repeated)[:5]}")
    if unmatched:
        print(f"NO ENGINE LINE for {len(unmatched)} decisions, e.g. {unmatched[:3]}")
    if errors:
        print(f"NO SIDE VALUES on {len(errors)} of the probe's lines, e.g. {errors[:3]}")
    need = [k for k in a.need.split(",") if k]
    missed = [k for k in need if not compared[k]]
    if missed:
        print("NOT COMPARED: " + ", ".join(missed))
    differing = total - sum(equal.values())
    print(f"result: {total} compared, {differing} with a difference, {len(by_path)} differing paths, "
          f"{len(unmatched)} unmatched, {len(engine_only)} engine lines never matched, {repeated} repeated, "
          f"{len(errors)} without side values, {len(missed)} kinds not compared")
    return 1 if differing or unmatched or engine_only or repeated or errors or missed or not total else 0


if __name__ == "__main__":
    sys.exit(main())
