"""Watching: the bridge mod's own view of the game held against the engine, while CommunicationMod plays (step 2 of a
bridge of our own, ``docs/research/2026-12-30-own-mod/HANDOFF.md``).

    uv run python -m sts_bridge.watch [RUN_DIR ...]      (default: the newest run under runs/bridge that has a watch)

**What is compared.** Since version 32 the mod works out at every frame, by the code lockstep verifies
(``java/decisions``), whether the game stands at a decision, which one and what is legal there (its class ``Watch``; on
under ``-Dselfsts.watch=on``, `launch`'s default). The engine says the same of itself after every input. If the two always
agree, the agent can one day be told by the mod where the game stands, and answer in the engine's words, with no
CommunicationMod in between. Nothing here plays: a run goes the same way with the watch and without (``--no-watch``).

**The log** (``watch.ndjson`` in the run's folder, written by `Watcher`), in order:

- ``{"t", "f", "ms", "ev", "looks", "us", "max_us"}``: a state message's watch (`Watcher.take`): the mod's frame count and
  clock when the message was built, and what happened since the message before: ``["=", frame, ms, q, d(, legal)]`` a
  look that differs from the last, ``["C", frame, ms, command]`` a command carried out (the agent's ``state`` and ``wait``
  polls left out, and a message with nothing else to tell). A look may end in ``early``: ``["=", frame, ms, q, d, legal,
  early]``, the decision that stands while cards are only on their way (below). ``q`` is the oracle's test on the live game: a decision's kind,
  ``-`` (quiet, no decision) or ``!`` and what it waits for; ``d`` is ``Dumpable``'s, which knows how the live game differs
  from the oracle; ``legal`` the legal inputs, joined by commas. ``us``: the looks' microseconds in all;
- ``{"i", "f", "ms", "how", "kind", "legal"}``: the engine after input ``i``, once the game's message agreed with it
  (`Watcher.engine`): ``legal`` null where it is the list of the mod's last look. ``how``: ``start``, ``own`` (a command of
  the agent's), ``human`` (a click), ``adopted`` (`recover`).

**The verdict of each decision** (`verdicts`), over the frames from the command that led there to the next one:

- ``same``: the mod saw this very decision, kind and legal list; ``late`` is how many frames after the message the agent
  went by (0: by then, or before). This is what waiting for the mod's word would cost. ``unchanged``: nothing it looks at
  moved, so the decision before stood for this one;
- ``different``: it never saw this one, but another (``others``: the kind, or the inputs only the game has, ``extra``, and
  only the engine, ``missing``);
- ``waiting``: the next command came first, the mod still at work (``why``). The agent was faster than our "settled": the
  list is not compared, and the wait is only known to be longer. A run with a delay between the moves (``--delay 1
  --macro-delay 1``) shows it. ``never``: so for `STUCK` frames or more: not haste, a decision the mod does not see;
- ``failed`` (the look threw), ``off`` (the watch had ended), ``overtaken`` (a person's next click came before a word),
  ``unplaced`` (the message was built before the command it is taken for: nothing to compare).

**Settled and early.** All of this twice (`verdicts`' ``early``): for the oracle's own "settled", which waits until every card
has landed, and for the decision that stands while cards are only in flight. CommunicationMod reports at the second, and a
bot at full speed moves there, so that is the one a bridge of our own has to get right to be as fast.

**Others on the way:** a decision can be ``same`` in the end and the mod have seen another first (or after, with no
command). A mod that pushed its word at once would have told the agent that one, so they are counted in the headline.

What it cannot show: whether the game's *state* at the mod's "settled" is the engine's (``--recover-check 1`` compares
states), and who opened a view."""

from __future__ import annotations

import argparse
import json
import sys
from collections import Counter
from pathlib import Path

WATCH_MOD_VERSION = 32
FILE = "watch.ndjson"
POLLS = ("state", "wait")
SHOWN = 20  # differences the report lists
NAME = {False: "settled", True: "early (something may still be drawn)"}
STUCK = 120  # frames past the message (two seconds) after which a mod that still waits is a difference, not haste


class Watcher:
    """The run's ``watch.ndjson`` (module docs). It may fail, never the run: the first exception is said in the log and
    ends it. The file appears with the first message that carries a watch (an older mod, ``--no-watch``: none)."""

    def __init__(self, out: Path, log):
        self.path, self.log = Path(out) / FILE, log
        self.f = None
        self.broken = False
        self.at = (0, 0)  # the last message's frame and clock
        self.last: str | None = None  # the legal list of the mod's last look, as it sent it
        self.held = {"looks": 0, "us": 0, "max_us": 0}  # of the messages left out since the last line
        self.off = False  # the mod has said its watch is off (written once)

    def _guard(self, work) -> None:
        if self.broken:
            return
        try:
            work()
        except Exception as e:  # noqa: BLE001 - a record for reading: never the run's problem
            self.broken = True
            try:
                self.log(f"watch: off ({type(e).__name__}: {e})")
            except Exception:  # noqa: BLE001 - (a full disk: the log is on it too)
                pass

    def _write(self, rec: dict) -> None:
        if self.f is None:
            self.f = open(self.path, "a", buffering=1)
        self.f.write(json.dumps(rec) + "\n")

    def take(self, msg, t: float) -> None:
        """Takes the watch off a message (always, so nothing else reads or records it) and logs it."""
        gs = msg.get("game_state") if isinstance(msg, dict) else None
        mod = gs.get("selfsts") if isinstance(gs, dict) else None
        w = mod.pop("watch", None) if isinstance(mod, dict) else None
        if w is not None:
            self._guard(lambda: self._take(w, t))

    def _take(self, w: dict, t: float) -> None:
        self.at = (w["f"], w["ms"])
        for e in w["events"]:
            if e[0] == "=":
                self.last = e[5] if len(e) > 5 else None
        events = [e for e in w["events"] if not (e[0] == "C" and e[3].split()[:1] and e[3].split()[0] in POLLS)]
        h = self.held
        h["looks"] += w.get("looks", 0)
        h["us"] += w.get("us", 0)
        h["max_us"] = max(h["max_us"], w.get("max_us", 0))
        said = {k: w[k] for k in ("dropped", "off") if k in w and not (k == "off" and self.off)}
        self.off = self.off or "off" in w
        if events or said:
            self._write({"t": t, "f": w["f"], "ms": w["ms"], "ev": events, **h, **said})
            self.held = {"looks": 0, "us": 0, "max_us": 0}

    def engine(self, i: int, kind: str, legal: list[str], how: str) -> None:
        """The engine's decision, the game's last message agreeing with it."""
        if self.f is None:
            return
        text = ",".join(legal)
        self._guard(lambda: self._write({"i": i, "f": self.at[0], "ms": self.at[1], "how": how, "kind": kind,
                                         "legal": None if text == self.last else text}))

    def finish(self) -> None:
        """The run's end: one line a view in the log (the file's alone: `launch.AgentLog` prints none of them)."""
        if self.f is None:
            return

        def end() -> None:
            self.f.flush()
            for early in views(self.path):
                self.log(f"watch: {NAME[early]}: " + headline(summarise(self.path, early)))

        self._guard(end)


# ---- reading it ------------------------------------------------------------------------------------------------------


def _timeline(path: Path):
    """The log as looks ``(frame, ms, q, d, legal, early)``, commands ``(frame, command)``, the engine's decisions (each with
    ``legal`` filled in, ``cmd``: how many commands came before it, ``off``: the watch had ended), and totals."""
    looks: list[tuple] = []
    commands: list[tuple] = []
    engine: list[dict] = []
    totals = {"looks": 0, "us": 0, "max_us": 0, "dropped": 0, "off": None, "last": 0}
    with open(path) as f:
        for line in f:
            try:
                r = json.loads(line)
            except ValueError:
                continue  # (a run killed as it wrote)
            totals["last"] = max(totals["last"], r["f"])
            if "ev" in r:
                for e in r["ev"]:
                    if e[0] == "=":
                        looks.append((e[1], e[2], e[3], e[4], e[5] if len(e) > 5 else None, e[6] if len(e) > 6 else None))
                    else:
                        commands.append((e[1], e[3]))
                for k in ("looks", "us", "dropped"):
                    totals[k] += r.get(k, 0)
                totals["max_us"] = max(totals["max_us"], r.get("max_us", 0))
                totals["off"] = totals["off"] or r.get("off")
            elif "kind" in r:
                legal = r["legal"] if r["legal"] is not None else (looks[-1][4] if looks else None)
                engine.append({**r, "legal": legal, "cmd": len(commands), "off": bool(totals["off"])})
    return looks, commands, engine, totals


def views(path: Path) -> tuple[bool, ...]:
    """What the log can be read by (`verdicts`' ``early``): the early one where the mod told it (its first build did not)."""
    return (False, True) if any(x[5] is not None for x in _timeline(path)[0]) else (False,)


def _decides(look: tuple) -> bool:
    return look[2] != "-" and not look[2].startswith("!")


def verdicts(path: Path, early: bool = False) -> tuple[list[dict], dict]:
    """Each decision's verdict (module docs), with the ``Dumpable`` view beside it (``dump``: ``same``, or what it said
    where the oracle's test had the decision), and the totals. ``early``: by the decision that stands while cards are in
    flight, else by the settled one."""
    looks, commands, engine, totals = _timeline(path)
    looks = [(f, ms, e, d, legal) if early and e is not None else (f, ms, q, d, None if e is not None else legal)
             for f, ms, q, d, legal, e in looks]
    out = []
    k = 0  # (the looks before a window: they only grow)
    for n, r in enumerate(engine):
        later = engine[n + 1] if n + 1 < len(engine) else None
        own = r["how"] == "own"
        v = {"i": r["i"], "kind": r["kind"], "how": r["how"], "f": r["f"]}
        out.append(v)
        if own and r["cmd"] == (engine[n - 1]["cmd"] if n else 0):
            v["is"] = "unplaced"
            continue
        start = commands[r["cmd"] - 1][0] if own else r["f"]
        end = commands[r["cmd"]][0] if len(commands) > r["cmd"] else totals["last"] + 1
        clicked = later is not None and later["how"] != "own" and later["f"] <= end  # (a click's own frame is not known)
        if clicked:
            end = later["f"]
        while k + 1 < len(looks) and looks[k + 1][0] < start + (not own):
            k += 1
        before = looks[k] if looks and looks[k][0] < start + (not own) else None
        # After a command the look it was sent at is the decision before's until something moves; else (the run's start, a
        # click, an adoption) the look that stands is this decision's.
        window = [] if own or before is None else [before]
        j = k + 1 if before is not None else k
        while j < len(looks) and looks[j][0] < end:
            window.append(looks[j])
            j += 1
        if r["kind"] == "TERMINAL":
            at = window[-1] if window else before
            v.update(**{"is": "terminal"}, q=at[2] if at else None, dump=at[3] if at else None)
            continue
        if not window and before is None:
            v["is"] = "unplaced"
            continue
        want = (r["kind"], r["legal"])
        hit = next((x for x in window if (x[2], x[4]) == want), None)
        if own and hit is None and not window and (before[2], before[4]) == want:
            hit, v["unchanged"] = (start, r["ms"], *before[2:]), True
        until = [*(x[0] for x in window[1:]), end]
        others = []
        for x, stop in zip(window, until):
            if not _decides(x) or (x[2], x[4]) == want or clicked and x[0] > (hit[0] if hit is not None else r["f"]):
                continue
            o = {"game": x[2], "frames": stop - max(x[0], start), "when": "before" if hit is None or x[0] < hit[0] else "after"}
            if x[2] == r["kind"]:
                game, eng = set((x[4] or "").split(",")), set((r["legal"] or "").split(","))
                o.update(extra=sorted(game - eng), missing=sorted(eng - game))
            others.append(o)
        if others:
            v["others"] = others
        waited = max(0, end - r["f"])
        last = (window[-1] if window else before)[2]
        if hit is not None:
            late = max(0, hit[0] - r["f"])
            v.update(**{"is": "same"}, late=late, late_ms=max(0, hit[1] - r["ms"]) if late else 0)
        elif r["off"]:
            v["is"] = "off"
        elif others:
            v["is"] = "different"
        elif last.startswith("!exception"):
            v.update(**{"is": "failed"}, why=last)
        elif clicked:
            v.update(**{"is": "overtaken"}, why=last)
        else:
            v.update(**{"is": "never" if waited >= STUCK else "waiting"}, why=last if window else "unchanged", waited=waited)
        dump = next((x for x in window if x[3] == r["kind"]), None)
        if dump is not None:
            v.update(dump="same", dump_late=max(0, dump[0] - r["f"]))
        elif v.get("unchanged"):
            v["dump"] = "same" if before[3] == r["kind"] else before[3]
        else:
            v["dump"] = hit[3] if hit is not None else (window[-1] if window else before)[3]
        if v.get("late") or v["is"] in ("waiting", "never"):
            # What the frames past the message were spent on, by the look they stood under.
            stop = hit[0] if hit is not None else end
            spent: Counter = Counter()
            for x, nxt in zip([before, *window] if own and before is not None else window, [*(window if own and before is not None else window[1:]), None]):
                a, b = max(x[0], r["f"]), min(nxt[0] if nxt is not None else stop, stop)
                if b > a:
                    spent[x[2]] += b - a
            v["spent"] = dict(spent)
    return out, totals


def _spread(xs: list[int]) -> dict:
    xs = sorted(xs)
    at = lambda p: xs[min(len(xs) - 1, int(p * len(xs)))]  # noqa: E731
    return {"n": len(xs), "p50": at(0.5), "p90": at(0.9), "p99": at(0.99), "max": xs[-1]} if xs else {"n": 0}


# The verdicts that say the mod and the engine part (the report lists each), and those that leave a decision uncompared.
PARTED = ("different", "never", "failed")
UNKNOWN = ("waiting", "overtaken", "unplaced", "off")


def summarise(path: Path, early: bool = False) -> dict:
    """The run in numbers (`report` prints them)."""
    vs, totals = verdicts(path, early)
    live = [v for v in vs if v["is"] != "terminal"]
    count = Counter(v["is"] for v in live)
    late = [v for v in live if v.get("late")]
    by_kind: dict[str, Counter] = {}
    spent: Counter = Counter()
    for v in live:
        by_kind.setdefault(v["kind"], Counter())["late" if v.get("late") else v["is"]] += 1
        spent.update(v.get("spent", {}))
    return {
        "decisions": len(live), **{k: count[k] for k in ("same", *PARTED, *UNKNOWN)},
        "at_once": count["same"] - len(late), "unchanged": sum(bool(v.get("unchanged")) for v in live),
        "late": _spread([v["late"] for v in late]), "late_ms": _spread([v["late_ms"] for v in late]),
        "ours": _spread([v["late"] for v in live if v["is"] == "same"]),
        "dumpables": _spread([v["dump_late"] for v in live if "dump_late" in v]),
        "waited": max((v["waited"] for v in live if v["is"] == "waiting"), default=0),
        "by_kind": {k: dict(c) for k, c in sorted(by_kind.items())},
        "spent": dict(spent.most_common()),
        "differences": [v for v in live if v["is"] in PARTED],
        "on_the_way": [v for v in live if v["is"] not in PARTED and v.get("others")],
        "dump": dict(Counter("same" if v["dump"] == "same" else f"{v['kind']}: {v['dump']}" for v in live if "dump" in v).most_common()),
        "terminal": [{"q": v["q"], "dump": v["dump"]} for v in vs if v["is"] == "terminal"],
        "us_a_look": round(totals["us"] / totals["looks"], 1) if totals["looks"] else None,
        **{k: totals[k] for k in ("looks", "max_us", "dropped", "off")},
    }


def headline(s: dict) -> str:
    """One line: whether the mod saw what the engine says, and what is not known."""
    n, way = len(s["differences"]), len(s["on_the_way"])
    unknown = [f"{s[k]} {said}" for k, said in (
        ("waiting", f"left while the mod still waited (up to {s['waited']} frames)"), ("overtaken", "overtaken by a click"),
        ("unplaced", "with no message of their own"), ("off", "after the watch went off")) if s[k]]
    return (f"{s['decisions']} decisions: {f'{n} DIFFERENT' if n else 'none different'}, the same at {s['same']} ({s['at_once']} by the time of "
            f"the message, {s['late']['n']} later)" + (f", another decision seen on the way at {way}" if way else "")
            + (f"; not compared: {', '.join(unknown)}" if unknown else "") + (f"; THE WATCH WENT OFF: {s['off']}" if s["off"] else ""))


def _other(o: dict) -> str:
    what = f"only the game's {o['extra']}, only the engine's {o['missing']}" if "extra" in o else f"the game at {o['game']}"
    return f"{what} for {o['frames']} frames" + (" after it" if o["when"] == "after" else "")


def report(path: Path) -> str:
    return "\n".join([str(path.parent), *(line for early in views(path) for line in _section(path, early))])


def _section(path: Path, early: bool) -> list[str]:
    s = summarise(path, early)
    out = [f"  {NAME[early].upper()}: " + headline(s)]
    fr = lambda d: ", ".join(f"{k} {v}" for k, v in d.items() if k != "n")  # noqa: E731
    if s["late"]["n"]:
        out.append(f"  later than the message the agent went by: {s['late']['n']} decisions, frames {fr(s['late'])}; ms {fr(s['late_ms'])}")
    if s["ours"]["n"] and s["dumpables"]["n"]:
        out.append(f"  frames past the message, all decisions: ours {fr(s['ours'])}; Dumpable's {fr(s['dumpables'])}")
    if s["spent"]:
        out.append("  what those frames waited for: " + ", ".join(f"{k} {v}" for k, v in list(s["spent"].items())[:12]))
    out.append("  by kind: " + "; ".join(f"{k} " + ", ".join(f"{a} {b}" for a, b in c.items()) for k, c in s["by_kind"].items()))
    if not early:
        out.append("  Dumpable's view: " + ", ".join(f"{k} x{v}" for k, v in list(s["dump"].items())[:12]))
    if s["terminal"] and not early:
        out.append(f"  at the run's end: {s['terminal'][-1]}")
    if not early:
        out.append(f"  cost: {s['us_a_look']} us a look over {s['looks']} looks, the longest {s['max_us']} us"
                   + (f"; {s['unchanged']} decisions with nothing moved" if s["unchanged"] else "") + (f"; {s['dropped']} events dropped" if s["dropped"] else ""))
    for title, vs in (("DIFFERENT", s["differences"]), ("on the way", s["on_the_way"])):
        for v in vs[:SHOWN]:
            what = "; ".join(_other(o) for o in v["others"][:3]) if v.get("others") else \
                f"the look failed: {v['why']}" if v["is"] == "failed" else f"never a decision, {v['waited']} frames at {v['why']}"
            out.append(f"  {title}: input {v['i']} (frame {v['f']}), {v['kind']} ({v['how']}): {what}; Dumpable: {v['dump']}")
        if len(vs) > SHOWN:
            out.append(f"  {title}: ... and {len(vs) - SHOWN} more")
    return out


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(prog="sts_bridge.watch", description="What the bridge mod saw of a run beside the engine (module docs).")
    ap.add_argument("runs", nargs="*", metavar="RUN_DIR", help="the run's folder (default: the newest with a watch)")
    args = ap.parse_args(argv)
    if args.runs:
        paths = [Path(r) / FILE if Path(r).is_dir() else Path(r) for r in args.runs]
    else:
        from .gamedir import repo_root

        found = sorted((repo_root() / "runs" / "bridge").glob(f"*/{FILE}"), key=lambda p: p.stat().st_mtime)
        paths = found[-1:]
    if not paths or not all(p.exists() for p in paths):
        print("no watch: " + (", ".join(str(p) for p in paths if not p.exists()) or f"no run with a {FILE} (the bridge mod's "
              f"version {WATCH_MOD_VERSION}, launch without --no-watch)"), file=sys.stderr)
        return 2
    for p in paths:
        print(report(p))
    return 0


if __name__ == "__main__":
    sys.exit(main())
