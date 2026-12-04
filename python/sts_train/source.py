"""The source tree a process runs from: its git commit, and whether its engine differed from it.

A replay of a run's episodes against the jar (``scripts/replay-check``) is exact only on the
engine the run used, so ``ppo.py`` and ``eval.py`` record this with every checkpoint, summary and
replay export. Stdlib only, Python 3.9+: ``scripts/sync_to_remote.sh`` also runs this file on the
Mac (``python3 python/sts_train/source.py --stamp``) to write the stamp below into each mirror.

``source_info()`` tries, in order:

1. ``git`` in the checkout this package lives in (the Mac, or a mirror synced from the main
   checkout, which carries ``.git``): ``rev-parse HEAD`` and ``status --porcelain``;
2. the stamp ``target/sts-source.json`` that ``scripts/sync_to_remote.sh`` writes into the
   mirror (a worktree's mirror has no git; ``target/`` is git-ignored, so syncs leave it alone).
   The script removes it before the rsync, computes it before and after, and writes it only if
   the two agree;
3. ``$STS_GIT_HASH`` (whether the tree was dirty is then unknown);
4. ``"unknown"``.

``dirty`` is True when a path that can change the engine differs from the commit: anything
outside ``NON_ENGINE`` (the trainer, tools, scripts, docs and notes), which fails closed for any
new directory. None means unknown. ``dirty_paths`` lists every differing path, and
``engine_dirty_paths`` the ones that make it dirty.

With ``native`` (the loaded ``sts_env._native`` file), ``dirty`` also becomes None (with
``stale_native`` saying why) when that module is older than the newest file uv's cache keys name
(``[tool.uv] cache-keys`` in pyproject.toml, plus rust-toolchain.toml): then the process was not
launched through ``uv run``, which rebuilds it, and runs an older engine than the tree's.
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
import time

STAMP = os.path.join("target", "sts-source.json")
# Paths that neither build the engine (sts-engine, sts-env, sts_env._native, the oracle) nor
# change an exported episode's inputs. Everything else counts, so a new directory fails closed.
NON_ENGINE = ("python/sts_train/", "tools/", "scripts/", "docs/", "notes/")


def _git(args: list[str], cwd: str) -> str | None:
    try:
        # --no-optional-locks: status must not take the index lock (every sync runs it).
        p = subprocess.run(
            ["git", "--no-optional-locks", *args], cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, timeout=60
        )
    except (OSError, subprocess.SubprocessError):
        return None
    return p.stdout.decode("utf-8", "replace") if p.returncode == 0 else None


def porcelain_paths(out: str) -> list[str]:
    """The paths of ``git status --porcelain=v1 -z`` output (both names of a rename or copy)."""
    toks = out.split("\0")
    paths: list[str] = []
    i = 0
    while i < len(toks):
        t = toks[i]
        i += 1
        if len(t) < 4:
            continue
        paths.append(t[3:])
        if "R" in t[:2] or "C" in t[:2]:
            if i < len(toks) and toks[i]:
                paths.append(toks[i])
            i += 1
    return paths


def dirty_fields(paths: list[str]) -> dict:
    """``dirty`` (a path outside ``NON_ENGINE`` differs), ``dirty_count``, ``dirty_paths`` (all)
    and ``engine_dirty_paths`` (those outside ``NON_ENGINE``)."""
    engine = sorted(p for p in paths if not p.startswith(NON_ENGINE))
    return {"dirty": bool(engine), "dirty_count": len(paths), "dirty_paths": sorted(paths), "engine_dirty_paths": engine}


def git_source(root: str) -> dict | None:
    """The commit and dirty state of the git checkout whose top level is ``root``, else None
    (no git, or ``root`` is not a checkout's top level: a mirror inside some other repository)."""
    top = _git(["rev-parse", "--show-toplevel"], root)
    head = _git(["rev-parse", "HEAD"], root)
    if not top or not head or os.path.realpath(top.strip()) != os.path.realpath(root):
        return None
    info: dict = {"commit": head.strip(), "from": "git"}
    st = _git(["status", "--porcelain=v1", "-z", "--untracked-files=normal"], root)
    if st is None:
        info.update(dirty=None, dirty_count=None, dirty_paths=[], engine_dirty_paths=[])
    else:
        info.update(dirty_fields(porcelain_paths(st)))
    return info


def read_stamp(root: str) -> dict | None:
    """The stamp ``scripts/sync_to_remote.sh`` wrote into the mirror at ``root``, if valid."""
    try:
        with open(os.path.join(root, STAMP)) as f:
            s = json.load(f)
    except (OSError, ValueError):
        return None
    if not isinstance(s, dict) or not isinstance(s.get("commit"), str) or not s["commit"]:
        return None
    s["from"] = "stamp"
    return s


def unknown(commit: str = "unknown", source: str = "none") -> dict:
    return {"commit": commit, "dirty": None, "dirty_count": None, "dirty_paths": [], "engine_dirty_paths": [], "from": source}


def cache_key_files(root: str) -> list[str] | None:
    """The files that ``[tool.uv] cache-keys`` in ``root/pyproject.toml`` names (uv rebuilds
    ``sts_env._native`` when one changes), plus ``rust-toolchain.toml``; None if unreadable."""
    try:
        import tomllib  # Python 3.11+ (the trainer's floor; the sync script never gets here)
        from pathlib import Path

        with open(os.path.join(root, "pyproject.toml"), "rb") as f:
            keys = tomllib.load(f)["tool"]["uv"]["cache-keys"]
        files = {str(p) for k in keys if isinstance(k, dict) and "file" in k for p in Path(root).glob(k["file"]) if p.is_file()}
    except (ImportError, OSError, KeyError, TypeError, ValueError):
        return None
    tc = os.path.join(root, "rust-toolchain.toml")
    if os.path.exists(tc):
        files.add(tc)
    return sorted(files)


def native_staleness(native: str, root: str) -> str | None:
    """Why the loaded native module ``native`` may be an older engine than the tree at ``root``
    (module docs), or None."""
    files = cache_key_files(root)
    if not files:
        return f"cannot read uv's cache keys in {root}/pyproject.toml to check {os.path.basename(native)}"
    try:
        built = os.stat(native).st_mtime
        newest = max(files, key=lambda p: os.stat(p).st_mtime)
        changed = os.stat(newest).st_mtime
    except OSError as e:
        return f"cannot compare {native} with the tree: {e}"
    if built < changed:
        return (
            f"{os.path.basename(native)} is older than {os.path.relpath(newest, root)}: "
            "the tree changed after the engine was built (launch through `uv run`, which rebuilds it)"
        )
    return None


def default_roots() -> list[str]:
    """The checkout this file lives in (python/sts_train/source.py), then the working directory."""
    here = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    return list(dict.fromkeys([here, os.getcwd()]))


def source_info(roots: list[str] | None = None, native: str | None = None) -> dict:
    """``{commit, dirty, dirty_count, dirty_paths, engine_dirty_paths, from}`` (module docs),
    plus ``stale_native`` when ``native`` is given and stale; ``from`` is ``git``, ``stamp``,
    ``env`` or ``none``. Call it once at start-up: a sync during a long run rewrites the tree and
    the stamp, not the code already loaded."""
    roots = roots or default_roots()
    info, root = None, None
    for r in roots:
        info, root = git_source(r), r
        if info:
            break
    if not info:
        for r in roots:
            info, root = read_stamp(r), r
            if info:
                break
    if not info:
        env = os.environ.get("STS_GIT_HASH")
        return unknown(env, "env") if env else unknown()
    if native:
        why = native_staleness(native, root)
        if why:
            info.update(dirty=None, stale_native=why)
    return info


def describe(src: dict) -> str:
    """``abcdef123456`` / ``abcdef123456 (dirty: 3 engine paths)`` / ``… (dirty: unknown …)``."""
    c = str(src.get("commit", "unknown"))[:12]
    if src.get("dirty") is None:
        return f"{c} (dirty: unknown, from {src.get('from')}{': ' + src['stale_native'] if src.get('stale_native') else ''})"
    return f"{c} (dirty: {len(src.get('engine_dirty_paths') or [])} engine paths)" if src["dirty"] else c


USAGE = """usage: python3 python/sts_train/source.py --stamp [--same-as -]
  --stamp            the stamp for the git checkout at the working directory (JSON)
  --same-as -        only if it equals the stamp on stdin (synced_at aside); else exit 3"""


def main(argv: list[str]) -> int:
    if argv not in (["--stamp"], ["--stamp", "--same-as", "-"]):
        print(USAGE, file=sys.stderr)
        return 2
    g = git_source(os.getcwd())
    if g is None:
        print("source.py: the working directory is not a git checkout's top level", file=sys.stderr)
        return 1
    del g["from"]
    if "--same-as" in argv:
        try:
            before = json.loads(sys.stdin.read())
            before.pop("synced_at", None)
        except (ValueError, AttributeError):
            before = None
        if before != g:
            print("source.py: the checkout changed during the sync; no stamp", file=sys.stderr)
            return 3
    g["synced_at"] = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    print(json.dumps(g, sort_keys=True))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
