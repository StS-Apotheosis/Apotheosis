"""The patched classes kept between starts (the user, 2027-01-01: "records the mods which are loaded, checksums them, and saves artifacts
with matching checksums"; ``launch --fast-start``; the launcher's ``Kept``, java/bridge-mod/src/selfsts/launch/Kept.java).

ModTheSpire works every mod's patches into the game's classes at each start, and opens its window for it. While everything that goes
into that is the same, so is what comes out: some 1.4 MB, kept in the game folder's ``kept/``, each file under the checksum of what it was
made from (`ingredients`):

- every file in the game's jar (its table of checksums), ModTheSpire's jar, our launcher's, the game's Java, ModTheSpire's arguments;
- every jar in the ``mods`` folder, chosen or not (ModTheSpire may add one that a chosen one asks for);
- **the mods' settings files:** a mod may patch by them. All of them but those of `OURS`, which do not and change at every start; a
  ``.properties`` file without its comments, among them the date every save writes. Where a mod's settings do change each time, so that the
  last `UNSETTLED` files made for the same mods were never taken again, no more are made: the game starts ModTheSpire's way.

`ready` gives the kept file for a launch, or has it made first, in a process of its own before the game (no window, 8 s: with the start
after it as long as a start without). It is made on the player's computer from their own copy of the game, holds classes of the game, and
is no part of anything given out. **Nothing may depend on it:** where it cannot be made, or a start with it fails or hangs before the game has
sent its first message (`failed`; `launch.main` then starts the game ModTheSpire's way at once), the reason is written beside it (``KEY.no``) and
that set of files is not tried again; deleting the folder ``kept`` forgets it."""

from __future__ import annotations

import hashlib
import json
import os
import subprocess
import time
import zipfile
from pathlib import Path

from . import gamedir

CLASS = "selfsts.launch.Kept"
# In the run's folder, from the agent: the game's first message has come (`agent.Link._read`), and whose run it is (`agent.main`: an agent
# left behind by a start that failed writes no result over the next one's).
HEARD, AGENT = "heard", "agent.pid"
# A start from the kept classes that has not had the game's first message by now hangs (a slow computer's full start takes two minutes).
PATIENCE = 180.0
# In the checksum: raise it when `Kept` comes to make or read the file differently.
FORMAT = 1
# The mods' settings left out of the checksum, by their folder or file under ModTheSpire's: ours and the two libraries under them, whose
# patches do not read them, and ModTheSpire's own (its window's place).
OURS = frozenset({"BaseMod", "CommunicationMod", "SelfStsBridge", "ModTheSpire.properties", "Updater.json", "mod_lists.json", "WorkshopInfo.json"})
BUILD_TIMEOUT = 300.0
KEEP = 4
# So many files in a row made for the same mods and never taken again: their settings change at every start.
UNSETTLED = 2
AGAIN = "deleting the folder {} has it tried again"


def _contents(jar: Path) -> str:
    """The checksum of a large jar by the checksums it holds of its files: as sure as its bytes, and 365 MB need no reading."""
    h = hashlib.sha256()
    with zipfile.ZipFile(jar) as z:
        for i in z.infolist():
            h.update(f"{i.filename}\0{i.CRC}\0{i.file_size}\n".encode())
    return h.hexdigest()


def _settings(p: Path) -> str:
    """The checksum of a settings file; a ``.properties`` file's without its comment lines (``Properties.store`` writes the date in one)."""
    if p.suffix.lower() != ".properties":
        return gamedir.sha256_file(p)
    return hashlib.sha256(b"\n".join(ln for ln in p.read_bytes().splitlines() if not ln.lstrip().startswith((b"#", b"!")))).hexdigest()


def ingredients(files: gamedir.GameFiles, game: Path, rest: list[str]) -> dict:
    """What the patched classes are made from, each by its checksum (the module's docs); ``rest``: ModTheSpire's arguments."""
    config = game / "home" / gamedir.mts_config()
    java = files.java.stat()
    return {
        "format": FORMAT,
        "game": _contents(files.game_jar),
        "modthespire": gamedir.sha256_file(files.modthespire),
        "launcher": gamedir.sha256_file(files.launcher),
        "java": [str(files.java), java.st_size, java.st_mtime_ns],
        "arguments": rest,
        "mods": {p.relative_to(game / "mods").as_posix(): gamedir.sha256_file(p) for p in sorted((game / "mods").rglob("*"))
                 if p.suffix.lower() == ".jar" and p.is_file()},
        "settings": {p.relative_to(config).as_posix(): _settings(p) for p in sorted(config.rglob("*"))
                     if p.is_file() and p.relative_to(config).parts[0] not in OURS},
    }


def key_of(made_from: dict) -> str:
    return hashlib.sha256(json.dumps(made_from, sort_keys=True).encode()).hexdigest()[:24]


def command(cmd: list[str], launch_class: str, verb: str, kept: str) -> list[str]:
    """The game's JVM command ``cmd`` (`launch.jvm_command`'s) with `Kept` in `Launch`'s place."""
    k = cmd.index(launch_class)
    return [*cmd[:k], CLASS, verb, "--kept", kept, *cmd[k + 1:]]


class Kept:
    """The kept file of one launch: ``path``, or None with ``why``."""

    def __init__(self, folder: Path, key: str):
        self.folder, self.key, self.path, self.why = folder, key, folder / f"{key}.jar", None

    def whole(self) -> bool:
        """Whether the file is there and is the one that was made (its own checksum beside it)."""
        try:
            return json.loads((self.folder / f"{self.key}.json").read_text())["sha256"] == gamedir.sha256_file(self.path)
        except (OSError, ValueError, KeyError, TypeError):
            return False

    def give_up(self, why: str) -> None:
        """This set of files is not tried again; ``why`` is written beside it."""
        self.why, self.path = f"{why} ({AGAIN.format(self.folder)})", None
        for act in (lambda: (self.folder / f"{self.key}.no").write_text(self.why + "\n", encoding="utf-8"),
                    lambda: (self.folder / f"{self.key}.jar").unlink(missing_ok=True)):
            try:
                act()
            except OSError:
                pass  # (on Windows the jar of a game that still ends is locked: the word beside it is what counts)

    def taken(self) -> None:
        """This launch takes the file: `unsettled` counts those nobody took."""
        try:
            rec = self.folder / f"{self.key}.json"
            rec.write_text(json.dumps({**json.loads(rec.read_text()), "taken": True}, indent=1), encoding="utf-8")
            os.utime(self.path)  # (`prune` keeps the newest)
        except (OSError, ValueError):
            pass


def unsettled(folder: Path, made_from: dict) -> bool:
    """Whether the last `UNSETTLED` files made for the same game, mods and arguments, whatever the settings, were never taken again."""
    same = lambda m: {k: v for k, v in m.items() if k != "settings"}
    recs = []
    for p in folder.glob("*.json"):
        try:
            r = json.loads(p.read_text())
            if same(r["made_from"]) == same(made_from):
                recs.append((p.stat().st_mtime, bool(r.get("taken"))))
        except (OSError, ValueError, KeyError, TypeError, AttributeError):
            continue
    last = [taken for _, taken in sorted(recs)[-UNSETTLED:]]
    return len(last) == UNSETTLED and not any(last)


# How a game ends that a player ended: its window closed, or by force (a signal).
BY_HAND = (0, -15, -9, -2)


def failed(rc: int | None, heard: bool, seconds: float) -> str | None:
    """Why a start from the kept classes has to be begun again ModTheSpire's way, or None: it ended by itself with an error (``rc``: `Kept`'s
    own two codes, or the Java's) or hangs, and the game was never heard of (``heard``: its first message). A player who closes the window
    ends it with 0, one who ends it by force with a signal: no failures."""
    if heard or rc in BY_HAND:
        return None
    if rc is not None:
        return f"the last start from the kept classes failed before the game was there (rc {rc})"
    return f"the last start from the kept classes had no game after {PATIENCE:.0f} s" if seconds > PATIENCE else None


def ready(files: gamedir.GameFiles, game: Path, cmd: list[str], launch_class: str, env: dict, jvm_path, say=print) -> Kept | None:
    """The kept classes for the game command ``cmd``, made now where there are none for these files (`Kept`: ``path`` None and ``why`` where that
    cannot be); None where not even the checksum could be taken. Never raises: the game can always start without."""
    try:
        made_from = ingredients(files, game, cmd[cmd.index("--") + 1:])
        kept = Kept(game / "kept", key_of(made_from))
        kept.folder.mkdir(exist_ok=True)
        no = kept.folder / f"{kept.key}.no"
        if no.exists():
            kept.path, kept.why = None, no.read_text(encoding="utf-8").strip()
            return kept
        if kept.whole():
            kept.taken()
            return kept
        if unsettled(kept.folder, made_from):
            kept.path, kept.why = None, "a mod's settings change at every start, so nothing can be kept (" + AGAIN.format(kept.folder) + ")"
            return kept
        say("[launch] preparing the fast start: once for this version of the game and the mods", flush=True)
        t0, part = time.monotonic(), kept.folder / f"{kept.key}.{os.getpid()}.new"
        # (`jvm_path` of the folder: on Windows it can only be asked about what is there.)
        build = command([cmd[0], "-Djava.awt.headless=true", *cmd[1:]], launch_class, "build", os.path.join(jvm_path(kept.folder), part.name))
        log = kept.folder / f"{kept.key}.log"
        try:
            with open(log, "wb") as f:
                rc = subprocess.run(build, cwd=game, env=env, stdin=subprocess.DEVNULL, stdout=f, stderr=subprocess.STDOUT,
                                    timeout=BUILD_TIMEOUT).returncode
        except subprocess.TimeoutExpired:
            rc = f"none after {BUILD_TIMEOUT:.0f} s"
        if rc != 0 or not part.is_file():
            kept.give_up(f"the patched classes could not be made (rc {rc}; {log})")
            return kept
        made = {"made_from": made_from, "sha256": gamedir.sha256_file(part), "seconds": round(time.monotonic() - t0, 1)}
        os.replace(part, kept.path)
        (kept.folder / f"{kept.key}.json").write_text(json.dumps(made, indent=1), encoding="utf-8")
        prune(kept.folder)
        return kept
    except Exception as e:  # noqa: BLE001 - (a full disk, a folder that cannot be written, a jar of another shape)
        say(f"[launch] no fast start from kept classes: {type(e).__name__}: {e}", flush=True)
        return None


def prune(folder: Path) -> None:
    """Keeps the `KEEP` files used last (each about 1.4 MB, with its record and its log)."""
    for p in sorted(folder.glob("*.jar"), key=lambda p: p.stat().st_mtime, reverse=True)[KEEP:]:
        for s in (".jar", ".json", ".log"):
            p.with_suffix(s).unlink(missing_ok=True)
    old = time.time() - 30 * 86400
    for p in folder.iterdir():  # (what failed or was broken off long ago)
        if p.suffix != ".jar" and p.stat().st_mtime < old and not (folder / f"{p.name.split('.')[0]}.jar").exists():
            p.unlink(missing_ok=True)
