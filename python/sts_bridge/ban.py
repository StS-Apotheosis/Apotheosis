"""Banned cards: ``./play --ban "feel no pain,rampage+,second wind-"`` (the user, 2026-12-28): cards the network does not pick,
buy, upgrade into or play. ``card`` bans both versions, ``card+`` the upgraded one alone, ``card-`` the un-upgraded one alone.

The rule is the env's (``sts.banned_cards``, `sts_env.vec_env`'s docs; `crates/sts-env/src/sts/ban.rs` says what it covers), so
that a search's lines keep it too; `with_ban` writes it into the env config the shadow, the searches and the simulator play. It
binds the network alone: the shadow's env holds it (`sts_bridge.shadow.env_config` "The ban"), and a human who plays with the
advisor plays what they like. A card another card plays at random (Havoc, Mayhem, Distilled Chaos) may be a banned one.

**The names** (`parse`), without regard to case, an item's ``+`` or ``-`` taken off first. A card's name or a nickname of
`NICKNAMES` is taken. Anything else stops the launch before the game starts, with the cards it may have meant (`suggest`): a
wrong guess would ban the wrong card for a whole run. A name several cards share (``strike``: one a class) names them all.

A run's ``job.json`` holds its ban (``ban``: the config's own entries), and a resumed run plays under it unless ``--ban`` is given
(``--ban=``: without one; `sts_bridge.launch.resolve_ban`).

**In a Windows Command Prompt** only double quotes quote: what people read here says ``--ban "..."`` and ``--ban=``, which every shell
passes on alike, and quotes around the whole value that a shell left in it are dropped.
"""

from __future__ import annotations

import copy
import difflib
import functools
import re

# The game's name of a card whose Java id does not read as it (`display`). `sts_trace.narrate`'s table, which no release
# holds: a test keeps the two equal on every card.
NAMES = {
    "AscendersBane": "Ascender's Bane", "Ghostly": "Apparition",
    "Adaptation": "Rushdown", "All Out Attack": "All-Out Attack", "Auto Shields": "Auto-Shields", "ClearTheMind": "Tranquility",
    "Conserve Battery": "Charge Battery", "Crippling Poison": "Crippling Cloud", "Fasting2": "Fasting", "FollowUp": "Follow-Up",
    "Gash": "Claw", "Judgement": "Judgment", "Lockon": "Bullseye", "Night Terror": "Nightmare", "PathToVictory": "Pressure Points",
    "Redo": "Recursion", "Riddle With Holes": "Riddle with Holes", "Steam": "Steam Barrier", "Steam Power": "Overclock",
    "Turbo": "TURBO", "Underhanded Strike": "Sneaky Strike", "Undo": "Equilibrium", "Vengeance": "Simmering Fury",
    "Venomology": "Alchemize", "Well Laid Plans": "Well-Laid Plans", "Wireheading": "Foresight", "Wraith Form v2": "Wraith Form",
}
_SMALL = {"of", "the", "and", "in", "a", "to", "for", "on"}

# The nicknames, reviewed by the user line by line (2026-12-28): no other without their word. A card's name wins over one.
NICKNAMES = {
    "slambo": "Body Slam",
    "fnp": "Feel No Pain",
    "shrug": "Shrug It Off",
    "pstrike": "Perfected Strike",
    "de": "Dark Embrace",
    "ff": "Fiend Fire",
    "bfb": "Blood for Blood",
    "b4b": "Blood for Blood",
    "apo": "Apotheosis",
    "hog": "Hand of Greed",
    "ghosts": "Apparition",
    "apps": "Apparition",
    "trance": "Battle Trance",
}

SHOWN = 6  # the suggestions an unknown name gets at most
SUFFIXES = {"": "", "+": ", upgraded only", "-": ", un-upgraded only"}


def display(card: str) -> str:
    """The game's name of the card with the Java id ``card``: the id split at its capitals, its class's suffix dropped, or
    `NAMES`' where the game names it otherwise."""
    if card in NAMES:
        return NAMES[card]
    s = re.sub(r"_[RGBP]$", "", card)
    words = re.sub(r"(?<=[a-z])(?=[A-Z])|(?<=[A-Z])(?=[A-Z][a-z])", " ", s).split(" ")
    return " ".join(w.lower() if i and w.lower() in _SMALL else w for i, w in enumerate(words))


@functools.cache
def cards() -> dict[str, list[str]]:
    """Every card's name in lower case -> its Java ids (several for a name the classes share)."""
    import sts_env

    out: dict[str, list[str]] = {}
    for c in sts_env.vocab_names()["card"]:
        out.setdefault(display(c).lower(), []).append(c)
    return out


def split(item: str) -> tuple[str, str]:
    """An item as ``(name, suffix)``: the name in lower case, its spaces single, without the last character's ``+`` or ``-``
    (no card's name ends in either)."""
    s = " ".join(item.replace("\u2019", "'").lower().split())
    return (s[:-1].rstrip(), s[-1]) if s[-1:] in ("+", "-") else (s, "")


def suggest(name: str) -> list[str]:
    """The names an unknown ``name`` may have meant, by the first of these that finds any: its letters are the name's initials
    (two or more), it starts a word of the name, it is a typo of the name (`difflib`, three at most)."""
    if not name:
        return []
    known = list(cards())
    out = [n for n in known if len(name) >= 2 and "".join(w[0] for w in re.split(r"[\s-]+", n)) == name]
    out = out or [n for n in known if re.search(r"(?:^|[\s-])" + re.escape(name), n)]
    out = out or difflib.get_close_matches(name, known, n=3, cutoff=0.6)
    return [display(cards()[n][0]) for n in out]


def parse(text: str) -> list[str]:
    """``--ban``'s value as ``sts.banned_cards``' entries (Java ids with the item's ``+`` or ``-``), each once, in order; none
    for an empty value. ValueError naming every item that is no card, with what it may have meant."""
    text = text.strip().strip("'\"")  # (single quotes a Command Prompt passed on: no card's name starts or ends with one)
    if not text.strip():
        return []
    out, wrong = [], []
    for item in text.split(","):
        name, suffix = split(item)
        ids = cards().get(name) or cards().get(NICKNAMES.get(name, "").lower())
        if ids:
            out += [c + suffix for c in ids if c + suffix not in out]
            continue
        if not name:
            wrong.append(f"an empty name in {text!r}")
            continue
        near = suggest(name)
        more = f", or {len(near) - SHOWN} more" if len(near) > SHOWN else ""
        wrong.append(f"no card is called {name!r}" + (f" (did you mean {', '.join(n + suffix for n in near[:SHOWN])}{more}?)" if near else ""))
    if wrong:
        raise ValueError("; ".join(wrong))
    return out


def _named(entries: list[str]) -> list[tuple[str, str]]:
    """The entries as ``(the card's name, its suffix)``, a name the classes share once."""
    out = []
    for e in entries:
        card, suffix = (e[:-1], e[-1]) if e[-1:] in ("+", "-") else (e, "")
        if (display(card), suffix) not in out:
            out.append((display(card), suffix))
    return out


def say(entries: list[str]) -> str:
    """The ban in words, for the launch line and the agent's log."""
    return "; ".join(n + SUFFIXES[s] for n, s in _named(entries))


def text(entries: list[str]) -> str:
    """The ban as ``--ban`` takes it (`parse` reads it back)."""
    return ",".join(n + s for n, s in _named(entries))


def recorded(job: dict) -> list[str]:
    """The ban of a run's ``job.json`` (``job``), as `parse` gave it."""
    b = job.get("ban")
    return [e for e in b if isinstance(e, str)] if isinstance(b, list) else []


def with_ban(env_config: dict | None, entries: list[str] | None) -> dict | None:
    """``env_config`` (None: `shadow.DEFAULT_BASE`) under the ban ``entries`` in a copy; as it is for None or none (a config
    trained under a ban keeps its own)."""
    if not entries:
        return env_config
    from .shadow import DEFAULT_BASE

    cfg = copy.deepcopy(env_config if env_config is not None else DEFAULT_BASE)
    cfg.setdefault("sts", {})["banned_cards"] = list(entries)
    return cfg


def check(entries: list[str]) -> None:
    """ValueError when the engine takes no such ban: a recorded entry it does not know, an engine of before the rule."""
    if entries:
        import sts_env

        sts_env.VecEnv(1, num_threads=1, config={"sts": {"banned_cards": list(entries)}})
