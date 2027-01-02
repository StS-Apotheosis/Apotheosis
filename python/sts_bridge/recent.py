"""The run's last rooms, as the run goes: the end-of-run summary's rows (`sts_bridge.summary`) kept live for the
overlay's log panel (the user, 2026-11-19: under autoplay the choices between fights, which card, rest or smith, an
event's option, fly by too fast to read, while a fight's plays are slow enough to watch).

`Recent` is fed what `summary.phases` reads from ``messages.ndjson``, in the same order: each command (the agent's,
or the one a human's click amounts to) with the game's state it was made at, then the game's state after it. It
keeps the last `KEEP` finished phases and turns them into the panel's rows with the summary's own code
(`summary.rows`, one phase at a time), so a room reads here as it will in the table printed when the game closes,
without the columns a player sees on screen anyway (the floor's HP and gold). A phase is shown once it is over (the
next one began): the room the run stands in is not a row yet.

A row of the payload (`rows`): ``{"n": its phase's number in the run (the mod keeps every row it was told by it: the panel's
scrolling), "notes": how many of its last lines are notes (left out without one), "f": the floor, "room": [text, colour], "lines":
[[[text, colour], ...], ...], "new": the newest floor's rows, "w": [the win probability at the floor's end, its
change from the floor before, the change's colour]}`` (``w`` where `rows` is given the run's values: the user,
2026-11-19; the mod shows it once a floor, at the right); the colours are the overlay's, by one rule
(`_colour`: ``gold`` what was chosen, ``dim`` what was passed over, ``good`` a gain, ``bad`` a loss, ``text`` the
rest; the floor and the room's label are ``text`` for every room). A note (`command`'s ``note``:
the network's own choice where a human chose otherwise) is one more line of its phase's row; on the map, which has
no row in the table, the note (the human's node and the network's) is a row of its own.

Display only: it reads messages and commands, never the shadow, and every method swallows its own errors (a row
that cannot be built is left out)."""

from __future__ import annotations

import re

from . import summary
from .names import english

KEEP = 14  # finished phases kept (a floor is one to three: a fight, its rewards, the map between)

# A fight's length, which the table shows and the panel leaves out (not a choice, and it wraps).
_TURNS = re.compile(r"^ \(\d+ turns?\)$")

# The Chinese full stop and the comma of a list (`_breaks`).
_MARKS = "\u3002\u3001"


def _colour(style: str) -> str | None:
    """The overlay's colour of a summary span's ``style`` (`summary`'s roles, marks and SGR styles), by one rule:
    ``gold`` what was chosen (an offer's pick, an event's option, the campfire's action, what a shop sold or removed, a
    key taken), ``dim`` what was offered and passed over or left, ``good`` and ``bad`` a gain and a loss (max HP, a
    curse, a relic lost), ``text`` everything else (names, labels, a card removed elsewhere). None: a span shown only
    without colours."""
    tokens = style.split()
    if "plain" in tokens:
        return None
    if "choice" in tokens or "pick" in tokens:
        return "gold"
    if "name" in tokens or "gone" in tokens:
        return "text"
    if "pass" in tokens or "left" in tokens or "dim" in tokens:
        return "dim"
    return "bad" if "red" in tokens else "good" if "green" in tokens else "gold" if "cyan" in tokens else "text"


def _segments(spans, say=english) -> list[list[str]]:
    """A summary line's spans as the overlay's segments, neighbours of one colour joined. A line says less here than
    in the table: a fight's turns go; an upgrade names the card it made (``Bludgeon+``, not ``Bludgeon ->
    Bludgeon+``); an offer's pick is gold and the rest dim, so ``Offered:`` goes, and an offer with no pick says
    ``Skipped:``."""
    out: list[list[str]] = []
    for text, style in spans:
        colour = _colour(style)
        if colour is None or not text or _TURNS.match(text):
            continue
        if " -> " in text and "choice" not in style.split():  # (an event's options read "a -> b" too: those stay)
            text = text.split(" -> ", 1)[1]
        if out and out[-1][1] == colour:
            out[-1][0] += text
        else:
            out.append([text, colour])
    if out and out[0][0].startswith(say("Offered:")):
        rest = out[0][0][len(say("Offered:")):].lstrip()
        picked = any(colour == "gold" for _, colour in out[1:])
        out = ([] if picked else [[say("Skipped:") + say(" "), "dim"]]) + ([[rest, out[0][1]]] if rest else []) + out[1:]
    return out


def _smithed(line: list[list[str]], say=english) -> list[list[str]]:
    """A campfire's line with the card the smith upgraded in gold: it is half of the choice (``Smith`` is the other)."""
    out: list[list[str]] = []
    for text, colour in line:
        head, mark, tail = text.partition(say("Upgraded:") + say(" "))
        if colour != "text" or not mark:
            out.append([text, colour])
            continue
        card, dot, rest = tail.partition(say(". "))
        out += [[head + mark, "text"], [card, "gold"]] + ([[dot + rest, "text"]] if dot else [])
    return out


def _breaks(line: list[list[str]]) -> list[list[str]]:
    """A Chinese line in pieces the panel may break between. It breaks at a space and between two segments (J:LogPanel.java, wrap, in our
    mod), and Chinese has no spaces: a segment ends after each ``\u3002`` and ``\u3001``, and one that begins with such a mark gives it to the
    segment before, so that no line begins with one. (Neighbours of one colour are drawn as one.)"""
    out: list[list[str]] = []
    for text, colour in line:
        while out and text[:1] in _MARKS and text:
            out[-1][0] += text[0]
            text = text[1:]
        out += [[piece, colour] for piece in re.split("(?<=[" + _MARKS + "])", text) if piece]
    return out


class Recent:
    """The live phases of a run (module docs)."""

    def __init__(self, keep: int = KEEP, say=english):
        self.keep = keep
        self.say = say  # the words of the language being played (`names.words`)
        self.done: list[summary.Phase] = []
        self.gone: dict[int, int] = {}  # boss fights an act among the phases no longer kept (its second is "Boss 2")
        self.dropped = 0  # finished phases no longer kept: a row's number (``n``) counts them too
        self.cur: summary.Phase | None = None
        self.last: dict | None = None
        self.notes: dict[int, list[list[list[str]]]] = {}  # a phase's note lines, by its id()
        self.changed = False  # a phase finished since `rows` was last read

    def state(self, msg: dict | None) -> None:
        """The game's message after a command or a click (or the run's first)."""
        try:
            gs = (msg or {}).get("game_state")
            if not gs or not msg.get("in_game", True):
                return
            kind = summary._kind(gs, self.cur)
            if self.cur is None or kind != self.cur.kind or gs.get("floor") != self.cur.floor:
                if self.cur is not None:
                    self.cur.end = gs
                    self.done.append(self.cur)
                    for old in self.done[: -self.keep]:
                        self.notes.pop(id(old), None)
                    self.dropped += max(0, len(self.done) - self.keep)
                    for old in self.done[: -self.keep]:
                        if old.kind == "combat" and old.start.get("room_type") == "MonsterRoomBoss":
                            act = summary._act(old.start)
                            self.gone[act] = self.gone.get(act, 0) + 1
                    del self.done[: -self.keep]
                    self.changed = True
                self.cur = summary.Phase(kind, gs)
            self.cur.see(gs)
            self.last = gs
        except Exception:  # noqa: BLE001 - the log is for reading: never the run's problem
            pass

    def command(self, cmd: str, gs: dict | None = None, note: list | None = None) -> None:
        """A command sent at the game's state ``gs`` (default: the last seen), or the command a human's click amounts
        to; ``note``: a line of segments for the phase's row."""
        try:
            if self.cur is None:
                return
            at = gs or self.last
            if at is not None and cmd and not cmd.startswith("("):
                self.cur.command(cmd, at)
            if note:
                self.notes.setdefault(id(self.cur), []).append(note)
        except Exception:  # noqa: BLE001
            pass

    def rows(self, wins: dict | None = None) -> list[dict]:
        """The finished phases' rows, oldest first (module docs). ``wins``: the win probability at each floor's end
        (`summary.floor_wins`), told on that floor's rows."""
        self.changed = False
        try:
            out = self._rows()
        except Exception:  # noqa: BLE001 - the log is for reading: never the run's problem
            return []
        try:
            for r in out:
                win = (wins or {}).get(int(r["f"]))
                if win is not None:
                    value, change = summary.win_text(win)
                    r["w"] = [value, change, "good" if (win[1] or 0) > 0 else "bad"]
        except Exception:  # noqa: BLE001
            pass
        return out

    def _rows(self) -> list[dict]:
        out: list[dict] = []
        bosses = dict(self.gone)
        for n, p in enumerate(self.done, self.dropped):
            try:
                made = [r for r in summary.rows([p], self.say) if r.act is None]
            except Exception:  # noqa: BLE001
                continue
            for r in made:
                room = r.room[0]
                if room == "Boss":  # (one phase at a time: the second boss of an act is counted here)
                    act = summary._act(p.start)
                    bosses[act] = bosses.get(act, 0) + 1
                    room = "Boss 2" if bosses[act] > 1 else room
                lines = [seg for seg in (_segments(line, self.say) for line in r.lines) if seg]
                if p.kind == "campfire":
                    lines = [_smithed(line, self.say) for line in lines]
                notes = self.notes.get(id(p), [])
                lines += notes
                if not lines:
                    continue
                out.append({"n": n, **({"notes": len(notes)} if notes else {}), "f": str(p.floor), "room": [self.say(room), "text"], "lines": lines})
            if not made and self.notes.get(id(p)):
                # A phase the table has no row for (the map between two rooms) whose choice was noted: a row of its own.
                out.append({"n": n, "f": str(p.floor), "room": [self.say(summary._ROOMS.get(p.kind, (p.kind.title(), ""))[0]), "text"],
                            "lines": list(self.notes[id(p)]), "notes": len(self.notes[id(p)])})
        for r in out:
            r["new"] = r["f"] == out[-1]["f"]
            if self.say is not english:
                r["lines"] = [_breaks(line) for line in r["lines"]]
        return out
