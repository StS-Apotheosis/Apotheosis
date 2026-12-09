"""The RNG Fix mod's seeding in the bridge's engine (``launch --rng-fix``): **play only**.

The RNG Fix mod (Steam Workshop 2181005326, github.com/nferris165/RngFix) gives each of the game's random streams a seed
of its own; a game that runs it is followed only by an engine seeded the same way (`sts_engine::rng::fix`, which came
as the public repository's pull request #2).

**The rule (the user, 2026-12-05): the mode is never on in training, and the training code is bit for bit what it
was.** It holds by construction, in three parts:

1. The engine's mode is behind the Cargo feature ``rng-fix``. No build of the development repository has it (what
   every training machine, its CI and its oracle build): there the engine cannot seed as the mod does, whatever the
   environment says. The released engine package alone has it (the release's ``engine/pyproject.toml``).
2. In a build that has it, the mode is off when a process starts and only a call turns it on (``set_rng_fix``): the
   engine reads no environment.
3. Only this module makes that call (and the released wheel's smoke test, once on and off). ``launch --rng-fix`` (or
   ``launch --resume RUN_DIR`` of a run whose job.json recorded the mode: `launch.resolve_rng_fix`) writes `ENV` into the environment of the game it starts; the agent (the game's child) and the agent's workers
   (``python -m sts_bridge.search``, ``.estimate``, ``.winif``) inherit it, and each calls `apply` before it makes a
   game. Nothing but the bridge, the engine and the release's own files may name the mode: the development
   repository's tests and its merge queue's tripwire hold the trainer, the env's Python, the kits and the scripts to
   that.

It cannot be gated against the oracle (the oracle is the game without mods): its evidence is the seeds checked against
the game's own ``Random`` class (the engine's unit test) and runs of the real game with the mod under
``--recover-check 1``, which compares every stream's state at every decision (notes/communication-mod-notes.md).
"""

from __future__ import annotations

import os

# The bridge's own variable: read here and nowhere else (never by the engine).
ENV = "SELF_STS_RNG_FIX"
NO_MODE = ("this engine was built without the RNG Fix mode (the Cargo feature rng-fix: the release's engine wheels "
           "from 1.2.0 have it; a build from the development checkout has not, on purpose, since the mode is for play "
           "only)")


def compiled() -> bool:
    """Whether this process's engine has the mode at all (an engine older than the option: no)."""
    import sts_env._native as native

    return bool(getattr(native, "rng_fix_compiled", lambda: False)())


def ask(environ, on: bool) -> None:
    """Writes one launch's or one job's word into ``environ``: `ENV` set for the mode, removed without it (a variable
    left in a player's shell must not seed the engine against a game that runs without the mod)."""
    if on:
        environ[ENV] = "1"
    else:
        environ.pop(ENV, None)


def wanted(environ=None) -> bool:
    return (os.environ if environ is None else environ).get(ENV) == "1"


def apply(environ=None) -> bool:
    """Turns the engine's mode on when ``environ`` (default this process's) asks for it, before the process makes its
    first game; returns whether the mode is on. Asked for on an engine without it, the process stops (`NO_MODE`):
    a run out of step from its first stream is worth nothing."""
    if not wanted(environ):
        return False
    import sts_env._native as native

    if not compiled():
        raise SystemExit(f"{ENV}=1: {NO_MODE}")
    native.set_rng_fix(True)
    return bool(native.rng_fix())
