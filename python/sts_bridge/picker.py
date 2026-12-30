"""``./play --resume`` with no run named: the run and the save to play on from, chosen from two lists in the terminal
(the user, 2026-12-09; notes/communication-mod-notes.md "Resuming a run mid-way").

    uv run python -m sts_bridge.picker [--root DIR] [--game-dir DIR ...]

run alone is a dry run: the two lists, then the launch's arguments printed, no game started.

**The first list, the runs** (`find_runs`; most recent first), found with no settings:

- **the bot's runs** (`bot_runs`): every ``runs/bridge/*/saves/index.json`` under the checkout's (or release folder's)
  root, the checkpoints launch keeps (`saves.Checkpoints`); the time from the run folder's unix-seconds suffix (the
  launch's), the outcome from its ``result.json`` (none yet: ``in progress``), the RNG Fix mod from its ``job.json``;
- **Run Resumer's runs** (`runresumer_runs`) in the player's own game folder (`game_dirs`): the mod's
  ``runresumer/[N_]CLASS/<timestamp>/<floor>`` (`saves.runresumer_floors`), its time the timestamp (the run's end, the
  name of the game's run history file ``runs/[N_]CLASS/<timestamp>.run``: Metrics.gatherAllDataAndSave), its outcome
  from that file (``victory``, ``floor_reached``), else none;
- **the player's run in progress** (`current_runs`): ``saves/[N_]CLASS.autosave`` there (``N_`` a profile slot's;
  the ``BETA`` copies and ``.backUp`` files are not the game's current save), with Run Resumer's copies of its earlier
  floors when the mod runs (``saves/[N_]CLASS/<floor>``, its ``CopySaves``; only the copies of the same seed).

Only what the bot can play is listed (`saves.refusal`: the Ironclad's and the Silent's standard runs; each row names its
class, and the save's class picks the network); the rest is counted in a line under the list. **The second list, a run's saves** (`checkpoints`; descending by floor, a floor's save after its fight
above its room's entry; under a header, ``Floor Room HP Gold``, as the run table's): each row's room (Hallway, Elite or
Boss with the monsters' names, Event with the event's name, Shop, Rest site, Treasure, Boss chest, Neow, Combat
rewards for a save after a fight), the HP (`summary.hp_bar`) and the gold the save holds. The names: a bot run's from
its ``messages.ndjson`` (`summary.phases`), a Run Resumer run's from its run history file (``damage_taken``'s
``enemies``, ``event_choices``' ``event_name``, ``path_per_floor``), a run in progress's none (the room's class).
**A bot run that was itself resumed** holds in its own folder the saves of the run it was resumed from below its join
(launch copies them: `saves.inherit`, their labels stored), listed under a row naming that run that cannot be chosen.
**Floor 0
for every run:** a list with no save there ends with Neow's row, a new run of the seed (`neow_row`). Each row is a
launch's arguments (`Checkpoint.argv`): ``--resume RUN_DIR --floor N [--after-fight]`` for a bot run's or a Run Resumer
folder's save (`saves.pick` is the scripted form's choice, so the row is what that command plays), ``--resume-save
FILE`` for the current save, ``--seed SEED --ascension A`` (and ``--character silent`` for a run of hers) for Neow's row;
`sts_bridge.launch` parses them as it parses
its command line (the refusals, the RNG Fix mod's rule for a run recorded with it).

**The player's game folder** (`game_dirs`): the game's working directory, where it keeps ``saves/``, ``runs/`` and Run
Resumer's ``runresumer/`` (``Gdx.files.local``: SaveAndContinue, Metrics; Run Resumer's ``SaveTheSaves`` resolves its
folder against ``Gdx.files.getLocalStoragePath()``): the folder holding ``desktop-1.0.jar``, ``SlayTheSpire.app/
Contents/Resources`` on macOS and the game's folder on Windows and Linux (Steam's ``steamapps/common/SlayTheSpire``).
From ``game.json``'s ``game_jar`` (a release folder's, or ``SELFSTS_GAME_JSON``'s), and the install ``setup_game.py``
finds (`setup_game`: its ``steam_roots``, ``steam_libraries`` and ``find_game``: Steam's libraries on every system,
then GOG's and the app's usual places). The bridge's own game folder is never one (it is emptied at every launch).

**The terminal** (no dependency beyond the standard library): on Unix ``termios``/``tty`` cbreak mode (no echo, keys
as they come, Ctrl-C still interrupts), on Windows ``msvcrt`` (arrow keys as ``\\xe0``/``\\x00`` and a code) with the
console's virtual-terminal mode turned on through ``ctypes`` (``SetConsoleMode`` with
ENABLE_VIRTUAL_TERMINAL_PROCESSING) so that bold and colors work; the alternate screen while the lists show; all of it
restored on every exit (`UnixTerminal`, `WindowsTerminal`). Keys: up and down (or k and j), Home and End, Page Up and
Page Down, Enter, Esc (back; quits the first list), q (quits). A list longer than the terminal scrolls. **Without a
terminal** (stdin or stdout not one, ``TERM=dumb``, a Windows console without the mode) the lists are printed
numbered and a number is read from a line (`LineMenu`; an empty line or q quits, b goes back).
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import os
import re
import shutil
import sys
from dataclasses import dataclass
from datetime import datetime, tzinfo
from pathlib import Path
from typing import Callable, Optional

from . import gamedir, saves
from .ban import recorded, text
from .saves import CLASS_NAMES
from .summary import Span, _monsters, _paint, hp_bar, phases, use_color

# A folder name of the game's (``runs/``, Run Resumer's ``runresumer/`` and ``saves/[N_]CLASS/``): a class's, with
# a profile slot's ``N_`` (Metrics.gatherAllDataAndSave, SaveAndContinue.getPlayerSavePath).
_CLASS_DIR = re.compile(r"^(?:[1-9]_)?(IRONCLAD|THE_SILENT|DEFECT|WATCHER)$")
# The file the game reads a profile slot's run in progress from (no ``BETA``, no ``.backUp``: `saves` module docs).
_CURRENT = re.compile(r"^(?:[1-9]_)?(IRONCLAD|THE_SILENT|DEFECT|WATCHER)\.autosave$")
# A bridge run's folder name, ``<name>_<unix seconds>`` (launch).
_STAMP = re.compile(r"_(\d{9,})$")
# A run history whose victory reached this floor killed the Heart (Act 4: floor 55 at A0, 56 at A20, the run's end
# one later; an Act-3 victory ends by floor 52).
HEART_FLOOR = 55

SOURCES = {"bot": "[bot]", "runresumer": "[Run Resumer]", "current": "[your current run]"}
ROOMS = {"MonsterRoom": "Hallway", "MonsterRoomElite": "Elite", "MonsterRoomBoss": "Boss", "EventRoom": "Event",
         "ShopRoom": "Shop", "RestRoom": "Rest site", "TreasureRoom": "Treasure", "TreasureRoomBoss": "Boss chest",
         "NeowRoom": "Neow", "VictoryRoom": "Victory room", "TrueVictoryRoom": "True victory room", "EmptyRoom": "Empty room"}
FIGHT_ROOMS = ("MonsterRoom", "MonsterRoomElite", "MonsterRoomBoss")
# A run history's ``path_per_floor`` symbols for what a ``?`` room turned out to be (its fights: ``damage_taken``).
_TURNED = {"T": "a treasure", "$": "a shop"}

TITLE_RUNS = "Select a run to resume (↑/↓ j/k: move, Enter or →/l: open, Esc or q: quit):"
KEYS_SAVES = "↑/↓ j/k: move, Enter: play on from it, Esc or ←/h: back, q: quit"
# Under the saves of a run in progress that has no copies of its earlier floors (`save_notes`).
ONLY_CURRENT = "Only the current save is kept for this run. Runs played with the Run Resumer mod keep a save at every floor."
# What a menu returns instead of a row's index.
BACK, QUIT = "back", "quit"


class NothingToResume(ValueError):
    """No run anywhere the picker looks has a save the bot can play (the message says where it looked)."""


# ---- the runs -------------------------------------------------------------------------------------------------------
@dataclass
class Run:
    """A row of the first list."""

    source: str  # `SOURCES`' key
    path: Path  # bot: the run's folder; runresumer: its folder of saves; current: the save file
    when: float  # unix seconds
    cls: str  # the game's class name (``IRONCLAD``)
    floor: int
    act: Optional[int]
    seed: Optional[str]
    outcome: str = ""
    rng_fix: bool = False
    ban: tuple[str, ...] = ()  # a bot run's banned cards (`sts_bridge.ban`)
    resumed_from: Optional[int] = None  # a bot run that was itself resumed: the floor it started from
    history: Optional[Path] = None  # runresumer: the game's run history file, when there is one
    copies: Optional[Path] = None  # current: Run Resumer's copies of the run's floors (``saves/[N_]CLASS/``)
    ascension: Optional[int] = None  # (with the seed: a new run of it, `neow_row`)
    final_act: Optional[bool] = None


@dataclass
class Found:
    runs: list
    hidden: int  # runs found that the bot cannot play
    root: Path
    games: list  # the game folders looked in

    def notes(self) -> list[str]:
        return [f"Not listed: {self.hidden} run{'s' if self.hidden != 1 else ''} the bot cannot play (it plays "
                f"{saves.whose()} standard runs only)."] if self.hidden else []

    def nothing(self) -> str:
        """Where the picker looked and found nothing (paths as `shown` gives them: no home folder)."""
        where = ", ".join(shown([str(g)], self.root)[0] for g in self.games) or "no game folder found (game.json, Steam)"
        return (f"no run with a save the bot can play: none under {shown([str(self.root / 'runs/bridge')], self.root)[0]} "
                f"(the bot's runs keep their saves from 2026-12-09 on), and no Run Resumer run or run in progress in "
                f"{where}" + (f" ({self.hidden} the bot cannot play)" if self.hidden else ""))


def _json(path: Path) -> Optional[dict]:
    try:
        v = json.loads(Path(path).read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return None
    return v if isinstance(v, dict) else None


def bot_outcome(result: Optional[dict]) -> str:
    """A bot run's outcome in a few words, from its ``result.json`` (None: not written yet)."""
    if result is None:
        return "in progress"
    if result.get("heart_killed"):
        return "Heart killed"
    outcome = result.get("outcome")
    if outcome == "DEATH":
        return f"died on floor {result.get('floor')}"
    if outcome == "VICTORY":
        return "won"
    if outcome == "ACT_END":
        return "Act 1 done"
    return "stopped"


def history_outcome(data: Optional[dict]) -> str:
    """A run's outcome from the game's run history file (Metrics: ``victory``, ``floor_reached``, ``killed_by``), or
    "". A loss without ``killed_by`` "ended": the game writes none for a run abandoned outside a fight, a death in an
    event (AbstractPlayer's death screen with no monsters) or the Act 3 ending without the keys (SpireHeart)."""
    if not data:
        return ""
    floor = data.get("floor_reached")
    if data.get("victory"):
        return "Heart killed" if isinstance(floor, int) and floor >= HEART_FLOOR else "won"
    return f"{'died' if data.get('killed_by') else 'ended'} on floor {floor}"


def bot_runs(root: Path) -> tuple[list[Run], int]:
    """The bot's runs with checkpoints under ``root/runs/bridge`` (module docs), and how many the bot cannot play."""
    out, hidden = [], 0
    for index in sorted((Path(root) / "runs/bridge").glob(f"*/saves/{saves.INDEX}")):
        run = index.parent.parent
        try:
            entries = [e for e in saves.index(run) if isinstance(e, dict) and isinstance(e.get("floor"), int)]
        except ValueError:
            continue
        if not entries:
            continue
        last = max(reversed(entries), key=lambda e: e["floor"])  # (the last of the highest floor's)
        cls = last.get("class") or saves.character({}, last.get("source"))
        if cls not in saves.resumable():
            hidden += 1
            continue
        m = _STAMP.search(run.name)
        when = int(m.group(1)) if m else index.stat().st_mtime
        job = _json(run / "job.json") or {}
        resumed = job.get("resume") if isinstance(job.get("resume"), dict) else None
        out.append(Run("bot", run, when, cls, last["floor"], last.get("act"), last.get("seed"),
                       bot_outcome(_json(run / "result.json")), rng_fix=job.get("rng_fix") is True, ban=tuple(recorded(job)),
                       resumed_from=resumed.get("floor") if resumed else None, ascension=_int(last.get("ascension")),
                       final_act=last["final_act"] if isinstance(last.get("final_act"), bool) else None))
    return out, hidden


def _facts(path: Path, name: str) -> tuple[Optional[dict], Optional[str]]:
    """A save file's `saves.facts` and `saves.refusal` (its name the one its class is read from); (None, why) when it
    does not read."""
    try:
        _, save = saves.read(path)
        return saves.facts(save, name), saves.refusal(save, name)
    except (OSError, ValueError, KeyError, TypeError) as e:
        return None, str(e)


def runresumer_runs(game: Path) -> tuple[list[Run], int]:
    """Run Resumer's runs in the game folder ``game`` (module docs), and how many the bot cannot play."""
    out, hidden = [], 0
    for folder in sorted((Path(game) / "runresumer").glob("*/*")):
        if not folder.name.isdigit() or not folder.is_dir():
            continue
        floors = saves.runresumer_floors(folder)
        if not floors:
            continue
        m = _CLASS_DIR.match(folder.parent.name)
        if not m or m.group(1) not in saves.resumable():
            hidden += 1
            continue
        f, refused = _facts(folder / str(floors[-1]), saves.runresumer_source(folder))
        if f is None or refused:
            hidden += 1
            continue
        history = run_history(folder)
        out.append(Run("runresumer", folder, int(folder.name), m.group(1), f["floor"], f["act"], f["seed"],
                       history_outcome(_json(history) if history else None), history=history,
                       ascension=f["ascension"], final_act=f["final_act"]))
    return out, hidden


def current_runs(game: Path) -> tuple[list[Run], int]:
    """The player's runs in progress in the game folder ``game`` (module docs), and how many the bot cannot play."""
    out, hidden = [], 0
    try:
        files = sorted(p for p in (Path(game) / "saves").iterdir() if _CURRENT.match(p.name) and p.is_file())
    except OSError:
        return out, hidden
    for p in files:
        f, refused = _facts(p, p.name)
        if f is None or refused:
            hidden += 1
            continue
        out.append(Run("current", p, p.stat().st_mtime, f["class"], f["floor"], f["act"], f["seed"], "in progress",
                       copies=saves.copies_beside(p), ascension=f["ascension"], final_act=f["final_act"]))
    return out, hidden


def setup_game(root: Path):
    """``setup_game.py`` (the release's own, at a release folder's root; ``tools/release/files/`` in a checkout) as a
    module, for its Steam and install detection; None without it."""
    for path in (Path(root) / "setup_game.py", Path(root) / "tools/release/files/setup_game.py"):
        if path.is_file():
            spec = importlib.util.spec_from_file_location("_selfsts_setup_game", path)
            mod = importlib.util.module_from_spec(spec)
            try:
                spec.loader.exec_module(mod)
            except Exception:  # noqa: BLE001 - no detection rather than no picker
                return None
            return mod
    return None


def game_dirs(root: Optional[Path] = None, environ: Optional[dict] = None, home: Optional[Path] = None,
              libraries: Optional[list] = None) -> list[Path]:
    """The player's game folders (module docs): ``game.json``'s game's (``SELFSTS_GAME_JSON``'s, else ``root``'s), then
    the install `setup_game` finds (``libraries``: Steam's, found under ``home`` when not given). Each once."""
    root = gamedir.repo_root() if root is None else Path(root)
    environ = os.environ if environ is None else environ
    found = []
    named = environ.get("SELFSTS_GAME_JSON") or (root / gamedir.GAME_JSON if (root / gamedir.GAME_JSON).exists() else None)
    if named:
        try:
            found.append(gamedir.read_game_json(Path(named)).game_jar.parent)
        except SystemExit:
            pass
    sg = setup_game(root)
    if sg is not None:
        try:
            libs = sg.steam_libraries(sg.steam_roots(home, environ)) if libraries is None else libraries
            game = sg.find_game(libs, home, environ)
        except OSError:
            game = None
        if game is not None:
            found.append(Path(game))
    out, seen = [], set()
    for g in found:
        key = os.path.normcase(os.path.realpath(g))
        if key not in seen and g.is_dir():
            seen.add(key)
            out.append(g)
    return out


def find_runs(root: Optional[Path] = None, games: Optional[list] = None) -> Found:
    """Every run the picker lists (module docs), most recent first; ``games`` the game folders (default `game_dirs`)."""
    root = gamedir.repo_root() if root is None else Path(root)
    games = game_dirs(root) if games is None else [Path(g) for g in games]
    runs, hidden = bot_runs(root)
    for g in games:
        for source in (runresumer_runs, current_runs):
            got, h = source(g)
            runs += got
            hidden += h
    runs.sort(key=lambda r: r.when, reverse=True)
    return Found(runs, hidden, root, games)


# ---- a run's saves --------------------------------------------------------------------------------------------------
@dataclass
class Checkpoint:
    """A row of the second list: a save (or Neow's new run of the seed, `neow_row`), and the launch's arguments."""

    floor: int
    act: Optional[int]
    label: str
    hp: Optional[tuple]
    argv: list
    note: str = ""
    gold: Optional[int] = None


@dataclass
class Separator:
    """A row of the second list that is no save (not selectable): where a resumed run's own saves end and those it
    inherited from the run it was resumed from begin (their index entries' ``from``: `saves.inherit`)."""

    text: str


def _messages(path: Path):
    """A bridge run's ``messages.ndjson`` records, a line that does not read skipped (a run still writing it)."""
    try:
        with open(path, encoding="utf-8") as f:
            for line in f:
                try:
                    yield json.loads(line)
                except ValueError:
                    continue
    except OSError:
        return


def bot_names(run: Path) -> dict[int, dict]:
    """What each floor of a bot run held, from its messages (`summary.phases`): ``monsters`` (the first fight's, as the
    run table names them), ``event`` (the event's name), ``then`` (what a ``?`` room turned out to be when no event)."""
    out: dict[int, dict] = {}
    for p in phases(_messages(Path(run) / "messages.ndjson")):
        d = out.setdefault(p.floor, {})
        if p.kind == "combat" and p.monsters:
            d.setdefault("monsters", _monsters(p.monsters))
        elif p.kind == "event" and p.event_name:
            d.setdefault("event", p.event_name)
        elif p.kind in ("chest", "shop"):
            d.setdefault("then", "a treasure" if p.kind == "chest" else "a shop")
    return out


def history_names(data: Optional[dict]) -> dict[int, dict]:
    """What each floor held by the game's run history (Metrics): ``damage_taken``'s ``enemies`` (the encounter), the
    ``event_choices``' ``event_name``, a ``?`` room's turn by ``path_per_floor`` (a floor's symbol at index floor - 1)."""
    out: dict[int, dict] = {}
    if not data:
        return out

    def floor_of(x) -> Optional[int]:
        try:
            return int(x.get("floor"))
        except (AttributeError, TypeError, ValueError):
            return None

    for d in data.get("damage_taken") or []:
        f = floor_of(d)
        if f is not None and d.get("enemies"):
            out.setdefault(f, {}).setdefault("monsters", str(d["enemies"]))
    for e in data.get("event_choices") or []:
        f = floor_of(e)
        if f is not None and e.get("event_name"):
            out.setdefault(f, {}).setdefault("event", str(e["event_name"]))
    for i, sym in enumerate(data.get("path_per_floor") or []):
        if sym in _TURNED:
            out.setdefault(i + 1, {}).setdefault("then", _TURNED[sym])
    return out


def room_label(room: str, kind: str, names: Optional[dict] = None) -> str:
    """A save's row: the room it stands at and what the run met there (``names``: `bot_names`' or `history_names`'
    entry for its floor)."""
    names = names or {}
    if kind == "after_fight":
        return "Combat rewards"
    if kind == "after_neow":
        return "Neow, after its choice"
    if room == "NeowRoom":
        return "Neow, the run's start"
    word = ROOMS.get(room, room)
    if room in FIGHT_ROOMS:
        return f"{word}: {names['monsters']}" if names.get("monsters") else word
    if room == "EventRoom":
        if names.get("event"):
            return f"Event: {names['event']}"
        if names.get("monsters"):
            return f"Event: a fight, {names['monsters']}"
        if names.get("then"):
            return f"Event: {names['then']}"
    return word


def _hp(hp) -> Optional[tuple]:
    if isinstance(hp, (list, tuple)) and len(hp) == 2 and all(isinstance(x, int) for x in hp):
        return int(hp[0]), int(hp[1])
    return None


def _int(x) -> Optional[int]:
    return x if isinstance(x, int) and not isinstance(x, bool) else None


def run_history(folder: Path) -> Optional[Path]:
    """The game's run history file of a Run Resumer folder ``<game>/runresumer/[N_]CLASS/<timestamp>``:
    ``<game>/runs/[N_]CLASS/<timestamp>.run`` (module docs), when there is one; none for the copies of the run in
    progress (``saves/[N_]CLASS/``: the game writes the file at the run's end)."""
    folder = Path(folder)
    if folder.parent.name == "saves":
        return None
    path = folder.parent.parent.parent / "runs" / folder.parent.name / f"{folder.name}.run"
    return path if path.is_file() else None


def labeler(source: Path) -> Callable[[dict], str]:
    """The room's label of a checkpoint entry of the run ``source`` (`room_label`; a stored ``label`` first): a bot
    run's names from its messages (`bot_names`), a Run Resumer folder's from its run history (`history_names`), read
    once, when first needed. `saves.inherit` stores it with the entries a resumed run inherits, whose own messages
    never saw those floors."""
    source = Path(source)
    names: dict = {}

    def label(entry: dict) -> str:
        if entry.get("label"):
            return str(entry["label"])
        if "got" not in names:
            if (source / "saves" / saves.INDEX).exists():
                names["got"] = bot_names(source)
            else:
                history = run_history(source)
                names["got"] = history_names(_json(history) if history else None)
        return room_label(str(entry.get("room") or "?"), entry.get("kind") or "enter", names["got"].get(entry.get("floor")))

    return label


def origin_text(origin: str, tz: Optional[tzinfo] = None) -> str:
    """An inherited entry's ``from`` as a separator names it: a bot run's folder with its time, Run Resumer's run by
    its time."""
    parts = str(origin).split("/")
    if parts[0] == "runresumer" and parts[-1].isdigit():
        return f"Run Resumer's run of {when_text(int(parts[-1]), tz)}"
    if parts[0] == "saves":
        return "your run in progress (Run Resumer's copies)"
    m = _STAMP.search(str(origin))
    return str(origin) + (f", {when_text(int(m.group(1)), tz)}" if m else "")


def bot_rows(run_dir: Path, tz: Optional[tzinfo] = None) -> list:
    """A bot run's saves, descending (for each floor `saves.pick`'s choices, the save after its fight above its room's
    entry: what ``--resume RUN_DIR --floor N [--after-fight]`` plays), named by their stored labels, else by the run's
    messages (`labeler`); where its own saves end and inherited ones begin (their ``from``), a `Separator`."""
    entries = [e for e in saves.index(run_dir) if isinstance(e, dict) and isinstance(e.get("floor"), int)]
    label = labeler(run_dir)
    out: list = []
    origin = None
    for floor in sorted({e["floor"] for e in entries}, reverse=True):
        for after in (True, False):
            e = saves.pick(entries, floor, after)
            if e is None:
                continue
            if e.get("from") and e.get("from") != origin:
                out.append(Separator(f"earlier floors: from {origin_text(e['from'], tz)}"))
            origin = e.get("from") or None
            out.append(Checkpoint(floor, e.get("act"), label(e), _hp(e.get("hp")),
                                  ["--resume", str(run_dir), "--floor", str(floor), *(["--after-fight"] if after else [])],
                                  gold=_int(e.get("gold"))))
    return out


def rr_rows(folder: Path, names: dict, seed: Optional[str] = None) -> list[Checkpoint]:
    """Run Resumer's saves in ``folder`` (`saves.runresumer_floors`: room entries), descending (``seed``: only that
    seed's)."""
    out = []
    source = saves.runresumer_source(folder)
    for floor in reversed(saves.runresumer_floors(folder)):
        f, _ = _facts(folder / str(floor), source)
        if f is None or seed is not None and f["seed"] != seed:
            continue
        out.append(Checkpoint(floor, f["act"], room_label(f["room"], f["kind"], names.get(floor)), _hp(f["hp"]),
                              ["--resume", str(folder), "--floor", str(floor)], gold=_int(f["gold"])))
    return out


def neow_row(seed: Optional[str], ascension: Optional[int], final_act: Optional[bool], rng_fix: bool,
             ban: tuple[str, ...] = (), cls: str = "IRONCLAD") -> Optional[Checkpoint]:
    """Floor 0 for a run whose list has no save there: a new run of its seed at its ascension with its class (``cls``:
    ``--character`` for any but the Ironclad; ``--act3-only`` when it
    played without the final act, ``--rng-fix`` when it played with the mod, ``--ban`` its banned cards), not a resume;
    None when the seed or the ascension is not known."""
    if not seed or _int(ascension) is None:
        return None
    return Checkpoint(0, 1, "Neow: a new run of this seed", None,
                      ["--seed", seed, "--ascension", str(ascension),
                       *(["--character", saves.CLASSES[cls]] if cls != "IRONCLAD" else []), *(["--act3-only"] if final_act is False else []),
                       *(["--rng-fix"] if rng_fix else []), *(["--ban", text(list(ban))] if ban else [])])


def current_checkpoints(run: Run) -> list[Checkpoint]:
    """The current save, then Run Resumer's copies of the run's earlier floors (the same seed's; not one holding the
    current save's bytes)."""
    f, _ = _facts(run.path, run.path.name)
    if f is None:
        raise ValueError(f"{run.path}: no longer a save the bot can play")
    out = [Checkpoint(f["floor"], f["act"], room_label(f["room"], f["kind"]), _hp(f["hp"]), ["--resume-save", str(run.path)],
                      "your save now", _int(f["gold"]))]
    if run.copies is not None:
        raw = run.path.read_bytes()
        last = f["floor"] + (1 if f["kind"] == "after_fight" else 0)  # (this run's past: what `saves.inherit` takes)
        for c in rr_rows(run.copies, {}, seed=f["seed"]):
            if c.floor < last and (run.copies / str(c.floor)).read_bytes() != raw:
                out.append(c)
    return out


def checkpoints(run: Run, tz: Optional[tzinfo] = None) -> list:
    """The second list's rows for ``run`` (module docs; `Checkpoint`s and `Separator`s): its saves (a bot run's own and
    those it inherited, all in its own folder: `saves.inherit`), and when none of them is at floor 0 a last row for a
    new run of the seed (`neow_row`). ValueError when its saves no longer read."""
    if run.source == "bot":
        rows = bot_rows(run.path, tz)
    elif run.source == "runresumer":
        rows = rr_rows(run.path, history_names(_json(run.history) if run.history else None))
    else:
        rows = current_checkpoints(run)
    if not any(isinstance(r, Checkpoint) and r.floor == 0 for r in rows):
        neow = neow_row(run.seed, run.ascension, run.final_act, run.rng_fix, run.ban, run.cls)
        if neow is not None:
            rows.append(neow)
    return rows


# ---- the rows' text -------------------------------------------------------------------------------------------------
def when_text(ts: float, tz: Optional[tzinfo] = None) -> str:
    """``2026-12-09 02:41 PM``: the computer's local time (``tz`` for the tests), 12-hour with AM/PM."""
    d = datetime.fromtimestamp(ts, tz) if tz is not None else datetime.fromtimestamp(ts)
    return f"{d:%Y-%m-%d} {d.hour % 12 or 12:02d}:{d:%M} {'AM' if d.hour < 12 else 'PM'}"


def floor_text(floor: int, act: Optional[int]) -> str:
    return f"Floor {floor}" + (f" (Act {act})" if act else "")


_OUTCOME_STYLES = {"Heart killed": "bold green", "won": "green", "in progress": "yellow", "stopped": "dim",
                   "Act 1 done": "dim"}


def run_row(run: Run, tz: Optional[tzinfo] = None) -> list[Span]:
    """A run's row of the first list (what a narrow terminal cuts first last: a bot run's folder name, dim)."""
    out: list[Span] = [(when_text(run.when, tz), ""), ("  ", ""), (f"{CLASS_NAMES.get(run.cls, run.cls):<8}", ""),
                       ("  ", ""), (f"{floor_text(run.floor, run.act):<16}", ""), ("  ", ""),
                       (f"seed {run.seed or '?':<13}", ""), ("  ", ""), (SOURCES[run.source], "cyan")]
    if run.resumed_from is not None:
        out += [(" ", ""), (f"(resumed from floor {run.resumed_from})", "dim")]
    if run.outcome:
        out += [(" ", ""), (run.outcome, _OUTCOME_STYLES.get(run.outcome, "red"))]
    if run.rng_fix:
        out += [("  ", ""), ("RNG Fix", "magenta")]
    if run.ban:
        out += [("  ", ""), ("cards banned", "magenta")]
    if run.source == "bot":
        out += [("  ", ""), (run.path.name, "dim")]
    return out


def run_title(run: Run, tz: Optional[tzinfo] = None) -> str:
    """The second list's first line: the run chosen (a bot run's folder; a run in progress: the save's file name)."""
    return (f"{CLASS_NAMES.get(run.cls, run.cls)}, {when_text(run.when, tz)}, seed {run.seed or '?'} {SOURCES[run.source]}"
            + (f" (resumed from floor {run.resumed_from})" if run.resumed_from is not None else "")
            + (f" {run.outcome}" if run.outcome else "") + (" RNG Fix" if run.rng_fix else "")
            + (" cards banned" if run.ban else "")
            + (f" ({run.path.name})" if run.source == "bot" else "")
            + (f" (saves/{run.path.name})" if run.source == "current" else ""))


HP_COLUMN = 10 + 2 + 7  # (the bar, a gap, "156/168")


def checkpoint_rows(items: list, width: int = 100) -> tuple[list[Span], list[list[Span]], list[bool]]:
    """The second list's header (``Floor``, ``Room``, ``HP``, ``Gold``, as the run table's), its rows (a save: its
    floor, the room's label padded to the longest that fits ``width``, the HP bar and numbers, the gold; a
    `Separator`: its text, dim) and which rows can be chosen."""
    cps = [c for c in items if isinstance(c, Checkpoint)]
    fixed = 3 + 16 + 2 + 2 + HP_COLUMN + 2 + 4  # (the pointer, the floor, gaps, HP, the gold)
    room = max(8, min(max((len(c.label) for c in cps), default=8), width - fixed))
    header: list[Span] = [(f"{'Floor':<16}  {'Room':<{room}}  {'HP':<{HP_COLUMN}}  {'Gold':>4}", "bold")]
    rows, selectable = [], []
    for c in items:
        if isinstance(c, Separator):
            rows.append([(f"── {c.text} ──", "dim")])
            selectable.append(False)
            continue
        label = c.label if len(c.label) <= room else c.label[: room - 1] + "…"
        row: list[Span] = [(f"{floor_text(c.floor, c.act):<16}", ""), ("  ", ""), (f"{label:<{room}}", ""), ("  ", "")]
        if c.hp is not None:
            row += [*hp_bar(*c.hp), (f"  {f'{c.hp[0]}/{c.hp[1]}':<7}", "")]
        else:
            row += [(" " * HP_COLUMN, "")]
        row += [("  ", ""), (f"{c.gold:>4}" if c.gold is not None else "    ", "yellow")]
        if c.note:
            row += [("  ", ""), (f"({c.note})", "dim")]
        rows.append(row)
        selectable.append(True)
    return header, rows, selectable


def plain(spans: list[Span]) -> str:
    return "".join(t for t, _ in spans)


def fit(spans: list[Span], width: int) -> list[Span]:
    """``spans`` cut to ``width`` characters (an ellipsis where cut)."""
    out, n = [], 0
    for text, style in spans:
        if n + len(text) > width:
            if width - n > 0:
                out.append((text[: max(0, width - n - 1)] + "…", style))
            return out
        out.append((text, style))
        n += len(text)
    return out


def paint(spans: list[Span], color: bool, bold: bool = False) -> str:
    if not color:
        return plain(spans)
    return "".join(_paint(t, " ".join(x for x in (s, "bold" if bold else "") if x), True) for t, s in spans)


def shown(argv: list[str], root: Optional[Path] = None) -> list[str]:
    """``argv`` as launch prints it (its terminal is on streams: no home folder): a path under ``root`` (the checkout's)
    relative to it, as ``./play`` reads it from there; under the home folder from ``~``; any other by its last three
    parts after ``…``."""
    root = (gamedir.repo_root() if root is None else Path(root)).absolute()
    home = Path.home().absolute()
    out = []
    for a in argv:
        p = Path(a)
        if p.is_absolute():
            if p == root or root in p.parents:
                a = p.relative_to(root).as_posix()
            elif home in p.parents:
                a = "~/" + p.relative_to(home).as_posix()
            else:
                a = "…/" + "/".join(p.parts[-3:])
        out.append(a)
    return out


def tidy_text(text: str, root: Optional[Path] = None) -> str:
    """A message (an error's) as the terminal shows it: the root's path cut (paths under it relative), the home
    folder's as ``~`` (`shown`'s rule for paths inside a text)."""
    root = (gamedir.repo_root() if root is None else Path(root)).absolute()
    for prefix, to in ((str(root) + os.sep, ""), (str(root), "."), (str(Path.home().absolute()), "~")):
        text = text.replace(prefix, to)
    return text


def command_line(argv: list[str]) -> str:
    """``argv`` as one line a shell (cmd.exe on Windows) reads back (`shown`'s ``…`` and ``~`` left unquoted)."""
    if gamedir.windows():
        import subprocess

        return subprocess.list2cmdline(argv)
    import shlex

    def word(a: str) -> str:
        if re.fullmatch(r"[\w@%+=:,./…~-]+", a):
            return a
        if a.startswith("~/"):  # (the shell's ~ outside the quotes)
            return "~/" + shlex.quote(a[2:])
        return shlex.quote(a)

    return " ".join(word(a) for a in argv)


# ---- the terminal ---------------------------------------------------------------------------------------------------
# The alternate screen and a hidden cursor while the lists show; the screen and the cursor given back after.
ENTER_SCREEN, LEAVE_SCREEN = "\x1b[?1049h\x1b[?25l", "\x1b[?25h\x1b[?1049l"
# Unix: an escape's sequence (CSI ``ESC [``, SS3 ``ESC O``) to a key's name; the rest of what follows an escape waited
# for this long (a lone Esc has nothing after it).
ESC_WAIT = 0.05
SEQUENCES = {"[A": "up", "OA": "up", "[B": "down", "OB": "down", "[C": "right", "OC": "right", "[D": "left", "OD": "left",
             "[H": "home", "OH": "home", "[1~": "home", "[7~": "home", "[F": "end", "OF": "end", "[4~": "end", "[8~": "end",
             "[5~": "pgup", "[6~": "pgdn"}
# A key reader's answer when no key came within `TICK_WAIT` seconds: the menu looks at the terminal's size again (a
# terminal resized while the lists show is redrawn at once, on every system, without a signal handler).
TICK, TICK_WAIT = "tick", 0.15
# Windows: ``msvcrt.getwch``'s code after a ``\x00`` or ``\xe0`` prefix to a key's name.
WINDOWS_CODES = {"H": "up", "P": "down", "M": "right", "K": "left", "G": "home", "O": "end", "I": "pgup", "Q": "pgdn"}
STD_OUTPUT_HANDLE = -11
ENABLE_VIRTUAL_TERMINAL_PROCESSING = 0x0004


def unix_key(read1: Callable[[], str], ready: Callable[[float], bool]) -> str:
    """One key from a terminal in cbreak mode: ``read1`` a character, ``ready(t)`` whether another comes within t
    seconds. Names: ``up``, ``down``, ``left``, ``right``, ``home``, ``end``, ``pgup``, ``pgdn``, ``enter``, ``esc``; any
    other character as itself; an unknown sequence ""."""
    c = read1()
    if c in ("\r", "\n"):
        return "enter"
    if c == "\x03":
        raise KeyboardInterrupt
    if c != "\x1b":
        return c
    if not ready(ESC_WAIT):
        return "esc"
    lead = read1()
    if lead not in ("[", "O"):
        return "esc"  # (Alt and a key)
    seq = lead
    while ready(ESC_WAIT):
        ch = read1()
        seq += ch
        if "@" <= ch <= "~":
            break
    return SEQUENCES.get(seq, "")


def windows_key(getwch: Callable[[], str], kbhit: Optional[Callable[[], bool]] = None, sleep=None,
                wait: float = TICK_WAIT) -> str:
    """One key from Windows' console (``msvcrt.getwch``), named as `unix_key` names them; with ``kbhit``
    (``msvcrt.kbhit``) `TICK` when none comes within ``wait`` seconds (polled every 0.02 s)."""
    if kbhit is not None:
        import time

        sleep = sleep or time.sleep
        waited = 0.0
        while not kbhit():
            if waited >= wait:
                return TICK
            sleep(0.02)
            waited += 0.02
    c = getwch()
    if c in ("\x00", "\xe0"):
        return WINDOWS_CODES.get(getwch(), "")
    if c in ("\r", "\n"):
        return "enter"
    if c == "\x1b":
        return "esc"
    if c == "\x03":
        raise KeyboardInterrupt
    return c


class UnixTerminal:
    """A Unix terminal for the lists (module docs): ``fd`` (stdin's) in cbreak mode and the alternate screen on ``out``
    while inside; the terminal's own settings put back on every exit (keys typed meanwhile dropped), after Ctrl-C and
    after SIGTERM or SIGHUP too (while inside, they exit, 128 + the signal, through the restore; the old handlers back
    after). ``termios``/``tty`` injectable (tests)."""

    SIGNALS = ("SIGTERM", "SIGHUP")

    def __init__(self, fd: int, out, termios_mod=None, tty_mod=None):
        import termios
        import tty

        self.fd, self.out = fd, out
        self.termios, self.tty = termios_mod or termios, tty_mod or tty
        self.saved = None
        self.handlers: dict = {}

    def key(self) -> str:
        import select

        def read1() -> str:
            b = os.read(self.fd, 1)
            if not b:
                raise EOFError
            return b.decode("latin-1")

        def ready(t: float) -> bool:
            return bool(select.select([self.fd], [], [], t)[0])

        if not ready(TICK_WAIT):
            return TICK
        return unix_key(read1, ready)

    def _hold_signals(self) -> None:
        import signal

        def leave(signum, frame):
            raise SystemExit(128 + signum)

        for name in self.SIGNALS:
            sig = getattr(signal, name, None)
            if sig is None:
                continue
            try:
                self.handlers[sig] = signal.signal(sig, leave)
            except (ValueError, OSError):  # (not the main thread)
                pass

    def _release_signals(self) -> None:
        import signal

        for sig, old in self.handlers.items():
            signal.signal(sig, old)
        self.handlers = {}

    def __enter__(self) -> Callable[[], str]:
        self.saved = self.termios.tcgetattr(self.fd)
        try:
            self._hold_signals()
            self.tty.setcbreak(self.fd)
            self.out.write(ENTER_SCREEN)
            self.out.flush()
        except BaseException:
            self.termios.tcsetattr(self.fd, self.termios.TCSAFLUSH, self.saved)
            self._release_signals()
            raise
        return self.key

    def __exit__(self, *exc) -> None:
        try:
            self.out.write(LEAVE_SCREEN)
            self.out.flush()
        finally:
            try:
                self.termios.tcsetattr(self.fd, self.termios.TCSAFLUSH, self.saved)
            finally:
                self._release_signals()


def _kernel32():
    import ctypes

    k = ctypes.WinDLL("kernel32", use_last_error=True)
    k.GetStdHandle.restype = ctypes.c_void_p
    k.GetStdHandle.argtypes = [ctypes.c_long]
    k.GetConsoleMode.argtypes = [ctypes.c_void_p, ctypes.POINTER(ctypes.c_uint32)]
    k.SetConsoleMode.argtypes = [ctypes.c_void_p, ctypes.c_uint32]
    return k


def enable_vt(kernel32=None) -> Optional[Callable[[], None]]:
    """Windows' console with ENABLE_VIRTUAL_TERMINAL_PROCESSING on (its escape sequences: the alternate screen, bold,
    colors): the call that puts the console's mode back, or None when the console has no such mode (an old console, no
    console)."""
    import ctypes

    k = _kernel32() if kernel32 is None else kernel32
    handle = k.GetStdHandle(STD_OUTPUT_HANDLE)
    mode = ctypes.c_uint32()
    if not k.GetConsoleMode(handle, ctypes.byref(mode)):
        return None
    old = mode.value
    if not old & ENABLE_VIRTUAL_TERMINAL_PROCESSING and not k.SetConsoleMode(handle, old | ENABLE_VIRTUAL_TERMINAL_PROCESSING):
        return None
    return lambda: k.SetConsoleMode(handle, old)


class WindowsTerminal:
    """Windows' console for the lists (module docs): the virtual-terminal mode and the alternate screen while inside,
    the console's mode put back on every exit; OSError on entry when the console has no such mode. ``msvcrt`` and
    kernel32 injectable (tests)."""

    def __init__(self, out, msvcrt_mod=None, kernel32=None):
        if msvcrt_mod is None:
            import msvcrt as msvcrt_mod
        self.out, self.msvcrt, self.kernel32 = out, msvcrt_mod, kernel32
        self.restore = None

    def __enter__(self) -> Callable[[], str]:
        self.restore = enable_vt(self.kernel32)
        if self.restore is None:
            raise OSError("the console has no virtual-terminal mode")
        try:
            self.out.write(ENTER_SCREEN)
            self.out.flush()
        except BaseException:
            self.restore()
            raise
        return lambda: windows_key(self.msvcrt.getwch, self.msvcrt.kbhit)

    def __exit__(self, *exc) -> None:
        try:
            self.out.write(LEAVE_SCREEN)
            self.out.flush()
        finally:
            self.restore()


# ---- the menus ------------------------------------------------------------------------------------------------------
def _step(selectable: list[bool], sel: int, d: int) -> int:
    """The next row that can be chosen from ``sel`` in direction ``d`` (``sel`` when there is none)."""
    i = sel + d
    while 0 <= i < len(selectable) and not selectable[i]:
        i += d
    return i if 0 <= i < len(selectable) else sel


def _near(selectable: list[bool], i: int, d: int) -> int:
    """Row ``i`` (clamped) if it can be chosen, else the next one in direction ``d``, else the next the other way."""
    i = max(0, min(i, len(selectable) - 1))
    if selectable[i]:
        return i
    j = _step(selectable, i, d)
    return j if j != i else _step(selectable, i, -d)


class KeyMenu:
    """The lists in a terminal (module docs): ``key()`` a key's name (`unix_key`), ``size()`` the terminal's
    (columns, lines). The frame is drawn from the screen's top, one line short of its height (a line written on the
    last would scroll it). A header stays above the rows; a row that cannot be chosen (a `Separator`) is passed over.
    A frame is drawn when what it shows changed: a key that moved the pointer, or the terminal's size, looked at again
    at every key and every `TICK` (a resize shows within `TICK_WAIT`; a shrink keeps the pointer's row in view)."""

    hints = True
    indent = 3  # (the pointer's columns)

    def __init__(self, key: Callable[[], str], out, size: Callable[[], tuple] | None = None, color: bool = True):
        self.key, self.out, self.color = key, out, color
        self.size = size or (lambda: tuple(shutil.get_terminal_size((100, 24))))

    def width(self) -> int:
        return self.size()[0]

    def frame(self, title: list[str], rows: list[list[Span]], notes: list[str], sel: int, top: int, visible: int,
              cols: int, header: Optional[list[Span]] = None) -> list[str]:
        width = max(10, cols - 1)
        lines = [paint(fit([(t, "bold")], width), self.color) for t in title] + [""]
        if header:
            lines.append(paint(fit([(" " * self.indent, "")] + header, width), self.color))
        if len(rows) > visible:
            lines.append(paint([(f"   ↑ {top} more" if top else "", "dim")], self.color))
        for i in range(top, min(len(rows), top + visible)):
            pointer = ">  " if i == sel else "   "
            lines.append(paint(fit([(pointer, "")] + rows[i], width), self.color, bold=i == sel))
        if len(rows) > visible:
            below = len(rows) - top - visible
            lines.append(paint([(f"   ↓ {below} more" if below > 0 else "", "dim")], self.color))
        lines += [""] + [paint(fit([(n, "dim")], width), self.color) for n in notes]
        return lines

    def menu(self, title: list[str], rows: list[list[Span]], notes: list[str] = (), start: int = 0,
             back: bool = False, header: Optional[list[Span]] = None, selectable: Optional[list[bool]] = None,
             forward: bool = False, layout: Optional[Callable[[int], tuple]] = None):
        """The chosen row's index, or `BACK` (Esc, and with ``back`` the left arrow or h), or `QUIT` (q). Enter chooses,
        and with ``forward`` the right arrow or l too. ``layout(columns)``: the header, the rows and which can be chosen
        for a terminal that wide, made again when its width changes (in place of ``rows``, ``header``, ``selectable``)."""
        laid = None
        if layout is not None:
            header, rows, selectable = layout(self.size()[0])
            laid = self.size()[0]
        selectable = list(selectable) if selectable is not None else [True] * len(rows)
        sel, top = _near(selectable, start, 1), 0
        drawn = None  # (the terminal's size, the pointer, the top row) of the last frame
        while True:
            cols, height = self.size()
            if layout is not None and cols != laid:
                header, rows, _ = layout(cols)
                laid = cols
            room = max(1, height - 1 - len(title) - 2 - len(notes) - (1 if header else 0))
            visible = room if len(rows) <= room else max(1, room - 2)
            lead = sel  # (the rows that cannot be chosen just above the pointer: shown with it)
            while lead > 0 and not selectable[lead - 1] and sel - (lead - 1) < visible:
                lead -= 1
            top = min(max(top, sel - visible + 1), lead)
            top = max(0, min(top, len(rows) - visible))
            if drawn != (cols, height, sel, top):
                self.out.write("\x1b[H" + "".join(line + "\x1b[K\n" for line in self.frame(
                    title, rows, list(notes), sel, top, visible, cols, header)) + "\x1b[J")
                self.out.flush()
                drawn = (cols, height, sel, top)
            try:
                k = self.key()
            except EOFError:  # (the terminal went away)
                return QUIT
            if k == TICK:
                continue
            if k in ("up", "k"):
                sel = _step(selectable, sel, -1)
            elif k in ("down", "j"):
                sel = _step(selectable, sel, 1)
            elif k == "home":
                sel = _near(selectable, 0, 1)
            elif k == "end":
                sel = _near(selectable, len(rows) - 1, -1)
            elif k == "pgup":
                sel = _near(selectable, sel - visible, -1)
            elif k == "pgdn":
                sel = _near(selectable, sel + visible, 1)
            elif (k == "enter" or forward and k in ("right", "l")) and rows:
                return sel
            elif k == "esc" or back and k in ("left", "h"):
                return BACK
            elif k in ("q", "Q"):
                return QUIT


class LineMenu:
    """The lists without a terminal (module docs): the rows that can be chosen numbered, a number read from a line of
    ``inp``."""

    hints = False
    indent = 6  # (a row's number)

    def __init__(self, inp, out):
        self.inp, self.out = inp, out

    def width(self) -> int:
        return 120

    def menu(self, title: list[str], rows: list[list[Span]], notes: list[str] = (), start: int = 0, back: bool = False,
             header: Optional[list[Span]] = None, selectable: Optional[list[bool]] = None, forward: bool = False,
             layout: Optional[Callable[[int], tuple]] = None):
        if layout is not None:
            header, rows, selectable = layout(self.width())
        selectable = list(selectable) if selectable is not None else [True] * len(rows)
        chosen = [i for i, ok in enumerate(selectable) if ok]
        lines, n = list(title), 0
        if header:
            lines.append(" " * self.indent + plain(header))
        for i, r in enumerate(rows):
            if selectable[i]:
                n += 1
                lines.append(f"{n:>4}  {plain(r)}")
            else:
                lines.append(" " * self.indent + plain(r))
        self.out.write("\n".join([*lines, *notes]) + "\n")
        while True:
            self.out.write(f"A number from 1 to {len(chosen)}{', b to go back' if back else ''}, or q to quit: ")
            self.out.flush()
            line = self.inp.readline()
            if not line:
                self.out.write("\n")
                return QUIT
            text = line.strip().lower()
            if text in ("", "q", "quit"):
                return QUIT
            if back and text in ("b", "back"):
                return BACK
            if text.isdigit() and 1 <= int(text) <= len(chosen):
                return chosen[int(text) - 1]
            self.out.write(f"{line.strip()!r} is not one of them\n")


def save_notes(run: Run, items: list) -> list[str]:
    """The lines under a run's saves: for the player's run in progress whose only save is the current one (no Run
    Resumer copies of its earlier floors), where more come from (`ONLY_CURRENT`)."""
    saved = [c for c in items if isinstance(c, Checkpoint) and c.argv[0] != "--seed"]
    return [ONLY_CURRENT] if run.source == "current" and len(saved) == 1 else []


def run_screens(found: Found, ui, tz: Optional[tzinfo] = None) -> Optional[list[str]]:
    """The two lists (module docs) on ``ui`` (`KeyMenu`, `LineMenu`): the chosen row's launch arguments, or None."""
    rows = [run_row(r, tz) for r in found.runs]
    sel, trouble = 0, []
    while True:
        i = ui.menu([TITLE_RUNS if ui.hints else "Select a run to resume:"], rows, [*trouble, *found.notes()], start=sel,
                    forward=True)
        if i in (BACK, QUIT):
            return None
        sel, run = i, found.runs[i]
        try:
            items = checkpoints(run, tz)
            if not any(isinstance(c, Checkpoint) for c in items):
                raise ValueError("no saves")
        except (OSError, ValueError) as e:
            trouble = [f"That run's saves do not read: {tidy_text(str(e), found.root)}"]
            continue
        trouble = []
        title = [run_title(run, tz), f"Select a save to play on from ({KEYS_SAVES}):" if ui.hints
                 else "Select a save to play on from:"]
        j = ui.menu(title, [], save_notes(run, items), back=True, layout=lambda width: checkpoint_rows(items, width - 1))
        if j == QUIT:
            return None
        if j == BACK:
            continue
        return items[j].argv


def choose(root: Optional[Path] = None, games: Optional[list] = None, stdin=None, stdout=None,
           environ: Optional[dict] = None, tz: Optional[tzinfo] = None) -> Optional[list[str]]:
    """The save a resumed run plays on from, chosen in the two lists (module docs): its launch arguments
    (``--resume RUN_DIR --floor N [--after-fight]`` or ``--resume-save FILE``; Neow's row a new run of the seed,
    ``--seed SEED --ascension A ...``), or None when the player quit. NothingToResume when there is nothing to choose."""
    found = find_runs(root, games)
    if not found.runs:
        raise NothingToResume(found.nothing())
    stdin, stdout = sys.stdin if stdin is None else stdin, sys.stdout if stdout is None else stdout
    environ = os.environ if environ is None else environ
    try:
        tty_both = stdin.isatty() and stdout.isatty()
    except (AttributeError, ValueError):
        tty_both = False
    term = None
    if tty_both and environ.get("TERM") != "dumb":
        try:
            term = WindowsTerminal(stdout) if gamedir.windows() else UnixTerminal(stdin.fileno(), stdout)
            key = term.__enter__()
        except Exception:  # noqa: BLE001 - no terminal to be had (no termios or msvcrt, no console mode): the lines
            term = None
    if term is None:
        return run_screens(found, LineMenu(stdin, stdout), tz)
    try:
        return run_screens(found, KeyMenu(key, stdout, color=use_color(stdout)), tz)
    finally:
        term.__exit__(None, None, None)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(prog="python -m sts_bridge.picker",
                                 description="A dry run of ./play --resume's lists: the launch's arguments printed, no "
                                             "game started.")
    ap.add_argument("--root", type=Path, default=None,
                    help="the checkout or release folder whose runs/bridge/ is listed (default this one)")
    ap.add_argument("--game-dir", type=Path, action="append", default=None,
                    help="a game folder to look in (the one holding saves/ and runs/; may be given more than once; "
                         "default: game.json's game and the Steam install setup_game.py finds)")
    args = ap.parse_args(argv)
    try:
        chosen = choose(root=args.root, games=args.game_dir)
    except NothingToResume as e:
        print(f"nothing to resume: {e}")
        return 2
    except KeyboardInterrupt:
        print()
        return 130
    if chosen is None:
        print("no save chosen")  # (launch's word and code for a quit)
        return 0
    print(command_line(["./play", *shown(chosen, args.root)]))
    return 0


if __name__ == "__main__":
    sys.exit(main())
