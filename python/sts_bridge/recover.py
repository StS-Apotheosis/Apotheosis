"""The bridge's recovery after it lost track of the real game (notes/communication-mod-notes.md "Recovering after losing
track"): the agent asks the bridge mod for the game's state in the canonical format and the shadow adopts it
(`shadow.Shadow.adopt`). This module holds the wire's pure pieces, `take` (one reply checked and adopted), `Requests`
(the agent's requests, the replies its link kept, ``recover.ndjson``) and the state check of ``launch
--recover-check`` (`check_diffs`). The agent's flow around them is `agent._play`'s.

**The wire** (the mod's version 20 on; ``tests/fake_game.py`` speaks it):

- **Request:** a datagram on the overlay's UDP port, ``{"canon": {"seq": N}}`` (N counts the agent's requests).
- **Reply:** in the first state message the mod builds at a moment it calls dumpable after the request, once, under
  ``game_state.selfsts``: ``"canon": {"seq": N, "state": "<the canonical state's bytes, as a string>", "hash": "0x…"
  (FNV-1a-64 of those bytes), "extras": {…}, "fields_digest": "0x…", "width": W, "height": H}``, or ``{"seq": N,
  "error": "…"}``. While no moment is dumpable the request stays pending and the messages carry no ``canon``.
- **The agent** checks the hash and the digest (`sts_env._native.canonical_fields_json`), rescales ``draw_x`` (the
  player's and each monster's, f32 bits) from the window's ``W`` to the engine's 1280 (`rescale_x`), adopts, and checks
  that the replica's own dump is the state it loaded (orphans apart: `no_orphans`).

**Where the replies are read:** the agent's link keeps every ``selfsts.canon`` it receives by ``seq``
(``agent.Link.canons``, the fake game's alike), whichever of the agent's loops reads the message that carries it: a
message the agent's own loop never looks at (the pause loop takes the newest message only) loses nothing.
"""

from __future__ import annotations

import json
import re
import struct
import time
from collections import Counter
from dataclasses import dataclass, field
from pathlib import Path

FNV_OFFSET = 0xCBF29CE484222325
FNV_PRIME = 0x100000001B3
_MASK64 = (1 << 64) - 1
# The engine's window width (the pinned profile's 1280x720): every ``draw_x`` the engine computes is at this width.
ENGINE_WIDTH = 1280
# Failures in a row (a hash or digest that does not match, ``malformed``, an ``error`` reply, an adoption that does not
# explain the game's message) after which the agent stops asking for the rest of the run.
MAX_FAILURES = 3


def fnv1a64(data: bytes) -> str:
    """FNV-1a-64 of ``data`` as ``"0x%016x"`` (docs/contracts/canonical_state.md §3: the state hash)."""
    h = FNV_OFFSET
    for b in data:
        h = ((h ^ b) * FNV_PRIME) & _MASK64
    return f"0x{h:016x}"


def f32_of_bits(bits: str) -> float:
    """The float32 a canonical ``"0x%08x"`` holds."""
    return struct.unpack(">f", struct.pack(">I", int(bits, 16) & 0xFFFFFFFF))[0]


def bits_of_f32(x: float) -> str:
    """``x`` rounded to float32 (to nearest, ties to even), as its canonical ``"0x%08x"`` (a NaN as ``0x7fc00000``)."""
    if x != x:
        return "0x7fc00000"
    return f"0x{struct.unpack('>I', struct.pack('>f', x))[0]:08x}"


def rescale_x(bits: str | None, width: int) -> str | None:
    """A ``draw_x`` (f32 bits, or None) written at a window ``width`` wide, at the engine's 1280: ``x * 1280 / width``
    rounded to float32 (the product and the quotient in double). None stays None; at 1280 the bits are untouched."""
    if bits is None or int(width) == ENGINE_WIDTH:
        return bits
    x = f32_of_bits(bits)
    if x != x:
        return bits
    return bits_of_f32(x * ENGINE_WIDTH / int(width))


def rescale_state(state: dict, width: int) -> dict:
    """``state`` (a canonical state, parsed) with the player's and every monster's ``draw_x`` at the engine's width
    (`rescale_x`), in place; returned."""
    if int(width) == ENGINE_WIDTH:
        return state
    p = state.get("player") or {}
    if "draw_x" in p:
        p["draw_x"] = rescale_x(p["draw_x"], width)
    for m in state.get("monsters") or []:
        if "draw_x" in m:
            m["draw_x"] = rescale_x(m["draw_x"], width)
    return state


def dumps(obj) -> str:
    """JSON text in the canonical layout (keys sorted, no whitespace, every non-ASCII character escaped in lowercase
    hex: docs/contracts/canonical_state.md §2), for a state the agent changed (the rescale) and the side values."""
    return json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=True)


def no_orphans(state: dict) -> dict:
    """A canonical state (parsed) without its orphaned cards (``orphans`` and the card table's last ``len(orphans)``
    records): a card no logic reaches, listed only by a writer that has watched the fight from its start (the mod
    dumps with a new registry, the replica's may hold some). A copy; the input is untouched."""
    s = dict(state)
    n = len(s.get("orphans") or [])
    s["cards"] = list(s.get("cards") or [])[: len(s.get("cards") or []) - n]
    s["orphans"] = []
    return s


def diff_paths(a, b, path: str = "", out: list | None = None, limit: int | None = None) -> list[dict]:
    """The JSON paths where ``a`` and ``b`` differ, each ``{"path", "a", "b"}`` (a value missing on one side is absent
    there); objects by key, arrays by index (a longer array's extra entries one path each). ``limit``: stop after that
    many (the count is then a lower bound)."""
    out = [] if out is None else out
    if limit is not None and len(out) >= limit:
        return out
    if isinstance(a, dict) and isinstance(b, dict):
        for k in sorted(a.keys() | b.keys()):
            p = f"{path}.{k}" if path else k
            if k not in a:
                out.append({"path": p, "b": b[k]})
            elif k not in b:
                out.append({"path": p, "a": a[k]})
            else:
                diff_paths(a[k], b[k], p, out, limit)
            if limit is not None and len(out) >= limit:
                break
    elif isinstance(a, list) and isinstance(b, list):
        for i in range(max(len(a), len(b))):
            p = f"{path}[{i}]"
            if i >= len(a):
                out.append({"path": p, "b": b[i]})
            elif i >= len(b):
                out.append({"path": p, "a": a[i]})
            else:
                diff_paths(a[i], b[i], p, out, limit)
            if limit is not None and len(out) >= limit:
                break
    elif a != b or type(a) is not type(b):
        out.append({"path": path, "a": a, "b": b})
    return out


def _obj(v) -> dict:
    """``v`` when it is a JSON object, else an empty one (a message whose ``game_state`` or ``selfsts`` is something
    else: nothing to read there, never an exception)."""
    return v if isinstance(v, dict) else {}


def visible(msg: dict | None) -> str:
    """What the game shows in a message, for "has it changed": the game's state apart from its ``playtime`` and a
    reply of the wire (``selfsts.canon``)."""
    gs = dict(_obj(_obj(msg).get("game_state")))
    gs.pop("playtime", None)
    if "canon" in _obj(gs.get("selfsts")):
        gs["selfsts"] = {k: v for k, v in gs["selfsts"].items() if k != "canon"}
    return json.dumps(gs, sort_keys=True)


def sig(msg: dict | None) -> str:
    """A short digest of `visible` (the records' ``sig``: which requests and replies saw the same game state)."""
    return fnv1a64(visible(msg).encode("utf-8"))[2:14]


def canon_of(msg: dict | None) -> dict | None:
    """The wire's reply a message carries (``game_state.selfsts.canon`` with an integer ``seq``), or None; any other
    shape of message is no reply (never an exception: `agent.Link` looks at every message)."""
    c = _obj(_obj(_obj(msg).get("game_state")).get("selfsts")).get("canon")
    return c if isinstance(c, dict) and isinstance(c.get("seq"), int) and not isinstance(c.get("seq"), bool) else None


# ---- the run's indexes across adoptions ------------------------------------------------------------------------
def decision_index(sh) -> int:
    """The shadow's agent decisions so far, across adoptions (``offset`` plus the actions since the base): the index every
    record and log line uses, global over a run. It can stand still or go back by one at an adoption: after a loss the
    human's untracked moves are not counted (the adopted decision may carry the lost one's number), and an adoption
    after the agent's own action failed before it reached the game leaves that action out (`Shadow.adopt`'s
    ``unsent``). ``len(sh.actions)`` counts from the last
    adoption: a per-decision random seed may stay keyed on it. A shadow-like object without ``offset`` counts its
    actions. (Here, not in `shadow`, so that the display modules stay free of the native extension at import.)"""
    return getattr(sh, "offset", 0) + len(sh.actions)


def input_index(sh) -> int:
    """The engine inputs the replica has applied, across adoptions (``inputs_offset`` plus ``replica.step``, which
    restarts at an adoption): the input index of the records (``steps.ndjson``'s ``i``, the hazards, the resyncs)."""
    return getattr(sh, "inputs_offset", 0) + sh.replica.step


@dataclass
class Taken:
    """What became of one reply (`take`): ``outcome`` ``adopted``; ``mismatch`` (adopted, the shadow HAS changed, but the
    replica's own dump differs from the state it loaded: the caller's mismatch path, still lost); ``unsupported`` (the
    reader refused the state as outside its scope: ``why`` its text; nothing changed; ask again once the game's state
    changes) or ``failed`` (``why``: the hash, the digest, the reply's error, ``malformed``, the env's refusal; nothing
    changed); ``approximate``: what the adoption could not carry over or rebuild (`shadow.Shadow.adopt`); ``state``:
    the text loaded (the reply's, rescaled); ``extras``: the side values loaded (the reply's as they are)."""

    outcome: str
    why: str | None = None
    approximate: list[str] = field(default_factory=list)
    state: str | None = None
    width: int | None = None
    extras: dict | None = None


def reply_state(canon: dict, fields_digest: str, seq: int | None = None) -> tuple[str, dict, int] | str:
    """The reply's state at the engine's width, its side values as they are (a key the mod left out, a null to its Gson,
    stays out: the engine's reader keeps what the run built there) and the window's width, or why the reply is unusable
    (a text): the ``seq`` (when given), the mod's ``error``, the hash of the state's bytes, the digest of the field list
    the mod wrote under, the width."""
    if seq is not None and canon.get("seq") != seq:
        return f"the reply's seq {canon.get('seq')!r} is not the request's {seq}"
    if "error" in canon:
        return f"the mod could not write the state: {canon['error']}"
    state = canon.get("state")
    if not isinstance(state, str):
        return "the reply holds no state"
    got = fnv1a64(state.encode("utf-8"))
    if canon.get("hash") != got:
        return f"the state's hash is {got}, the reply says {canon.get('hash')!r}"
    if canon.get("fields_digest") != fields_digest:
        return (f"the mod wrote under the field list {canon.get('fields_digest')!r}, the engine's is {fields_digest} "
                "(a mod or engine of another build)")
    extras = canon.get("extras")
    if not isinstance(extras, dict):
        return "the reply holds no side values (extras)"
    width = canon.get("width")
    if not isinstance(width, int) or isinstance(width, bool) or width <= 0:
        return f"the reply's window width {width!r} is not a positive integer"
    if width != ENGINE_WIDTH:
        try:
            state = dumps(rescale_state(json.loads(state), width))
        except (ValueError, TypeError, AttributeError) as e:
            return f"malformed state: {type(e).__name__}: {e}"
    return state, extras, width


def _same_dump(dump: str, loaded: str) -> list[dict]:
    """Where the replica's own dump differs from the state it loaded, orphans apart (`no_orphans`)."""
    return diff_paths(no_orphans(json.loads(dump)), no_orphans(json.loads(loaded)), limit=8)


def take(shadow, canon: dict, fields_digest: str, seq: int | None = None, unsent: int = 0) -> Taken:
    """Checks one reply of the wire (`reply_state`) and adopts its state (`shadow.Shadow.adopt`), returning what became
    of it (`Taken`). The load is tried first on a copy of the replica, so that a state the reader refuses
    (``ValueError``: ``unsupported ...`` or ``malformed ...``) or whose dump would not be the state loaded changes
    nothing (``unsupported``, ``failed``). `shadow.Shadow.adopt` is atomic: where the env's side refuses the state or
    its auto chain fails (its ``RuntimeError``) the replica stands where it stood (``failed``), as after an engine panic
    anywhere in the load (never the agent's end). Once it succeeded the shadow HAS changed: a replica's dump that then
    differs from the state loaded is ``mismatch``, never ``failed``. After the adoption the env's auto chain at the
    adopted decision, if any, is ``shadow.take_inputs()`` (as after a step: the caller sends it). ``unsent``:
    `shadow.Shadow.adopt`'s (the agent's own last action, never taken by the game, is not counted)."""
    from .estimate import recoverable

    got = reply_state(canon, fields_digest, seq)
    if isinstance(got, str):
        return Taken("failed", got)
    state, extras, width = got
    text = dumps(extras)
    try:
        trial = shadow.replica.copy()
        trial.adopt(state, text, shadow.env.hints_json(state))
        apart = _same_dump(trial.state_json(), state)
    except ValueError as e:
        why = str(e)
        return Taken("unsupported" if why.startswith("unsupported") else "failed", why, width=width)
    except BaseException as e:  # noqa: BLE001 - a Rust panic too (`estimate.recoverable`)
        if not recoverable(e):
            raise
        return Taken("failed", f"the engine failed loading the state: {type(e).__name__}: {e}", width=width)
    if apart:
        return Taken("failed", f"the replica's dump would not be the state it loaded: {apart}", width=width)
    try:
        approximate = shadow.adopt(state, text, unsent) if unsent else shadow.adopt(state, text)
    except BaseException as e:  # noqa: BLE001 - the env's refusal or its auto chain's failure (atomic), a panic
        if not recoverable(e):
            raise
        return Taken("failed", f"the shadow's adoption failed (nothing changed): {type(e).__name__}: {e}", width=width)
    apart = _same_dump(shadow.replica.state_json(), state)
    if apart:  # (the copy's was the same: never expected; the shadow has changed all the same)
        return Taken("mismatch", f"adopted, but the replica's dump is not the state it loaded: {apart}",
                     list(approximate), state, width, extras)
    return Taken("adopted", None, list(approximate), state, width, extras)


def timings(canon: dict) -> dict:
    """The reply's own timings, when the mod sends them (``ms``: the state's build on the game thread; ``fields_ms``:
    the field list's one parse, off the game thread), for the records."""
    return {k: canon[k] for k in ("ms", "fields_ms") if isinstance(canon.get(k), (int, float))}


def _readable(diffs: list[dict], limit: int) -> list[dict]:
    """`diff_paths`' entries of (the mod's, the shadow's) as ``{"path", "mod", "shadow"}`` (a side that lacks the path
    has no key), the first ``limit``."""
    return [{"path": d["path"], **({"mod": d["a"]} if "a" in d else {}), **({"shadow": d["b"]} if "b" in d else {})}
            for d in diffs[:limit]]


def extras_diffs(mod: dict, shadow: dict) -> tuple[list[dict], list[str]]:
    """The side values the mod wrote (a reply's ``extras``) against the replica's own (``extras_json()``), key by key
    and recursively (`diff_paths`: the mod's value as ``a``), and the tolerances that applied (by key). An object's key
    absent on one side equals null on the other (CommunicationMod's Gson drops a null object value; an array's entries
    are compared as they are). One tolerance:
    ``colorless_pool`` is null in the replica until the act's pool was shuffled, where the mod always writes the game's
    pool as a list of ids: no difference while the replica's is null (named in the second list when it applied)."""
    diffs = [d for d in diff_paths(mod, shadow) if d["path"].endswith("]")
             or not (("a" not in d and d.get("b") is None) or ("b" not in d and d.get("a") is None))]
    tolerated = []
    if isinstance(shadow, dict) and shadow.get("colorless_pool") is None:
        kept = [d for d in diffs if d["path"] != "colorless_pool"
                and not d["path"].startswith(("colorless_pool.", "colorless_pool["))]
        if len(kept) != len(diffs):
            tolerated.append("colorless_pool")
        diffs = kept
    return diffs, tolerated


DRAW_X = ("player.draw_x",)  # (and every monster's: `_draw_x_path`)


def _draw_x_path(path: str) -> bool:
    return path in DRAW_X or (path.startswith("monsters[") and path.endswith("].draw_x"))


def ulps(a: str, b: str) -> int | None:
    """How many float32 steps apart two f32 bit strings are (None when they are not both such strings)."""
    try:
        x, y = int(a, 16), int(b, 16)
    except (TypeError, ValueError):
        return None
    # (Ordered as integers: a negative float's bits counted down from zero, so -0.0 and 0.0 are 0 apart.)
    key = (lambda v: v if v < 0x80000000 else 0x80000000 - v)
    return abs(key(x) - key(y))


RELICS_TO_REMOVE = "relics_to_remove_on_start"


# A dead monster's computed damage (``damage[j].output`` and its ``is_modified``): what its last `applyPowers` left, read
# by nothing once it is dead. In the real game a dying monster keeps its powers until its death animation ends
# (J:monsters/AbstractMonster.java:1031-1038, 1 to 2.8 s of real time), so a power applied meanwhile (a Fungi Beast's
# Spore Cloud makes the player Vulnerable) recomputes its damage with its Strength still there; the oracle's settled
# time, and so the engine, clears the powers first. Seen once in 1,234 real-game states (16 against 9).
_DEAD_DAMAGE = re.compile(r"^monsters\[(\d+)\]\.damage\[\d+\]\.(?:output|is_modified)$")


def _is_dead(state: dict, i: int) -> bool:
    monsters = state.get("monsters")
    return isinstance(monsters, list) and i < len(monsters) and isinstance(monsters[i], dict) \
        and monsters[i].get("is_dead") is True


def check_diffs(canon: dict, replica_json: str, replica_extras: str, fields_digest: str, limit: int = 20) -> dict | str:
    """``launch --recover-check``: the mod's state (a reply, at the engine's width) against the replica's own dump,
    orphans apart on both sides, and the mod's side values against the replica's (`extras_diffs`): ``diffs`` (the first
    ``limit`` differing paths of the state, ``{"path", "mod", "shadow"}``) and ``n_diffs`` (all of them), likewise
    ``extras_diffs`` and ``n_extras_diffs``, the tolerances that applied (``tolerated``), and ``draw_x_ulps``: the
    ``draw_x`` paths within one float32 step of the shadow's, which count as equal (the game computes a position at its
    own width in float32, ``W * 0.75f + offset * (W / 1920f)``, and the rescale to 1280 rounds once more: one step
    apart is expected). Two more tolerances, named in ``tolerated``: ``run.relics_to_remove_on_start`` when the mod's
    list holds every entry of the shadow's (the real game's is its session's history: every character's starter relics
    once per character object it built), and ``am.previous`` (the last action's class, read by no logic; counted in
    ``previous_action``). A third, ``monsters.damage (dead)``, counted in ``dead_damage``: the computed damage of a
    monster dead on both sides (`_DEAD_DAMAGE`). Or why the reply is unusable (`reply_state`)."""
    got = reply_state(canon, fields_digest)
    if isinstance(got, str):
        return got
    mod, ours = no_orphans(json.loads(got[0])), no_orphans(json.loads(replica_json))
    tolerated = []
    # The real game's list is its session's history (every character's starter relics, once per character object the
    # game built: 18 entries where the engine's run holds ["Burning Blood"]); the reader loads it as it is.
    theirs, mine = (mod.get("run") or {}).get(RELICS_TO_REMOVE), (ours.get("run") or {}).get(RELICS_TO_REMOVE)
    if isinstance(theirs, list) and isinstance(mine, list) and theirs != mine and all(r in theirs for r in mine):
        mod["run"] = {**mod["run"], RELICS_TO_REMOVE: mine}
        tolerated.append(f"run.{RELICS_TO_REMOVE}")
    diffs, near, previous, dead = [], 0, 0, 0
    for d in diff_paths(mod, ours):
        u = ulps(d.get("a"), d.get("b")) if _draw_x_path(d["path"]) else None
        m = _DEAD_DAMAGE.match(d["path"])
        if u is not None and u <= 1:
            near += 1
        elif d["path"] == "am.previous":
            # (Written, never read, by the game's and the engine's logic; under autoplay CommunicationMod's `potion use`
            # skips the HandCheckAction the game's own pop-up queues, so the last action's class can differ.)
            previous += 1
        elif m and _is_dead(mod, int(m.group(1))) and _is_dead(ours, int(m.group(1))):
            dead += 1
        else:
            diffs.append(d)
    if previous:
        tolerated.append("am.previous")
    if dead:
        tolerated.append("monsters.damage (dead)")
    extras, more = extras_diffs(got[1], json.loads(replica_extras))
    tolerated += more
    return {"n_diffs": len(diffs), "diffs": _readable(diffs, limit), "n_extras_diffs": len(extras),
            "extras_diffs": _readable(extras, limit), "draw_x_ulps": near, "previous_action": previous,
            "dead_damage": dead,
            **({"tolerated": tolerated} if tolerated else {})}


# How many polls a pending request waits before the agent sends it again (the same seq: the mod keeps the latest
# arrival, and a datagram can be lost; a seq it already answered is not answered again).
RESEND_POLLS = 10


class Requests:
    """The agent's side of the wire for one run (module docs): ``send(datagram)`` puts a request on the overlay's port
    (`hud.Sender.send`, or the fake game's `canon_request`), ``link`` keeps the replies (``link.canons``: seq ->
    ``(reply, the message that carried it)``), and every request and outcome is a line of ``recover.ndjson`` in ``out``
    (``recover_check.ndjson`` for the checks; each line's ``sig``: `sig` of the game's message there). One request is
    pending at a time; a reply to an older one is dropped. Waiting is never a failure: the mod stays silent while no
    moment is dumpable (a human can sit in an event or a shop for minutes); a pending request is sent again every
    `RESEND_POLLS` polls (`tick`)."""

    def __init__(self, send, link, out: Path | None, log=None):
        self.send, self.link = send, link
        self.log = log or (lambda m: None)
        self.t0 = time.monotonic()
        self.f = open(Path(out) / "recover.ndjson", "a", buffering=1) if out else None
        self.checks_f = None
        self.out = Path(out) if out else None
        self.seq = 0
        self.pending: dict | None = None  # the request awaiting its reply: seq, why, decision, polls waited
        self.wait_sig: str | None = None  # the game's state an ``unsupported`` reply was about (asked again once it changes)
        self.failures = 0  # failures since the last adoption that moved on (`MAX_FAILURES` stops the asking)
        self.last_hash: str | None = None  # the state hash of the last reply adopted (`repeats`)
        self.fight: int | None = None  # the floor of a fight whose end the next request waits for (`hold_fight`)
        self.stopped = False
        self.counts: Counter = Counter()

    def record(self, **rec) -> None:
        if self.f is not None:
            self.f.write(json.dumps({"t": round(time.monotonic() - self.t0, 3), **rec}) + "\n")

    def check_record(self, **rec) -> None:
        if self.out is None:
            return
        if self.checks_f is None:
            self.checks_f = open(self.out / "recover_check.ndjson", "a", buffering=1)
        self.checks_f.write(json.dumps(rec) + "\n")

    def wants(self, msg: dict | None) -> bool:
        """Whether to ask now (nothing pending, not stopped; after an ``unsupported`` reply only once the game shows
        another state; after `hold_fight` only once the game has left that fight)."""
        if self.fight is not None:
            gs = _obj(_obj(msg).get("game_state"))
            if gs.get("room_phase") == "COMBAT" and gs.get("floor") == self.fight:
                return False
            self.fight = None
        return not self.stopped and self.pending is None and (self.wait_sig is None or visible(msg) != self.wait_sig)

    def hold_fight(self, floor: int) -> None:
        """The next request waits until the game has left the fight on ``floor`` (an adopted state the env's turn cap
        ends at once: it holds until the fight's end)."""
        self.fight = floor

    def ask(self, why: str, decision: int, msg: dict | None = None, **rec) -> int:
        """Sends a new request (``why``: ``lost``, ``autoplay``, ``check``, ``adopt_every``; ``decision``: the shadow's
        global decision index; ``msg``: the game's message at hand), dropping the replies to older ones; its seq."""
        self.seq += 1
        canons = getattr(self.link, "canons", None)
        if canons is not None:
            for s in [s for s in canons if s < self.seq]:
                del canons[s]
        self.pending = {"seq": self.seq, "why": why, "decision": decision, "polls": 0}
        self.counts["requests"] += 1
        self.record(seq=self.seq, decision=decision, event="request", why=why, sig=sig(msg), **rec)
        self.send({"canon": {"seq": self.seq}})
        return self.seq

    def tick(self) -> bool:
        """One poll waited on the pending request: every `RESEND_POLLS` the same request goes out again (recorded);
        whether it did."""
        if self.pending is None:
            return False
        self.pending["polls"] += 1
        if self.pending["polls"] % RESEND_POLLS:
            return False
        self.counts["resends"] += 1
        self.record(seq=self.pending["seq"], event="resend", polls=self.pending["polls"])
        self.send({"canon": {"seq": self.pending["seq"]}})
        return True

    def reply(self) -> tuple[dict, dict] | None:
        """The pending request's reply and the message that carried it, once it came (taken from the link), or None."""
        if self.pending is None:
            return None
        canons = getattr(self.link, "canons", None)
        return None if canons is None else canons.pop(self.pending["seq"], None)

    def repeats(self, canon: dict) -> bool:
        """Whether a reply holds the very state the last adoption took (its hash): the game has not moved since, so an
        adoption cannot help (the agent's own step fails there the same way). Counted as a failure
        (`MAX_FAILURES` in a row stop the asking: the report stands); not an adoption that moved on."""
        return self.last_hash is not None and canon.get("hash") == self.last_hash

    def back_in_step(self) -> None:
        """The agent follows the game again by its moves (no adoption): a pending request is dropped (`drop`) and the
        failures in a row start again (losses far apart in a long run do not add up to the stop); the repeat rule's
        last state stays (`repeats`)."""
        self.drop("back_in_step")
        self.failures = 0

    def drop(self, event: str, **rec) -> None:
        """The pending request given up (``event``: ``no_reply`` within the decision, ``back_in_step`` without an
        adoption): recorded; a reply that comes later is dropped."""
        if self.pending is None:
            return
        self.counts[event] += 1
        self.record(seq=self.pending["seq"], decision=self.pending["decision"], event=event, **rec)
        self.pending = None

    def outcome(self, event: str, carrier: dict | None = None, *, repeat: bool = False, failure: bool = False,
                **rec) -> None:
        """What became of the pending request's reply (``event``: ``adopted``, ``unsupported``, ``failed``, ``mismatch``
        (adopted, but the game's message, or the replica's dump, differs from the adopted state), ``checked``),
        recorded with the carrier's `sig`; the failures in a row counted (`MAX_FAILURES` stops the asking, said in the
        log). ``repeat``: an adoption of the last one's state (`repeats`); ``failure``: an adoption the game had moved on
        from under autoplay: each a failure, not a reset."""
        p = self.pending or {"seq": None, "decision": None}
        self.pending = None
        self.counts[event] += 1
        self.record(seq=p["seq"], decision=p["decision"], event=event, sig=sig(carrier), **({"repeat": True} if repeat else {}),
                    **({"failure": True} if failure else {}), **rec)
        if event == "adopted" and not (repeat or failure):
            self.failures, self.wait_sig = 0, None
        elif event == "unsupported":
            self.wait_sig = visible(carrier)
        elif event in ("failed", "mismatch") or repeat or failure:
            self.wait_sig = None
            self.failed_in_a_row()

    def failed_in_a_row(self) -> None:
        """One more failure in a row (a reply's, or an adoption under autoplay that the game had moved on from:
        nobody moves the game there); `MAX_FAILURES` of them stop the asking, recorded and said in the log."""
        self.failures += 1
        if self.failures >= MAX_FAILURES and not self.stopped:
            self.stopped = True
            self.record(event="stopped", failures=self.failures)
            self.log(f"recover: {self.failures} failures in a row: no more requests for the game's state this run")

    def result(self, sh, checks: bool = False) -> dict:
        """The run's result's part: the adoptions (count and `shadow.Shadow.adoptions`) and the requests' outcomes; with
        ``checks`` (``launch --recover-check``), ``canon_checks`` (replies compared), ``canon_diffs`` (those whose state
        differs), ``canon_extras_diffs`` (those whose side values differ), ``canon_draw_x_ulps`` (the ``draw_x`` one
        float32 step apart, counted as equal), ``canon_previous_action`` (``am.previous`` apart, tolerated) and
        ``canon_no_reply``."""
        out = {"adopted": len(sh.adoptions), "adoptions": list(sh.adoptions), "recover": dict(sorted(self.counts.items()))}
        if checks:
            out.update(canon_checks=self.counts["check_compared"], canon_diffs=self.counts["check_differs"],
                       canon_extras_diffs=self.counts["check_extras_differ"],
                       canon_draw_x_ulps=self.counts["check_draw_x_ulps"],
                       canon_previous_action=self.counts["check_previous_action"], canon_no_reply=self.counts["check_no_reply"])
        return out

    def close(self) -> None:
        for f in (self.f, self.checks_f):
            if f is not None:
                f.close()
