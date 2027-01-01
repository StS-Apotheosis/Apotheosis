"""Where the game stands after a move of the mod's own hands, held against the engine in one look (`Stand` in the bridge mod, its
``selfsts.at``; step 4a of a bridge of our own, docs/research/2026-12-30-own-mod/HANDOFF.md).

The mod tells once after each move the decision, its legal inputs in the engine's words, and the whole canonical state. At full
speed that is while cards still fly: the engine has them landed. **What may differ meanwhile is a closed list** (`moving`), each
entry tied to the one object under way, measured in the oracle over whole real runs (the state at the first live decision
against the one it settles on: 33,755 inputs, 2027-01-01). No stream of random numbers, no pile, no HP, block or energy is on it:

- ``effects``: what is being drawn;
- ``flying card's cost``: a card whose soul or exhaust effect is under way, where the engine's cost for the turn is the card's own (the soul's reset);
- ``effect's card``: a card only an effect holds, behind the engine's card table;
- ``dying monster``: one with ``pending_death``, dead on the engine's side, its powers gone there;
- ``fleeing monster``: the same with ``pending_escape``.

Not on it, though it was measured: the intents before a battle's banner has made them. Cards read them (Spot Weakness), so the mod
waits for them (`Stand.unfinished`), and a word without them is a difference. An exhaust pile in another order is none only once the
game had cause to shuffle it (``any_order``: the agent's `EtherealOrder`).

Anything else is a difference, and where the mod says all is quiet nothing of the list is allowed. Two things more, quiet or not:
``card values``: a card's shown damage and block, which the game computes again as cards land and whenever one is played (docs/DEVIATIONS.md's
class 7; what they are computed from, the card's base values and the powers, is compared); ``Eviscerate's cost in the discard pile``: discarded itself with other cards, its soul resets it after their reductions in the game and
before them in the engine (R-SOUL); nothing reads it there, and a draw computes it anew (J:cards/green/Eviscerate.java, triggerWhenDrawn).
"""

from __future__ import annotations

import json
import re
import time
from collections import Counter
from pathlib import Path

_CARD = re.compile(r"cards\[(\d+)\]\.(\w+)$")
_MONSTER = re.compile(r"monsters\[(\d+)\]\.(\w+)")
_SHOWN = frozenset({"damage", "is_damage_modified", "block", "is_block_modified"})
_TURN_COST = frozenset({"cost_for_turn", "is_cost_modified_for_turn"})
MARK = "communicationmod.EndOfTurnAction"


def flying_cards(state: dict, flying: list[str]) -> set[int]:
    """The card table's indices of ``flying`` (``pile:position`` in the state's own lists) and of the cards an effect holds (one being
    exhausted: the effect's end resets it as the soul's does)."""
    out = {e["f"][k] for es in state["effects"].values() for e in es for k in ("c", "card") if isinstance((e.get("f") or {}).get(k), int)}
    for f in flying:
        pile, _, i = f.partition(":")
        cards = state["player"].get(pile) or []
        if int(i) < len(cards):
            out.add(cards[int(i)])
    return out


def moving(d: dict, game: dict, ours: dict, flying: set[int]) -> str | None:
    """The entry of the list (the module's docs) that explains ``d`` (``path``, ``mod`` the game's value, ``shadow`` the engine's, as
    `recover.check_diffs` has them), or None: a difference."""
    path = d["path"]
    if path.startswith("effects."):
        return "effects"
    if m := _CARD.match(path):
        i, field = int(m.group(1)), m.group(2)
        card = ours["cards"][i] if i < len(ours["cards"]) else None
        if field in _TURN_COST and i in flying and card and card["cost_for_turn"] == card["cost"] and not card["is_cost_modified_for_turn"]:
            return "flying card's cost"
    elif re.fullmatch(r"cards\[\d+\]", path) and "shadow" not in d:
        return "effect's card"
    elif (m := _MONSTER.match(path)) and int(m.group(1)) < min(len(game["monsters"]), len(ours["monsters"])):
        theirs, mine, field = game["monsters"][int(m.group(1))], ours["monsters"][int(m.group(1))], m.group(2)
        if field in ("is_dead", "pending_death", "powers") and theirs["pending_death"] and mine["is_dead"]:
            return "dying monster"
        if field in ("escaped", "pending_escape") and theirs["pending_escape"] and mine["escaped"]:
            return "fleeing monster"
    return None


def at_rest(d: dict, game: dict, ours: dict) -> str | None:
    """Which of the two that may differ with all quiet (the module's docs) ``d`` is, or None."""
    m = _CARD.match(d["path"])
    if m and m.group(2) in _SHOWN:
        return "card values"
    if m and m.group(2) in _TURN_COST and all(
            int(m.group(1)) in s["player"]["discard"] and s["cards"][int(m.group(1))]["id"] == "Eviscerate" for s in (game, ours)):
        return "Eviscerate's cost in the discard pile"
    return None


def reordered(game: dict, ours: dict) -> bool:
    """Whether the exhaust piles hold the same cards in another order (the game shuffles several that burn up at a turn's end without a
    seed: `recover.check_diffs`' own rule, which compares whole records), what may be under way in them apart, and their ``uuid``: the
    state numbers the copies made in a fight by their places (bridge_1798813224: a Dazed and a Void in each other's)."""
    def pile(s: dict) -> list[str]:
        return [json.dumps({k: v for k, v in s["cards"][i].items() if k not in _SHOWN | _TURN_COST | {"uuid"}}, sort_keys=True) for i in s["player"]["exhaust"]]

    a, b = pile(game), pile(ours)
    return a != b and sorted(a) == sorted(b)


def tidied(canon: dict, ours: dict) -> dict:
    """``canon`` without what is no difference of the game's: CommunicationMod's own action in the queue (its mark of a turn's end, which
    the writer names but does not know: it does nothing to the game, and the engine has none), and the exhaust pile in the engine's
    order (`reordered`)."""
    state = json.loads(canon["state"])
    other = reordered(state, ours)
    if MARK not in canon["state"] and not other:
        return canon
    from . import recover

    if other:
        for i, j in zip(state["player"]["exhaust"], ours["player"]["exhaust"]):
            state["cards"][i] = ours["cards"][j]
    for k, v in state["am"].items():
        if isinstance(v, list):
            state["am"][k] = [a for a in v if not (isinstance(a, dict) and a.get("class") == MARK)]
    text = recover.dumps(state)
    return {**canon, "state": text, "hash": recover.fnv1a64(text.encode("utf-8"))}


def split(diffs: list[dict], game: dict, ours: dict, quiet: bool, flying: list[str]) -> tuple[list[dict], Counter]:
    """``diffs`` without those that what is under way explains, and how many of each entry those were."""
    cards = flying_cards(game, flying)
    left, why = [], Counter()
    for d in diffs:
        name = at_rest(d, game, ours) or (None if quiet else moving(d, game, ours, cards))
        if name is None:
            left.append(d)
        else:
            why[name] += 1
    return left, why


def held_against(at: dict, sh, fields_digest: str, any_order: bool = True) -> dict:
    """``at`` against the replica (`shadow.Shadow`): ``{"kind", "legal", "diffs", "moving", ...}``: whether the decision and the legal
    inputs are the engine's, the differences left (`recover.check_diffs`' tolerances, then the list's), or ``error``."""
    from . import recover

    out: dict = {"n": at.get("n"), "quiet": at.get("quiet")}
    if "error" in at:
        return {**out, "error": at["error"]}
    ep = sh.replica
    out["kind"] = at["kind"] == ep.kind
    out["legal"] = at["legal"] == ",".join(sorted(ep.legal))
    ours = json.loads(ep.state_json())
    canon = at["canon"] if "state" not in at["canon"] else tidied(at["canon"], ours)
    got = recover.check_diffs(canon, ep.state_json(), ep.extras_json(), fields_digest, limit=1 << 20)
    if isinstance(got, str):
        return {**out, "error": got}
    game = json.loads(canon["state"])
    left, why = split(got["diffs"], game, ours, bool(at["quiet"]), at["flying"])
    # (In the fight alone: the pile lies there until the next room, and nothing reads it any more.)
    if not any_order and ours["room"]["phase"] == "COMBAT" and (got["exhaust_order"] or reordered(json.loads(at["canon"]["state"]), ours)):
        left.append({"path": "player.exhaust", "mod": "the same cards in another order, and no reason known"})
    return {**out, "diffs": left, "moving": dict(why), "extras_diffs": got["n_extras_diffs"], "ms": at["canon"].get("ms")}


class Ledger:
    """The mod's ``at`` of each move: where `same` holds the agent goes on at once; where it does not (or the mod said nothing), its
    older comparison, which waits, looks again and repairs, decides as before. ``stand.ndjson``: a line for each move whose state was
    not simply the engine's in the end, and one line in the log at the run's end (``waits``: how often the agent looked again at that
    move). Whatever goes wrong here ends the ledger, never the run."""

    def __init__(self, out: Path, log):
        self.path, self.log, self.at, self.off = out / "stand.ndjson", log, None, False
        self.n, self.why, self.ms = Counter(), Counter(), 0.0
        self.digest: str | None = None
        self.got: dict | None = None  # (`same`'s result for the move at hand)

    def take(self, msg) -> None:
        """Takes ``at`` off a message (always: nothing else reads or records it), the newest kept until `check`."""
        gs = msg.get("game_state") if isinstance(msg, dict) else None
        mod = gs.get("selfsts") if isinstance(gs, dict) else None
        at = mod.pop("at", None) if isinstance(mod, dict) else None
        if at is not None:
            self.at, self.got = at, None

    def _hold(self, sh, any_order: bool) -> dict:
        t0 = time.perf_counter()
        if self.digest is None:
            from sts_env._native import canonical_fields_json

            self.digest = canonical_fields_json()[1]
        got = held_against(self.at, sh, self.digest, any_order) if self.at is not None else {"error": "the mod said nothing of it"}
        self.ms += (time.perf_counter() - t0) * 1e3
        return got

    def same(self, sh, any_order: bool) -> bool:
        """Whether the move's word is there and is the engine's: the decision, the legal inputs, the whole state (``any_order``: the
        exhaust pile's order is the game's own, `held_against`)."""
        if self.off or self.at is None or sh.replica.kind == "TERMINAL":
            return False
        try:
            self.got = self._hold(sh, any_order)
            return "error" not in self.got and self.got["kind"] and self.got["legal"] and not self.got["diffs"]
        except Exception as e:  # noqa: BLE001
            self.off = True
            self.log(f"stand: off after {type(e).__name__}: {e}")
            return False

    def check(self, sh, i: int, x: str, waits: int, agreed: bool, any_order: bool) -> None:
        """Move ``i`` (``x``) is done, by `same` (``agreed``) or by the older comparison: the mod's word for it against the engine."""
        if self.off or sh.replica.kind == "TERMINAL":
            return
        try:
            first, self.got = self.got, None
            # (Where the older comparison had to help, it may have repaired the engine: the word is read again.)
            got = first if agreed and first is not None else self._hold(sh, any_order)
            self.at = None
            self.n["at once"] += agreed
            how = "no word" if "error" in got else "same" if got["kind"] and got["legal"] and not got["diffs"] else "DIFFERENT"
            self.n[how] += 1
            self.n["moving"] += bool(got.get("moving"))
            self.n["side values"] += bool(got.get("extras_diffs"))
            self.n["looked again"] += waits > 0
            self.why.update(got.get("moving") or {})
            if how != "same" or waits or got.get("extras_diffs"):
                with self.path.open("a", encoding="utf-8") as f:
                    f.write(json.dumps({"i": i, "input": x, "next": sh.replica.kind, "how": how, "waits": waits, **got}) + "\n")
        except Exception as e:  # noqa: BLE001
            self.off = True
            self.log(f"stand: off after {type(e).__name__}: {e}")

    def finish(self) -> None:
        n = self.n["same"] + self.n["DIFFERENT"] + self.n["no word"]
        if n:
            self.log(f"stand: {n} moves: the mod's decision, legal inputs and whole state the engine's at {self.n['same']}, "
                     f"{'NONE' if not self.n['DIFFERENT'] else self.n['DIFFERENT']} different, {self.n['no word']} without a word; at {self.n['moving']} "
                     f"something was still under way ({', '.join(f'{k} {v}' for k, v in self.why.most_common())}); the agent went on at once at "
                     f"{self.n['at once']} and looked again at {self.n['looked again']}; "
                     + (f"side values differed at {self.n['side values']} (recorded, not decided by); " if self.n["side values"] else "") + f"{self.ms / n:.1f} ms a move")
