"""The run's last rooms, as the run goes: the end-of-run summary's rows (`sts_bridge.summary`) kept live for the
overlay's log panel (the user, 2026-11-19: under autoplay the choices between fights, which card, rest or smith, an
event's option, fly by too fast to read, while a fight's plays are slow enough to watch).

`Recent` is fed what `summary.phases` reads from ``messages.ndjson``, in the same order: each command (the agent's,
or the one a human's click amounts to) with the game's state it was made at, then the game's state after it. It
keeps the last `KEEP` finished phases and turns them into the panel's rows with the summary's own code
(`summary.rows`, one phase at a time), so a room reads here as it will in the table printed when the game closes,
without the columns a player sees on screen anyway (the floor's HP and gold). A phase is shown once it is over (the
next one began): the room the run stands in is not a row yet.

A row of the payload (`rows`): ``{"f": the floor, "room": [text, colour], "lines":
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

KEEP = 14  # finished phases kept (a floor is one to three: a fight, its rewards, the map between)

# A fight's length, which the table shows and the panel leaves out (not a choice, and it wraps).
_TURNS = re.compile(r"^ \(\d+ turns?\)$")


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


def _segments(spans) -> list[list[str]]:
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
    if out and out[0][0].startswith("Offered:"):
        rest = out[0][0][len("Offered:"):].lstrip()
        picked = any(colour == "gold" for _, colour in out[1:])
        out = ([] if picked else [["Skipped: ", "dim"]]) + ([[rest, out[0][1]]] if rest else []) + out[1:]
    return out


def _smithed(line: list[list[str]]) -> list[list[str]]:
    """A campfire's line with the card the smith upgraded in gold: it is half of the choice (``Smith`` is the other)."""
    out: list[list[str]] = []
    for text, colour in line:
        head, mark, tail = text.partition("Upgraded: ")
        if colour != "text" or not mark:
            out.append([text, colour])
            continue
        card, dot, rest = tail.partition(". ")
        out += [[head + mark, "text"], [card, "gold"]] + ([[dot + rest, "text"]] if dot else [])
    return out


class Recent:
    """The live phases of a run (module docs)."""

    def __init__(self, keep: int = KEEP):
        self.keep = keep
        self.done: list[summary.Phase] = []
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
        bosses: dict[int, int] = {}
        for p in self.done:
            try:
                made = [r for r in summary.rows([p]) if r.act is None]
            except Exception:  # noqa: BLE001
                continue
            for r in made:
                room = r.room[0]
                if room == "Boss":  # (one phase at a time: the second boss of an act is counted here)
                    act = summary._act(p.start)
                    bosses[act] = bosses.get(act, 0) + 1
                    room = "Boss 2" if bosses[act] > 1 else room
                lines = [seg for seg in (_segments(line) for line in r.lines) if seg]
                if p.kind == "campfire":
                    lines = [_smithed(line) for line in lines]
                lines += self.notes.get(id(p), [])
                if not lines:
                    continue
                out.append({"f": str(p.floor), "room": [room, "text"], "lines": lines})
            if not made and self.notes.get(id(p)):
                # A phase the table has no row for (the map between two rooms) whose choice was noted: a row of its own.
                out.append({"f": str(p.floor), "room": [summary._ROOMS.get(p.kind, (p.kind.title(), ""))[0], "text"],
                            "lines": list(self.notes[id(p)])})
        for r in out:
            r["new"] = r["f"] == out[-1]["f"]
        return out
