"""The bridge's recovery after it lost track of the real game (notes/communication-mod-notes.md "Recovering after losing
track"): the agent asks the bridge mod for the game's state in the canonical format and the shadow adopts it
(`shadow.Shadow.adopt`). This module holds the wire's pure pieces, `take` (one reply checked and adopted), `Requests`
(the agent's requests, the replies its link kept, ``recover.ndjson``) and the state check of ``launch
--recover-check`` (`check_diffs`). The agent's flow around them is `agent._play`'s.

**The wire** (the mod's version 20 on; ``tests/fake_game.py`` speaks it):

- **Request:** a datagram on the overlay's UDP port, ``{"canon": {"seq": N}}`` (N counts the agent's requests).
- **Reply:** in the first state message the mod builds at a moment it calls dumpable after the request, once, under
  ``game_state.selfsts``: ``"canon": {"seq": N, "state": "<the canonical state's bytes, as a string>", "hash": "0x…"
  (FNV-1a-64 of those bytes), "extras": "<the side values' object, as a string>", "fields_digest": "0x…", "width": W,
  "height": H}``, or ``{"seq": N, "error": "…"}``. While no moment is dumpable the request stays pending and the
  messages carry no ``canon``. **The side values come in one of three forms** (`side_values`, `extras_form`):
  ``text``, a string holding their object's JSON, as the state is sent (the mod's version 21: CommunicationMod writes
  its message with a Gson of its own, which drops every null member of a map and writes an object it does not know by
  its fields, so only a string arrives whole); ``object``, the map itself with every null member dropped (version 20's
  jar: `with_nulls` puts back what a record needs); ``wrapped``, ``{"json": "<the text>"}`` (a jar built between the
  two, whose carrier object that Gson wrote by its one field: seen in the real game on 2026-12-06).
- **The agent** checks the hash and the digest (`sts_env._native.canonical_fields_json`), rescales ``draw_x`` (the
  player's and each monster's, f32 bits) from the window's ``W`` to the engine's 1280 (`rescale_x`), adopts, and checks
  that the replica's own dump is the state it loaded (orphans apart: `no_orphans`).

**Where the mod answers** (`may_report`): version 20 at a fight's plain turn and at the map between rooms; version 21
(`WIDE_MOD_VERSION`; the same wire) at every settled decision of the player's, so a run a human holds is recovered at
the decision where it stands (a shop, a reward screen, a rest site, ...) as far as the engine's reader takes the state
(``unsupported`` is asked again once the game shows another state: never a failure). **How the agent polls for the
reply** (`agent._play`'s ``poll``): with version 21 by ``state`` commands paced on its own clock, since CommunicationMod
answers a ``state`` in the frame it arrives (CommandExecutor.java:69-71, 192-194; CommunicationMod.java:130-137) and
does not always answer a ``wait`` (GameStateListener.java:99-197 returns before it counts the wait's timeout down while
its update is blocked, :100-102, the game fades, :109-111, in a fight outside the player's turn with no screen up,
:121-125, in an event's room whose timer is not 0, :128-133, and in a fight with the end turn queued, :165-167: at
Nilry's Codex's choice no ``wait`` is ever answered, yet the mod can write the state there); with version 20 by
``wait`` as before (its two kinds of moment are ones a ``wait`` is answered at).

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
# The refusal's resync under autoplay (`agent._play`'s ``refusal``; issue #13): a command the game does not take (a button
# it shows otherwise than the shadow) is answered by adopting the game's state and deciding again. Its own switch (the
# job's ``refusal_resync``, ``launch --refusal-resync/--no-refusal-resync``), apart from the recovery's ``recover``: the
# one exception to the user's rule of 2026-12-05 (a resync is automatic when a human plays, off by default under
# autoplay), on by default (the user's decision, 2026-12-11): this line is the launch flag's default (a
# job without the key is off, the agent of before). Off: the run stops at such a refusal with its reason (class
# ``refused``).
REFUSAL_RESYNC = True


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


# The bridge mod's version whose `selfsts.canon.Dumpable` answers at every settled decision of the player's (`may_report`);
# version 20 (the wire's first) answers at a fight's plain turn and at the map between rooms only.
WIDE_MOD_VERSION = 21

# `may_report` for a mod of `WIDE_MOD_VERSION` on: CommunicationMod's ``screen_type``
# (``ChoiceScreenUtils.getCurrentChoiceType``) against the kinds of java/canon/src/selfsts/canon/Dumpable.java as landed
# with the mod's version 21 (``check``, :173-257; each line names the test it mirrors). A screen type not listed is no kind
# (``GAME_OVER``: ``dead``, ``victory`` and ``screen:DEATH``, :197-198, 250-251; ``NONE`` out of a fight: ``noDecision`` or
# ``screen:...``, :254, 425-426).
#
#   room_phase COMBAT, screen NONE   COMBAT_TURN    combatTurn (:287-301), reached at :255            (version 20 too)
#   screen MAP, room_phase COMPLETE  MAP            map (:347-362: ``phase:...`` in any other phase)  (version 20 too)
#   screen HAND_SELECT               HAND_SELECT    handSelect (:307-316), :229-231
#   screen GRID                      GRID_SELECT    grid (:323-344), :232-235; not a transform's confirm step
#                                                   (``transformPreview``, :325-327: the message's ``screen_state``
#                                                   ``for_transform`` and ``confirm_up``)
#   screen CARD_REWARD               CARD_CHOICE in a fight, CARD_REWARD out of one (:236-239)
#   screen COMBAT_REWARD             COMBAT_REWARD  :240-243
#   screen BOSS_REWARD               BOSS_RELIC     bossRelic (:370-377), :246-247
#   screen SHOP_SCREEN               SHOP           shop (:384-389), :248-249
#   screen EVENT (no screen up)      NEOW, EVENT, MATCH_GAME (event, specialEvent: :461-512), or MAP once the event is
#                                                   over and Proceed shows (room, :423-424)
#   screen REST                      CAMPFIRE       campfire (:441-449; room, :415-416), or MAP once the room is
#                                                   complete (:423-424)
#   screen CHEST                     CHEST          room (:417-420: a closed chest, Proceed out), or MAP once it is open
#   screen SHOP_ROOM                 SHOP           room (:421-422: the merchant's room, Proceed out)
#   screen COMPLETE                  MAP            room (:423-424: a complete room whose way on is Proceed)
#
# What the message cannot tell stays the mod's own silence (a request then waits, which is never a failure): a screen
# opened over a waiting one (the map over a card reward, the deck view: ``previousScreen``, ``screen:...``), the peek
# button at a grid, a card choice or a hand select (``peeking``), a frame still in flight (an effect, a soul, a relic
# flying in, Proceed not out yet, an event's timer).
_WIDE_SCREENS = frozenset({"HAND_SELECT", "CARD_REWARD", "COMBAT_REWARD", "BOSS_REWARD", "SHOP_SCREEN", "EVENT", "REST",
                           "CHEST", "SHOP_ROOM", "COMPLETE"})


def mod_version(msg: dict | None) -> int:
    """The bridge mod's version a message of the game reports (``game_state.selfsts.version``; 1 without one)."""
    v = _obj(_obj(_obj(msg).get("game_state")).get("selfsts")).get("version", 1)
    return v if isinstance(v, int) and not isinstance(v, bool) else 1


def narrow(msg: dict | None) -> bool:
    """Whether a message shows one of the two kinds of moment the mod's version 20 writes a state at: a fight's plain
    decision (in combat, no screen up) or the map over a complete room. The kinds a mod of version 21 alone answers at
    are every other one `may_report` names: a failure there is the new ground's (`Requests.outcome`'s ``uncounted``)."""
    gs = _obj(_obj(msg).get("game_state"))
    screen, phase = gs.get("screen_type"), gs.get("room_phase")
    return (phase == "COMBAT" and screen == "NONE") or (phase == "COMPLETE" and screen == "MAP")


def may_report(msg: dict | None) -> bool:
    """Whether the mod can write the game's state at the moment ``msg`` (a message of the game) shows, as far as the
    message tells, by the mod's version (`mod_version` of the message itself).

    **Version 20** (and a message that names no version): a fight's plain decision (in combat, no screen up) or the map
    over a complete room, the two kinds of moment its `selfsts.canon.Dumpable` allows (in a real Act 1 every one of the
    mod's 210 replies came at one of the two, none at the other screens' 344 messages).

    **Version 21 on** (`WIDE_MOD_VERSION`): every kind of settled decision its ``Dumpable`` names, read from the
    message's screen type, room phase and, at a card grid, its purpose and step (the table above this function): the
    two above, a hand select, a card grid but for a transform's confirm step (its preview timer runs on real time and
    a curse's preview draws ``cardRng``: the state moves by itself there, and a poll that holds the game at that step
    would let it), a card choice or card reward, the reward screen, the boss relics, the shop screen and the
    merchant's room, an event's dialog and Neow's, a rest site, a chest, a done room's Proceed.

    Under autoplay nobody moves the game, so at any other screen no reply can come and the agent sends no poll there
    (`agent._play`'s ``await_reply``). With version 20 a poll there is worse than useless: it is a ``wait``, and
    CommunicationMod 1.2.1 never answers a ``wait`` sent while the end turn is queued (its timeout is counted after that
    test: Nilry's Codex's card choice at the turn's end), so the agent would wait for ever (a real-game run,
    2026-12-06); with version 21 the recovery's polls are ``state`` commands, which are always answered."""
    gs = msg.get("game_state") if isinstance(msg, dict) else None
    if not isinstance(gs, dict):
        return False
    if narrow(msg):
        return True
    if mod_version(msg) < WIDE_MOD_VERSION:
        return False
    screen = gs.get("screen_type")
    if screen == "GRID":
        ss = _obj(gs.get("screen_state"))
        return not (ss.get("for_transform") and ss.get("confirm_up"))
    return screen in _WIDE_SCREENS


def ready(msg: dict | None) -> bool:
    """Whether a message says the game stands still as CommunicationMod judges it (``ready_for_command``; a message
    without the key counts as ready). The answer to a ``state`` command is built at once, whatever the game is doing:
    ``ready_for_command`` is then false from a command's execution or a change the game registered
    (GameStateListener.java:29-32, 45-47) until CommunicationMod's own next report of a stable state (:225-238), which
    comes by itself. The answer to a ``wait`` is such a report, so it is always ready."""
    return _obj(msg).get("ready_for_command", True) is not False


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


# A reward item's record (docs/contracts/canonical_state.md §6 ``combat_reward``; the engine's ``reward_items``): its
# keys, for `with_nulls` (`tests/test_recover.py` holds them against the engine's own records).
REWARD_KEYS = ("bonus_gold", "cards", "gold", "ignore_reward", "is_done", "potion", "relic", "relic_link", "type")


def with_nulls(extras: dict, state: str) -> dict:
    """The side values with the nulls put back that CommunicationMod's Gson dropped inside their records: the mod's
    reply rides CommunicationMod's message, whose Gson leaves out every null value of an object, at any depth. For a
    side value of its own that is the reader's rule (an absent key keeps what the run built). But the side values of a
    room's own decision hold records of the state's own kinds, which the reader reads as it reads the state's (every
    key there: ``malformed ... missing key`` otherwise, a failure in a row): ``screens.cards`` (card records: a card
    of the shop's stock or of a reward behind the current screen, e.g. its ``multi_damage`` null) and
    ``screens.combat_reward.rewards`` (reward items: ``relic``, ``potion``, ``cards``, ``relic_link`` null by the
    item's type). Each such record gets the keys it lacks, null: a card's from the records of ``state``'s own card
    table (the same record, written by the mod's writer as text, which no Gson touches), a reward item's from
    `REWARD_KEYS`. Arrays keep their nulls in Gson, and nothing else among the side values is a record with a null of
    its own. A copy where something was added; ``extras`` itself otherwise."""
    screens = extras.get("screens")
    if not isinstance(screens, dict):
        return extras
    out = dict(screens)
    cards = out.get("cards")
    if isinstance(cards, list) and any(isinstance(c, dict) for c in cards):
        try:
            table = json.loads(state).get("cards")
        except (ValueError, AttributeError):
            table = None  # (a state that does not parse is the reader's to refuse)
        keys = list(table[0]) if isinstance(table, list) and table and isinstance(table[0], dict) else []
        out["cards"] = [{**dict.fromkeys(keys), **c} if isinstance(c, dict) else c for c in cards]
    reward = out.get("combat_reward")
    if isinstance(reward, dict) and isinstance(reward.get("rewards"), list):
        out["combat_reward"] = {**reward, "rewards": [{**dict.fromkeys(REWARD_KEYS), **r} if isinstance(r, dict) else r
                                                     for r in reward["rewards"]]}
    return {**extras, "screens": out}


def extras_form(canon: dict) -> str | None:
    """Which form a reply's side values came in (module docs): ``text`` (a string), ``wrapped`` (an object whose one
    member ``json`` is a string: no side value is named so), ``object`` (any other object); None when the reply holds
    neither."""
    x = canon.get("extras")
    if isinstance(x, str):
        return "text"
    if isinstance(x, dict):
        return "wrapped" if len(x) == 1 and isinstance(x.get("json"), str) else "object"
    return None


def side_values(canon: dict, state: str) -> dict | str:
    """A reply's side values as their object, whichever form they came in (`extras_form`), or why they are unusable (a
    text). A text (``text``, ``wrapped``) is parsed and must hold a JSON object: it is the mod's writer's own, every
    null in it. An ``object`` went through CommunicationMod's Gson as a map, every null member dropped: a key of the
    side values' own left out stays out (the engine's reader keeps what the run built there), and the nulls inside
    their records are put back (`with_nulls`, from ``state``)."""
    form = extras_form(canon)
    x = canon.get("extras")
    if form is None:
        return "the reply holds no side values (extras)"
    if form == "object":
        return with_nulls(x, state)
    try:
        got = json.loads(x if form == "text" else x["json"])
    except ValueError as e:
        return f"the reply's side values ({form}) are not JSON: {e}"
    if not isinstance(got, dict):
        return f"the reply's side values ({form}) are a JSON {type(got).__name__}, not an object"
    return got


def reply_state(canon: dict, fields_digest: str, seq: int | None = None) -> tuple[str, dict, int] | str:
    """The reply's state at the engine's width, its side values as their object (`side_values`: whichever of the three
    forms they came in), and the window's width, or why the reply is unusable
    (a text): the ``seq`` (when given), the mod's ``error``, the hash of the state's bytes, the digest of the field list
    the mod wrote under, side values that are no JSON object, the width."""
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
    if extras_form(canon) is None:
        return "the reply holds no side values (extras)"
    width = canon.get("width")
    if not isinstance(width, int) or isinstance(width, bool) or width <= 0:
        return f"the reply's window width {width!r} is not a positive integer"
    if width != ENGINE_WIDTH:
        try:
            state = dumps(rescale_state(json.loads(state), width))
        except (ValueError, TypeError, AttributeError) as e:
            return f"malformed state: {type(e).__name__}: {e}"
    extras = side_values(canon, state)
    return extras if isinstance(extras, str) else (state, extras, width)


def _same_dump(dump: str, loaded: str) -> list[dict]:
    """Where the replica's own dump differs from the state it loaded, orphans apart (`no_orphans`)."""
    return diff_paths(no_orphans(json.loads(dump)), no_orphans(json.loads(loaded)), limit=8)


def take(shadow, canon: dict, fields_digest: str, seq: int | None = None, unsent: int = 0, hints: bool = True) -> Taken:
    """Checks one reply of the wire (`reply_state`) and adopts its state (`shadow.Shadow.adopt`), returning what became
    of it (`Taken`). The load is tried first on a copy of the replica, so that a state the reader refuses
    (``ValueError``: ``unsupported ...`` or ``malformed ...``) or whose dump would not be the state loaded changes
    nothing (``unsupported``, ``failed``). `shadow.Shadow.adopt` is atomic: where the env's side refuses the state or
    its auto chain fails (its ``RuntimeError``) the replica stands where it stood (``failed``), as after an engine panic
    anywhere in the load (never the agent's end). Once it succeeded the shadow HAS changed: a replica's dump that then
    differs from the state loaded is ``mismatch``, never ``failed``. After the adoption the env's auto chain at the
    adopted decision, if any, is ``shadow.take_inputs()`` (as after a step: the caller sends it). ``unsent``:
    `shadow.Shadow.adopt`'s (the agent's own last action, never taken by the game, is not counted); ``hints`` false:
    the shadow's own hints are not given (`shadow.Shadow.adopt`'s: a resumed run's, whose replica stands at the seed's
    Neow and knows nothing of the save's history)."""
    from .estimate import recoverable

    got = reply_state(canon, fields_digest, seq)
    if isinstance(got, str):
        return Taken("failed", got)
    state, extras, width = got
    text = dumps(extras)
    try:
        trial = shadow.replica.copy()
        trial.adopt(state, text, shadow.env.hints_json(state) if hints else "null")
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
        approximate = shadow.adopt(state, text, unsent, hints=hints) if unsent or not hints else shadow.adopt(state, text)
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
    the field list's one parse, off the game thread), for the records; and ``extras_form``, the form its side values
    came in (`extras_form`: ``text`` from the mod's version 21, ``object`` from version 20's jar, ``wrapped`` from a
    jar built between the two), on every reply that holds side values."""
    out = {k: canon[k] for k in ("ms", "fields_ms") if isinstance(canon.get(k), (int, float)) and not isinstance(canon.get(k), bool)}
    form = extras_form(canon)
    if form is not None:
        out["extras_form"] = form
    return out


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


# A card's computed values: what the last `applyPowers` left on it. Outside a fight they are read by nothing, and the
# real game computes them once more than the oracle's settled time does (a fight's last hand, applyPowers run on it
# after the fight: seen in the real game as Pommel Strike 13 against 10 under Strength 3, at the map).
_CARD_FIELD = re.compile(r"^cards\[(\d+)\]\.([a-z_]+)(?:\[\d+\])?$")
_COMPUTED = frozenset({"damage", "block", "magic", "multi_damage", "is_damage_modified", "is_block_modified", "is_magic_modified"})


# The transform preview's countdown (``ritualAnimTimer``, J:screens/select/GridCardSelectScreen.java:59, 287-293): it
# runs on real time while a transform's confirm step is up, and the screen is one static object, so what a confirm left
# of it stays until the next transform (docs/contracts/canonical_state.md §6 ``ritual_anim_timer``). The engine counts
# it in its own ticks; the real game's value is whatever the player's look left. Read by nothing but a transform's
# confirm step, where the mod writes no state (`may_report`). In the state while a grid is the current screen, and
# always among the side values.
RITUAL_TIMER = "ui.grid.ritual_anim_timer"
_RITUAL_TIMER_EXTRA = "screens.grid.ritual_anim_timer"

# The rest site's hide timer among the side values (``campfire_hide_timer``: ``campfireUI.hideStuffTimer``,
# J:rooms/CampfireUI.java:38, 132-136): 0.5 until an option is clicked, then counting down until the fire hides at zero.
# The real game goes on subtracting every frame it spends in the room after that; the engine counts none of those
# frames (docs/contracts/canonical_state.md §6 ``campfire``), and nothing reads the value once it is at or below zero.
CAMPFIRE_TIMER = "campfire_hide_timer"

# The game's five static screens (``AbstractDungeon``'s static fields, J:dungeons/AbstractDungeon.java:197-208: built once
# a game session, not once a run) by their name among the side values (``screens.<name>``) and their
# ``CurrentScreen`` name, and the scalars of each that the side values carry and the engine's reader loads as given
# (``load_extras``' assignments, crates/sts-engine/src/canonical/load.rs "screens": no check, no derived value). Until a
# run first opens such a screen its fields are whatever the session's last use left (a second run in one session: the
# boss relics' cancel button shown since the last boss chest, a grid's last purpose), where the engine's game is new;
# opening it sets them on both sides. `check_diffs` tolerates these keys for a screen the shadow has not opened yet in
# its run (``unopened``), and no other key of ``screens`` (the lists and indices a room's decision needs are not such
# leftovers).
STATIC_SCREENS = {"GRID": "grid", "HAND_SELECT": "hand_select", "CARD_REWARD": "card_reward", "COMBAT_REWARD": "combat_reward",
                  "BOSS_REWARD": "boss_relic"}
STATIC_KEYS = {
    "grid": ("any_number", "can_cancel", "card_select_amount", "confirm_disabled", "confirm_hidden", "confirm_screen_up",
             "for_clarity", "for_purge", "for_transform", "for_upgrade", "is_just_for_confirming", "num_cards"),
    "hand_select": ("any_number", "can_pick_zero", "confirm_disabled", "for_transform", "for_upgrade", "num_cards_to_select",
                    "up_to", "were_cards_retrieved"),
    "card_reward": ("choose_one", "codex", "discovery", "draft", "skip_hidden", "skippable"),
    "combat_reward": ("has_taken_all", "label_override", "mug", "smoke"),
    "boss_relic": ("cancel_hidden", "is_done"),
}
_STATIC_PATHS = {f"screens.{name}.{k}": name for name, keys in STATIC_KEYS.items() for k in keys}


def _past_zero(bits) -> bool:
    """Whether a float's bits (``"0x%08x"``) hold a value at or below zero."""
    try:
        return f32_of_bits(bits) <= 0.0
    except (TypeError, ValueError, struct.error):
        return False


def _in_fight(state: dict) -> bool:
    return isinstance(state.get("room"), dict) and state["room"].get("phase") == "COMBAT"


def _exhaust_reordered(mod: dict, ours: dict) -> int:
    """How many of the exhaust pile's card records differ when the pile holds the same records in another order (the
    same indices on both sides, the records equal as a multiset), else 0. The order of two Ethereal cards exhausted at
    the same turn's end is the game's timing's (the agent's ``ethereal_order`` hazard; seen in the real game: Carnage
    and Dazed swapped); the order is read by nothing but the display."""
    try:
        a, b = mod["player"]["exhaust"], ours["player"]["exhaust"]
        if a != b or not a:
            return 0
        ra, rb = [mod["cards"][i] for i in a], [ours["cards"][i] for i in b]
    except (KeyError, IndexError, TypeError):
        return 0
    moved = sum(x != y for x, y in zip(ra, rb))
    key = lambda r: json.dumps(r, sort_keys=True)
    return moved if moved and sorted(map(key, ra)) == sorted(map(key, rb)) else 0


def _is_dead(state: dict, i: int) -> bool:
    monsters = state.get("monsters")
    return isinstance(monsters, list) and i < len(monsters) and isinstance(monsters[i], dict) \
        and monsters[i].get("is_dead") is True


# ---- what is real time at the kinds a mod of version 21 answers at (two real-game runs, 2026-12-06) ----------------
# Each rule below names one path, its exact condition and why the two sides differ there by a real frame against the
# engine's tick (0.1 s) and by nothing else; a difference at the path outside the condition is reported as any other.
ENGINE_HEIGHT = 720  # (the engine's window: `ENGINE_WIDTH` x 720)
# The rules' names: `check_diffs`' counts and its ``tolerated`` entries.
REAL_TIME = ("campfire_effect", "action_tick", "screen_centre", "tail_cut", "engine_only")
# The rest site's two effects that open a card grid (J:vfx/campfire/CampfireSmithEffect.java, CampfireTokeEffect.java).
CAMPFIRE_GRID_EFFECTS = ("vfx.campfire.CampfireSmithEffect", "vfx.campfire.CampfireTokeEffect")
_EFFECT_DURATION = re.compile(r"^effects\.(list|queue|top_level|top_level_queue)\[(\d+)\]\.f\.duration$")
_ACTION_XY = re.compile(r"^(am\..+)\.f\.([xy])$")
MAKE_TEMP_CARD = "actions.common.MakeTempCardInDrawPileAction"
# The screens an action of a fight opens and waits behind (`_action_tick`).
_ACTION_SCREENS = ("HAND_SELECT", "GRID", "CARD_REWARD")
# The engine's hide timer at a Smith's or Toke's grid: 0.5 less five ticks of 0.1 in float32 is +2.98e-8 (0x33000000),
# where real frames have passed zero. Nothing else it can hold lies between zero and this bound (the value before is a
# whole tick, 0.1).
_HAIR = 1e-6


def _float(bits) -> float | None:
    """The finite float a canonical ``"0x%08x"`` holds, else None (not such a string, a NaN, an infinity)."""
    try:
        x = f32_of_bits(bits)
    except (TypeError, ValueError, struct.error):
        return None
    return x if x == x and abs(x) != float("inf") else None


def _at(state, path: str):
    """The value at a dotted path with ``[i]`` indices (`diff_paths`' form), or None where it does not lead."""
    v = state
    for part in re.findall(r"[^.\[\]]+|\[\d+\]", path):
        try:
            v = v[int(part[1:-1])] if part.startswith("[") else v[part]
        except (KeyError, IndexError, TypeError):
            return None
    return v


def _both(mod: dict, ours: dict, path: str, value) -> bool:
    return _at(mod, path) == value and _at(ours, path) == value


def _campfire_grids(mod: dict, ours: dict) -> set[tuple[str, int]]:
    """Where (an effect list and an index) both sides hold a rest site's Smith or Toke effect waiting behind its grid:
    the screen is GRID and the room a ``rooms.RestRoom`` on both sides, the record's class is one of
    `CAMPFIRE_GRID_EFFECTS` and the same on both, its ``openedScreen`` is true on both, and both durations are finite
    and below 1.0. The effect opens its grid in the frame its duration passes below 1.0 (a real frame's worth below in
    the game, one tick of 0.1 from above in the engine: 0.9999999) and counts on to its end only once no screen is up
    (J:vfx/campfire/CampfireSmithEffect.java:35-38), so the two durations stand apart for as long as the grid is up."""
    if not (_both(mod, ours, "ui.screen", "GRID") and _both(mod, ours, "room.class", "rooms.RestRoom")):
        return set()
    found = set()
    for name in ("list", "queue", "top_level", "top_level_queue"):
        a, b = _at(mod, f"effects.{name}"), _at(ours, f"effects.{name}")
        for i, (x, y) in enumerate(zip(a if isinstance(a, list) else [], b if isinstance(b, list) else [])):
            if not (isinstance(x, dict) and isinstance(y, dict) and x.get("class") == y.get("class")
                    and x.get("class") in CAMPFIRE_GRID_EFFECTS):
                continue
            fx, fy = _obj(x.get("f")), _obj(y.get("f"))
            dx, dy = _float(fx.get("duration")), _float(fy.get("duration"))
            if fx.get("openedScreen") is True and fy.get("openedScreen") is True and dx is not None and dy is not None \
                    and dx < 1.0 and dy < 1.0:
                found.add((name, i))
    return found


def _action_tick(mod: dict, ours: dict, d: dict) -> bool:
    """``am.current.duration`` behind a screen its action opened in a fight: the room's phase is COMBAT and the screen
    HAND_SELECT, GRID or CARD_REWARD on both sides, ``am.current`` is an action of the same class with ``is_done``
    false on both, and both durations are above 0 and at most 0.1 apart. The action opens its screen on its first
    update and ticks once in it (one real frame against the engine's tick), then stands still behind the screen."""
    if not (_both(mod, ours, "room.phase", "COMBAT") and _at(mod, "ui.screen") in _ACTION_SCREENS
            and _at(mod, "ui.screen") == _at(ours, "ui.screen")):
        return False
    a, b = _at(mod, "am.current"), _at(ours, "am.current")
    if not (isinstance(a, dict) and isinstance(b, dict) and a.get("class") == b.get("class")
            and a.get("is_done") is False and b.get("is_done") is False):
        return False
    x, y = _float(d.get("a")), _float(d.get("b"))
    return x is not None and y is not None and x > 0 and y > 0 and abs(x - y) <= 0.1


def _screen_centre(mod: dict, ours: dict, d: dict, width: int, height) -> bool:
    """An ``f.x`` or ``f.y`` of a `MAKE_TEMP_CARD` action (the same class on both sides), anywhere under ``am``: where
    the card it adds is shown, the screen's centre at the window's size (J:actions/common/
    MakeTempCardInDrawPileAction.java: ``Settings.WIDTH / 2.0F``, ``Settings.HEIGHT / 2.0F``), which no logic reads.
    Tolerated when the game's value at the engine's size (x * 1280 / W, y * 720 / H, the reply's ``width`` and
    ``height``) is the engine's, to one float32 step (as a rescaled ``draw_x``)."""
    m = _ACTION_XY.match(d["path"])
    if not m or _obj(_at(mod, m.group(1))).get("class") != MAKE_TEMP_CARD or _obj(_at(ours, m.group(1))).get("class") != MAKE_TEMP_CARD:
        return False
    full = (width, ENGINE_WIDTH) if m.group(2) == "x" else (height, ENGINE_HEIGHT)
    x = _float(d.get("a"))
    if x is None or not isinstance(full[0], int) or isinstance(full[0], bool) or full[0] <= 0:
        return False
    u = ulps(bits_of_f32(x * full[1] / full[0]), d.get("b"))
    return u is not None and u <= 1


def check_diffs(canon: dict, replica_json: str, replica_extras: str, fields_digest: str, limit: int = 20,
                unopened: frozenset[str] | set[str] = frozenset()) -> dict | str:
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
    monster dead on both sides (`_DEAD_DAMAGE`). Two more from a real run with the mod: ``player.exhaust order``,
    counted in ``exhaust_order`` (`_exhaust_reordered`: the pile's records the shadow's in another order), and
    ``cards (computed, out of a fight)``, counted in ``stale_values`` (`_COMPUTED`: a card's computed values while
    neither side is in a fight; in a fight they stay differences). One more for the kinds a mod of version 21 answers
    at: ``ui.grid.ritual_anim_timer``, counted in ``ritual_timer`` (`RITUAL_TIMER`: the transform preview's countdown,
    real time in the game; the state's field at a card grid and the side value ``screens.grid.ritual_anim_timer``).
    Two among the side values alone: ``campfire_hide_timer (past zero)``, counted in ``campfire_timer`` (`CAMPFIRE_TIMER`:
    both values at or below zero, where the game goes on counting and nothing reads it), and ``screens.<name> (not
    opened this run)``, counted in ``static_leftover`` (`STATIC_KEYS`: a scalar of a static screen the shadow has not
    opened yet in its run, ``unopened``: its names among the side values; the game's is what its session left there).

    **What is real time at the kinds a mod of version 21 answers at** (two real-game runs; each named in ``tolerated``
    and counted under its name; a difference at the path outside its condition is reported):

    - ``campfire_effect``, a rest site's Smith or Toke behind its grid (`_campfire_grids`: the screen GRID, the room a
      RestRoom, the effect's ``openedScreen`` true on both sides and both durations below 1.0): that effect's
      ``effects.<list>[i].f.duration``; ``room.campfire.hidden`` when the game's is true and the engine's false and
      ``something_selected`` is true on both sides (in real time the buttons hide in the frame the grid opens; the
      engine's ticks leave its hide timer a hair above zero); and the side value ``campfire_hide_timer`` there when the
      game's ``hidden`` is true, the game's value is at or below zero and the engine's above zero by less than
      1e-6 (`_HAIR`: 0.5 less five ticks of 0.1 in float32, +2.98e-8). Both values at or below zero is the rule
      above (``campfire_timer``), unchanged.
    - ``action_tick``: ``am.current.duration`` behind a screen its action opened in a fight (`_action_tick`: the same
      class, not done, both above 0, at most 0.1 apart).
    - ``screen_centre``: ``f.x`` and ``f.y`` of a ``MakeTempCardInDrawPileAction`` under ``am`` whose game value, at
      the engine's window size, is the engine's (`_screen_centre`).
    - ``tail_cut`` (evidence that the game cut a fight's queued tail: it ends a fight when the last death animation
      ends, whatever the queue still holds): ``am.has_control`` out of a fight when the game's is true and the
      engine's false (``endBattle`` clears the queue without writing it; its one reader is inside a fight), and
      ``player.block`` out of a fight in a room whose battle is over (what the dropped actions would have changed;
      cleared on leaving the room).
    - ``engine_only``, a side value the game has none of: ``courier_counter`` (the engine's own stream's count, which
      the mod leaves out by design) when the mod's is null or absent, whatever the engine's.

    Or why the reply is unusable (`reply_state`)."""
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
    reordered = _exhaust_reordered(mod, ours)
    if reordered:
        cards = list(mod["cards"])
        for i in mod["player"]["exhaust"]:
            cards[i] = ours["cards"][i]
        mod = {**mod, "cards": cards}
        tolerated.append("player.exhaust order")
    out_of_fight = not _in_fight(mod) and not _in_fight(ours)
    campfire_grids = _campfire_grids(mod, ours)
    no_fight = _at(mod, "room.phase") != "COMBAT" and _at(ours, "room.phase") != "COMBAT"
    real = Counter()  # the real-time rules that applied, by name (the docs' last part)
    diffs, near, previous, dead, stale, ritual = [], 0, 0, 0, 0, 0
    for d in diff_paths(mod, ours):
        u = ulps(d.get("a"), d.get("b")) if _draw_x_path(d["path"]) else None
        m = _DEAD_DAMAGE.match(d["path"])
        c = _CARD_FIELD.match(d["path"])
        e = _EFFECT_DURATION.match(d["path"])
        if u is not None and u <= 1:
            near += 1
        elif e and (e.group(1), int(e.group(2))) in campfire_grids:
            real["campfire_effect"] += 1
        elif d["path"] == "room.campfire.hidden" and campfire_grids and d.get("a") is True and d.get("b") is False \
                and _both(mod, ours, "room.campfire.something_selected", True):
            real["campfire_effect"] += 1
        elif d["path"] == "am.current.duration" and _action_tick(mod, ours, d):
            real["action_tick"] += 1
        elif _screen_centre(mod, ours, d, got[2], canon.get("height")):
            real["screen_centre"] += 1
        elif d["path"] == "am.has_control" and no_fight and d.get("a") is True and d.get("b") is False:
            real["tail_cut"] += 1
        elif d["path"] == "player.block" and no_fight and _both(mod, ours, "room.is_battle_over", True):
            real["tail_cut"] += 1
        elif d["path"] == RITUAL_TIMER:
            ritual += 1
        elif out_of_fight and c and c.group(2) in _COMPUTED:
            stale += 1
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
    if stale:
        tolerated.append("cards (computed, out of a fight)")
    extras, more = extras_diffs(got[1], json.loads(replica_extras))
    tolerated += more
    kept, campfire, leftover = [], 0, Counter()
    for d in extras:
        if d["path"] == _RITUAL_TIMER_EXTRA:
            ritual += 1
        elif d["path"] == CAMPFIRE_TIMER and _past_zero(d.get("a")) and _past_zero(d.get("b")):
            campfire += 1
        elif d["path"] == CAMPFIRE_TIMER and campfire_grids and _at(mod, "room.campfire.hidden") is True \
                and _past_zero(d.get("a")) and 0.0 < (_float(d.get("b")) or 0.0) < _HAIR:
            real["campfire_effect"] += 1
        elif d["path"] == "courier_counter" and d.get("a") is None:
            real["engine_only"] += 1
        elif _STATIC_PATHS.get(d["path"]) in unopened:
            leftover[_STATIC_PATHS[d["path"]]] += 1
        else:
            kept.append(d)
    extras = kept
    if ritual:
        tolerated.append(RITUAL_TIMER)
    if campfire:
        tolerated.append(f"{CAMPFIRE_TIMER} (past zero)")
    tolerated += [f"screens.{name} (not opened this run)" for name in sorted(leftover)]
    tolerated += [name for name in REAL_TIME if real[name]]
    return {"n_diffs": len(diffs), "diffs": _readable(diffs, limit), "n_extras_diffs": len(extras),
            "extras_diffs": _readable(extras, limit), "draw_x_ulps": near, "previous_action": previous,
            "dead_damage": dead, "exhaust_order": reordered, "stale_values": stale, "ritual_timer": ritual,
            "campfire_timer": campfire, "static_leftover": sum(leftover.values()),
            **{name: real[name] for name in REAL_TIME},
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
        """Whether to ask now (nothing pending, not stopped; after an ``unsupported`` reply, or a failure that was not
        counted (`outcome`'s ``uncounted``), only once the game shows another state; after `hold_fight` only once the
        game has left that fight)."""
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
        """Sends a new request (``why``: ``lost``, ``autoplay``, ``check``, ``adopt_every``, ``attach``, ``refused`` (a
        command the game would not take: `agent._play`'s ``refusal``); ``decision``: the shadow's global decision index;
        ``msg``: the game's message at hand), dropping the replies to older ones; its seq."""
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
                uncounted: bool = False, **rec) -> None:
        """What became of the pending request's reply (``event``: ``adopted``, ``unsupported``, ``failed``, ``mismatch``
        (adopted, but the game's message, or the replica's dump, differs from the adopted state), ``checked``),
        recorded with the carrier's `sig`; the failures in a row counted (`MAX_FAILURES` stops the asking, said in the
        log). ``repeat``: an adoption of the last one's state (`repeats`); ``failure``: an adoption the game had moved on
        from under autoplay: each a failure, not a reset. ``uncounted`` (the caller's: a mod of version 21 answered at
        one of the kinds it alone answers at, `narrow` false of the carrier): a ``failed``, a ``mismatch`` or a repeat
        there is recorded (``uncounted``) but is no failure in a row, and, as after ``unsupported``, the next request
        waits until the game shows another state (`wants`): a reply that fails the same way at every poll of one
        unchanged screen (the mod's error at a shop, a state the reader calls malformed) must not switch the recovery
        off for the fights and maps that follow."""
        p = self.pending or {"seq": None, "decision": None}
        self.pending = None
        self.counts[event] += 1
        spared = uncounted and not failure and (event in ("failed", "mismatch") or repeat)
        self.record(seq=p["seq"], decision=p["decision"], event=event, sig=sig(carrier), **({"repeat": True} if repeat else {}),
                    **({"failure": True} if failure else {}), **({"uncounted": True} if spared else {}), **rec)
        if event == "adopted" and not (repeat or failure):
            self.failures, self.wait_sig = 0, None
        elif event == "unsupported" or spared:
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
