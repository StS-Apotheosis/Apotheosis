"""The game as the displays read it, from the engine's state and the game's own names (`names.Names`): the fields of
CommunicationMod's ``game_state`` that `labels` and `recent` (the log panel) take their words from, in the same shape, so that
they need no message for them. (The table printed after a run still reads the messages: `summary`.)

What the engine does not hold stays the message's (`mirror`'s ``gs``): the map's next rooms, an event's texts (the game
writes them as it goes), a campfire's labels (our own mod reports them: ``selfsts.campfire``).

`differences` holds the two against each other, field by field: the test of this file on recorded runs."""

from __future__ import annotations

from .names import Names

EMPTY = "Potion Slot"
# The curses (J:cards/curses): the one card type a display tells apart.
CURSES = frozenset({"AscendersBane", "Clumsy", "CurseOfTheBell", "Decay", "Doubt", "Injury", "Necronomicurse", "Normality", "Pain", "Parasite", "Pride",
                    "Regret", "Shame", "Writhe"})


class Deck:
    """The deck's cards under lasting numbers, as the game's ``uuid`` is one: the engine's state has none (its ``uuid`` numbers the cards anew in
    every state). The deck is followed from state to state: the game takes a card out, changes one where it stands or puts one at the end, so the
    fewest such changes say which card is which. (Of two cards the same in every respect the one that went may be the other: they read alike.)"""

    def __init__(self):
        self.cards: list[tuple[int, str, int]] = []  # (number, id, upgrades)
        self.next = 0

    def numbers(self, now: list[tuple[str, int]]) -> list[int]:
        """The numbers of the deck ``now`` ((id, upgrades) in its order), which becomes the deck to follow."""
        was = self.cards
        if [(i, u) for _, i, u in was] != now:
            n, m = len(was), len(now)
            # cost[a][b]: the changes that make now[b:] of was[a:] (a card gone, a card new: 2 each; an upgrade: 1).
            cost = [[0] * (m + 1) for _ in range(n + 1)]
            for a in range(n, -1, -1):
                for b in range(m, -1, -1):
                    if a == n or b == m:
                        cost[a][b] = 2 * (n - a + m - b)
                        continue
                    (_, i, u), (j, v) = was[a], now[b]
                    keep = cost[a + 1][b + 1] + (0 if u == v else 1) if i == j and u <= v else 1 << 30
                    cost[a][b] = min(keep, 2 + cost[a + 1][b], 2 + cost[a][b + 1])
            a, out = 0, []
            for b, (j, v) in enumerate(now):
                while a < n and cost[a][b] == 2 + cost[a + 1][b] and not (was[a][1] == j and was[a][2] <= v and cost[a][b] == cost[a + 1][b + 1] + (was[a][2] != v)):
                    a += 1
                if a < n and was[a][1] == j and was[a][2] <= v and cost[a][b] == cost[a + 1][b + 1] + (was[a][2] != v):
                    out.append((was[a][0], j, v))
                    a += 1
                else:
                    out.append((self.next, j, v))
                    self.next += 1
            self.cards = out
        return [k for k, _, _ in self.cards]


class View:
    """``names``: the game's names in the language being played. One for a run, given its states in their order (`Deck`)."""

    def __init__(self, names: Names):
        self.names = names
        self.deck = Deck()

    def _deck(self, eng: dict) -> list[dict]:
        cards = self.cards(eng, eng["player"]["master_deck"])
        return [{**c, "uuid": k} for c, k in zip(cards, self.deck.numbers([(c["id"], c["upgrades"]) for c in cards]))]

    def seen(self, eng, gs: dict) -> dict:
        """`mirror`, or ``gs`` itself where the state cannot be read so: a label must never stop the bridge. ``eng`` may be a function."""
        try:
            eng = eng() if callable(eng) else eng
            return self.mirror(eng, gs) if eng and gs else gs
        except Exception:  # noqa: BLE001
            return gs

    def card(self, eng: dict, o: int) -> dict:
        c = eng["cards"][o]
        # (``uuid``: what an offer's card is known by while the offer stands, upgraded meanwhile or not: an egg taken beside it. A card of the
        # deck has its own: `Deck`.)
        return {"id": c["id"], "upgrades": c["times_upgraded"], "name": self.names.card(c["id"], c["times_upgraded"]), "uuid": c["id"],
                **({"type": "CURSE"} if c["id"] in CURSES else {}), **({"misc": c["misc"]} if c.get("misc") else {})}

    def cards(self, eng: dict, ordinals) -> list[dict]:
        return [self.card(eng, o) for o in ordinals or []]

    def relic(self, i: str, **more) -> dict:
        return {"id": i, "name": self.names.relic(i), **more}

    def potion(self, i: str | None, **more) -> dict:
        return {"id": i or EMPTY, "name": self.names.potion(i or EMPTY), **more}

    def monster(self, m: dict) -> dict:
        # (CommunicationMod's ``is_gone`` is ``isDeadOrEscaped()``: `compare.compare`.)
        return {"id": m["id"], "name": self.names.monster(m["id"]), "is_gone": bool(m["is_dying"] or m["half_dead"] or m["is_escaping"])}

    def _reward(self, eng: dict, r: dict, rewards: list[dict]) -> dict:
        out = {"reward_type": r["type"]}
        if r["type"] in ("GOLD", "STOLEN_GOLD"):
            out["gold"] = r["gold"] + r["bonus_gold"]
        elif r["type"] == "RELIC":
            out["relic"] = self.relic(r["relic"])
        elif r["type"] == "POTION":
            out["potion"] = self.potion(r["potion"])
        elif r["type"] == "SAPPHIRE_KEY" and r.get("relic_link") is not None:
            out["link"] = self.relic(rewards[r["relic_link"]]["relic"])
        return out

    def _screen(self, eng: dict, st: str | None) -> dict:
        """What the screen ``st`` shows, as CommunicationMod's ``screen_state`` names it; {}: not of this state."""
        from .compare import EVENT_ID, grid_cards

        ui = eng["ui"]
        if st == "CARD_REWARD" and ui.get("card_reward"):
            return {"cards": self.cards(eng, ui["card_reward"]["reward_group"])}
        if st == "COMBAT_REWARD" and ui.get("combat_reward"):
            rewards = ui["combat_reward"]["rewards"]
            return {"rewards": [self._reward(eng, r, rewards) for r in rewards]}
        if st == "BOSS_REWARD" and ui.get("boss_relic"):
            return {"relics": [self.relic(i) for i in ui["boss_relic"]["relics"]]}
        if st == "SHOP_SCREEN" and ui.get("shop"):
            sh = ui["shop"]
            priced = [*zip(sh["colored_cards"], sh["prices"]["colored"]), *zip(sh["colorless_cards"], sh["prices"]["colorless"])]
            return {"cards": [{**self.card(eng, o), "price": p} for o, p in priced],
                    "relics": [self.relic(r["id"], price=r["price"]) for r in sh["relics"]],
                    "potions": [self.potion(q["id"], price=q["price"]) for q in sh["potions"]]}
        if st == "GRID" and ui.get("grid"):
            return {"cards": self.cards(eng, grid_cards(eng)), "selected_cards": self.cards(eng, ui["grid"]["selected"])}
        if st == "EVENT" and eng["room"].get("event"):
            i = EVENT_ID.get(eng["room"]["event"]["class"].rsplit(".", 1)[-1])
            return {"event_id": i, "event_name": self.names.event(i)} if i else {}
        if st == "HAND_SELECT" and ui.get("hand_select"):
            return {"selected": self.cards(eng, ui["hand_select"]["selected"])}
        return {}

    def mirror(self, eng: dict, gs: dict) -> dict:
        """``gs`` with everything the engine holds written from the engine (``eng``: its canonical state)."""
        p = eng["player"]
        out = {**gs, "deck": self._deck(eng), "relics": [self.relic(r["id"], counter=r["counter"]) for r in p["relics"]],
               "potions": [self.potion(q["id"] if q else None) for q in p["potions"]],
               "current_hp": p["hp"], "max_hp": p["max_hp"], "gold": p["gold"], "floor": eng["run"]["floor"], "act": eng["run"]["act"]}
        if eng["room"]["phase"] == "COMBAT":
            out["combat_state"] = {**(gs.get("combat_state") or {}), "hand": self.cards(eng, p["hand"]), "monsters": [self.monster(m) for m in eng["monsters"]],
                                   "turn": eng["am"]["turn"]}
        else:
            out.pop("combat_state", None)
        held = eng["run"].get("final_act")
        if held:
            out["keys"] = {k: bool(held[f"has_{k}_key"]) for k in ("ruby", "emerald", "sapphire")}
        rewards = (eng["ui"].get("combat_reward") or {}).get("rewards")
        if rewards and gs.get("screen_type") == "COMBAT_REWARD":
            # (Our mod's ``reward_cards``: what each card reward holds, opened or not.)
            out["selfsts"] = {**(gs.get("selfsts") or {}), "reward_cards": [self.cards(eng, r["cards"]) if r["cards"] else None for r in rewards]}
        screen = self._screen(eng, gs.get("screen_type"))
        if screen:
            out["screen_state"] = {**(gs.get("screen_state") or {}), **screen}
        return out


class Log:
    """What the log panel (`recent.Recent`) is fed, seen through ``view`` (None: the messages as they are): the state after each step, and each
    command at the state it was made at. Through the view a moment at which the engine is not where the game is, or whose state cannot be read, is
    left out: a row is never made of both."""

    def __init__(self, recent, view: View | None, state):
        self.recent, self.view = recent, view
        self.read = state  # the engine's state now (``Shadow.replica_state``)
        self.eng: dict | None = None  # as last read

    def _seen(self, eng: dict | None, gs: dict) -> dict | None:
        try:
            return self.view.mirror(eng, gs)
        except Exception:  # noqa: BLE001 - the log is for reading: never the run's problem
            return None

    def state(self, msg: dict | None, agreed: bool = True) -> None:
        """The game after a step (or as the run was joined); ``agreed``: the engine is where the message is."""
        gs = (msg or {}).get("game_state")
        if self.view is not None and gs:
            seen = None
            if agreed:
                self.eng = self.read()
                seen = self._seen(self.eng, gs)
            if seen is None:
                return
            msg = {**msg, "game_state": seen}
        self.recent.state(msg)

    def command(self, cmd: str, gs: dict | None, note: list | None = None, eng: dict | None = None) -> None:
        """A command made at the message's ``gs``, the engine then at ``eng`` (None: as last read)."""
        self.recent.command(cmd, self._seen(eng or self.eng, gs) if self.view is not None and gs else gs, note)


def differences(ours, theirs, at: str = "") -> list[str]:
    """Where ``ours`` (`View.mirror`'s) says something else than the message ``theirs``: every key of ours (but a card's ``uuid``, each side's own),
    and every list's length."""
    if isinstance(ours, dict) and isinstance(theirs, dict):
        return [d for k, v in ours.items() if k != "uuid" for d in (differences(v, theirs[k], f"{at}.{k}") if k in theirs else [f"{at}.{k}: {v!r}, and the message has none"])]
    if isinstance(ours, list) and isinstance(theirs, list):
        if len(ours) != len(theirs):
            return [f"{at}: {len(ours)} of them, and {len(theirs)} in the message"]
        return [d for i, (a, b) in enumerate(zip(ours, theirs)) for d in differences(a, b, f"{at}[{i}]")]
    return [] if ours == theirs else [f"{at}: {ours!r}, and {theirs!r} in the message"]
