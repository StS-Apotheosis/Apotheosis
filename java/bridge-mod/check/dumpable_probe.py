#!/usr/bin/env python3
"""Checks the oracle's dumpable probe (java/oracle/src/sts/oracle/DumpableProbe.java): the bridge mod's
`selfsts.canon.Dumpable` must say "dumpable" exactly where the oracle stands at a settled decision.

    rm -rf runs/probe/b && mkdir -p runs/probe/b && STS_ORACLE_DUMPABLE_PROBE=$PWD/runs/probe/b cargo run --profile opt \
        -p sts-oracle --bin sts-diff -- --preset survival --runs 48 --stop none --final-act --base-seed 7 --workers 16 \
        -q --no-corpus
    python3 java/bridge-mod/check/dumpable_probe.py runs/probe/b

(48 whole runs through every act, seconds on xxxxxx: every kind; a fight's card choices are few there, so a second
campaign of fights reaches them: `--combats 600 --loadout stress --cards @implemented --relics @implemented --potions
@implemented --encounters @implemented --base-seed 11`, checked with `--need
COMBAT_TURN,HAND_SELECT,GRID_SELECT,CARD_CHOICE`. The probe's variable reaches the oracle's JVMs of `cargo xtask
oracle-gate --inputs FILE` too: the same episodes at 1/60 s and 1/144 s frames, FAST_MODE on and off, and with
`--o12-check --o12-only` the arms without the oracle's hold of the DEFERRED effects.) The probe appends: give each
campaign a new directory.

Each argument is a probe file or a directory of them. Prints the decisions by kind (and by where they stand:
the screen, in or out of a fight, the screen behind) and exits 1 on any difference:

  * a decision of the oracle's at which Dumpable says no, or names another kind, other than the designed
    difference (`transformPreview` at a grid: a transform's confirm step, whose preview timer, a field of the
    state, runs on real time, a curse's preview drawing cardRng);
  * a BETWEEN line: a frame boundary the oracle pumped past at which Dumpable said yes;
  * a decision at which the side values (`Extras`) did not build, or a probe error;
  * with the probe's stability test on (`STS_ORACLE_DUMPABLE_PROBE_IDLE=20`: at every dumpable decision the state as
    the mod writes it, then 20 frames with no input and the state again after each), a decision whose state or kind
    moved by itself;
  * a kind of `--need` (default: every kind but the rare MATCH_GAME) that no run reached.

A TERMINAL line (the run's end) must not be dumpable. Standard library only.
"""

import argparse
import collections
import json
import pathlib
import sys

KINDS = [
    "COMBAT_TURN", "HAND_SELECT", "GRID_SELECT", "CARD_CHOICE", "CARD_REWARD", "COMBAT_REWARD", "MAP", "BOSS_RELIC",
    "SHOP", "CAMPFIRE", "CHEST", "NEOW", "EVENT", "MATCH_GAME",
]
DEFAULT_NEED = [k for k in KINDS if k != "MATCH_GAME"]
# The oracle's decisions that are not dumpable by design (Dumpable's class docs): the blocker, and where alone it
# counts as designed (the line's kind and its screen, None for no screen).
BY_DESIGN = {"transformPreview": ("GRID_SELECT", "GRID")}


def designed_difference(m):
    where = BY_DESIGN.get(m.get("blocker"))
    screen = m.get("screen") if m.get("screen_up") else None
    return where is not None and where == (m.get("kind"), screen)


def lines(paths):
    for p in paths:
        p = pathlib.Path(p)
        files = sorted(p.glob("*.ndjson")) if p.is_dir() else [p]
        for f in files:
            with open(f, encoding="utf-8") as fh:
                for n, line in enumerate(fh, 1):
                    if line.strip():
                        try:
                            yield json.loads(line)
                        except ValueError as e:
                            raise SystemExit(f"{f}:{n}: not a JSON line ({e})")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("paths", nargs="+")
    ap.add_argument("--need", default=",".join(DEFAULT_NEED), help="kinds that must be reached, comma-separated")
    ap.add_argument("--show", type=int, default=10, help="differences printed per class")
    a = ap.parse_args()

    by_kind = collections.Counter()
    by_place = collections.Counter()
    ok = collections.Counter()
    designed = collections.Counter()
    tested = collections.Counter()
    unstable = collections.Counter()
    events = collections.Counter()
    idle = set()
    bad = collections.defaultdict(list)
    seeds = set()
    frames = 0
    total = 0
    for m in lines(a.paths):
        total += 1
        seeds.add(m.get("seed"))
        kind = m.get("kind")
        if "probe_error" in m:
            bad["probe error"].append(m)
            continue
        if kind == "BETWEEN":
            bad["dumpable between decisions"].append(m)
            continue
        frames += m.get("frames_between", 0)
        by_kind[kind] += 1
        if kind == "TERMINAL":
            if m.get("dumpable"):
                bad["dumpable at the run's end"].append(m)
            continue
        fight = "fight" if m.get("phase") == "COMBAT" else "no fight"
        screen = m.get("screen") if m.get("screen_up") else "no screen"
        by_place[(kind, screen, fight, m.get("previous_screen") or "-", m.get("room") or "-")] += 1
        if kind in ("NEOW", "EVENT", "MATCH_GAME") and m.get("event"):
            events[m["event"]] += 1
        if "idle_frames" in m:
            idle.add(m["idle_frames"])
            tested[kind] += 1
            if not m.get("stable"):
                unstable[kind] += 1
                bad["moved with no input (the stability test)"].append(m)
                continue
        if m.get("extras_ok") is False:
            bad["the side values did not build"].append(m)
            continue
        if not m.get("dumpable"):
            if designed_difference(m):
                designed[(kind, m.get("blocker"))] += 1
            else:
                bad["not dumpable at a decision"].append(m)
        elif m.get("dumpable_kind") != kind:
            bad["another kind"].append(m)
        elif not m.get("extras_ok"):
            bad["the side values did not build"].append(m)
        else:
            ok[kind] += 1

    print(f"{total} lines, {len(seeds)} seeds, {frames} frame boundaries between decisions (none dumpable unless listed)")
    print(f"{'kind':<14} {'decisions':>9} {'dumpable':>9} {'by design':>9}")
    for k in KINDS + sorted(set(by_kind) - set(KINDS)):
        if by_kind[k] or k in KINDS:
            d = sum(n for (kk, _), n in designed.items() if kk == k)
            print(f"{k:<14} {by_kind[k]:>9} {ok[k]:>9} {d:>9}")
    for (k, b), n in sorted(designed.items()):
        print(f"by design: {n} {k} not dumpable ({b})")
    if idle:
        frames_text = ", ".join(str(k) for k in sorted(idle))
        print(f"stability ({frames_text} frames with no input at each dumpable decision): {sum(tested.values())} tested, "
              f"{sum(unstable.values())} moved")
        print(f"{'kind':<14} {'tested':>9} {'moved':>9}")
        for k in KINDS:
            print(f"{k:<14} {tested[k]:>9} {unstable[k]:>9}")
    if events:
        print(f"events at a decision: {len(events)} classes: " + ", ".join(f"{e} {n}" for e, n in sorted(events.items())))
    print("where (kind, screen, fight, the screen behind, room):")
    for key, n in sorted(by_place.items()):
        print(f"  {n:>7}  " + ", ".join(key))
    need = [k for k in a.need.split(",") if k]
    missed = [k for k in need if not by_kind[k]]
    differences = sum(len(v) for v in bad.values())
    for what, ms in sorted(bad.items()):
        print(f"DIFFERENCE: {what}: {len(ms)}")
        for m in ms[: a.show]:
            print("  " + json.dumps({k: v for k, v in m.items() if k != "extras"}, sort_keys=True))
    if missed:
        print("NOT REACHED: " + ", ".join(missed))
    decisions = sum(n for k, n in by_kind.items() if k != "TERMINAL")
    print(f"result: {decisions} decisions, {differences} differences, {len(missed)} kinds not reached")
    return 1 if differences or missed or not decisions else 0


if __name__ == "__main__":
    sys.exit(main())
