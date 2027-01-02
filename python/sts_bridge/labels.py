"""The game's own names for what the agent does: `describe` names one engine input at a decision as CommunicationMod's message
shows it (the hand's cards with ``+``, targets when two or more monsters stand, potions, map nodes by symbol and their place
from the left, rewards, shop items with prices, event labels, campfire options in the game's language). Used by the advisor (`sts_bridge.advisor`) and by the
agent's log panel.

(To 2026-12-17 these stood in ``hud.py``, with the HUD's panel, which was removed.)
"""

from __future__ import annotations

from .names import english
from .summary import campfire

MAX_LABEL = 26  # characters of one label

MAP_SYMBOLS = {"M": "Monster", "E": "Elite", "R": "Rest", "$": "Shop", "?": "Unknown", "T": "Treasure"}
REWARDS = {"CARD": "Card reward", "EMERALD_KEY": "Emerald key", "SAPPHIRE_KEY": "Sapphire key"}


def clean(s, n: int = MAX_LABEL) -> str:
    """A label as the game window's panels show it: one line, no markup brackets, at most ``n`` characters."""
    s = " ".join(str(s).replace("[", "").replace("]", "").replace("NL", " ").split())
    return s if len(s) <= n else s[: n - 1].rstrip() + "."


def _name(obj, default: str = "?") -> str:
    obj = obj or {}
    return clean(obj.get("name") or obj.get("id") or default)


def _at(seq, i):
    return seq[i] if seq is not None and 0 <= i < len(seq) else None


def _target(gs: dict, t: int) -> str:
    """`` > Monster`` when two or more monsters stand (one target needs no name)."""
    mons = (gs.get("combat_state") or {}).get("monsters") or []
    if sum(not m.get("is_gone") for m in mons) <= 1:
        return ""
    m = _at(mons, t)
    return f" > {_name(m)}" if m else ""


def _map_node(ss: dict, k: int, say=english) -> str:
    if ss.get("boss_available"):
        return say("Boss")
    node = _at(ss.get("next_nodes"), k) or {}
    name = say(MAP_SYMBOLS.get(node.get("symbol"), clean(node.get("symbol") or "Node")))
    x = node.get("x")
    xs = sorted({n["x"] for n in ss.get("next_nodes") or [] if n.get("x") is not None})
    if x is None or len(xs) < 2:
        return name
    # The path's place among those that can be taken, by where the map draws them (public issue #17: "left" said
    # which way from the current node, not which of three rooms side by side); the game's own order is left as it is.
    n = xs.index(x) + 1
    nth = f"{n}{ {1: 'st', 2: 'nd', 3: 'rd'}.get(n, 'th')}" if say is english else n
    return say("{} ({} from left)").format(name, nth)


def _reward(item: dict, say=english) -> str:
    t = item.get("reward_type", "")
    if t in ("GOLD", "STOLEN_GOLD"):
        return say("{} gold").format(item.get("gold", "?"))
    if t == "RELIC":
        return _name(item.get("relic"))
    if t == "POTION":
        return _name(item.get("potion"))
    return say(REWARDS.get(t, clean(t.replace("_", " ").title())))


def _shop_item(slot: int, eng: dict, ss: dict, say=english) -> str:
    sh = eng["ui"]["shop"]
    n_cards = len(sh["colored_cards"]) + len(sh["colorless_cards"])
    n_relics, n_potions = len(sh["relics"]), len(sh["potions"])
    if slot < n_cards:
        item = _at(ss.get("cards"), slot)
    elif slot < n_cards + n_relics:
        item = _at(ss.get("relics"), slot - n_cards)
    elif slot < n_cards + n_relics + n_potions:
        item = _at(ss.get("potions"), slot - n_cards - n_relics)
    else:
        return say("Remove a card")
    if not item:
        return f"Shop item {slot}"
    price = item.get("price")
    return _name(item) + (f" ({price}g)" if price is not None else "")


def describe(inp: str, kind: str, gs: dict, eng=None, say=english) -> str:
    """The label of engine input ``inp`` at the replica's decision ``kind``, the game showing
    ``gs`` (CommunicationMod's ``game_state``); ``eng`` (the canonical state, or a function giving
    it) is read at the shop only; ``say``: our own words in the game's language (`names.words`). Falls back to the input itself, never raises."""
    try:
        return _describe(inp, kind, gs or {}, eng, say)
    except Exception:  # noqa: BLE001 - a label must never stop the bridge
        return clean(inp)


def _describe(inp: str, kind: str, gs: dict, eng, say=english) -> str:
    from .translate import to_command

    tok = inp.split()
    verb = tok[0]
    cs = gs.get("combat_state") or {}
    ss = gs.get("screen_state") or {}
    if verb == "end":
        return say("End turn")
    if verb == "play":
        name = _name(_at(cs.get("hand"), int(tok[1])), "Card")
        return name + ("" if tok[2] == "tn" else _target(gs, int(tok[2][1:])))
    if verb == "potion":
        name = _name(_at(gs.get("potions"), int(tok[1])), "Potion")
        return name + ("" if tok[2] == "tn" else _target(gs, int(tok[2][1:])))
    if verb == "discard_potion":
        return say("Discard {}").format(_name(_at(gs.get("potions"), int(tok[1])), "potion"))
    if verb == "confirm":
        return say("Confirm") if kind in ("HAND_SELECT", "GRID_SELECT", "DECK_SELECT") else say("Proceed")
    if verb == "skip":
        return say({"HAND_SELECT": "Cancel", "GRID_SELECT": "Cancel", "DECK_SELECT": "Cancel", "SHOP": "Leave"}.get(kind, "Skip"))
    if verb == "pick":
        i = int(tok[2])
        if tok[1] == "hand":
            return _name(_at(cs.get("hand"), i), "Card")
        return _name(_at(ss.get("cards"), i), "Card")
    if verb != "opt":
        return clean(inp)
    st = gs.get("screen_type")
    i = int(tok[1])
    if kind == "MATCH_GAME":
        return say("Flip a card")
    if kind == "SHOP" and st == "SHOP_SCREEN":
        return _shop_item(i, eng() if callable(eng) else eng, ss, say)
    cmd = to_command(inp, kind, eng if not callable(eng) else None, gs) if kind != "SHOP" else f"choose {i}"
    k = int(cmd.split()[1]) if cmd.startswith("choose ") else i
    if st == "MAP":
        return _map_node(ss, k, say)
    if st == "CARD_REWARD":
        card = _at(ss.get("cards"), k)
        return say("Take {}").format(_name(card)) if card else say("Singing Bowl")
    if st == "COMBAT_REWARD":
        return _reward(_at(ss.get("rewards"), k) or {}, say)
    if st == "BOSS_REWARD":
        return _name(_at(ss.get("relics"), k), "Boss relic")
    if st == "SHOP_ROOM":
        return say("Open the shop")
    if st == "REST":
        return clean(campfire(gs, _at(ss.get("rest_options"), k) or say("Campfire")))
    if st == "CHEST":
        return say("Open the chest")
    if st == "EVENT":
        for o in ss.get("options") or []:
            if o.get("choice_index") == k:
                return clean(o.get("label") or o.get("text") or f"Option {k}")
    choice = _at(gs.get("choice_list"), k)
    return clean(str(choice).capitalize()) if choice is not None else clean(inp)
