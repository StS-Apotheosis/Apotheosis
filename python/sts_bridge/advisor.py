"""The advisor: the human plays the real game and the network recommends (the user, 2026-11-18;
docs/research/2026-11-18-advisor-mode-handoff.md).

A key in the game window (the bridge mod's `Advisor`, version 13: ``P`` by default) flips who plays, and the mod
reports it on every message as ``selfsts.autoplay``. While it is false the agent sends no input: `agent._play`
polls the game (``wait``), finds the env action whose engine input gives the state the game then shows (the
human's click: `moves`, each tried on a copy of the replica; `two_steps` when two clicks came as one report), and steps the shadow with it, so the network's
observation follows the human and autoplay can take over again at any decision. A move the env's conventions mask
(the engine allows it: a card reward opened again, an upgrade's preview cancelled, a potion thrown away) is followed
too, by an unmasked step (`EnvEpisode.step(a, True)`, `shadow.Shadow.step`). The env's own auto-steps after the
human's input (the gold claim, a forced step) are still sent by the bridge: the env has no state without them.

This module is the agent's half of what the human sees: at each decision of the human's it sends the mod an
``adv`` payload on the overlay's UDP port (`overlay.Sender`; the mod's HudOverlay): the network's choice and the
alternatives the policy gives at least ``min_p``, each as the CommunicationMod command autoplay would send (the mod
draws a mark where that command would click) with its probability, and the panel's lines. A thread repeats the last
payload every `KEEPALIVE` seconds (the mod hides a silent advisor after 4 s, and reads the key only while one is
live). **The recommendation is the network's greedy action: what autoplay without the search would play.** It reads the shadow's observation and copies of its env; it steps
nothing.

**The style file** (``job["advisor_style"]``, by default ``runs/bridge/advisor_style.json`` in the checkout; optional):
a JSON object overriding `STYLE`'s keys, read again whenever it changes, so the look can be tuned while the game runs:
``color`` and ``alt`` (hex RRGGBB: the choice's and the alternatives' marks), ``glow`` and ``alt_glow`` (strength, 0 to
3), ``pulse`` (seconds), ``labels`` and ``top_label`` (the percent labels, the choice's own), ``prob_labels`` (the
policy's probability on the marks: off, a mark carries the win rate alone), ``min_p`` and
``max_marks`` (which alternatives are marked), ``lines`` (the panel's text lines), the log panel's ``log``,
``log_title``, ``log_lines``, ``log_width``, ``log_y``, ``log_on_screens`` and ``log_faint`` (transparent
over a full screen, where it is otherwise hidden), and the deck panel's ``deck``,
``deck_scale``, ``deck_min_scale``, ``deck_sort``, ``deck_upgraded``, ``deck_rare``, ``deck_uncommon``, ``deck_title``,
``deck_rows`` and ``deck_intents`` (`STYLE`'s comments).

**The log panel** (`sts_bridge.recent`; the user, 2026-11-19): the run's last rooms, as the summary printed after a
run tells them, ride in the same payload (``log``) and the mod draws them at the top left (its `LogPanel`, version
14; ``L`` hides it). `agent._play` feeds `recent.Recent` every command and state and calls `Advisor.rooms` when a room
is over.

**The deck panel** (the user, 2026-11-19): the player's cards by name with their counts, in columns as wide as each
other (in a fight the hand, the draw pile and the discard pile; elsewhere the run's deck), rare cards first and
tinted gold, uncommon ones blue, an upgraded card's name green and bold: a column at the window's right (in a fight
over the monsters there; while the human plays their intents are left free and drawn again over it), a band along
the top in an event with a picture (its text stands on the right). The mod reads the game's piles itself each frame (its `DeckPanel`, version 15; ``C`` hides it); the
payload's ``deck`` only says how to draw it. With it the win-probability panel and the advisor's moved to the left,
under the log panel (the mod's `HudOverlay`).

**The win rate if an option is taken** (`sts_bridge.winif`; the user, 2026-12-04: a streamer's ask): beside each
option's probability, the estimated probability that the run kills the Heart if the human takes that option and the
network plays on from there: a mark's second label and the panel line's ``win 91.3%``, in blue (the style's
``win_color``; the mod's version 19). It needs the display's two networks (``job["w_model"]`` and ``job["v_model"]``:
the default run's), is computed in `winif`'s worker processes after the recommendation is on screen, and arrives a
moment later in the same payload (the same ``seq``: the marks do not fade in again). The style's ``win`` turns it off,
``win_worlds`` sets the worlds it averages over. The recommendation stays the network's own choice: where a number says
another option is better, both are shown as they are.

**The autoplay's delay** (``launch --delay SECONDS``; the user, 2026-12-08: streamers found autoplay too fast to
follow): while the network plays, its actions go at least that many seconds apart (`Pace`, once per action, right after the
network chose and before the agent's look for the key, so a key pressed during the wait gives the decision to the
human; counted from its previous command, so a search's own time counts toward it; the human's moves and the env's own
steps under the human's hand are never delayed; a run slowed down this way gets launch's timeout of a run a human
plays: the agent's marker ``paced``). Every payload carries the
agent's ``delay``; the mod (version 22) adopts it from the first payload it accepts, then ``[`` and ``]`` in the game
window step it along `DELAYS` (slower, faster), its title line shows it, and it reports it on every message as
``selfsts.delay``, which `Pace` takes over the launch's. An older mod has no keys: the launch's delay holds.
**Since version 27 it is a fight's alone** (the user, 2026-12-29): the decisions out of combat (rewards, the map, events,
shops, campfires) have a delay of their own (``launch --macro-delay``, the payload's ``macro_delay``, the mod's
``selfsts.macro_delay``), each held that long from when it came up. ``--delay`` alone sets both. With the network's own hints on a
fight's decision is held from when it came up too (below, "While the network plays").

**The control panel** (the user, 2026-12-29: mostly for streaming; docs/research/2026-12-29-control-panel/HANDOFF.md; the
mod's `ControlPanel`, version 27): the options above as checkboxes and sliders at the window's top right, ``H`` hides it.
At rest it is nearly transparent, and it lights up while the cursor is on it (version 29).
The payload's ``controls`` asks for it and says what the mod cannot know: whether this run can search (``launch --search
full`` or ``lite``) and the banned cards (`controls_of`). Its search box is ``selfsts.search`` (`searching`): off, the agent plays the
network's own moves until it is on again. ``selfsts.panels`` says which panels are shown; what the player changes is kept
for the next launch (`Kept`; ``gamedir.CONTROLS_KEPT``), but for the control panel itself, shown at every start, and for who plays, the search
and the hints, which follow the command line: an unattended loop never starts in a human's hands. The deck panel is hidden until asked for.

**The hints** (``launch --no-hints``; the user, 2026-12-24: the win probability alone, "without spoiling the moves", as a
chess engine's bar): the mod (version 26) draws the recommendation, its marks and the panel's lines (a payload's
``hint`` says they are one), only while its hints are on: ``T`` flips them while the human plays, ``--no-hints`` starts
without them, and every message says which (``selfsts.hints``: `hints`). While they are hidden the agent still makes
each recommendation (one pass of the network: ``T`` shows it at once), but no win rates of the options, which cost
seconds of several cores (`watch` starts them when the hints come back at the same decision), and the log panel's rows
go without their notes of what the network would have chosen, those made before the key too (`without_notes`; back with
the hints). The win-probability panel is as ever.
**While the network plays** (version 30; the user, 2026-12-30) its choice and the probabilities stand on the game's UI too, ahead
of each command, as long as a delay holds the move (`Advisor.showing`, `Pace.left`: `SHOWING_SECONDS`); at full speed
nothing is computed or sent. A fight's delay then counts from when the decision came up (`Pace`), so fights run a little slower at the
same slider. ``T`` and the control panel's box switch the hints whoever plays. No win rates of the options there.

``advisor.ndjson`` records each recommendation (each option's ``win`` when it arrived in time) and what the human then
played.
"""

from __future__ import annotations

import json
import math
import threading
import time
from pathlib import Path

import numpy as np

from .labels import describe
from .names import WORDS, english, words
from .overlay import Sender
from .recover import decision_index
from .shadow import network_mask

# The bridge mod's version with the advisor (``selfsts.autoplay``, the hotkey, the marks).
ADVISOR_MOD_VERSION = 13
POLL_FRAMES = 6  # the pause loop's ``wait`` (0.1 s at 60 fps): how soon a click or the key is seen
LOST_POLLS = 30  # idle polls of a state no move explains before the agent says it has lost track (about 3 s)
HAND_WAITS = 3  # polls a human's last input settles for before the pause loop takes the difference (`agent._play`)
THOUGHT = 0.3  # seconds of the agent's own choice past which it asks whether the key was pressed meanwhile
KEEPALIVE = 1.0
STYLE = {"color": "5cff7a", "alt": "5cff7a", "glow": 1.0, "alt_glow": 0.45, "pulse": 1.6, "labels": True,
         "top_label": True, "min_p": 0.10, "max_marks": 4, "lines": True,
         # The policy's probability on each mark (the green label). Off (the user, 2026-12-05: with many options
         # marked the two numbers are "quite busy"): a mark is sent without its ``p``, so the mod draws the win rate
         # alone (any version: a mark without ``p`` has no probability label); the panel's lines keep the percent.
         "prob_labels": True,
         # The log panel (`sts_bridge.recent`; the mod's LogPanel, version 14): shown at all, its title (none: no title
         # line), the most lines drawn, its width in the text's measures, its top as a fraction of the window's height
         # (none: below the relic row), and whether it also shows over a full screen (the map, a reward, the shop).
         "log": True, "log_title": "Last rooms", "log_lines": 9, "log_width": 636, "log_y": None, "log_on_screens": False, "log_faint": False,
         # The deck panel (the mod's DeckPanel, version 15): shown at all; its text's size against the other panels'
         # and the size it may shrink to where a place is too small for every card; its order ("rarity": rare,
         # uncommon, common, the starter's and special cards, then status and curse cards, each by name; "name": by
         # name, status and curse cards last; "type": attacks, skills, powers, statuses, curses); how an upgraded card
         # is told ("bold": its whole name green and bold, over its rarity's tint; "name": green; "plus": its plus
         # sign alone in green; "none"); the tints of a rare and an
         # uncommon card's name (hex RRGGBB); the first cell's word (none: no such cell); the most rows (0: as many as
         # the place holds); when the column in a fight leaves a monster's intent free, with a gap in the list and the
         # intent drawn over the panel ("playing": while the human plays; "always"; "never": the list whole, the
         # intent under it covered).
         "deck": True, "deck_scale": 0.9, "deck_min_scale": 0.76, "deck_sort": "rarity", "deck_upgraded": "bold",
         "deck_rare": "f1d27c", "deck_uncommon": "9fd4ee", "deck_title": "Deck", "deck_rows": 0,
         "deck_intents": "playing",
         # The win rate if an option is taken (`sts_bridge.winif`; the mod's version 19 draws the marks' labels):
         # computed and shown at all, its colour (hex RRGGBB) and the determinized worlds each number averages over.
         "win": True, "win_color": "6fc3ff", "win_worlds": 8}
MOD_STYLE = ("color", "alt", "glow", "alt_glow", "pulse", "labels", "top_label")
# What each style key takes (`Advisor._style` keeps the default for anything else: the file is edited by hand while
# the game runs, and neither a typo nor a null may stop the display, let alone the run).
_KINDS = {**{k: ("bool", "true or false") for k in ("labels", "top_label", "prob_labels", "lines", "log", "log_on_screens", "log_faint",
                                                    "deck", "win")},
          **{k: ("number", "a number") for k in ("glow", "alt_glow", "pulse", "min_p", "max_marks", "log_lines", "log_width",
                                                 "deck_scale", "deck_min_scale", "deck_rows", "win_worlds")},
          **{k: ("hex", "six hex digits (RRGGBB)") for k in ("color", "alt", "deck_rare", "deck_uncommon", "win_color")},
          "log_title": ("text", "text or null"), "log_y": ("fraction", "a number or null"),
          "deck_title": ("text", "text or null"),
          "deck_sort": ("choice", '"rarity", "name" or "type"', ("rarity", "name", "type")),
          "deck_upgraded": ("choice", '"bold", "name", "plus" or "none"', ("bold", "name", "plus", "none")),
          "deck_intents": ("choice", '"playing", "always" or "never"', ("playing", "always", "never"))}


def _fits(key: str, value) -> bool:
    kind = _KINDS[key][0]
    # (Finite: `json.loads` reads Infinity and 1e999, and `int(inf)` raises where the payload is dressed.)
    number = isinstance(value, (int, float)) and not isinstance(value, bool) and math.isfinite(value)
    if kind == "bool":
        return isinstance(value, bool)
    if kind == "number":
        return number and value >= 0
    if kind == "hex":
        return isinstance(value, str) and len(value) == 6 and all(c in "0123456789abcdefABCDEF" for c in value)
    if kind == "text":
        return value is None or isinstance(value, str)
    if kind == "choice":
        return isinstance(value, str) and value in _KINDS[key][2]
    return value is None or number  # (a fraction)


# The bridge mod's version that draws the log panel (an older one ignores the payload's ``log``).
LOG_MOD_VERSION = 14
# The bridge mod's version that draws the deck panel (an older one ignores the payload's ``deck``).
DECK_MOD_VERSION = 15
# The bridge mod's version that draws the log panel's win column (an older one ignores a row's ``w``).
WIN_MOD_VERSION = 17
# The bridge mod's version that draws a mark's win label and knows the colour ``win`` (an older one ignores a mark's
# ``win`` and draws the panel's ``win`` segments in the text's colour).
WINIF_MOD_VERSION = 19
# The largest payload sent (bytes): macOS refuses a UDP datagram past 9,216 (net.inet.udp.maxdgram), and `overlay.Sender`
# swallows the refusal, so a payload past it would silently never arrive.
MAX_DATAGRAM = 8000


# The bridge mod's version with the autoplay's delay (``selfsts.delay``, the ``[`` and ``]`` keys: module docs).
DELAY_MOD_VERSION = 22
# The bridge mod's version whose hints a key hides (``selfsts.hints``; an older one always draws them) and that presses a
# first-time tip's button in a window of any shape (its ``TipPatch``: `agent.TIP_GOT_IT`).
HINTS_MOD_VERSION = 26
# The bridge mod's version with the control panel (module docs: ``selfsts.macro_delay``, ``selfsts.search``, ``selfsts.panels``).
CONTROLS_MOD_VERSION = 27
# ... the one that draws the network's hints while it plays (`Advisor.showing`).
SHOWING_MOD_VERSION = 30
# The least time a move must still be held for its hints to be shown first: under it they would only flicker.
SHOWING_SECONDS = 0.15
# The delays ``[`` and ``]`` and the control panel's sliders step through, in seconds (the mod's own ladder, ``Advisor.DELAYS``: kept equal by
# tests/test_advisor.py). The largest a launch takes (`launch`'s ``--delay``) and the mod reports.
DELAYS = (0.0, 0.25, 0.5, 1.0, 2.0)
MAX_DELAY = 60.0


def mod_delay(msg: dict | None, key: str = "delay") -> float | None:
    """The autoplay's delay the game reports (the bridge mod's ``selfsts.delay``, seconds: the agent's own until a key
    moved it; ``key`` ``macro_delay``: its delay out of combat), or None: an older mod, or none adopted yet."""
    mod = ((msg or {}).get("game_state") or {}).get("selfsts") or {}
    d = mod.get(key)
    if isinstance(d, bool) or not isinstance(d, (int, float)) or not 0.0 <= d <= MAX_DELAY:
        return None
    return float(d)


class Pace:
    """The network's pace while it autoplays (module docs), `wait` before each of its commands. In a fight its actions go at
    least ``delay`` seconds apart: the wait is what is left since the previous one was sent (`sent`), so the agent's own
    time (a search's, the free-kill probe's) counts toward it, and the first waits for nothing. Out of combat (`wait`'s
    ``shown``: when the decision came up) a decision stays up for ``macro`` seconds: a fight paces itself by its cards'
    animations, a reward or a map screen is gone at once. The two never add up nor bound each other (the user, 2026-12-29).
    **With the network's own hints on** (`Advisor.showing`; the user, 2026-12-30: "show every move") a fight's decision too stays
    up for ``delay`` from when it came up (``fight``): counted from the last command, a card's animation (0.6-0.8 s) used it up.
    What the game reports (`mod_delay`: the keys, the control panel's sliders) wins over the launch's ``delay`` and
    ``macro`` (absent: ``delay``'s). A mod of before the control panel reports the one delay: once its keys moved it, both
    follow it. ``clock`` and ``sleep`` are the tests'."""

    _sleep = staticmethod(time.sleep)  # (the default sleep, looked up at each call: a test replaces it here)

    def __init__(self, delay: float = 0.0, log=None, clock=time.monotonic, sleep=None, macro: float | None = None):
        self.delay = float(delay)
        self.macro = self.delay if macro is None else float(macro)
        self.log = log or (lambda m: None)
        self.clock = clock
        self.sleep = sleep or (lambda s: Pace._sleep(s))
        self.last: float | None = None
        self.said = (0.0, 0.0)
        self.slept = 0.0

    def current(self, msg: dict | None) -> tuple[float, float]:
        """The two delays at the game's message: a fight's, and out of combat."""
        d, m = mod_delay(msg), mod_delay(msg, "macro_delay")
        if m is None:
            m = self.macro if d is None or abs(d - self.delay) < 1e-3 else d  # (the mod holds a float: 0.3 comes back 0.30000001)
        return self.delay if d is None else d, m

    def left(self, msg: dict | None, shown: float | None = None, fight: bool = False) -> float:
        """What `wait` would sleep now (0 or less: nothing)."""
        now = self.current(msg)
        if shown is not None:
            return now[0 if fight else 1] - (self.clock() - shown)
        return now[0] - (self.clock() - self.last) if self.last is not None else 0.0

    def wait(self, msg: dict | None, shown: float | None = None, fight: bool = False) -> float:
        """Sleeps before one of the network's commands at the game's message ``msg``; the seconds slept. ``shown``: for a
        decision out of combat, when it came up (the clock's time), and for a fight's whose hints are shown (``fight``); None: in
        a fight."""
        now = self.current(msg)
        if now != self.said:
            self.log(f"autoplay delay: {now[0]:g} s between the network's actions in a fight, {now[1]:g} s at each decision out of combat")
        self.said = now
        left = self.left(msg, shown, fight)
        if left <= 0:
            return 0.0
        self.sleep(left)
        self.slept += left
        return left

    def sent(self) -> None:
        """One of the network's commands went to the game now."""
        self.last = self.clock()


def searching(msg: dict | None) -> bool:
    """Whether the agent may search (the control panel's box, ``selfsts.search``: the bridge mod's version 27 says it in a
    run that can; else it may)."""
    mod = ((msg or {}).get("game_state") or {}).get("selfsts") or {}
    return mod.get("search", True) is not False


class Kept:
    """What the player set in the game window, kept for the next launch (``gamedir.CONTROLS_KEPT``; module docs). The first
    report of a run is where it started (the command line, else what was kept); only what moves away from it is written,
    so an option of one launch does not become the next one's default. The control panel hidden with ``H`` is not kept: every
    run starts with it shown (the user, 2026-12-29: hidden once, it had stayed hidden). ``path`` None: nothing is kept."""

    def __init__(self, path: str | Path | None, log=None):
        self.path = Path(path) if path else None
        self.log = log or (lambda m: None)
        self.seen: dict | None = None

    def saw(self, msg: dict | None) -> None:
        """A message of the game. Never raises: the file is a convenience."""
        if self.path is None:
            return
        mod = ((msg or {}).get("game_state") or {}).get("selfsts") or {}
        panels = mod.get("panels")
        if not isinstance(panels, dict):
            return
        now = {k: v for k, v in (("delay", mod_delay(msg)), ("macro_delay", mod_delay(msg, "macro_delay"))) if v is not None}
        if isinstance(speed := mod.get("animation_speed"), (int, float)):  # (version 31)
            now["animation_speed"] = round(float(speed), 3)  # (the game's float32: 1.15 is 1.149999976)
        now.update({k: v for k, v in panels.items() if k in ("log", "deck") and isinstance(v, bool)})
        seen, self.seen = self.seen, {**(self.seen or {}), **now}
        moved = {k: v for k, v in now.items() if seen is not None and k in seen and seen[k] != v}
        if moved:
            try:
                from .gamedir import keep_controls

                keep_controls(self.path, moved)
            except OSError as e:
                self.log(f"the control panel's settings were not kept ({type(e).__name__}: {e})")
                self.path = None


def controls_of(job: dict) -> dict:
    """The payload's ``controls`` for the job (module docs): whether its search can be switched (``search``: `networks.SEARCHES`'s, built
    before the game started), else what the box says beside it (``note``), and the banned cards' names (``ban``)."""
    from . import ban, networks

    full = job.get("search") in networks.SEARCHES
    net = networks.load().of_class(job.get("character", "ironclad"))
    note = "--search lite" if net is not None and net.search else "none yet"
    names = [n for n in ban.text(ban.recorded(job)).split(",") if n]
    return {"search": full, **({} if full else {"note": note}), **({"ban": names[:40]} if names else {})}


def autoplay(msg: dict | None) -> bool:
    """Whether the game says the agent plays (the bridge mod's ``selfsts.autoplay``; an older mod has no key and no
    advisor: the agent plays)."""
    mod = ((msg or {}).get("game_state") or {}).get("selfsts") or {}
    return bool(mod.get("autoplay", True))


def hints(msg: dict | None) -> bool:
    """Whether the game draws the network's hints (the bridge mod's ``selfsts.hints``, version 26: its key ``T``; since version
    30 while the network plays too; an older mod always draws the human's)."""
    mod = ((msg or {}).get("game_state") or {}).get("selfsts") or {}
    return bool(mod.get("hints", True))


# The first segment of a log row's note (`agent._play`): what the network would have chosen where the human chose otherwise.
NOTE = ["Network: ", "dim"]
NOTES = [NOTE, *([w, NOTE[1]] for w in WORDS[NOTE[0]])]  # (in every language)


def without_notes(rows: list[dict]) -> list[dict]:
    """The log panel's rows (`recent.Recent.rows`) without what the network would have chosen: the lines holding a `NOTE`,
    and a row that held nothing else (a map choice's)."""
    out = []
    for row in rows:
        lines = [line for line in row["lines"] if not any(seg in NOTES for seg in line)]
        if len(lines) == len(row["lines"]):
            out.append(row)
        elif lines:
            out.append({k: v for k, v in {**row, "lines": lines}.items() if k != "notes"})
    return out


def idle(msg: dict | None) -> bool:
    """Whether the game stood still at the message (the bridge mod's ``selfsts.idle``: no fade, and in a fight with no
    screen up the action manager waiting on the user with nothing queued). A state reported while a click still
    resolves (a ``wait`` that ran out mid-animation) explains nothing yet: the pause loop waits for an idle one."""
    mod = ((msg or {}).get("game_state") or {}).get("selfsts") or {}
    return bool(mod.get("idle", True))


def _moves(env, mask, legal: list[str], eng) -> list[tuple[int, str, bool, bool]]:
    mask = np.asarray(mask)
    out, seen = [], set()
    for a, x in sorted(env.engine_actions(), key=lambda ax: (not mask[ax[0]], ax[0])):
        if x not in seen:
            seen.add(x)
            out.append((int(a), x, not mask[a], False))
    # The other copies of a grid's identical cards: the env's grid rows hold one row a key, so they have no action of
    # their own; each takes its key's action with its own input (`EnvEpisode.step`'s ``input``). Which copy matters
    # where the pick changes the card in place (an upgrade moves nothing, so the deck's order then differs).
    extra = [x for x in legal if x not in seen and x.startswith("pick grid ")]
    if extra:
        from .compare import grid_cards

        eng = eng() if callable(eng) else eng
        target, cards = grid_cards(eng) or [], eng["cards"]

        def key(x: str) -> str | None:
            j = int(x.split()[2])
            if j >= len(target):
                return None
            return json.dumps({k: v for k, v in cards[target[j]].items() if k != "uuid"}, sort_keys=True)

        own = {key(x): (a, masked) for a, x, masked, _ in out if x.startswith("pick grid ")}
        for x in extra:
            if key(x) in own:
                a, masked = own[key(x)]
                out.append((a, x, masked, True))
    return out


def moves(sh, eng=None) -> list[tuple[int, str, bool, bool]]:
    """The moves a human can make at the shadow's decision, as ``(action, input, masked, override)``: each flat
    action whose engine input the engine allows (`EnvEpisode.engine_actions`), ``masked`` when an env convention
    leaves it out of the network's mask (a reopened card reward, a grid's cancel, a discard with no potion waiting);
    and each pick of another copy of a grid's identical cards, which takes its key's action with its own input
    (``override``). The network's own first, one move an input. ``eng``: the replica's state, or a function giving it."""
    return _moves(sh.env, sh.mask(), sh.replica.legal, eng if eng is not None else sh.replica_state)


def _hand(gs: dict | None) -> list:
    return [c.get("uuid") for c in ((gs or {}).get("combat_state") or {}).get("hand") or []]


def used_since(before: dict | None, gs: dict) -> list[str] | None:
    """The uuids of the cards the game used between ``before`` (the game's state at the decision) and ``gs``, in
    order (the bridge mod's ``selfsts.played``: the count and the last few), or None when the mod does not say (an
    older mod, more cards than it keeps)."""
    was, now = ((before or {}).get("selfsts") or {}).get("played"), (gs.get("selfsts") or {}).get("played")
    if not was or not now:
        return None
    k = int(now["n"]) - int(was["n"])
    last = list(now.get("last") or [])
    return [] if k <= 0 else last[-k:] if k <= len(last) else None


def hinted(x: str, msg: dict, before: dict | None = None) -> bool:
    """Whether engine input ``x`` agrees with what the game's message says of the click itself, where the state does
    not tell: at a grid's confirm step the bridge mod's ``selfsts.grid_pick`` is the grid index of the card picked
    (identical cards); a play from the hand of ``before`` (the game's state at the decision, its cards' uuids) is of
    the first card the game used since (``selfsts.played``: identical cards, and two cards that both end the fight
    leave one state), or without that report of a card no longer in the message's hand."""
    gs = msg.get("game_state") or {}
    k = (gs.get("selfsts") or {}).get("grid_pick")
    if k is not None and x.startswith("pick grid ") and int(x.split()[2]) != int(k):
        return False
    if before is not None and x.startswith("play "):
        hand, i = _hand(before), int(x.split()[1])
        used = used_since(before, gs)
        if used is not None:
            return bool(used) and i < len(hand) and hand[i] == used[0]
        if i < len(hand) and hand[i] is not None and hand[i] in set(_hand(gs)):
            return False
    return True


def hinted_pair(x1: str, x2: str, msg: dict, before: dict | None) -> bool:
    """`hinted` for two clicks reported as one state: the first as ever; a second play's hand index counts in the
    hand the first play left (the cards it left keep their order, what it drew comes after them), and its card is
    one the game used after the first (``selfsts.played``), or without that report one the message's hand no longer
    holds."""
    if not hinted(x1, msg, before) or not hinted(x2, msg):
        return False
    if before is None or not (x1.startswith("play ") and x2.startswith("play ")):
        return True
    hand, i, j = _hand(before), int(x1.split()[1]), int(x2.split()[1])
    rest = hand[:i] + hand[i + 1:]
    if j >= len(rest) or rest[j] is None:
        return True  # (a card the first play drew: its uuid is not known here)
    used = used_since(before, msg.get("game_state") or {})
    return rest[j] in used[1:] if used is not None else rest[j] not in set(_hand(msg.get("game_state")))


def extra_diffs(eng: dict, msg: dict) -> list[str]:
    """What the pause loop checks beside `compare.compare` (which the agent's own play never needed): a grid's
    confirm step (the engine's ``confirm_screen_up`` or ``is_just_for_confirming`` against CommunicationMod's
    ``confirm_up``), which nothing else tells apart from the grid before the pick (a transform's pick clears the
    selection); and the current map node."""
    gs = msg.get("game_state") or {}
    ss = gs.get("screen_state") or {}
    out = []
    grid = (eng.get("ui") or {}).get("grid")
    if gs.get("screen_type") == "GRID" and grid is not None:
        if "confirm_up" in ss:
            ours = bool(grid.get("confirm_screen_up") or grid.get("is_just_for_confirming"))
            if ours != bool(ss["confirm_up"]):
                out.append(f"grid confirm step: engine {ours} != game {bool(ss['confirm_up'])}")
        # What the grid is for: an event's remove, transform and upgrade open the same cards (Living Wall).
        for k in ("for_upgrade", "for_transform", "for_purge", "any_number", "num_cards"):
            if k in ss and k in grid and ss[k] != grid[k]:
                out.append(f"grid {k}: engine {grid[k]} != game {ss[k]}")
    # The room the run stands in (the bridge mod's ``selfsts.node``): two map nodes of one kind give states that
    # differ in nothing else until the next map screen.
    node, ours = (gs.get("selfsts") or {}).get("node"), (eng.get("run") or {}).get("curr_map_node")
    if node is not None and ours is not None and list(node) != list(ours):
        out.append(f"map node: engine {list(ours)} != game {list(node)}")
    return out


def same_state(a: dict, b: dict) -> bool:
    """Whether two engine states are one state up to which of several identical cards is which (their ``uuid``s
    apart): two moves that both explain the game's message are then one move for everything that follows."""
    def strip(v):
        if isinstance(v, dict):
            return {k: strip(x) for k, x in v.items() if k != "uuid"}
        return [strip(x) for x in v] if isinstance(v, list) else v

    return strip(a) == strip(b)


def two_steps(sh, explains, first=None) -> list[tuple[int, str, bool, bool]] | None:
    """Two clicks the game reported as one state (a second card queued while the first resolved; a grid's pick and
    its confirm): the first pair of moves (`moves`' tuples) after which a copy of the replica is the game's state
    (``explains(episode, first input, second input)``: no difference), or None. The first move (of ``first``, default `moves`)
    must have no auto-step behind it (the bridge sends those before a second click could land) and must not end the
    episode."""
    for a1, x1, m1, o1 in first if first is not None else moves(sh):
        try:
            c1 = sh.env.copy()
            if c1.step(a1, m1, x1 if o1 else None) or len(c1.inputs()) != 1:
                continue
            r1 = sh.replica.copy()
            r1.act(x1)
            second = _moves(c1, network_mask(c1, c1.observation()["mask"][0]), r1.legal, lambda: json.loads(r1.state_json()))
        except Exception:  # noqa: BLE001 - a move a copy refuses starts no pair
            continue
        for a2, x2, m2, o2 in second:
            try:
                ep = r1.copy()
                ep.act(x2)
                if explains(ep, x1, x2):
                    return [(a1, x1, m1, o1), (a2, x2, m2, o2)]
            except Exception:  # noqa: BLE001
                continue
    return None


def probabilities(logits, mask) -> np.ndarray:
    """The policy's probabilities over the actions (softmax of the masked logits; 0 where illegal)."""
    z = np.asarray(logits, dtype=np.float64)
    legal = np.asarray(mask).astype(bool)
    p = np.zeros(len(z))
    if legal.any():
        e = np.exp(z[legal] - z[legal].max())
        p[legal] = e / e.sum()
    return p


def pct(p: float) -> str:
    return f"{int(np.floor(p * 100 + 0.5))}%"


class Advisor:
    """The agent's side of the advisor's display (module docs). ``net``: the policy's numpy network (None: no
    recommendation, the mode line alone); ``win``: what
    `winif`'s workers load (``model``, ``w_model``, ``v_model``; for tests ``policy`` and ``values``
    ``"simple"``, ``procs``), or None: no win rates."""

    def __init__(self, port: int | None, net=None, out: Path | None = None, log=None,
                 style_path: str | Path | None = None, win: dict | None = None, delay: float = 0.0,
                 macro_delay: float | None = None, controls: dict | None = None, say=english, view=None):
        self.say = say  # our own words in the game's language (`names.words`)
        self.view = view  # the game's names for the engine's state (`view.View`), or None: the message's own
        self.sender = Sender(port) if port else None
        self.delay = float(delay)  # the autoplay's delay the mod adopts from the first payload (module docs)
        self.macro_delay = self.delay if macro_delay is None else float(macro_delay)  # its delay out of combat, as the other
        self.controls = controls  # the control panel's part of every payload (`controls_of`), or None: no panel
        self.net = net
        self.log = log or (lambda m: None)
        self.seq = 0
        self.last: dict | None = None  # the payload on show (the keepalive's)
        self.auto: bool | None = None
        self.style_path = Path(style_path) if style_path else None
        self.style_mtime: float | None = None
        self.style = dict(STYLE)
        # A style file there at the start is read at once: the first payloads are in it, not in the defaults until the
        # keepalive's first look a second later (the deck panel's text would change size a second into a run).
        try:
            self._style()
        except Exception:  # noqa: BLE001 - the display must never stop the run
            pass
        self.records = open(Path(out) / "advisor.ndjson", "a", buffering=1) if out else None
        self.rec: dict | None = None  # the recommendation at the current decision
        self.hints = True  # whether the mod draws it (`hints`, as the last message said)
        self.win_due = False  # the hints came back on (`keyed`) and `watch` has not looked at the win rates yet
        self.marked = False  # the payload on show holds the network's own hints (`showing`)
        self.show_said = False  # a decision the network's own hints failed at was said (`not_shown`)
        self.log_rows: list[dict] = []  # the log panel's rows (`rooms`)
        self.followed = [0, 0]  # the human's choices that were the network's, and all of them
        # The win rates (`winif`): the workers' init, their client (started at the first recommendation), and whether
        # a failure turned them off for the run.
        self.win = dict(win) if win else None
        self.win_out = Path(out) if out else None
        self.win_client = None
        self.win_off = False
        self.win_said = False
        self.win_errors: set[str] = set()  # the workers' errors already said in the log (each once, a handful at most)
        self.lock = threading.Lock()
        self.stop = threading.Event()
        self.thread = threading.Thread(target=self._loop, name="advisor", daemon=True)
        self.thread.start()

    # ---- the style ----------------------------------------------------------------------------
    def _style(self) -> bool:
        """Reads the style file when it changed; whether the style did."""
        if self.style_path is None:
            return False
        try:
            mtime = self.style_path.stat().st_mtime
        except OSError:
            mtime = None
        if mtime == self.style_mtime:
            return False
        self.style_mtime = mtime
        style = dict(STYLE)
        if mtime is not None:
            try:
                given = json.loads(self.style_path.read_text())
                if not isinstance(given, dict):
                    raise ValueError("not a JSON object")
            except (OSError, ValueError) as e:
                self.log(f"advisor: {self.style_path} not read ({type(e).__name__}: {e}); the style stays")
                return False
            for k, v in given.items():
                if k in STYLE and _fits(k, v):
                    style[k] = v
                elif k in STYLE:  # (a value of another kind would raise here or be refused whole by the mod)
                    self.log(f"advisor: {self.style_path}: {k} = {v!r} is not {_KINDS[k][1]}; its default stays")
        changed, self.style = style != self.style, style
        return changed

    # ---- the payloads -------------------------------------------------------------------------
    def _dress(self) -> None:
        """The payload on show in the current style, with the log panel's rows (the lock held)."""
        adv = self.last["adv"]
        adv["style"] = {**{k: self.style[k] for k in MOD_STYLE}, "win": self.style["win_color"]}
        adv["delay"] = self.delay  # (the mod adopts the first it accepts: the keys move it from there)
        adv["macro_delay"] = self.macro_delay
        if self.controls is not None:
            adv["controls"] = self.controls
        adv.pop("deck", None)
        if self.style["deck"]:
            # How to draw the deck panel: the mod reads the cards from the game's piles itself.
            adv["deck"] = {"scale": float(self.style["deck_scale"]), "min_scale": float(self.style["deck_min_scale"]),
                           "sort": self.style["deck_sort"], "upgraded": self.style["deck_upgraded"],
                           # (The mod keeps 24 characters of the title; a longer one would only weigh on the datagram.)
                           "title": (self.style["deck_title"] or "")[:24] or None, "rows": int(self.style["deck_rows"]),
                           "rare": self.style["deck_rare"], "uncommon": self.style["deck_uncommon"],
                           "intents": self.style["deck_intents"]}
        adv.pop("log", None)
        log_rows = self.log_rows if self.hints else without_notes(self.log_rows)
        if self.style["log"] and log_rows:
            # The newest rows the panel can draw: about twice its lines (the mod wraps and drops the oldest itself),
            # and a datagram the loopback takes (macOS's limit is 9,216 bytes: `MAX_DATAGRAM`).
            lines, rows = 0, []
            for row in reversed(log_rows):
                lines += len(row["lines"])
                if rows and lines > 2 * int(self.style["log_lines"]):
                    break
                rows.insert(0, row)
            adv["log"] = {"rows": rows, "title": self.style["log_title"] or None,
                          "max_lines": int(self.style["log_lines"]), "width": float(self.style["log_width"]),
                          "on_screens": bool(self.style["log_on_screens"]), **({"faint": True} if self.style["log_faint"] else {}),
                          **({"y": float(self.style["log_y"])} if self.style["log_y"] is not None else {})}
            while rows and len(json.dumps(self.last, separators=(",", ":"), ensure_ascii=False).encode()) > MAX_DATAGRAM:
                del rows[0]
            if not rows:
                del adv["log"]  # (one row past the limit: the marks and the mode go without the panel)

    def _send(self, body: dict) -> None:
        with self.lock:
            self.seq += 1
            self.last = {"adv": {"seq": self.seq, **body}}
            self._dress()
            if self.sender is not None:
                self.sender.send(self.last)

    def _loop(self) -> None:
        while not self.stop.wait(KEEPALIVE):
            with self.lock:
                if self.last is not None and self.sender is not None:
                    if self._style():
                        self._dress()
                    self.sender.send(self.last)

    def rooms(self, rows: list[dict]) -> None:
        """The log panel's rows (`recent.Recent.rows`): kept, and sent with the payload on show (the same ``seq``: the
        marks and their fade are another matter)."""
        with self.lock:
            self.log_rows = rows
            if self.last is not None:
                self._dress()
                if self.sender is not None:
                    self.sender.send(self.last)

    def mode(self, auto: bool, lines: list | None = None) -> None:
        """The agent plays (``auto``) or follows the human with nothing to recommend (``lines``: why)."""
        if self.auto == auto and lines is None and self.rec is None and not self.marked:
            return
        self.auto, self.rec, self.marked = auto, None, False
        self._send({"auto": auto, "marks": [], **({"lines": lines} if lines else {})})

    def recommend(self, sh, msg: dict, kind: str, cands: list[tuple[int, str]], command, eng=None) -> dict | None:
        """The recommendation at the human's decision: computed, sent and returned (None without a network or on a
        failure: the mode line alone). ``cands``: the network's legal actions with their engine inputs (`moves`' unmasked
        ones); ``command(x)``: the CommunicationMod command of engine input ``x`` (None when it has none); ``eng``: the
        replica's state or a function giving it (the shop's labels)."""
        self._style()
        self.auto, self.hints, self.win_due, self.marked = False, hints(msg), False, False
        gs = msg.get("game_state") or {}
        try:
            rec = self._recommend(sh, gs, kind, cands, command, eng)
        except Exception as e:  # noqa: BLE001 - the display must never stop the run
            self.log(f"advisor: no recommendation at decision {decision_index(sh)} ({type(e).__name__}: {e})")
            rec = None
        self.rec = rec
        hand = [c.get("uuid") for c in (gs.get("combat_state") or {}).get("hand") or []]
        body = {"auto": False, "hint": True, "screen": gs.get("screen_type") or "", "floor": gs.get("floor", -1),
                **({"hand": hand} if gs.get("combat_state") else {}),
                "marks": rec["marks"] if rec else [], **({"lines": rec["lines"]} if rec and rec["lines"] else {})}
        self._send(body)
        if rec is not None:
            rec["seq"] = self.seq
            if self.hints:
                self._win_start(sh, rec)
        return rec

    def showing(self, sh, msg: dict, kind: str, cands: list[tuple[int, str]], command, chosen: int, eng=None) -> None:
        """While the network plays at a pace: its choice (``chosen``: the action about to be played, a search's too) and the
        probabilities of it and its alternatives, on the game's UI until the command moves the game (`mode` takes them
        away). `recommend`'s arguments; no lines, no win rates, no record. Never raises: a decision it fails at has none."""
        try:
            self._style()
            gs = msg.get("game_state") or {}
            rec = self._recommend(sh, gs, kind, cands, command, eng, chosen)
            if rec is None or not rec["marks"] or rec["mark_actions"][0] != chosen:
                return  # (a choice with nothing to point at: its alternatives alone would mislead)
            hand = [c.get("uuid") for c in (gs.get("combat_state") or {}).get("hand") or []]
            self.auto, self.rec, self.marked = True, None, True
            self._send({"auto": True, "hint": True, "screen": gs.get("screen_type") or "", "floor": gs.get("floor", -1),
                        **({"hand": hand} if gs.get("combat_state") else {}), "marks": rec["marks"]})
        except BaseException as e:  # noqa: BLE001 - the display must never stop the run (a Rust panic neither)
            self.not_shown(sh, e)

    def not_shown(self, sh, e: BaseException) -> None:
        """The network's own hints failed at this decision: said once a run, and the run goes on (an interrupt goes through)."""
        from .mirror import recoverable

        if not recoverable(e):
            raise e
        if not self.show_said:
            self.show_said = True
            self.log(f"advisor: no hints for the network's move at decision {decision_index(sh)} ({type(e).__name__}: {e}); said once")

    def keyed(self, msg: dict) -> None:
        """A message of the game, whoever plays, whether the agent follows it or has lost track: once the hints' key
        flipped them, the payload on show goes again, its log panel's rows with or without their notes (`without_notes`)."""
        now = hints(msg)
        if now == self.hints:
            return
        with self.lock:
            self.hints = self.win_due = now
            if self.last is not None:
                self._dress()
                if self.sender is not None:
                    self.sender.send(self.last)

    def watch(self, sh, msg: dict) -> None:
        """A poll at the decision the recommendation is for: `keyed`, and the hints back on start the win rates
        `recommend` left out while they were hidden."""
        self.keyed(msg)
        due, self.win_due = self.win_due, False
        if due and self.rec is not None and "win_job" not in self.rec:
            self._win_start(sh, self.rec)

    # ---- the win rate if an option is taken (`sts_bridge.winif`) --------------------------------
    def _win_start(self, sh, rec: dict) -> None:
        """Starts the estimate of ``rec``'s options in the workers (started here the first time): its numbers arrive
        at `_wins`. Never raises: a failure turns the win rates off for the run."""
        if self.win is None or self.win_off or not self.style["win"] or not rec["options"]:
            return
        try:
            from . import winif
            from .mirror import goal_of, snapshot

            if self.win_client is None:
                init = {k: v for k, v in self.win.items() if k != "procs"}
                n = int(self.win.get("procs") or winif.procs())
                self.win_client = winif.Client(
                    {**init, "cfg": sh.cfg, "seed": sh.seed_u64, "goal": goal_of(sh.stop, sh.final_act)}, n, self._wins,
                    self.win_out / "advisor_win_workers.log" if self.win_out else None)
                self.log(f"advisor: the win rate if an option is taken: {n} worker process{'es' if n != 1 else ''}, "
                         f"{int(self.style['win_worlds'])} worlds an option (sts_bridge.winif)")
            worlds = max(1, min(64, int(self.style["win_worlds"])))
            snap = snapshot(sh, [list(r) for r in sh.rng_sets])
            # (`_wins` reads the job's id under the lock: a job that came back at once finds it there. `submit` only
            # queues the job: nothing here waits on a worker.)
            with self.lock:
                rec["win_job"] = self.win_client.submit(snap, [o["action"] for o in rec["options"]],
                                                        winif.world_seeds(0, rec["decision"], worlds))
        except BaseException as e:  # noqa: BLE001 - the display must never stop the run (a Rust panic neither)
            from .mirror import recoverable

            if not recoverable(e):
                raise
            self.win_off = True
            self.log(f"advisor: no win rates this run ({type(e).__name__}: {e})")

    def _wins(self, jid: int, done: dict) -> None:
        """An estimate's numbers (`winif.Client`'s reader thread): written into the recommendation they belong to, if
        it is still the one on show, and sent in its payload (the same ``seq``)."""
        try:
            from .winif import pct as win_pct

            with self.lock:
                rec = self.rec
                if rec is None or rec.get("win_job") != jid or self.last is None or self.last["adv"].get("seq") != rec.get("seq"):
                    return
                rec["win_seconds"] = done.get("seconds")
                got = False
                for o in rec["options"]:
                    w = (done.get("wins") or {}).get(o["action"]) or {}
                    if w.get("p") is not None:
                        o["win"], o["win_n"], got = round(float(w["p"]), 4), int(w["n"]), True
                if not self.win_said:
                    self.win_said = True
                    self.log(f"advisor: the first win rates took {done.get('seconds')} s" + ("" if got else " and gave none"))
                for e in done.get("errors") or []:
                    if e not in self.win_errors and len(self.win_errors) < 5:
                        self.win_errors.add(e)
                        self.log(f"advisor: win rates at decision {rec['decision']}: {e}")
                if not got:
                    return
                wins = {o["action"]: win_pct(o["win"]) for o in rec["options"] if o.get("win") is not None}
                for m, a in zip(rec["marks"], rec["mark_actions"]):
                    if a in wins:
                        m["win"] = wins[a]
                rec["lines"] = self._lines(rec)
                adv = self.last["adv"]
                adv["marks"] = rec["marks"]
                if rec["lines"]:
                    adv["lines"] = rec["lines"]
                self._dress()
                if self.sender is not None:
                    self.sender.send(self.last)
        except Exception as e:  # noqa: BLE001 - the display must never stop the run (nor kill the reader thread)
            self.log(f"advisor: a win rate was not shown ({type(e).__name__}: {e})")

    def _lines(self, rec: dict) -> list:
        """The panel's lines of a recommendation: the choice, then up to two alternatives, each with the policy's
        probability and, once it is known, the win rate if it is taken (the colour ``win``)."""
        lines = []
        if not self.style["lines"]:
            return lines
        from .winif import pct as win_pct

        for o, (rank, text) in zip(rec["options"], rec["shown"]):
            if rank >= 3:
                continue
            line = [["" if rank == 0 else self.say("or "), "dim"], [o["label"], "adv" if rank == 0 else "text"], *([[f"  {text}", "dim"]] if text else [])]
            if o.get("win") is not None:
                line.append([self.say("   win {}").format(win_pct(o["win"])), "win"])
            lines.append(line)
        return lines

    def label(self, x: str, kind: str, gs: dict, eng) -> str:
        """What the input ``x`` is, for the panels (`labels.describe`), named from the engine's state where that can be."""
        return describe(x, kind, self.view.seen(eng, gs) if self.view is not None else gs, eng, self.say)

    def _recommend(self, sh, gs: dict, kind: str, cands, command, eng, chosen: int | None = None) -> dict | None:
        if self.net is None or not cands:
            return None
        obs, mask = sh.observation(), sh.mask()
        logits = self.net.logits(obs, mask)
        p = probabilities(logits, mask)
        from .net import greedy_action

        top = int(greedy_action(logits)) if chosen is None else int(chosen)
        inputs = dict(cands)
        order = [top] + [int(a) for a in np.argsort(-p, kind="stable") if int(a) != top and int(a) in inputs
                         and p[a] >= float(self.style["min_p"])]
        order = order[: max(1, int(self.style["max_marks"]))]
        hand = (gs.get("combat_state") or {}).get("hand") or []
        seen = self.view.seen(eng if eng is not None else sh.replica_state, gs) if self.view is not None else gs
        cap = sh.cap_name(self.say)  # (at a play cap END TURN is the rule's, not the policy's: named, and without a percent)
        marks, mark_actions, options, shown = [], [], [], []
        for rank, a in enumerate(order):
            x = inputs.get(a)
            if x is None:
                continue
            label = describe(x, kind, seen, eng, self.say) + (f" ({cap})" if cap else "")
            options.append({"action": a, "input": x, "p": round(float(p[a]), 4), "label": label})
            shown.append((rank, "" if cap else pct(p[a])))
            cmd = command(x)
            if cmd:
                mark = {"cmd": cmd, **({"p": round(float(p[a]), 3)} if self.style["prob_labels"] and not cap else {})}
                tok = x.split()
                if tok[0] == "play" and int(tok[1]) < len(hand) and hand[int(tok[1])].get("uuid"):
                    mark["uuid"] = hand[int(tok[1])]["uuid"]
                marks.append(mark)
                mark_actions.append(a)
        # (``mark_actions``: each mark's option, and ``shown``: each option's rank among the policy's choices and its
        # percent as text, for the lines made again when the win rates arrive: `_wins`, `_lines`.)
        rec = {"decision": decision_index(sh), "kind": kind, "floor": gs.get("floor"), "top": top, "options": options,
               "marks": marks, "mark_actions": mark_actions, "shown": shown}
        rec["lines"] = self._lines(rec)
        return rec

    def played(self, action: int, x: str, label: str | None = None) -> None:
        """The human played env action ``action`` (engine input ``x``): recorded against the recommendation."""
        rec = self.rec
        self.followed[1] += 1
        agreed = rec is not None and rec["top"] == action
        self.followed[0] += bool(agreed)
        if self.records is not None:
            self.records.write(json.dumps({
                "decision": rec["decision"] if rec else None, "kind": rec["kind"] if rec else None,
                "floor": rec["floor"] if rec else None, "played": action, "input": x, "label": label,
                "agreed": bool(agreed), "options": rec["options"] if rec else None}) + "\n")
        self.rec = None

    def lost(self, why: str, tail: str | None = None) -> None:
        """The agent no longer follows the game: said on the panel, whoever the key says plays (``lost``: the mod shows
        these lines in place of its own mode line, so the key cannot make the panel promise an autoplay that will
        not come). ``tail``: the last line in place of the default (the recovery's: the agent asks the game for its
        state)."""
        self.auto, self.rec = False, None
        self._send({"auto": False, "lost": True, "marks": [],
                    "lines": [[[self.say("Lost track of the game"), "bad"]], [[why[:80], "dim"]],
                              [[self.say(tail or "The network plays and suggests no more this run"), "dim"]]]})

    def found(self) -> None:
        """The agent follows the game again (the shadow adopted the game's state: `sts_bridge.recover`): the next payload
        (`recommend` or `mode`) replaces the panel's ``Lost track`` lines, whatever it says."""
        self.auto, self.rec = None, None

    def summary(self) -> dict:
        return {"human_decisions": self.followed[1], "agreed": self.followed[0]}

    def close(self) -> None:
        self.stop.set()
        self.thread.join(timeout=2.0)
        if self.win_client is not None:
            try:
                self.win_client.close()
            except Exception:  # noqa: BLE001
                pass
        if self.sender is not None:
            self.sender.close()
        if self.records is not None:
            self.records.close()


def win_of(job: dict, net) -> dict | None:
    """What `winif`'s workers load for the job's advisor (`Advisor`'s ``win``), or None: no win rates. They need the
    policy's export and the display's two networks (``w_model`` at map screens, ``v_model`` at a fight's turn
    starts: launch's default run has both), each the kind of export the display takes it for (`wtrack.refusal`);
    ``job["advisor_win"]`` gives the dict itself (tests: stand-ins), or False: off."""
    given = job.get("advisor_win")
    if given is False or net is None:
        return None
    if isinstance(given, dict):
        return dict(given)
    if not (job.get("model") and job.get("w_model") and job.get("v_model")):
        return None
    # The display's own test of what each network is (a W fit's export for the map screens, a win-probability V's for
    # the turn starts): the workers would load anything, and a policy's own W is no probability.
    from .wtrack import refusal

    if refusal(job["w_model"], "map_screen") is not None or refusal(job["v_model"], "turn_start") is not None:
        return None
    return {"model": str(job["model"]), "w_model": str(job["w_model"]), "v_model": str(job["v_model"])}


def view_of(job: dict):
    """The engine's state under the game's own names (``job["game_jar"]``, in ``job["language"]``), or None: a job without the jar's place, or
    a jar whose texts cannot be read."""
    from .names import Names
    from .view import View

    names = Names(job.get("game_jar"), job.get("language") or "eng")
    return View(names) if names.ready() else None


def from_job(job: dict, net, link) -> Advisor | None:
    """The job's advisor (``job["advisor"]``: launch's default with ``--policy net``), or None."""
    if not job.get("advisor"):
        return None
    return Advisor(job.get("advisor_port"), net=net, out=Path(job["out"]), say=words(job.get("language")), view=view_of(job),
                   log=link.log, style_path=job.get("advisor_style"), win=win_of(job, net),
                   delay=float(job.get("delay") or 0.0), macro_delay=job.get("macro_delay"), controls=controls_of(job))
