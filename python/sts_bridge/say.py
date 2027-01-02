"""Our own mod's word on what the game shows (``selfsts.own``: java/bridge-mod Say.java) as the message the agent reads, the one
CommunicationMod sent it (step 4b of a bridge of our own, docs/research/2026-12-30-own-mod/HANDOFF.md).

`message` makes it: the canonical state in the message's shape (`view.View.mirror`, and here the fight and the screens in full), the few
things that state does not hold (the screen, an event's buttons, the map's next rooms, the hand's ``uuid``), and the names from the
player's own files (`names.Names`). `differences` holds it against CommunicationMod's: python -m sts_bridge.say RUN_DIR, for a run played
with ``launch --say-beside``."""

from __future__ import annotations

import json
import re
import sys
from collections import Counter
from pathlib import Path

from .compare import EVENT_ID
from .view import View

# The event texts' marks: a colour (``#y``), a wave (``~word~``), a shake (``@word@``), a line's end (``NL``). (As CommunicationMod takes them
# out: GameStateConverter.removeTextFormatting, ChoiceScreenUtils.getOptionName; MIT, Copyright (c) 2019 ForgottenArbiter.)
_MOVING = re.compile(r"~|@(\S+)~|@")
_MARKS = re.compile(r"#.|NL")
_BRACKETS = re.compile(r"\[(.*?)\]")


def plain(text: str) -> str:
    return _MARKS.sub("", _MOVING.sub(lambda m: m[1] or "", text))


def label(text: str) -> str:
    """An event button's name: what its brackets hold (``[Pray] Gain 50 Gold.``), or the whole text."""
    bare = _MARKS.sub("", text)
    m = _BRACKETS.search(bare)
    return (m[1] if m else bare).strip()


def _last(cls: str) -> str:
    return cls.rsplit(".", 1)[-1]


class Words:
    """Messages made of our mod's word; one for a run (``view`` follows the deck)."""

    def __init__(self, view: View):
        self.view = view

    def _powers(self, ps) -> list[dict]:
        return [{"id": p["id"], "amount": p["amount"]} for p in ps]

    def _pile(self, eng: dict, own: dict, pile: str) -> list[dict]:
        """A fight's pile, each card by the game's own ``uuid`` (the marks in the game go by it, and the cards on their way), with what it costs now."""
        ordinals, ids = eng["player"][pile], (own.get("uuids") or {}).get(pile) or []
        cards = [{**c, "cost": eng["cards"][o]["cost_for_turn"]} for c, o in zip(self.view.cards(eng, ordinals), ordinals)]
        return [{**c, "uuid": u} for c, u in zip(cards, ids)] if len(ids) == len(cards) else cards

    @staticmethod
    def _move(m: dict, dome: bool) -> dict:
        """What a monster means to do; under Runic Dome nothing of it is told."""
        if dome:
            return {"intent": "NONE"}
        mv = m.get("move")
        return {**({"intent": m["intent"]} if m["intent"] else {}), **({} if not mv else {
            "move_id": mv["next_move"], "move_base_damage": mv["base_damage"], "move_hits": mv["multiplier"] if mv["is_multi_damage"] else 1,
            **({} if mv["base_damage"] > 0 and m["intent_dmg"] is None else {  # (a dead one's is gone)
                "move_adjusted_damage": m["intent_dmg"] if mv["base_damage"] > 0 else mv["base_damage"]})})}

    def _fight(self, eng: dict, own: dict) -> dict:
        p, v = eng["player"], self.view
        dome = any(r["id"] == "Runic Dome" for r in p["relics"])
        monsters = [{**v.monster(m), "half_dead": m["half_dead"], "current_hp": m["hp"], "max_hp": m["max_hp"], "block": m["block"],
                     **self._move(m, dome), "powers": self._powers(m["powers"])} for m in eng["monsters"]]
        return {**{key: self._pile(eng, own, pile) for key, pile in (("hand", "hand"), ("draw_pile", "draw"), ("discard_pile", "discard"),
                                                                       ("exhaust_pile", "exhaust"), ("limbo", "limbo"))},
                "monsters": monsters, "turn": eng["am"]["turn"],
                "player": {"current_hp": p["hp"], "max_hp": p["max_hp"], "block": p["block"], "energy": p["energy"], "powers": self._powers(p["powers"]),
                           "orbs": [{"id": o["id"], "evoke_amount": o["evoke_amount"], "passive_amount": o["passive_amount"]} for o in p.get("orbs") or []]}}

    def _screen(self, eng: dict, own: dict, shown: dict) -> tuple[dict, list[str]]:
        """What the screen shows beside `View`'s (``shown``), and its ``choice_list``."""
        st, ui = own.get("type"), eng["ui"]
        name = lambda xs: [x["name"].lower() for x in xs]  # noqa: E731
        if st == "EVENT":
            ev = own.get("event") or {}
            options, k = [], 0
            for text, off in ev.get("options") or []:
                options.append({"text": plain(text), "label": label(text), "disabled": off, **({} if off else {"choice_index": k})})
                k += not off
            if not options and own.get("decision"):
                # (Two events have no buttons: the wheel to spin, and Match and Keep's cards, by their place on the board.)
                wheel = ev.get("class") == "GremlinWheelGame"
                names = ["spin" if wheel else f"card{x.split()[1]}" for x in own["decision"][1].split(",") if x.startswith("opt ")]
                options = [{"text": n, "label": n, "disabled": False, "choice_index": k} for k, n in enumerate(names)]
            i = EVENT_ID.get(ev.get("class"))
            return {"options": options, "event_id": i, "event_name": self.view.names.event(i) if i else ""}, [o["label"].lower() for o in options if not o["disabled"]]
        if st == "MAP":
            m = own.get("map") or {}
            node = lambda n: {"x": n[0], "y": n[1], "symbol": n[2]}  # noqa: E731
            out = {"next_nodes": [node(n) for n in m.get("next") or []], "boss_available": bool(m.get("boss")), "first_node_chosen": bool(m.get("chosen"))}
            return {**out, **({"current_node": node(m["at"])} if m.get("at") else {})}, ["boss"] if out["boss_available"] else [f"x={n['x']}" for n in out["next_nodes"]]
        if st == "REST" and "campfire" in eng["room"]:
            done = eng["room"]["phase"] == "COMPLETE"
            options = [] if done else [_last(b["class"]).removesuffix("Option").lower() for b in eng["room"]["campfire"]["buttons"] if b["usable"]]
            return {"rest_options": options, "has_rested": done}, options
        if st == "CHEST":
            return {"chest_open": own.get("chest")}, [] if own.get("chest") else ["open"]
        if st == "SHOP_ROOM":
            return {}, ["shop"]
        if st == "CARD_REWARD" and ui.get("card_reward"):
            bowl = any(r["id"] == "Singing Bowl" for r in eng["player"]["relics"]) and not ui["card_reward"]["discovery"]
            return {}, name(shown["cards"]) + (["bowl"] if bowl else [])
        if st == "COMBAT_REWARD":
            return {}, [r["reward_type"].lower() for r in shown.get("rewards", [])]
        if st == "BOSS_REWARD":
            return {}, name(shown.get("relics", []))
        if st == "SHOP_SCREEN" and ui.get("shop"):
            sh, gold = ui["shop"], eng["player"]["gold"]
            wares = [*shown["cards"], *shown["relics"], *shown["potions"]]
            purge = sh["purge_available"] and gold >= sh["actual_purge_cost"]
            return {"purge_available": sh["purge_available"], "purge_cost": sh["actual_purge_cost"]}, (["purge"] if purge else []) + name(w for w in wares if w["price"] <= gold)
        if st == "GRID" and ui.get("grid"):
            g = ui["grid"]
            sure = g["confirm_screen_up"] or g["is_just_for_confirming"]
            return {"num_cards": g["num_cards"], "any_number": g["any_number"], "for_upgrade": g["for_upgrade"], "for_transform": g["for_transform"],
                    "for_purge": g["for_purge"], "confirm_up": sure}, [] if sure else name(shown["cards"])
        if st == "HAND_SELECT" and ui.get("hand_select"):
            h = ui["hand_select"]
            hand = self._pile(eng, own, "hand")
            full = len(h["selected"]) == h["num_cards_to_select"]
            return {"hand": hand, "max_cards": h["num_cards_to_select"], "can_pick_zero": h["can_pick_zero"]}, [] if full else name(hand)
        if st == "GAME_OVER":
            return {"victory": own.get("screen") == "VICTORY"}, []
        return {}, []

    def message(self, own: dict, rest: dict) -> dict:
        """The message's ``game_state``; ``rest``: what our mod says already beside it (``selfsts``, ``rng``, ``playtime``)."""
        eng = json.loads(own["canon"]["state"])
        gs = {**rest, "screen_name": own.get("screen"), "is_screen_up": own.get("up"), "screen_type": own.get("type"), "seed": own.get("seed"),
              "ascension_level": own.get("ascension"), "class": own.get("class"), "action_phase": own.get("phase"), "room_phase": eng["room"]["phase"],
              "room_type": _last(eng["room"]["class"]), "act_boss": eng["run"]["boss_key"], "screen_state": {}}
        out = self.view.mirror(eng, gs)
        more, choices = self._screen(eng, own, out["screen_state"])
        out["screen_state"] = {**out["screen_state"], **more}
        out["choice_list"] = choices
        if eng["room"]["phase"] == "COMBAT":
            out["combat_state"] = self._fight(eng, own)
        return out


# The commands a decision's legal inputs answer to, in the words the agent knows (`translate.offered`).
_VERBS = {"play": ("play",), "end": ("end",), "potion": ("potion",), "discard_potion": ("potion",), "opt": ("choose",), "pick": ("choose",),
          "confirm": ("confirm", "proceed"), "skip": ("skip", "cancel", "return", "leave")}


class Ours:
    """The agent's end of our mod's own line (java/bridge-mod Pipe.java; step 4c): what comes in is made the message the agent reads, and the
    few commands it still sends in CommunicationMod's words are made the mod's (``do KIND INPUT``)."""

    def __init__(self, words: Words):
        self.words = words
        self.decision: tuple[str, list[str]] | None = None  # the newest one told: its kind and legal inputs
        self.last: dict | None = None  # the newest game_state made of a whole state
        self.number = 0  # the decision last told (``n``)
        self.basis: int | None = None  # the one the agent's move is for: that of the message it was decided on (`agent._play`'s ``based``)
        self.moves: int | None = None  # the moves made when the mod last stood at a decision: its first word after each is `stand`'s
        self.sent = 0  # the agent's lines so far, and how many of them the newest message knew (``re``: Pipe.java)
        self.re = 0

    def made(self, raw: dict) -> dict:
        self.re = int(raw.get("re") or 0)
        if "error" in raw:
            return raw
        if not raw.get("in_game"):
            return {"in_game": False, "ready_for_command": True, "available_commands": ["start", "state"]}
        own, rest = raw.get("own") or {}, raw.get("game_state") or {}
        d = own.get("decision")
        self.decision = (d[0], d[1].split(",") if d[1] else []) if d else None
        self.number = raw.get("n", self.number)
        ready, mod = bool(raw.get("ready_for_command", True)), dict(rest.get("selfsts") or {})
        canon = own.get("canon") or {}
        whole = "state" in canon
        if not whole and not raw.get("same"):
            # (Asked in the middle of something the state's writer does not know. What stood before is shown, which is what the agent waits to
            # see change, and it says so itself: nothing stands, and it is no state to hold another against.)
            ready, mod["echo"] = False, True
        if not ready:
            mod["idle"] = False
        done = (mod.get("hands") or {}).get("done")
        if whole and self.decision is not None and done != self.moves:
            self.moves = done  # (the game's first stand after a move, `stand.Ledger`'s: said once)
            mod["at"] = {"n": done, "kind": d[0], "legal": d[1], "quiet": own.get("quiet"), "flying": own.get("flying") or [], "canon": canon}
        if "touches" in raw:
            mod["touches"] = raw["touches"]  # (the player's own presses so far: `agent._play`'s ``meddled``)
        rest = {**rest, "selfsts": mod}
        if own.get("type") == "MAP" and d is None:
            # (A map the player only looks at: no room can be entered from it. CommunicationMod's message reads the same as the run's own.)
            own = {**own, "map": {**(own.get("map") or {}), "next": [], "boss": False}}
        if whole:
            gs = self.last = self.words.message(own, rest)
        else:
            gs = {**(self.last or {}), **rest, "screen_name": own.get("screen"), "is_screen_up": own.get("up")}
        verbs = [v for x in (self.decision[1] if self.decision else []) for v in _VERBS.get(x.split()[0], ())]
        if own.get("cancel") and own.get("up"):
            verbs += _VERBS["skip"]  # (a button to go back: a map the player opened has one, `agent.looking`)
        return {"n": self.number, "in_game": True, "ready_for_command": ready, "available_commands": [*dict.fromkeys(verbs), "key", "click", "wait", "state"], "game_state": gs}

    def early(self) -> bool:
        """The newest message was made before the mod had the agent's last line: not its answer, which is still to come."""
        return self.re < self.sent

    def command(self, cmd: str) -> str:
        """``cmd`` in the mod's words. One that means nothing where the game stands goes as it is, and is refused."""
        self.sent += 1
        verb, *rest = cmd.split() or [""]
        if verb in ("key", "click"):
            return "state"  # (a first-time tip's "Got it": the moves here take care of it themselves)
        if verb == "do":
            return f"do {self.number if self.basis is None else self.basis} {' '.join(rest)}"
        if verb in ("state", "wait", "start", "") or self.decision is None:
            return cmd
        kind, legal = self.decision
        if verb in ("confirm", "proceed"):
            x = "confirm"
        elif verb in ("skip", "cancel", "return", "leave"):
            x = "skip"
        elif verb == "choose" and rest:
            # (By its place among what can be chosen, as CommunicationMod counts.)
            options = sorted((y for y in legal if y.split()[0] in ("opt", "pick")), key=lambda y: int(y.split()[-1]))
            x = options[int(rest[0])] if rest[0].isdigit() and int(rest[0]) < len(options) else None
        else:
            x = None
        return f"do {self.number} {kind} {x}" if x in legal else cmd


def ours_of(job: dict) -> Ours | None:
    """The job's own line (``job["pipe"]``: launch), or None: CommunicationMod speaks."""
    from .names import Names

    return Ours(Words(View(Names(job.get("game_jar"), job.get("language") or "eng")))) if job.get("pipe") else None


def differences(ours, theirs, at: str = "") -> list[str]:
    """As `view.differences`, a power by its id as the engine spells it, and a key the message leaves out where it is empty."""
    from .compare import _power_id

    if isinstance(ours, dict) and isinstance(theirs, dict):
        out = []
        for k, v in ours.items():
            if k == "uuid" and not (".combat_state." in at or at.startswith(".screen_state.hand")):
                continue
            if k not in theirs:
                out += [] if v in (None, [], False, "") else [f"{at}.{k}: {v!r}, and the message has none"]
            elif k == "id" and ".powers[" in at:
                out += [] if _power_id(v) == _power_id(theirs[k]) else [f"{at}.{k}: {v!r}, and {theirs[k]!r} in the message"]
            else:
                out += differences(v, theirs[k], f"{at}.{k}")
        return out
    if isinstance(ours, list) and isinstance(theirs, list):
        if len(ours) != len(theirs):
            return [f"{at}: {len(ours)} of them, and {len(theirs)} in the message"]
        return [d for i, (a, b) in enumerate(zip(ours, theirs)) for d in differences(a, b, f"{at}[{i}]")]
    return [] if ours == theirs else [f"{at}: {ours!r}, and {theirs!r} in the message"]


def main(argv: list[str] | None = None) -> int:
    """Every message of a run played with ``--say-beside``: CommunicationMod's against the one made of our mod's word."""
    from .names import Names

    run = Path((argv or sys.argv[1:])[0])
    job = json.loads((run / "job.json").read_text())
    words = Words(View(Names(job.get("game_jar"), job.get("language") or "eng")))
    n, equal, kinds, first, errors = 0, 0, Counter(), {}, Counter()
    with open(run / "messages.ndjson", encoding="utf-8") as f:
        for line in f:
            if not line.endswith("}\n"):
                break
            m = json.loads(line).get("from_game")
            gs = m.get("game_state") if isinstance(m, dict) else None
            own = ((gs or {}).get("selfsts") or {}).get("own")
            if own is None:
                continue
            n += 1
            errors.update(own.get("errors") or [])
            if "state" not in (own.get("canon") or {}):
                errors["no state: " + str((own.get("canon") or {}).get("error"))[:120]] += 1
                continue
            try:
                diff = differences(words.message(own, {k: gs[k] for k in ("selfsts", "rng", "playtime") if k in gs}), gs)
            except Exception as e:  # noqa: BLE001
                diff = [f".raised: {type(e).__name__} {e}"]
            equal += not diff
            for d in diff:
                k = re.sub(r"\[\d+\]", "[]", d.split(": ")[0]) + f" @{gs.get('screen_type')}"
                kinds[k] += 1
                first.setdefault(k, f"message {n}, floor {gs.get('floor')}: {d[:200]}")
    print(f"{n} messages, {equal} the same in every field of ours; errors of the mod's: {dict(errors.most_common(6))}")
    for k, c in kinds.most_common(40):
        print(f"  {c:6} {k} | {first[k]}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
