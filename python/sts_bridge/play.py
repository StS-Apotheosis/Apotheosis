"""``./play`` (``play.cmd`` on Windows): the network plays a whole Ascension 20 run in the real game, Neow to the Heart
with the three keys, on a random seed.

    uv run python -m sts_bridge.play [launch's options]

Every option goes to `sts_bridge.launch` (``--help`` lists them; a later one wins over this module's ``--policy net
--ascension 20``); ``--seed`` or ``--seed-long`` replaces the random seed; ``--resume RUN_DIR --floor N`` or
``--resume-save FILE`` plays on from a save, ``--resume`` alone from one chosen in a list (`sts_bridge.picker`) (no seed
and no ascension added: they are the save's). On Windows the run's table and logs need UTF-8
mode (a console's code page is not UTF-8): ``play.cmd`` starts the interpreter with ``-X utf8``; started without it,
this module starts the interpreter again in that mode, and leaves Ctrl+C to that process (it closes the game).
"""

from __future__ import annotations

import random
import signal
import subprocess
import sys

SEED_OPTIONS = ("--seed", "--seed-long")
# A resumed run (`sts_bridge.launch`'s ``--resume RUN_DIR --floor N``, ``--resume-save FILE``): its seed and ascension
# are its save's.
RESUME_OPTIONS = ("--resume", "--resume-save")


def _names(argv: list[str], options: tuple[str, ...]) -> bool:
    return any(a in options or a.startswith(tuple(f"{o}=" for o in options)) for a in argv)


def has_seed(argv: list[str]) -> bool:
    """Whether ``argv`` names the run's seed (``--seed X``, ``--seed=X``, ``--seed-long N``, ``--seed-long=N``)."""
    return _names(argv, SEED_OPTIONS)


def resumes(argv: list[str]) -> bool:
    """Whether ``argv`` resumes a run (``--resume``, ``--resume-save``, or their ``=`` forms)."""
    return _names(argv, RESUME_OPTIONS)


def launch_argv(argv: list[str], rng: random.Random | None = None) -> list[str]:
    """`sts_bridge.launch`'s arguments for ``./play ARGV``: the network at Ascension 20, a random seed (a positive
    63-bit long, as the game's own) unless ``argv`` names one, then ``argv``; a resumed run (`resumes`) the network
    alone, its seed and ascension being its save's."""
    if resumes(argv):
        return ["--policy", "net", *argv]
    seed = [] if has_seed(argv) else ["--seed-long", str((rng or random.SystemRandom()).getrandbits(63) or 1)]
    return ["--policy", "net", "--ascension", "20", *seed, *argv]


def main(argv: list[str] | None = None) -> int:
    argv = list(sys.argv[1:] if argv is None else argv)
    if sys.platform == "win32" and not sys.flags.utf8_mode:
        # Ctrl+C reaches both processes: this one waits while the other closes the game (launch's `stop_game`);
        # `subprocess.call` would otherwise kill it a moment after the interrupt, in the middle of that.
        signal.signal(signal.SIGINT, signal.SIG_IGN)
        return subprocess.call([sys.executable, "-X", "utf8", "-m", "sts_bridge.play", *argv])
    from . import launch

    return launch.main(launch_argv(argv))


if __name__ == "__main__":
    sys.exit(main())
