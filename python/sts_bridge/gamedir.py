"""The bridge's game directory: the real game's working directory, separate from the user's own.

The game reads and writes its profile (`PREFS_DIRS`: ``betaPreferences/`` on the GOG and beta builds,
``preferences/`` on every other one, Steam's included: SaveHelper.getSaveDir, J:helpers/SaveHelper.java:35-37),
``saves/`` and ``runs/`` relative to its working directory, and ModTheSpire keeps its own and the
mods' configs under ``user.home`` (``Library/Preferences/ModTheSpire/`` on macOS, ``.config/ModTheSpire/``
on Linux) or, on Windows, under ``%LOCALAPPDATA%`` (`mts_config`, `game_env`). The bridge runs the game from a
folder of its own (`GameFiles.game_dir`: ``ext-tools/bridge-game/`` in a development checkout, ``bridge-game/``
beside ``game.json`` elsewhere) with ``-Duser.home=<that folder>/home`` (and on Windows ``LOCALAPPDATA`` and
``APPDATA`` inside it), so the user's saves, ModTheSpire mod lists and mod configs are never read or written.

**Where the game's files are** (`game_files`; the user, 2026-12-02: no links, so that Windows works): a JSON file of
absolute paths, ``game.json`` at the checkout's root (a release folder's ``setup_game.py`` writes it; a player may
edit it by hand; ``SELFSTS_GAME_JSON`` names another)::

    {"game_jar": ".../desktop-1.0.jar",        the game's jar, read where it is
     "java": ".../jre/bin/java",               the game's own Java 8 (java.exe on Windows), run where it is
     "modthespire": ".../ModTheSpire.jar", "basemod": ".../BaseMod.jar", "communicationmod": ".../CommunicationMod.jar",
     "bridge_mod": ".../SelfStsBridge.jar",    optional: default mod/SelfStsBridge.jar beside game.json
     "launcher": ".../SelfStsLaunch.jar",      optional: default mod/SelfStsLaunch.jar beside game.json
     "game_dir": "..."}                        optional: default bridge-game/ beside game.json

Without a ``game.json`` the files are a development checkout's ``ext-tools/`` (`ext_files`: the jar, the mods built
there, the macOS app's Java; the launcher ``ext-tools/lib/SelfStsLaunch.jar``, ``java/bridge-mod/build.sh``'s).
Nothing is linked: the JVM is started by its absolute path with ModTheSpire's jar and the launcher on its class
path, and the launcher (``selfsts.launch.Launch``, java/bridge-mod) points ModTheSpire's ``Loader.STS_JAR`` and
``Loader.MOD_DIR`` at the game's jar and this folder's ``mods/`` before it calls ``Loader.main``
(`launch.jvm_command`).

Layout of the game's folder (git-ignored)::

    mods/BaseMod.jar, mods/CommunicationMod.jar, mods/SelfStsBridge.jar
                        plain copies of the three mods' jars (`copy_mods`: copied again when one changes)
    betaPreferences/,   the pinned profile O7 (data/profile/profile.json), rewritten every launch into both
    preferences/        (the build reads one: `PREFS_DIRS`)
    info.displayconfig  the profile's display config, with the window's size kept from the last launch (`window_size`)
    home/               the JVM's user.home: ModTheSpire's and the mods' configs; CommunicationMod's
                        ``command`` is the agent
    saves/, runs/       removed before every launch: every run starts from the pinned profile

Rewriting the profile before every launch matters: runs write prefs that later runs read
(``IRONCLAD_SPIRITS``, Neow's option count, is set to 0 by an early death; DeathScreen.java:120),
and the oracle re-pins them in memory before every episode (java/oracle/src/sts/oracle/Profile.java).
The bridge relaunches the game per run instead.

**The final act** (heart runs, ``final_act``; ``launch --act3-only`` leaves it off): the pinned
profile O7 has no ``_WIN`` prefs, so the game's final act is off. A heart run writes
``FINAL_ACT_PREFS`` (``IRONCLAD_WIN``, ``THE_SILENT_WIN``, ``DEFECT_WIN`` = ``"true"``) into
``STSPlayer`` as an overlay on the pinned profile, whose sha256 pin stays on the base file, as the
oracle sets the same prefs in memory (``Runs.embark``). CommunicationMod's ``start`` sets
``CardCrawlGame.startOver``, and the CHAR_SELECT branch of ``CardCrawlGame.update`` then calls
``Settings.setFinalActAvailability()`` (J:core/CardCrawlGame.java:650): the three prefs, not a daily
or trial run (neither is set by ``start`` for a non-trial seed; the engine refuses trial seeds),
or ``CustomModeScreen.finalActAvailable`` (J:core/Settings.java:635-642). Nothing writes the prefs
during a run: the ``_WIN`` writer, ``doorUnlockScreenCheck`` (J:core/CardCrawlGame.java:522-560),
runs from the death and victory screens' return button, after the run (and only for a prefs value
not yet true); ``SpireHeart`` and the VictoryScreen put other keys (``DMG_DEALT``, ``*_SPIRITS``),
and any flush writes the whole map, the overlay included. The next launch rewrites the profile
anyway.
"""

from __future__ import annotations

import dataclasses
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import zipfile
from pathlib import Path
from typing import Optional

MARKER = ".sts-bridge-game"
MODS = ("BaseMod.jar", "CommunicationMod.jar", "SelfStsBridge.jar")
# The launcher's jar (java/bridge-mod's ``selfsts.launch.Launch``; a jar of its own: ModTheSpire's class loader asks its
# parent, the JVM's class path, first, so a mod's classes must not be on it).
LAUNCHER = "SelfStsLaunch.jar"
# ``game.json``'s keys (module docs): the required paths, then the optional ones.
GAME_JSON = "game.json"
GAME_JSON_KEYS = ("game_jar", "java", "modthespire", "basemod")
# ("rngfix": the RNG Fix mod's rngFix.jar, for `launch --rng-fix`; "communicationmod": CommunicationMod's, for `launch --bridge communicationmod`,
# required before version 2.2.)
GAME_JSON_OPTIONAL = ("bridge_mod", "launcher", "game_dir", "rngfix", "communicationmod")
# The game's profile directory by build (SaveHelper.getSaveDir, J:helpers/SaveHelper.java:35-37): GOG's and the betas'
# ``betaPreferences``, every other build's (Steam's) ``preferences``. `prepare` writes the pinned profile into both, so
# whichever build runs reads it (a Steam build given only the GOG directory starts from a fresh, locked profile).
PREFS_DIRS = ("betaPreferences", "preferences")
# The prefs that make `Settings.setFinalActAvailability` true (module docs): every class's first win.
FINAL_ACT_PREFS = {"IRONCLAD_WIN": "true", "THE_SILENT_WIN": "true", "DEFECT_WIN": "true"}
# The game's screen shake (``STSGameplaySettings``' "Screen Shake", J:core/Settings.java:385; on in the pinned profile, as
# in a fresh install): off unless asked (`profile_prefs`' ``screen_shake``; ``launch --turn-on-screen-shake``), the
# streamers' and their viewers' preference (the user, 2026-12-07). It only moves the camera
# (J:helpers/ScreenShake.java:53, the one reader of ``Settings.SCREEN_SHAKE``): no logic reads it.
SCREEN_SHAKE = ("STSGameplaySettings", "Screen Shake")
# The languages ``launch --language`` starts the game in, by the game's own names (J:core/Settings.java GameLanguage): the pinned
# profile's English, and those the bridge mod's panels speak (its `Words`). The play is the same: the bridge goes by the game's ids.
LANGUAGE = ("STSGameplaySettings", "LANGUAGE")
LANGUAGES = ("eng", "zhs", "zht")


def repo_root() -> Path:
    """This checkout's root (a worktree's own)."""
    return Path(__file__).resolve().parents[2]


def ext_tools() -> Path:
    """This checkout's ``ext-tools/`` when it has one (the main checkout; a worktree with its link; a release folder,
    whose ``setup_game.py`` makes it); else the main checkout's (git-ignored, so a worktree has none of its own), or
    this checkout's path when there is no git (where a missing file is then reported)."""
    own = repo_root() / "ext-tools"
    if own.exists():
        return own
    try:
        common = subprocess.run(
            ["git", "rev-parse", "--path-format=absolute", "--git-common-dir"],
            cwd=repo_root(),
            check=True,
            capture_output=True,
            text=True,
        ).stdout.strip()
    except (OSError, subprocess.CalledProcessError):
        return own
    return Path(common).parent / "ext-tools"


def windows() -> bool:
    """Whether this is Windows (`sys.platform`: one place, so that the tests can say so on another system)."""
    return sys.platform == "win32"


def java_name() -> str:
    """The Java executable's file name in a ``jre/bin``."""
    return "java.exe" if windows() else "java"


def game_java(ext: Path) -> Path:
    """The game's own Java 8 in a development checkout's ``ext``, the real game as the user runs it: ``ext/jre`` when
    there is one, else the macOS app's (x86_64, run by Rosetta on Apple silicon)."""
    own = ext / "jre/bin" / java_name()
    if own.exists():
        return own
    return ext / "SlayTheSpire.app/Contents/Resources/jre/bin/java"


@dataclasses.dataclass(frozen=True)
class GameFiles:
    """Where the game's files are (module docs): absolute paths, and where they were read from (``source``)."""

    game_jar: Path
    java: Path
    modthespire: Path
    basemod: Path
    bridge_mod: Path
    launcher: Path
    game_dir: Path
    rngfix: Optional[Path] = None
    communicationmod: Optional[Path] = None  # (for ``--bridge communicationmod`` alone)
    source: str = ""

    def mods(self, rng_fix: bool = False, alone: bool = False) -> dict[str, Path]:
        """`MODS`' names -> the jars copied into the game folder's ``mods/`` (``rng_fix``: the RNG Fix mod's too; ``alone``: without
        CommunicationMod's, where our own mod speaks to the agent)."""
        jars = {"BaseMod.jar": self.basemod, **({} if alone else {"CommunicationMod.jar": self.communicationmod}), "SelfStsBridge.jar": self.bridge_mod}
        if rng_fix and self.rngfix is not None:
            jars["rngFix.jar"] = self.rngfix
        return jars

    def needed(self, alone: bool = False) -> list[Path]:
        """The files a launch needs (the game's jar aside: `jar_check` reports it)."""
        if not alone and self.communicationmod is None:
            raise SystemExit(f"{self.source}: no CommunicationMod.jar in it, which --bridge communicationmod plays through: install CommunicationMod "
                             "1.2.1 and run setup_game.py again, or leave --bridge out")
        return [self.modthespire, self.basemod, *([] if alone else [self.communicationmod]), self.bridge_mod, self.launcher, self.java]


def ext_files(ext: Path) -> GameFiles:
    """A development checkout's files (``ext``: its ``ext-tools/``; module docs)."""
    mods = ext / "_ModTheSpire/mods"
    return GameFiles(game_jar=ext / "desktop-1.0.jar", java=game_java(ext), modthespire=ext / "lib/ModTheSpire.jar",
                     basemod=mods / "BaseMod.jar", communicationmod=mods / "CommunicationMod.jar",
                     bridge_mod=mods / "SelfStsBridge.jar", launcher=ext / "lib" / LAUNCHER, game_dir=ext / "bridge-game",
                     source=str(ext))


def read_game_json(path: Path) -> GameFiles:
    """``path`` (a ``game.json``: module docs) as `GameFiles`; a relative path in it is its folder's, and the optional
    keys default to that folder's ``mod/`` jars and ``bridge-game/``. Raises SystemExit naming what is wrong."""
    path = Path(path)
    here = path.absolute().parent
    try:
        given = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as e:
        raise SystemExit(f"{path}: cannot read it ({e}); setup_game.py writes it (README.md)") from None
    if not isinstance(given, dict):
        raise SystemExit(f"{path}: a JSON object of paths, not {type(given).__name__}")
    known = (*GAME_JSON_KEYS, *GAME_JSON_OPTIONAL)
    odd = [k for k in given if k not in known and not k.startswith("_")]  # ("_..." keys: notes)
    missing = [k for k in GAME_JSON_KEYS if not given.get(k)]
    bad = [k for k in known if given.get(k) is not None and not isinstance(given[k], str)]
    if odd or missing or bad:
        raise SystemExit(f"{path}: " + "; ".join(x for x in (
            f"unknown keys {odd} (the keys: {', '.join(known)})" if odd else "",
            f"missing {missing}" if missing else "", f"not a path: {bad}" if bad else "") if x))
    paths = {"bridge_mod": "mod/SelfStsBridge.jar", "launcher": f"mod/{LAUNCHER}", "game_dir": "bridge-game"}
    paths.update({k: given[k] for k in known if given.get(k)})
    return GameFiles(**{k: here / Path(v).expanduser() for k, v in paths.items()}, source=str(path))


def write_game_json(path: Path, files: dict) -> None:
    """Writes ``files`` (`GAME_JSON_KEYS`, and any of `GAME_JSON_OPTIONAL`: paths) as ``path``, absolute, and reads it
    back (`read_game_json`'s checks)."""
    known = (*GAME_JSON_KEYS, *GAME_JSON_OPTIONAL)
    out = {k: str(Path(files[k]).expanduser().absolute()) for k in known if files.get(k)}
    Path(path).write_text(json.dumps(out, indent=2) + "\n", encoding="utf-8")
    read_game_json(path)


def game_files(root: Optional[Path] = None, environ: Optional[dict] = None) -> GameFiles:
    """Where the game's files are for a launch from ``root`` (default this checkout): ``SELFSTS_GAME_JSON``'s file, else
    ``root/game.json`` when there is one, else the development layout (`ext_files` of `ext_tools`); then the
    development overrides ``SELFSTS_GAME_DIR`` (the game's folder: two launches never share one), ``SELFSTS_MOD_JAR``
    (a trial build of the bridge mod) and ``SELFSTS_LAUNCH_JAR`` (of the launcher)."""
    root = repo_root() if root is None else Path(root)
    environ = os.environ if environ is None else environ
    named = environ.get("SELFSTS_GAME_JSON")
    if named:
        files = read_game_json(Path(named))
    elif (root / GAME_JSON).exists():
        files = read_game_json(root / GAME_JSON)
    else:
        files = ext_files(ext_tools())
    over = {k: Path(environ[e]).absolute() for k, e in (("game_dir", "SELFSTS_GAME_DIR"), ("bridge_mod", "SELFSTS_MOD_JAR"),
                                                         ("launcher", "SELFSTS_LAUNCH_JAR")) if environ.get(e)}
    return dataclasses.replace(files, **over) if over else files


def no_game_json(root: Path, environ: Optional[dict] = None) -> str | None:
    """What to tell a player when a launch from ``root`` has no ``game.json`` to read (None when it has one, or
    ``SELFSTS_GAME_JSON`` names one): the folder that was searched and what to do. ``./play`` reads ``game.json`` only
    in the folder it runs from, the one that holds ``play`` and ``setup_game.py``; a player who ran the setup, or
    ``./play``, from another folder saw only that a development file was missing (a player's report, 2026-12-05)."""
    environ = os.environ if environ is None else environ
    if environ.get("SELFSTS_GAME_JSON") or (root / GAME_JSON).exists():
        return None
    return (f"no {GAME_JSON} in {root}, the folder this runs from (the one that holds `play` and `setup_game.py`). Open a "
            f"terminal in that folder and run `uv run python setup_game.py`, then `play` again. A {GAME_JSON} written in "
            "another folder is not read: copy it here, or name it with SELFSTS_GAME_JSON")


# The game build the engine was checked against (data/profile/jar.sha256 pins its jar): V2.2 of 12-13-2020, the GOG build.
CHECKED_VERSION = (2, 2)
# `CardCrawlGame.VERSION_NUM` ("[V2.2] (12-13-2020)"), read from the class's constant pool in the jar.
_VERSION = re.compile(rb"\[V(\d+)\.(\d+)(?:\.(\d+))?\] \((\d\d-\d\d-\d{4})\)")


def jar_version(jar: Path) -> tuple[tuple[int, ...], str] | None:
    """The game's version in ``jar`` (``desktop-1.0.jar``): ``((2, 3, 4), "[V2.3.4] (12-18-2022)")``, read from
    ``CardCrawlGame.VERSION_NUM`` in the class file; None when the jar or the string is not there."""
    try:
        with zipfile.ZipFile(jar) as z:
            m = _VERSION.search(z.read("com/megacrit/cardcrawl/core/CardCrawlGame.class"))
    except (OSError, KeyError, zipfile.BadZipFile):
        return None
    if not m:
        return None
    return tuple(int(x) for x in m.groups()[:3] if x is not None), m.group(0).decode()


# The bridge mod's version as its jar holds it (java/bridge-mod/build.sh writes ``RngStatePatch.VERSION`` there from
# version 23 on; an older jar has no such entry).
MOD_VERSION_ENTRY = "selfsts/bridge/VERSION"


def mod_version(jar: Path) -> int | None:
    """The bridge mod's version in its ``jar`` (`MOD_VERSION_ENTRY`): None for a jar older than version 23, or no jar."""
    try:
        with zipfile.ZipFile(jar) as z:
            return int(z.read(MOD_VERSION_ENTRY).decode("ascii").strip())
    except (OSError, KeyError, ValueError, zipfile.BadZipFile):
        return None


def jar_check(jar: Path, pinned: str | None = None) -> tuple[bool, str | None]:
    """Whether to play on ``jar`` and a line for the terminal (None when there is nothing to say). The build the engine
    was checked against (``pinned``, default data/profile/jar.sha256's) plays silently; any other build of version
    `CHECKED_VERSION` or newer plays with a note (the user, 2026-12-02: Steam's V2.3.x changed other platforms, not the
    desktop game's rules; the agent stops a run at the first difference anyway); an older or unreadable one is refused
    (``launch --no-check-jar`` plays it all the same)."""
    if not jar.exists():
        return False, (f"missing {jar}: the game's jar is not there. Run `uv run python setup_game.py` again in the folder "
                       "that holds `play` (it finds the game and writes game.json); a development checkout: "
                       "notes/operations.md")
    if pinned is None:
        pinned = (repo_root() / "data/profile/jar.sha256").read_text().split()[0]
    if sha256_file(jar) == pinned:
        return True, None
    found = jar_version(jar)
    if found is None:
        return False, (f"{jar}: not the build the engine was checked against, and its version cannot be read "
                       "(--no-check-jar plays it anyway)")
    version, text = found
    if version[:2] < CHECKED_VERSION:
        return False, (f"{jar} is {text}, older than V{'.'.join(map(str, CHECKED_VERSION))}, the build the engine was checked "
                       "against (--no-check-jar plays it anyway)")
    return True, (f"the game is {text}, not the V2.2 (12-13-2020) build the engine was checked against; it plays on, and "
                  "the agent stops the run at the first step where the game and its simulator differ")


def mts_config(platform: str | None = None) -> str:
    """Where ModTheSpire keeps the mods' configs (its ConfigUtils) on ``platform`` (default this one's, `sys.platform`),
    relative to the game folder's ``home/``, the JVM's ``user.home``: macOS's directory, Linux's, and on Windows
    ``%LOCALAPPDATA%\\ModTheSpire``, which `game_env` puts at ``home/AppData/Local``."""
    platform = platform or sys.platform
    if platform == "win32":
        return "AppData/Local/ModTheSpire"
    return "Library/Preferences/ModTheSpire" if platform == "darwin" else ".config/ModTheSpire"


def game_env(game: Path, environ: Optional[dict] = None) -> dict:
    """The game process's environment (from ``environ``, default this process's):
    - on Windows ``LOCALAPPDATA`` and ``APPDATA`` inside the game's folder (ModTheSpire's ConfigUtils reads
      ``%LOCALAPPDATA%``, else ``%APPDATA%``, not ``user.home``: the player's own ModTheSpire settings stay unread and
      unwritten, as under ``-Duser.home`` elsewhere), and ``PYTHONUTF8=1`` for the agent the game starts (its logs
      and the game's text are UTF-8, not the console's code page);
    - ``SteamAppId`` and ``SteamGameId`` removed, so that the game's folder (which holds no ``steam_appid.txt``) never
      connects to Steam whatever started this process: no Workshop item is found (the three mods are the ``mods/``
      copies) and the agent's runs never reach the player's Steam account."""
    env = dict(os.environ if environ is None else environ)
    for k in [k for k in env if k.lower() in ("steamappid", "steamgameid")]:
        del env[k]
    if windows():
        home = Path(game) / "home"
        env["LOCALAPPDATA"] = str(home / "AppData/Local")
        env["APPDATA"] = str(home / "AppData/Roaming")
        env["PYTHONUTF8"] = "1"
    return env


def sha256_file(p: Path) -> str:
    h = hashlib.sha256()
    with open(p, "rb") as f:
        while chunk := f.read(1 << 20):
            h.update(chunk)
    return h.hexdigest()


def properties_escape(value: str) -> str:
    """``value`` as a Java properties file holds it: every character outside ASCII as ``\\uXXXX`` (a UTF-16 code unit
    each; a character beyond the BMP is two). ``Properties.load(InputStream)``, which ModTheSpire's SpireConfig reads
    the mods' configs with, decodes ISO-8859-1, so a UTF-8 ``é`` in a path would arrive as two other characters."""
    out = []
    for c in value:
        if ord(c) < 128:
            out.append(c)
        else:
            units = c.encode("utf-16-be")
            out += [f"\\u{int.from_bytes(units[i:i + 2], 'big'):04X}" for i in range(0, len(units), 2)]
    return "".join(out)


QUICK_LOGGING = "log4j2-quick.xml"


def quick_logging(jar: Path, game: Path) -> Path | None:
    """The game's own logging settings (``log4j2.xml`` in its jar) without their ``packages`` list, written into ``game``, for
    ``-Dlog4j.configurationFile`` (``launch --fast-start``); None where there is nothing to gain or the jar does not read.

    **Why:** the list has log4j look for plugins by reading the jar the packages lie in from its first byte to its last, 365 MB, about
    10 s. At a start through ModTheSpire that happens twice (a patch's class and the game itself load ``Settings``, whose logger starts
    log4j, each in a class loader of its own): to the main menu 17 s without, 35 with it (2027-01-01, M1 Max). log4j finds its own
    plugins without the list (the index in its jar); the one plugin that needs it is Sentry's, the makers' crash reports, which they
    have switched off in this build (J:core/STSSentry.java: ``sendToSentry = false``, a made-up address), and it goes with it. Everything else is the game's text: the same lines in the same
    places. No class of the game's or of any mod's is touched, so it goes with whatever mods are there."""
    try:
        with zipfile.ZipFile(jar) as z:
            text = z.read("log4j2.xml").decode("utf-8")
        quick = re.sub(r'(<configuration\b[^>]*?)\s+packages="[^"]*"', r"\1", text, count=1, flags=re.IGNORECASE)
        if quick == text:
            return None
        quick = re.sub(r"[ \t]*<Sentry\b[^>]*/>[ \t]*\r?\n?", "", quick, flags=re.IGNORECASE)
        quick = re.sub(r'[ \t]*<appender-?ref\b[^>]*\bref="Sentry"[^>]*/>[ \t]*\r?\n?', "", quick, flags=re.IGNORECASE)
        if "sentry" in quick.lower():
            return None  # (settings of another shape: the game's own, as ever)
        path = game / QUICK_LOGGING
        path.write_text(quick, encoding="utf-8")
        return path
    except (OSError, KeyError, UnicodeDecodeError, zipfile.BadZipFile):
        return None


def copy_mods(game: Path, jars: dict[str, Path]) -> list[str]:
    """Plain copies of the mods' ``jars`` (name -> file) in ``game/mods``; one is copied again when its source's size or
    modification time differs (or a link of the layout before 2026-12-02 is in its place). Returns the names copied."""
    mods = game / "mods"
    mods.mkdir(exist_ok=True)
    copied = []
    for name, src in jars.items():
        dst = mods / name
        if dst.is_symlink():
            dst.unlink()
        st = src.stat()
        if dst.exists() and (dst.stat().st_size, dst.stat().st_mtime_ns) == (st.st_size, st.st_mtime_ns):
            continue
        tmp = mods / f".{name}.tmp"  # (in the same folder: the replace is atomic, a killed copy leaves no half jar)
        try:
            shutil.copy2(src, tmp)  # (the modification time with it: the comparison above)
            os.replace(tmp, dst)
        except PermissionError as e:
            raise SystemExit(f"cannot write {dst} ({e}): is a game started from this folder still running?") from None
        copied.append(name)
    return copied


def pinned_profile(profile_dir: Path) -> dict:
    """The pinned profile, ``profile.json`` of ``profile_dir`` checked against ``profile.sha256`` and parsed. The pin is
    of the file as committed, with LF line endings; a checkout whose git rewrote them as CRLF (Git for Windows'
    default, ``core.autocrlf``) holds the same profile, so CRLF counts as LF (a player's ``./play`` was refused over
    it, 2026-12-05). The profile is the agent's own, written into the game folder it runs the game in, never one of
    the player's: the refusal says so and how to put the file back."""
    raw = (profile_dir / "profile.json").read_bytes().replace(b"\r\n", b"\n")
    want = (profile_dir / "profile.sha256").read_text().split()[0]
    if hashlib.sha256(raw).hexdigest() != want:
        raise SystemExit("refusing to run: data/profile/profile.json does not match profile.sha256. It is the agent's "
                         "own game profile, not one of yours, and has to stay as it came: put it back with "
                         "`git checkout -- data/profile/profile.json`, or download the folder again")
    profile = json.loads(raw)
    if profile["format"] != 1:
        raise SystemExit(f"unsupported profile format {profile['format']}")
    return profile


def profile_prefs(profile: dict, final_act: bool, screen_shake: bool = False,
                  language: str = "eng") -> dict[str, dict[str, str]]:
    """The pref files to write (name -> entries, as strings): the pinned profile's, with the final
    act's overlay on ``STSPlayer`` when ``final_act`` (module docs), and the game's screen shake on only with
    ``screen_shake`` (`SCREEN_SHAKE`; the profile's pin stays on the base file, as for the final act), in ``language``
    (`LANGUAGES`)."""
    prefs = {name: {k: str(v) for k, v in entries.items()} for name, entries in profile["prefs"].items()}
    if final_act:
        clash = {k: prefs["STSPlayer"][k] for k in FINAL_ACT_PREFS if k in prefs["STSPlayer"]}
        if clash:
            raise SystemExit(f"the pinned profile already sets {clash}: the final act's overlay expects none")
        prefs["STSPlayer"] = {**prefs["STSPlayer"], **FINAL_ACT_PREFS}
    name, key = SCREEN_SHAKE
    prefs[name] = {**prefs[name], key: "true" if screen_shake else "false"}
    name, key = LANGUAGE
    prefs[name] = {**prefs[name], key: language.upper()}
    return prefs


def window_ok(width: int, height: int) -> bool:
    """Whether the bridge runs in a window of this size: 16:9 (what it is tested in; a bridge mod before version 26 also
    needs it to click Calling Bell's tip: `agent.TIP_GOT_IT`. Another shape: ``--fullscreen``) and at least the game's own
    minimum (800 x 450, J:desktop/DesktopLauncher.java ``loadSettings``)."""
    return width * 9 == height * 16 and 800 <= width <= 7680


# `--fullscreen`'s size in ``info.displayconfig``: larger than any desktop. The game then takes the desktop's own size and
# writes it back (J:desktop/DesktopLauncher.java ``loadSettings``: a full-screen size past the desktop's is the desktop's),
# so the launcher need not know the screen. The window's size, which the file no longer holds then, waits in `WINDOW_KEPT`.
FULLSCREEN_SIZE = (32000, 18000)
WINDOW_KEPT = "window.kept"


# What the player set in the control panel (`advisor.Kept` writes it, launch reads it at the next start): the two delays, the
# animations' speed and which panels are shown.
CONTROLS_KEPT = "controls.kept.json"
# The fastest a fight goes (``launch --animation-speed``; the bridge mod's `AnimationSpeed`; its slider ends at 2).
ANIMATION_SPEED_MAX = 5.0


def kept_controls(path: Path) -> dict:
    """The settings `CONTROLS_KEPT` holds: ``delay`` and ``macro_delay`` (seconds), ``animation_speed``, ``log`` and ``deck``
    (whether each panel is shown; an older file's ``controls`` is not read: the control panel starts shown); what is missing or not of its kind is left out."""
    try:
        held = json.loads(Path(path).read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}
    if not isinstance(held, dict):
        return {}
    from .advisor import MAX_DELAY

    out = {k: float(v) for k in ("delay", "macro_delay")
           if isinstance(v := held.get(k), (int, float)) and not isinstance(v, bool) and 0.0 <= v <= MAX_DELAY}
    if isinstance(v := held.get("animation_speed"), (int, float)) and not isinstance(v, bool) and 1.0 <= v <= ANIMATION_SPEED_MAX:
        out["animation_speed"] = float(v)
    return {**out, **{k: held[k] for k in ("log", "deck") if isinstance(held.get(k), bool)}}


def keep_controls(path: Path, moved: dict) -> None:
    """Writes ``moved`` over what `CONTROLS_KEPT` holds (whole: a reader never sees half a file)."""
    path = Path(path)
    part = path.with_suffix(".part")
    part.write_text(json.dumps({**kept_controls(path), **moved}, indent=1) + "\n", encoding="utf-8")
    part.replace(path)


def window_size(game: Path, asked: tuple[int, int] | None, pinned: tuple[int, int]) -> tuple[tuple[int, int], str]:
    """The window's size for a launch from ``game``, and where it comes from: ``asked`` (``launch --window``); else
    the one the game directory holds (``kept``: the last launch's, or one chosen in the game's own settings, which
    writes the same ``info.displayconfig``) when the bridge runs in it (`window_ok`); else the pinned profile's
    (``pinned``). After a full-screen launch the file holds the screen's size: the window's is `WINDOW_KEPT`'s."""
    if asked is not None:
        return asked, "asked"
    kept = game / WINDOW_KEPT
    try:
        lines = (kept if kept.exists() else game / "info.displayconfig").read_text().split()
        held = (int(lines[0]), int(lines[1]))
    except (OSError, ValueError, IndexError):
        return pinned, "pinned"
    if held == pinned or not window_ok(*held):
        return pinned, "pinned"
    return held, "kept"


def prepare(game: Path, files: GameFiles, agent_command: str, *, check_jar: bool = True, fps: int | None = None,
            final_act: bool = False, mod_jar: Path | None = None,
            window: tuple[int, int] | None = None, verbose: bool = False,
            rng_fix: bool = False, screen_shake: bool = False, fullscreen: bool = False,
            language: str = "eng", alone: bool = False) -> tuple[tuple[int, int], str]:
    """Materializes ``game`` (creating it, or reusing one marked by ``MARKER``) for one launch with ``files``
    (`game_files`: the game's jar and Java stay where they are; the three mods' jars are copied in, `copy_mods`).
    ``fps`` overrides the profile's frame cap (and turns vsync off): at 10 fps the game's frame
    time is the engine's tick (``TICK`` = 0.1 s), so frame-counted logic such as Discovery's
    regenerations (3 at the tick, 16 at 60 fps: DESIGN V20) runs as in the engine. ``final_act``:
    the profile's final-act overlay (module docs; a heart run). ``mod_jar``: a bridge mod jar to run in place of the
    installed ``SelfStsBridge.jar`` (a development build: `launch`'s SELFSTS_MOD_JAR). ``window``: the game window's
    size (`window_size`: asked for here, else the one this directory holds, else the pinned profile's 1280 x 720);
    the rest of the display config (the frame cap, windowed, vsync) is the profile's at every launch. ``fullscreen``
    (``launch --fullscreen``): this launch fills the screen (`FULLSCREEN_SIZE`); the window's size is kept for the next
    one without it. Returns the window's size and where it came from.

    ``verbose`` (CommunicationMod's own option; off since 2026-12-05, ``launch --verbose-game-log`` on): the mod logs
    every message it sends and receives, the whole game state each time. **It must stay off for a run a human plays.**
    ModTheSpire started with ``--mods`` presses its own Play button, which redirects the game's output into a text
    area that is never trimmed (``ModSelectWindow``, ``MessageConsole``: its line limit is commented out), so every
    log line stays in the game's memory. That buffer doubles as it fills, and at 10 x 2^24 characters (about 168
    MB of log) the next doubling needs 671 MB beside the 336 MB it holds: more than ``-Xmx1G``. While a human plays
    the agent polls ten times a second and each reply is a state of about 9 KB, so the log reached that in 26 to 29
    minutes and the game froze or died of OutOfMemoryError (a streamer's four runs, each at 168-169 MB of
    ``game.log``; notes/communication-mod-notes.md). ``messages.ndjson`` holds every message anyway.

    ``rng_fix`` (``launch --rng-fix``): the RNG Fix mod's jar (``game.json``'s ``rngfix``) is copied in beside the
    three. ``language`` (``launch --language``): the game's language (`LANGUAGES`). ``screen_shake`` (``launch --turn-on-screen-shake``): the game's screen shake on (`SCREEN_SHAKE`: off by
    default; the game's own options screen still turns it on or off for the rest of a launch)."""
    root = repo_root()
    profile_dir = root / "data/profile"
    jar = files.game_jar
    if check_jar:  # (`jar_check`: the pinned build silently, V2.2 or newer with a note, older refused)
        playable, note = jar_check(jar, (profile_dir / "jar.sha256").read_text().split()[0])
        if not playable:
            # (No jar and no game.json: a player who has not run the setup in this folder. The folder searched says more
            # than the development layout's missing file.)
            raise SystemExit(f"refusing to run: {(not jar.exists() and no_game_json(root)) or note}")
        if note:
            print(f"[launch] {note}", flush=True)
    profile = pinned_profile(profile_dir)
    if mod_jar is not None:
        files = dataclasses.replace(files, bridge_mod=Path(mod_jar))
    for need in files.needed(alone):
        if not need.exists():
            raise SystemExit(f"missing {need}: find your game and the mods first: uv run python setup_game.py "
                             "(README.md)")

    if game.exists() and not (game / MARKER).exists() and any(game.iterdir()):
        raise SystemExit(f"refusing to use {game}: not empty and not marked by {MARKER}")
    game.mkdir(parents=True, exist_ok=True)
    (game / MARKER).write_text("sts bridge game directory (sts_bridge.gamedir)\n")
    for old in ("desktop-1.0.jar", "ModTheSpire.jar", "jre"):  # the links of the layout before 2026-12-02
        if (game / old).is_symlink():
            (game / old).unlink()
    if rng_fix and (files.rngfix is None or not files.rngfix.exists()):
        raise SystemExit('--rng-fix: game.json names no "rngfix" (the RNG Fix mod\'s rngFix.jar), or the file is gone')
    copy_mods(game, files.mods(rng_fix, alone))

    for d in ("saves", "runs", *PREFS_DIRS):
        shutil.rmtree(game / d, ignore_errors=True)
    prefs = profile_prefs(profile, final_act, screen_shake, language)
    for d in PREFS_DIRS:
        (game / d).mkdir()
        for name, entries in prefs.items():
            # Pref files are JSON maps of strings (SaveHelper.getPrefs reads them with Gson).
            (game / d / name).write_text(json.dumps(entries, indent=2), encoding="utf-8")
    display = [str(x) for x in profile["display_config"]]  # width, height, fps, fullscreen, wfs, vsync
    size, source = window_size(game, window, (int(display[0]), int(display[1])))
    display[0], display[1] = str(size[0]), str(size[1])
    if fullscreen:
        (game / WINDOW_KEPT).write_text(f"{size[0]}\n{size[1]}\n")
        display[0], display[1], display[3] = str(FULLSCREEN_SIZE[0]), str(FULLSCREEN_SIZE[1]), "true"
    else:
        (game / WINDOW_KEPT).unlink(missing_ok=True)
    if fps is not None:
        display[2], display[5] = str(fps), "false"
    (game / "info.displayconfig").write_text("".join(f"{line}\n" for line in display))

    if alone:  # (our own mod starts the agent, ``launch --pipe``: a copy of CommunicationMod's an earlier launch left here goes)
        old = game / "mods" / "CommunicationMod.jar"
        try:
            old.unlink(missing_ok=True)
        except PermissionError as e:  # (Windows: a game that runs holds it)
            raise SystemExit(f"cannot remove {old} ({e}): is a game started from this folder still running?") from None
        return size, source
    cfg = game / "home" / mts_config() / "CommunicationMod"
    cfg.mkdir(parents=True, exist_ok=True)
    # java.util.Properties: '\' escapes, so the command must not contain one (`launch.command_path` writes a Windows
    # path with forward slashes), and the file is read as ISO-8859-1 (`properties_escape`).
    if "\\" in agent_command:
        raise ValueError("the agent command must not contain a backslash")
    (cfg / "config.properties").write_text(
        "\n".join(
            [
                f"command={properties_escape(agent_command)}",
                "runAtGameStart=true",
                f"verbose={'true' if verbose else 'false'}",
                # Seconds the game waits for the agent's "ready" (the agent loads the engine first).
                "maxInitializationTimeout=60",
                "",
            ]
        ),
        encoding="ascii",
    )
    return size, source
