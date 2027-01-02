#!/usr/bin/env python3
"""Finds your Slay the Spire install and the two mods it needs, and writes where they are to ``game.json``, which
``./play`` (``play.cmd`` on Windows) reads.

    uv run python setup_game.py                     # finds a Steam install and the Workshop mods by itself
    uv run python setup_game.py --game PATH         # the game's folder (the one holding desktop-1.0.jar), or SlayTheSpire.app
    uv run python setup_game.py --mods DIR          # a folder holding ModTheSpire.jar and BaseMod.jar
    uv run python setup_game.py --mts JAR --basemod JAR

(``uv run python`` is the same on every system; any Python 3.9 or later runs it too.) Nothing of the game is copied or linked and nothing in your install
changes. ``game.json`` holds absolute paths, and you may edit it by hand (JSON: on Windows write a path's backslashes twice, or use forward slashes)::

    {"game_jar": ".../desktop-1.0.jar",            the game's jar
     "java": ".../jre/bin/java",                   the game's own Java 8 (jre\\bin\\java.exe on Windows)
     "modthespire": ".../ModTheSpire.jar", "basemod": ".../BaseMod.jar"}

and optionally ``bridge_mod`` and ``launcher`` (default ``mod/SelfStsBridge.jar`` and ``mod/SelfStsLaunch.jar`` here),
``game_dir`` (default ``bridge-game/`` here), ``rngfix`` (the RNG Fix mod's ``rngFix.jar``, for ``./play --rng-fix``) and
``communicationmod`` (CommunicationMod 1.2.1's jar, for ``./play --bridge communicationmod``, the way before version 2.2): these two are
written when the jar is found beside the others (or named, ``--commod JAR``). ``./play`` runs the game from that folder with its own profile and
settings and small copies of the mods' jars, so your saves, your profile and your ModTheSpire settings are never
read or written (``sts_bridge.gamedir``).

Run it again after the game or a mod moves (an update in place needs nothing). macOS, Linux and Windows; the standard
library only, Python 3.9 or later.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
MODS = {"mts": "ModTheSpire.jar", "basemod": "BaseMod.jar"}
MOD_KEYS = {"mts": "modthespire", "basemod": "basemod"}  # game.json's keys
COMMOD = "CommunicationMod.jar"  # optional since version 2.2, for ./play --bridge communicationmod
RNG_FIX = "rngFix.jar"  # the RNG Fix mod (Steam Workshop 2181005326): optional, for ./play --rng-fix
COMMOD_VERSION = "1.2.1"  # the bridge mod patches CommunicationMod 1.2.1's command executor
STS_APP_ID = "646570"


def windows() -> bool:
    return sys.platform == "win32"


def registry_values(wanted) -> list[str]:
    """Windows' registry values for ``wanted``, a list of ``(hive name, key, value name)``; a value name ``*/NAME``
    reads NAME of every subkey. Missing keys are skipped; on other systems nothing."""
    try:
        import winreg
    except ImportError:
        return []
    out = []
    for hive, key, name in wanted:
        try:
            with winreg.OpenKey(getattr(winreg, hive), key) as k:
                if not name.startswith("*/"):
                    out.append(str(winreg.QueryValueEx(k, name)[0]))
                    continue
                for i in range(winreg.QueryInfoKey(k)[0]):
                    try:
                        with winreg.OpenKey(k, winreg.EnumKey(k, i)) as sub:
                            out.append(str(winreg.QueryValueEx(sub, name[2:])[0]))
                    except OSError:
                        pass
        except OSError:
            pass
    return out


def program_files(environ=None) -> list[Path]:
    """Windows' program folders (``%ProgramFiles(x86)%``, ``%ProgramFiles%``, else their usual places)."""
    environ = os.environ if environ is None else environ
    given = [environ.get("ProgramFiles(x86)"), environ.get("ProgramFiles")]
    return [Path(p) for p in dict.fromkeys([*given, r"C:\Program Files (x86)", r"C:\Program Files"]) if p]


def steam_roots(home: Path | None = None, environ=None) -> list[Path]:
    """Steam's folders that exist. Windows: the registry's (``HKCU\\Software\\Valve\\Steam`` SteamPath, ``HKLM``'s
    InstallPath), then ``Program Files (x86)\\Steam``; macOS and Linux: the usual places under ``home``."""
    home = Path.home() if home is None else home
    if windows():
        reg = registry_values([("HKEY_CURRENT_USER", r"Software\Valve\Steam", "SteamPath"),
                               ("HKEY_LOCAL_MACHINE", r"SOFTWARE\WOW6432Node\Valve\Steam", "InstallPath"),
                               ("HKEY_LOCAL_MACHINE", r"SOFTWARE\Valve\Steam", "InstallPath")])
        roots = [*(Path(p) for p in reg), *(p / "Steam" for p in program_files(environ))]
    elif sys.platform == "darwin":
        roots = [home / "Library/Application Support/Steam"]
    else:
        roots = [home / ".steam/steam", home / ".local/share/Steam",
                 home / ".var/app/com.valvesoftware.Steam/.local/share/Steam"]
    return [r for r in roots if r.exists()]


def vdf_paths(text: str) -> list[str]:
    """The ``"path"`` values of a ``libraryfolders.vdf`` (a backslash is written twice there)."""
    return [p.replace("\\\\", "\\") for p in re.findall(r'"path"\s+"([^"]+)"', text)]


def steam_libraries(roots: list[Path] | None = None) -> list[Path]:
    """Every Steam library's ``steamapps`` (the default one and those ``libraryfolders.vdf`` lists)."""
    libs = []
    for root in steam_roots() if roots is None else roots:
        libs.append(root / "steamapps")
        for vdf in (root / "steamapps/libraryfolders.vdf", root / "config/libraryfolders.vdf"):
            if vdf.exists():
                libs += [Path(p) / "steamapps" for p in vdf_paths(vdf.read_text(encoding="utf-8", errors="replace"))]
    seen, out = set(), []
    for lib in libs:
        key = os.path.normcase(os.path.realpath(lib))
        if key not in seen and lib.exists():
            seen.add(key)
            out.append(lib)
    return out


def game_folder(path: Path) -> Path | None:
    """The folder holding desktop-1.0.jar and jre/ for ``path``: that folder, an app bundle, or a Steam install's folder."""
    for cand in (path, path / "Contents/Resources", path / "SlayTheSpire.app/Contents/Resources", path / "game"):
        if (cand / "desktop-1.0.jar").exists():
            return cand
    return None


def game_java(game: Path) -> Path:
    """The game's own Java in its folder."""
    return game / "jre/bin" / ("java.exe" if windows() else "java")


def find_game(libraries: list[Path], home: Path | None = None, environ=None) -> Path | None:
    """The game's folder: a Steam library's, else the usual places of a GOG install (Windows: the registry's GOG
    games too) or, on macOS, of the app."""
    home = Path.home() if home is None else home
    cands = [lib / "common/SlayTheSpire" for lib in libraries]
    if windows():
        gog = registry_values([("HKEY_LOCAL_MACHINE", r"SOFTWARE\WOW6432Node\GOG.com\Games", "*/path"),
                               ("HKEY_LOCAL_MACHINE", r"SOFTWARE\GOG.com\Games", "*/path")])
        cands += [Path(p) for p in gog]
        for name in ("Slay the Spire", "SlayTheSpire"):
            cands += [Path(r"C:\GOG Games") / name, *(p / "GOG Galaxy/Games" / name for p in program_files(environ)),
                      *(p / "GOG Games" / name for p in program_files(environ))]
    elif sys.platform == "darwin":
        cands += [Path("/Applications/SlayTheSpire.app"), Path("/Applications/Slay the Spire.app"),
                  home / "Applications/SlayTheSpire.app", home / "Applications/Slay the Spire.app"]
    else:
        cands += [home / "GOG Games/Slay the Spire", home / "GOG Games/SlayTheSpire"]
    for c in cands:
        found = game_folder(c)
        if found:
            return found
    return None


def find_mods(dirs: list[Path]) -> dict[str, Path]:
    """`MODS`' jars in ``dirs`` (each searched two levels deep: a Workshop item is a folder of its own)."""
    found = {}
    for d in dirs:
        if not d.exists():
            continue
        for key, name in MODS.items():
            if key in found:
                continue
            for hit in [d / name, *sorted(d.glob(f"*/{name}")), *sorted(d.glob(f"*/*/{name}"))]:
                if hit.is_file():
                    found[key] = hit
                    break
    return found


def find_jar(dirs: list[Path], name: str) -> Path | None:
    """``name`` in ``dirs``, searched as `find_mods` searches them (an optional mod's jar), or None."""
    for d in dirs:
        if d.exists():
            for hit in [d / name, *sorted(d.glob(f"*/{name}")), *sorted(d.glob(f"*/*/{name}"))]:
                if hit.is_file():
                    return hit
    return None


def commod_version(jar: Path) -> str | None:
    try:
        with zipfile.ZipFile(jar) as z:
            return json.loads(z.read("ModTheSpire.json")).get("version")
    except (OSError, KeyError, ValueError, zipfile.BadZipFile):
        return None


def discover(game_arg: Path | None, mod_dirs: list[Path], given: dict[str, Path | None],
             libraries: list[Path] | None = None, home: Path | None = None) -> tuple[dict | None, str | None]:
    """``(game.json's required entries, None)``, or ``(None, what was not found)``: the game from ``game_arg`` or
    `find_game`, the mods from ``mod_dirs``, the Steam Workshop's folders, the game's folder and its ``mods/``, each
    replaced by a jar named in ``given``. With them ``rngfix`` and ``communicationmod`` when those mods' jars are in one of those folders."""
    libraries = steam_libraries() if libraries is None else libraries
    game = game_folder(game_arg.expanduser().absolute()) if game_arg else find_game(libraries, home)
    if game is None:
        return None, (f"no Slay the Spire install found{f' at {game_arg}' if game_arg else ''}: pass --game with the "
                      "folder that holds desktop-1.0.jar (on macOS, SlayTheSpire.app)")
    java = game_java(game)
    if not java.exists():
        return None, f"{game} has no {java.relative_to(game)} (the game's own Java 8): is it the game's folder?"
    workshop = [lib / f"workshop/content/{STS_APP_ID}" for lib in libraries]
    dirs = [*(d.expanduser().absolute() for d in mod_dirs), *workshop, game, game / "mods"]
    mods = find_mods(dirs)
    for key in MODS:
        if given.get(key):
            mods[key] = given[key].expanduser().absolute()
    missing = [MODS[k] for k in MODS if k not in mods or not mods[k].is_file()]
    if missing:
        return None, (f"not found: {', '.join(missing)}. Subscribe to ModTheSpire and BaseMod "
                      "in the Steam Workshop (start the game once from Steam so they download), or pass --mods DIR, a "
                      "folder holding the two jars (README.md says where to get them without Steam).")
    rng_fix = find_jar(dirs, RNG_FIX)
    commod = given["commod"].expanduser().absolute() if given.get("commod") else find_jar(dirs, COMMOD)
    if commod is not None and not commod.is_file():
        return None, f"no CommunicationMod.jar at {commod}"
    return {"game_jar": game / "desktop-1.0.jar", "java": java, **{MOD_KEYS[k]: mods[k] for k in MODS},
            **({"rngfix": rng_fix} if rng_fix else {}), **({"communicationmod": commod} if commod else {})}, None


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0], formatter_class=argparse.RawDescriptionHelpFormatter,
                                 epilog="See README.md for where to get the game and the mods.")
    ap.add_argument("--game", type=Path, help="the game's folder (holding desktop-1.0.jar), or SlayTheSpire.app")
    ap.add_argument("--mods", type=Path, action="append", default=[],
                    help="a folder holding the mods' jars (searched two levels deep; may be given more than once)")
    ap.add_argument("--mts", type=Path, help="ModTheSpire.jar")
    ap.add_argument("--basemod", type=Path, help="BaseMod.jar")
    ap.add_argument("--commod", type=Path, help="CommunicationMod.jar (version 1.2.1; optional, for ./play --bridge communicationmod)")
    ap.add_argument("--out", type=Path, default=HERE / "game.json", help="the file to write (default game.json here)")
    args = ap.parse_args(argv)

    found, why = discover(args.game, args.mods, {k: getattr(args, k) for k in (*MODS, "commod")})
    if found is None:
        print(f"setup_game.py: {why}")
        return 2
    sys.path.insert(0, str(HERE / "python"))
    from sts_bridge import gamedir  # (the file's format and the check ./play runs; standard library only)

    gamedir.write_game_json(args.out, found)
    files = gamedir.read_game_json(args.out)
    print(f"the game:          {files.game_jar.parent}")
    for key in MODS:
        print(f"{MODS[key] + ':':<18} {found[MOD_KEYS[key]]}")
    if found.get("rngfix"):
        print(f"{RNG_FIX + ':':<18} {found['rngfix']} (optional: ./play --rng-fix)")
    if found.get("communicationmod"):
        version = commod_version(found["communicationmod"])
        print(f"{COMMOD + ':':<18} {found['communicationmod']} (optional: ./play --bridge communicationmod"
              + (")" if version == COMMOD_VERSION else f", which needs its version {COMMOD_VERSION}; this is {version})"))
    print(f"written to {args.out}")

    ok = True
    for jar in (files.bridge_mod, files.launcher):
        if not jar.exists():
            ok = False
            print(f"{jar.name + ':':<18} missing at {jar} (it ships with the release: download it again)")
    playable, note = gamedir.jar_check(files.game_jar)
    if note is None:
        print("desktop-1.0.jar:   the build the engine was checked against (V2.2, 12-13-2020)")
    else:
        ok = ok and playable
        print(f"desktop-1.0.jar:   {note}")
    try:
        res = subprocess.run([str(files.java), "-version"], capture_output=True, text=True, timeout=30)
        line = (res.stderr or res.stdout).strip().splitlines()[:1]
        if res.returncode != 0:
            raise OSError(line[0] if line else f"exit {res.returncode}")
        print(f"the game's Java:   {line[0] if line else 'runs'}")
    except (OSError, subprocess.TimeoutExpired) as e:
        ok = False
        hint = (" On Apple silicon the game's Java is an Intel build: install Rosetta "
                "(softwareupdate --install-rosetta)." if sys.platform == "darwin" else "")
        print(f"the game's Java:   cannot run {files.java} ({e}).{hint}")
    print(f"ready: {'play' if windows() else './play'}" if ok else "written, with the warnings above")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
