"""The game's own save file: read it, keep a copy of each one a bridge run writes, and put one back for a resumed run
(``launch --resume RUN_DIR --floor N``, ``launch --resume-save FILE``; notes/communication-mod-notes.md "Resuming a
run mid-way").

**The format** (J:saveAndContinue/SaveAndContinue.java ``save``, SaveFileObfuscator.java): a pretty-printed JSON object
(Gson, null members left out) of the run's state, written as base64 of its UTF-8 bytes XOR the key ``"key"``; the
game takes a text with a ``{`` in it as plain JSON (``isObfuscated``), and on a beta build it writes such a plain copy
beside the obfuscated one. `decode` reads both. The keys this module reads: ``seed`` (the long), ``ascension_level``
under ``is_ascension_mode``, ``floor_num``, ``act_num``, ``level_name``, ``is_final_act_on``, ``post_combat`` (the save
after a fight, with its reward screen), ``chose_neow_reward`` (after Neow's choice), ``current_room`` (the room's class: the
room being entered), ``current_health``, ``max_health``, ``gold``, ``relics``, ``cards`` and what makes a run no
standard one (``is_daily``, ``is_trial``, ``is_endless_mode``, ``custom_mods``). The ``name`` key is the profile's
player name: never copied into a record here.

**Where the game reads and writes it** (`save_name`): ``saves/[N_]CLASS.autosave`` under its working directory, ``N_``
for the profile slot N when it is not 0 (``getPlayerSavePath``); the bridge's pinned profile is slot 0
(data/profile/profile.json ``STSSaveSlots``), so a resumed run's save goes to ``saves/IRONCLAD.autosave``, the Silent's to
``saves/THE_SILENT.autosave`` (the only save there: Continue loads the first class's that has one). The game
writes it at a room's entry (``SaveHelper.saveIfAppropriate(ENTER_ROOM)``), after each fight (``AbstractRoom``'s
``POST_COMBAT``, the reward screen open) and after Neow's choice (``POST_NEOW``); a beta build (``Settings.isBeta``)
also writes the plain copy as ``...autosaveBETA``. Both the pinned jar and Steam's build of 2022 name it so (no
``BETA`` on the file the game reads); the ``BETA`` files on a player's disk are a beta branch's (2020). `Checkpoints`
watches every name the game can write (`is_save_name`) and each one's ``.backUp``, the save it replaced.
"""

from __future__ import annotations

import base64
import functools
import hashlib
import json
import re
import threading
import time
from pathlib import Path
from typing import Optional

KEY = b"key"  # SaveFileObfuscator's key

# The game's classes by their save names (``PlayerClass.name()``) and the env's names for them.
CLASSES = {"IRONCLAD": "ironclad", "THE_SILENT": "silent", "DEFECT": "defect", "WATCHER": "watcher"}
CLASS_NAMES = {"IRONCLAD": "Ironclad", "THE_SILENT": "Silent", "DEFECT": "Defect", "WATCHER": "Watcher"}
# The classes whose runs the bot plays on from a save: those the engine's state reader (which joins the loaded run) is
# tested on over whole runs (crates/sts-engine/tests/it/state_load.rs).
RESUMED = ("IRONCLAD", "THE_SILENT")

# The name the game reads for a class in profile slot 0 (`save_name`): the bridge's pinned profile's slot.
_SAVE_NAME = re.compile(r"^(?:(?P<slot>[1-9])_)?(?P<cls>IRONCLAD|THE_SILENT|DEFECT|WATCHER)\.autosave(?P<beta>BETA)?"
                        r"(?P<backup>\.backUp)?$")
# The game's backup of a save: the previous one, copied there before each write (helpers/File.java ``save``).
BACKUP = ".backUp"

# Each class's tells in a save that does not carry its class in its file name (`character`): its starter relic and
# its upgrade (Neow's boss swap can take the starter), its basic cards.
_RELICS = {"IRONCLAD": ("Burning Blood", "Black Blood"), "THE_SILENT": ("Ring of the Snake", "Ring of the Serpent"),
           "DEFECT": ("Cracked Core", "FrozenCore"), "WATCHER": ("PureWater", "HolyWater")}
_CARDS = {"IRONCLAD": ("Strike_R", "Defend_R", "Bash"), "THE_SILENT": ("Strike_G", "Defend_G", "Neutralize", "Survivor"),
          "DEFECT": ("Strike_B", "Defend_B", "Zap", "Dualcast"), "WATCHER": ("Strike_P", "Defend_P", "Eruption", "Vigilance")}

# A room's class (``current_room``'s last part) as a word in a checkpoint's file name.
ROOM_WORDS = {"MonsterRoom": "monster", "MonsterRoomElite": "elite", "MonsterRoomBoss": "boss", "EventRoom": "event",
              "RestRoom": "rest", "ShopRoom": "shop", "TreasureRoom": "treasure", "TreasureRoomBoss": "boss_chest",
              "NeowRoom": "neow", "VictoryRoom": "victory", "TrueVictoryRoom": "true_victory", "EmptyRoom": "empty"}

# The index of a run's checkpoints, in its ``saves/`` folder.
INDEX = "index.json"
# A checkpoint's `facts` its index entry keeps (beside its file, the name the game wrote it under, when, its sha256; an
# inherited one's ``inherited``, ``from`` and ``label``: `inherit`).
INDEX_FACTS = ("floor", "act", "kind", "room", "hp", "gold", "class", "ascension", "seed", "final_act")
# A save file modified within this many ns is read again even when its (size, mtime) stamp is unchanged (`Checkpoints._take`).
FRESH_NS = 2_500_000_000


def encode(save: dict) -> str:
    """A save as the game writes it (SaveFileObfuscator.encode of Gson's pretty JSON): for tests and tools."""
    data = json.dumps(save, indent=2).encode("utf-8")
    return base64.b64encode(bytes(b ^ KEY[i % len(KEY)] for i, b in enumerate(data))).decode("ascii")


def decode(raw: bytes | str) -> dict:
    """The save's JSON object from a file's bytes, obfuscated or plain (the game's own test: a text with a ``{`` is
    plain). ValueError when it is neither (a file cut short while the game writes it, or not a save at all)."""
    if isinstance(raw, str):
        raw = raw.encode("utf-8")
    if b"{" not in raw:
        try:
            raw = base64.b64decode(b"".join(raw.split()), validate=False)
        except ValueError as e:
            raise ValueError(f"not a save file (neither JSON nor the game's base64): {e}") from e
        raw = bytes(b ^ KEY[i % len(KEY)] for i, b in enumerate(raw))
    try:
        text = raw.decode("utf-8")
    except UnicodeDecodeError:
        text = raw.decode("latin-1")  # (Java's default charset on Windows writes the player's name so)
    try:
        save = json.loads(text)
    except ValueError as e:
        raise ValueError(f"not a save file (its JSON does not parse: {e})") from e
    if not isinstance(save, dict) or not isinstance(save.get("seed"), int) or "floor_num" not in save:
        raise ValueError("not a save file (no seed or floor_num)")
    return save


def content_digest(save: dict) -> str:
    """A save's content as `Checkpoints` tells saves apart: its decoded JSON, keys sorted."""
    return hashlib.sha256(json.dumps(save, sort_keys=True).encode("utf-8")).hexdigest()


def is_save_name(name: str, backups: bool = False) -> bool:
    """Whether ``name`` is one the game writes a run's save under (`_SAVE_NAME`); its ``.backUp`` (the previous save,
    `BACKUP`) too with ``backups``."""
    m = _SAVE_NAME.match(name)
    return m is not None and (backups or not m["backup"])


def save_name(cls: str = "IRONCLAD", slot: int = 0) -> str:
    """The file name the game reads a class's save under in profile ``slot`` (``getPlayerSavePath``)."""
    return f"{slot}_{cls}.autosave" if slot else f"{cls}.autosave"


def character(save: dict, filename: str | None = None) -> str | None:
    """The save's class (``IRONCLAD``, ...): from its file name when that is one the game writes, else from its relics
    (a starter or its upgrade), else from its basic cards; None when nothing tells."""
    m = _SAVE_NAME.match(Path(filename).name) if filename else None
    if m:
        return m["cls"]
    relics = set(save.get("relics") or [])
    hit = [c for c, rs in _RELICS.items() if relics & set(rs)]
    if len(hit) == 1:
        return hit[0]
    cards = {c.get("id") for c in save.get("cards") or [] if isinstance(c, dict)}
    hit = [c for c, ids in _CARDS.items() if cards & set(ids)]
    return hit[0] if len(hit) == 1 else None


@functools.lru_cache(maxsize=1)
def resumable() -> tuple[str, ...]:
    """The classes whose saves the bot plays on from: `RESUMED`, those a network plays (`sts_bridge.networks`: a release
    may leave a class out)."""
    from . import networks

    played = networks.load().default
    return tuple(c for c in RESUMED if CLASSES[c] in played)


def whose() -> str:
    """`resumable` in words: ``the Ironclad's and the Silent's``."""
    return " and ".join(f"the {CLASS_NAMES[c]}'s" for c in resumable())


def room_class(save: dict) -> str:
    """The room the save is at (``current_room``'s class name without its package)."""
    return str(save.get("current_room") or "?").rsplit(".", 1)[-1]


def kind(save: dict) -> str:
    """Which of the game's saves it is: ``after_fight`` (``post_combat``: the reward screen), ``after_neow`` (after Neow's
    choice: ``chose_neow_reward``, floor 0) or ``enter`` (a room's entry; at floor 0 the run's start, Neow's room)."""
    if save.get("post_combat"):
        return "after_fight"
    if save.get("chose_neow_reward"):
        return "after_neow"
    return "enter"


def facts(save: dict, filename: str | None = None) -> dict:
    """What the bridge reads of a save (module docs): its seed (the long and the game's string), class, ascension,
    floor, act, the final act, the kind of save, the room, HP and gold. Never the player's name."""
    from . import seeds

    seed = int(save["seed"])
    return {
        "seed": seeds.get_string(seed), "seed_long": seed, "class": character(save, filename),
        "ascension": int(save.get("ascension_level") or 0) if save.get("is_ascension_mode") else 0,
        "floor": int(save.get("floor_num") or 0), "act": int(save.get("act_num") or 1),
        "level": save.get("level_name"), "final_act": bool(save.get("is_final_act_on")), "kind": kind(save),
        # (Whether the door to Act 4 opens for the run as it stands: the three keys, the final act on.)
        "door": all(save.get(k) for k in ("is_final_act_on", "has_ruby_key", "has_emerald_key", "has_sapphire_key")),
        "room": room_class(save), "hp": [save.get("current_health"), save.get("max_health")], "gold": save.get("gold"),
    }


def refusal(save: dict, filename: str | None = None) -> str | None:
    """Why the bridge cannot play on from a save (a text), or None: not a class's the bot resumes (`resumable`), or a file
    name of one class on another's run (its starter relic says whose: no other class can come by it; the game would load
    the deck into the wrong character), or no standard run (a daily, a trial or seeded custom run, endless mode, custom
    modifiers: the engine plays standard runs), or a seed of 0 (no seed string)."""
    cls = character(save, filename)
    if cls is None:
        return ("the save does not say whose run it is (its file name is not CLASS.autosave, and neither its relics nor "
                "its cards tell)")
    if cls not in resumable():
        return f"the save is the {CLASS_NAMES[cls]}'s run: the bot resumes {whose()} runs only"
    held = set(save.get("relics") or [])
    owner = next((c for c, rs in _RELICS.items() if c != cls and held & set(rs)), None)
    if owner and not held & set(_RELICS[cls]):
        return (f"the save's name says the {CLASS_NAMES[cls]}'s run, but it holds the {CLASS_NAMES[owner]}'s starter relic: "
                f"was the file renamed? (the {CLASS_NAMES[owner]}'s is {save_name(owner)})")
    odd = [k for k in ("is_daily", "is_trial", "is_endless_mode") if save.get(k)]
    if save.get("custom_mods") or save.get("daily_mods"):
        odd.append("custom modifiers")
    if save.get("special_seed"):
        odd.append("a special (trial) seed")
    if odd:
        return f"the save is no standard run ({', '.join(odd)}): the engine plays standard runs only"
    if not int(save["seed"]):
        return "the save's seed is 0, which has no seed string"
    return None


def read(path: Path) -> tuple[bytes, dict]:
    """A save file's bytes and its JSON object (`decode`); ValueError (with the path) when it is no save."""
    raw = Path(path).read_bytes()
    try:
        return raw, decode(raw)
    except ValueError as e:
        raise ValueError(f"{path}: {e}") from e


def place(raw: bytes, game: Path, cls: str = "IRONCLAD") -> Path:
    """Puts a save's bytes where the game reads them in the bridge's game folder ``game`` (`save_name` of slot 0: the
    pinned profile's), as they are; returns the path. Run after `gamedir.prepare`, which empties ``saves/``."""
    target = Path(game) / "saves" / save_name(cls)
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_bytes(raw)
    return target


# ---- a run's checkpoints ------------------------------------------------------------------------------------------
def checkpoint_name(f: dict, taken: set[str]) -> str:
    """A checkpoint's file name from its `facts`: ``floor03_enter_monster.autosave``, ``floor03_after_fight_monster
    .autosave``, ``floor00_enter_neow.autosave`` (the run's start), ``floor00_after_neow.autosave``; a second save of the
    same floor and kind gets ``_2``, and so on."""
    room = ROOM_WORDS.get(f["room"], re.sub(r"[^a-z0-9]+", "_", f["room"].lower()).strip("_") or "room")
    stem = f"floor{f['floor']:02d}_{f['kind']}" + ("" if f["kind"] == "after_neow" else f"_{room}")
    name, n = f"{stem}.autosave", 1
    while name in taken:
        n += 1
        name = f"{stem}_{n}.autosave"
    return name


class Checkpoints:
    """Copies of the game's save, one each time the game writes a new one (module docs), into ``dest`` (a run's
    ``saves/``), with `INDEX`: one entry a copy, its file name, the name the game wrote it under, its `facts` and when.
    `poll` looks at every save name in ``source`` (the game folder's ``saves/``) by its size and modification time and
    copies a changed file once it decodes (the game writes it in place: a file read while it writes does not decode,
    and the next poll tries again); the same save under two names (a beta build's plain copy, the game's backup) is
    copied once. **Two saves within one poll** (the real game: a boss's post-combat save and the boss chest's room entry
    0.11 s apart): the game copies the save it replaces to ``NAME.backUp`` before it writes the new one (helpers/File.java
    ``save``), so each name's backup is watched too and taken first (the older save), and the polls are fast (``every``
    0.02 s). A copy that fails to be written is tried again at the next poll; a save whose facts cannot be read is
    counted in ``errors`` and left. `start` polls on a thread of its own every ``every`` seconds until `stop`, which
    polls a last time. ``inherited``: a resumed run's entries `inherit` copied into ``dest`` first, the index's head
    (their saves never copied again, their file names taken)."""

    def __init__(self, source: Path, dest: Path, every: float = 0.02, clock=time.monotonic, inherited=()):
        self.source, self.dest, self.every, self.clock = Path(source), Path(dest), every, clock
        self.t0 = clock()
        self.seen: dict[str, tuple[int, int]] = {}  # name -> (size, mtime_ns) last decoded
        self.copied: set[str] = set()  # digests of the saves copied (their decoded JSON)
        self.entries: list[dict] = [dict(e) for e in inherited]
        for e in self.entries:
            try:
                self.copied.add(content_digest(decode((self.dest / e["file"]).read_bytes())))
            except (OSError, ValueError, KeyError):
                pass
        self._stop = threading.Event()
        self._thread: threading.Thread | None = None
        self.errors = 0

    def poll(self) -> list[dict]:
        """One look at the game's saves; the entries of the copies made (the index rewritten when there are any)."""
        made: list[dict] = []
        try:
            names = [p.name for p in self.source.iterdir() if is_save_name(p.name, backups=True)]
        except OSError:
            return made

        def order(name: str) -> tuple:
            # The file the game reads before a beta build's plain copy; a name's backup (the older save) before it.
            base = name.removesuffix(BACKUP)
            return base.endswith("BETA"), base, not name.endswith(BACKUP)

        try:
            for name in sorted(names, key=order):
                entry = self._take(name)
                if entry is not None:
                    made.append(entry)
        finally:
            if made:
                tmp = self.dest / (INDEX + ".tmp")
                tmp.write_text(json.dumps(self.entries, indent=1) + "\n")
                tmp.replace(self.dest / INDEX)
        return made

    def _take(self, name: str) -> dict | None:
        """The file ``name`` copied when it holds a save not copied yet: its index entry, else None. Marked seen (by its
        stamp) once copied or found a copy's; a write that fails leaves it unmarked (the next poll tries again)."""
        p = self.source / name
        try:
            st = p.stat()
            stamp = (st.st_size, st.st_mtime_ns)
            # An unchanged stamp means an unchanged file only once the file is older than a clock tick can hide: two
            # saves of one size written within the file system's mtime granularity (a few ms on Linux, 2 s on FAT) share
            # a stamp, so a file written in the last `FRESH_NS` is read again and told apart by its content.
            if self.seen.get(name) == stamp and time.time_ns() - st.st_mtime_ns > FRESH_NS:
                return None
            raw = p.read_bytes()
            save = decode(raw)
        except (OSError, ValueError):
            return None  # (gone, or caught mid-write: the next poll)
        digest = content_digest(save)
        if digest in self.copied:
            self.seen[name] = stamp
            return None
        try:
            f = facts(save, name)
        except Exception:  # noqa: BLE001 - a save whose facts do not read: left, counted (never the run's problem)
            self.seen[name] = stamp
            self.errors += 1
            return None
        file = checkpoint_name(f, {e["file"] for e in self.entries})
        try:
            self.dest.mkdir(parents=True, exist_ok=True)
            (self.dest / file).write_bytes(raw)
        except OSError:
            self.errors += 1
            return None
        self.seen[name] = stamp
        self.copied.add(digest)
        entry = {"file": file, "source": name, **{k: f[k] for k in INDEX_FACTS},
                 "t": round(self.clock() - self.t0, 2), "sha256": hashlib.sha256(raw).hexdigest()}
        self.entries.append(entry)
        return entry

    def _run(self) -> None:
        while not self._stop.wait(self.every):
            try:
                self.poll()
            except Exception:  # noqa: BLE001 - the copies are a convenience: never the run's problem
                self.errors += 1

    def start(self) -> "Checkpoints":
        self._thread = threading.Thread(target=self._run, name="saves", daemon=True)
        self._thread.start()
        return self

    def stop(self) -> None:
        self._stop.set()
        if self._thread is not None:
            self._thread.join(timeout=2.0)
        try:
            self.poll()
        except Exception:  # noqa: BLE001
            self.errors += 1


def index(run_dir: Path) -> list[dict]:
    """A run folder's checkpoints (`INDEX` in its ``saves/``); ValueError when it has none."""
    path = Path(run_dir) / "saves" / INDEX
    try:
        entries = json.loads(path.read_text())
    except (OSError, ValueError) as e:
        raise ValueError(f"{run_dir}: no checkpoints ({path}: {e}); runs record them from 2026-12-09 on") from e
    entries = [e for e in entries if isinstance(e, dict) and isinstance(e.get("file"), str)] if isinstance(entries, list) else []
    if not entries:
        raise ValueError(f"{run_dir}: no checkpoints in {path}")
    return entries


def floors_line(entries: list[dict]) -> str:
    """The floors a run's checkpoints offer, for an error: room entries (Neow's at floor 0) and after a fight."""
    def fl(kinds) -> str:
        got = sorted({e["floor"] for e in entries if isinstance(e, dict) and e.get("kind") in kinds})
        return ", ".join(str(f) for f in got) or "none"

    return (f"room entries (floor 0: after Neow's choice, else the run's start): {fl(('enter', 'after_neow'))}; after a "
            f"fight (--after-fight): {fl(('after_fight',))}")


def runresumer_floors(run_dir: Path) -> list[int]:
    """The floors of Run Resumer's saves in ``run_dir``, a folder of that mod's (Steam Workshop 3127212809):
    ``runresumer/<CLASS>/<the run's timestamp>/<floor>`` beside the game's ``runs/<CLASS>/<timestamp>.run``, each file
    a byte copy of the game's save at that floor's room entry (floor 1 on; none after a fight: its ``CopySaves``
    copies a save with ``floor_num > 0`` and not ``post_combat``). Empty for any other folder."""
    try:
        return sorted(int(p.name) for p in Path(run_dir).iterdir() if p.is_file() and p.name.isdigit())
    except OSError:
        return []


def copies_beside(save: Path) -> Optional[Path]:
    """Run Resumer's folder of copies of the run in progress beside a save file the game reads (``saves/[N_]CLASS
    .autosave`` -> ``saves/[N_]CLASS/``: its ``CopySaves``), when there is one."""
    m = re.match(r"^((?:[1-9]_)?(?:IRONCLAD|THE_SILENT|DEFECT|WATCHER))\.autosave$", Path(save).name)
    folder = Path(save).with_name(m.group(1)) if m else None
    return folder if folder is not None and folder.is_dir() else None


def runresumer_source(run_dir: Path) -> str:
    """The save name a folder of Run Resumer's copies stands for (`character` reads the class from it): its parent's
    name for an ended run's (``runresumer/[N_]CLASS/<timestamp>/``: the mod's ``SaveTheSaves`` names it after the
    folder of the game's ``.run``), its own for the run in progress (``saves/[N_]CLASS/``: ``CopySaves`` names it after
    the save's file name without ``.autosave``)."""
    run_dir = Path(run_dir)
    stem = run_dir.name if run_dir.parent.name == "saves" else run_dir.parent.name
    return f"{stem.upper()}.autosave"


def pick(entries: list[dict], floor: int, after_fight: bool = False) -> dict | None:
    """The entry of a run's index (`index`) that `checkpoint` plays on from for ``floor``: its room-entry save (at floor 0
    the one after Neow's choice, else the run's start), or with ``after_fight`` the save after its fight; the first of
    several; None when there is none."""
    kinds = ("after_fight",) if after_fight else ("after_neow", "enter")
    hit = sorted((e for e in entries if isinstance(e, dict) and e.get("floor") == floor and e.get("kind") in kinds),
                 key=lambda e: kinds.index(e["kind"]))
    return hit[0] if hit else None


def checkpoint(run_dir: Path, floor: int, after_fight: bool = False) -> tuple[Path, dict]:
    """The checkpoint of ``floor`` in a bridge run's folder: its room-entry save (at floor 0 the save after Neow's
    choice, else the run's start), or with ``after_fight`` the save after its fight (the reward screen); the first of
    several. ValueError, listing the floors there are, when it has none. A folder of Run Resumer's saves
    (`runresumer_floors`, no index) gives its save of ``floor`` (room entries only), its class from the folder's
    parent's name (``runresumer/IRONCLAD/...``), or its own for the copies of a run in progress (``saves/IRONCLAD/``:
    `runresumer_source`)."""
    run_dir = Path(run_dir)
    if not (run_dir / "saves" / INDEX).exists():
        got = runresumer_floors(run_dir)
        if got:
            if after_fight:
                raise ValueError(f"{run_dir}: Run Resumer keeps each floor's room entry only (no save after a fight)")
            if floor not in got:
                raise ValueError(f"{run_dir}: no Run Resumer save on floor {floor}. Floors there: "
                                 f"{', '.join(str(f) for f in got)}")
            return run_dir / str(floor), {"file": str(floor), "source": runresumer_source(run_dir), "floor": floor,
                                          "kind": "enter"}
    entries = index(run_dir)
    hit = pick(entries, floor, after_fight)
    if hit is None:
        what = "after a fight" if after_fight else "at a room's entry"
        raise ValueError(f"{run_dir}: no save {what} on floor {floor}. Saves there: {floors_line(entries)}")
    return Path(run_dir) / "saves" / hit["file"], hit


def inherit(source: Path, chosen: dict, dest: Path, label=None, seed: Optional[str] = None) -> list[dict]:
    """A resumed run's folder made whole (the user, 2026-12-09: each run's folder self-contained): the checkpoints of the
    run ``source`` that came before its save ``chosen`` (`checkpoint`'s entry: its file, floor and kind), copied into
    ``dest`` (the new run's ``saves/``) with their index entries, written as its `INDEX`; returns the entries, which seed
    `Checkpoints`.

    A bot run's folder: every entry before ``chosen`` in its index (the floors below its floor, and with a save after a
    fight that floor's room entry too; an entry it inherited itself included, so a run resumed from a resumed run holds
    all of them), each as it was (its file name, ``t``, floor, kind, room, HP, gold, ...) with ``inherited`` and
    ``from`` (the run that wrote it: the source's name, or the ``from`` it already had). A Run Resumer folder
    (`runresumer_floors`: room entries): its saves of the floors below (and of the same floor when ``chosen`` is the
    save after its fight), only ``seed``'s when given (the copies of a run in progress may hold another run's), named
    and indexed as `Checkpoints` would (their `facts`; ``t`` None), ``from`` the folder from the game's folder on
    (``runresumer/CLASS/<timestamp>``, or ``saves/CLASS`` for the run in progress). ``label(entry)``: the room's name
    for an entry that has none yet (`sts_bridge.picker.labeler`, from the source's records), kept as ``label``. A save
    that cannot be read or copied is left out and the rest go on; so is a label that cannot be made."""
    source, dest = Path(source), Path(dest)
    dest.mkdir(parents=True, exist_ok=True)
    out: list[dict] = []

    def copy(raw_from: Path, file: str) -> Optional[bytes]:
        try:
            raw = raw_from.read_bytes()
            (dest / file).write_bytes(raw)
            return raw
        except OSError:
            return None

    if (source / "saves" / INDEX).exists():
        entries = index(source)
        at = next((i for i, e in enumerate(entries) if e.get("file") == chosen.get("file")), None)
        if at is None:
            raise ValueError(f"{source.name}: {chosen.get('file')} is not in its index")
        for e in entries[:at]:
            if copy(source / "saves" / e["file"], e["file"]) is not None:
                out.append({**e, "inherited": True, "from": e.get("from") or source.name})
    else:
        name = runresumer_source(source)
        origin = f"{source.parent.name}/{source.name}" if source.parent.name == "saves" else \
            f"runresumer/{source.parent.name}/{source.name}"
        last = chosen["floor"] + (1 if chosen.get("kind") == "after_fight" else 0)
        for floor in (f for f in runresumer_floors(source) if f < last):
            try:
                raw, save = read(source / str(floor))
                f = facts(save, name)
            except (OSError, ValueError, KeyError, TypeError):
                continue
            if seed is not None and f["seed"] != seed:
                continue
            file = checkpoint_name(f, {e["file"] for e in out})
            if copy(source / str(floor), file) is not None:
                out.append({"file": file, "source": name, **{k: f[k] for k in INDEX_FACTS}, "t": None,
                            "sha256": hashlib.sha256(raw).hexdigest(), "inherited": True, "from": origin})
    for e in out:
        if not e.get("label") and label is not None:
            try:
                text = label(e)
            except Exception:  # noqa: BLE001 - a row without a name rather than no inheritance
                text = None
            if text:
                e["label"] = text
    if out:
        tmp = dest / (INDEX + ".tmp")
        tmp.write_text(json.dumps(out, indent=1) + "\n")
        tmp.replace(dest / INDEX)
    return out
