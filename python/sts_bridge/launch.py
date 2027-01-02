"""Launches the real game through ModTheSpire with BaseMod and our own mod, runs one job of
the agent in it, and closes the game when the agent writes its result.

    uv run python -m sts_bridge.launch --mode shadow --seed 1A2B3C [--ascension 0] [--policy random]
        [--character ironclad|silent|defect|watcher]
    uv run python -m sts_bridge.launch --policy net [--model runs/bridge/models/RUN] --seed-long N [--act1]

**The class** (``--character``; the multi-character port's bridge): the game is started as the run's class and the
shadow plays it (`agent.run_shadow`'s "The class"). With ``--policy net`` it is the network's (its ``agent.json``'s
``env_config.sts.character``, absent the Ironclad), and without ``--model`` ``--character`` picks the network: that
class's default (`sts_bridge.networks`; a class without one is refused, as is a ``--character`` naming another class than
``--model``'s); else ``--character`` (default the Ironclad). A ``--w-model`` or ``--v-model`` of another class is refused
(`class_refusal`). An Ironclad run's job and commands are those of before.

By default the shadow plays the whole run (the user's decision, 2026-10-07: Neow to the Heart, or
to the VictoryRoom after the Act-3 boss, after both at A20, or a death: the env's run episode, the
engine replica's ``stop`` none); ``--act1`` plays Act 1 only (Neow to the boss relic, or a death:
the bridge's first mode, the default until then; ``--full-run`` is accepted and changes nothing).
One game launch per run: the profile is rewritten before every launch (``gamedir``).

**The network** (``--policy net``): ``--model`` (an export directory, ``sts_train.export_numpy``'s,
or a prefix ``PREFIX.{json,npz}``; a relative path is the caller's cwd's) is resolved to an absolute
path before the game starts, since the agent runs in the game's directory (`net.resolve_model`); by
default the class's entry of the table ``networks.json`` (`sts_bridge.networks`; a new default: notes/operations.md "A new
default"). The Ironclad's, rd9, plays greedily: only its policy was fit, so the bridge refuses its search by name
(`search.UNTRAINED_CRITICS`) and the launch line says so; the Silent's plays greedily too (her trained search is unported). ``--search full`` and ``--search lite`` (`sts_bridge.search_torch`)
play the entry's own torch checkpoints. A missing export fails at once, the default's naming the ``rclone copy`` that fetches it.

**The win-probability display** (`sts_bridge.wtrack`; ``--w-model``): at each map selection screen the agent
evaluates a W fit's network (P(the run kills the Heart) under the play it was fit to: the table's ``w`` beside the
network played; a fit of another network's play is said on the launch line, its ``w_note`` / ``v_note``) on the shadow's
observation, and the bridge mod (version 10) draws the series as a sparkline with the latest value,
``xx.x%``, on the right of the window; ``w.ndjson`` records it. Display only: the play is the same with it on
or off. By default it is on with a network whose table entry has a W, in a whole A20 heart run (``--ascension 20``, neither
``--act1`` nor ``--act3-only``: the runs its W was fit on) when that export is in the checkout (missing,
launch prints the ``rclone copy`` that fetches it and plays on without it), off with another ``--model`` or
another run; ``--w-model PATH`` names a W export (shown whatever the run), ``--w-model none`` turns it off. It
is drawn by the mod's overlay, whose port launch passes on (`sts_bridge.overlay`). **Inside a fight** (``--v-model``; the
user, 2026-11-17) the series goes on at the start of each of the player's turns from a second export, the
win-probability V (the same probability, fit inside fights), so the value and the line move during a fight; a heart
run that ends adds the truth as the last point (1 at the Heart's kill, else 0). By default the entry's ``v`` with the
default display (missing, launch prints the ``rclone copy`` that fetches it and the display shows the map screens
alone); with a named ``--w-model`` none unless ``--v-model PATH`` names one; ``--v-model none`` turns it off.

**Heart runs by default** (the user's decision, 2026-10-07): the final act is on, in the game (the
profile's ``_WIN`` overlay, `gamedir`) and in the shadow (`shadow`): the keys from Act 1 on, and in a
full run holding all three at the Act-3 boss, SpireHeart's door into Act 4 (TheEnding) to the Heart
(``VICTORY`` with ``heart_killed`` when it dies). A network must have encoding draft 10 for it
(`net.heart_run_refusal`: refused before the game starts) and the bridge mod version 4.
``--act3-only`` is the bridge as it was before: the pinned profile alone, the final act off, a full
run's win at Act 3's VictoryRoom.

**Secret Portal's gate** (on unless ``--no-open-portal``): the game offers Secret Portal only after
800 s of playtime and the simulator always does (docs/DEVIATIONS.md R-PORTAL). Launch passes
``-Dselfsts.portal=open``, and the bridge mod (version 8) opens the gate for the shrine roll alone, so
the agent never holds on the Act-3 map; an older jar, or ``--no-open-portal``, keeps the game's gate,
and the agent holds until the clock passes it (`agent.hold_for_portal`).

**Search at play time** (`sts_bridge.search`; ``--policy net``; the user, 2026-10-08: search when the
agent plays counts toward the goal): the trainer's lookahead (the evaluation's ``lookahead`` mode) run
on copies of the shadow's env with the numpy network: at a searched decision every legal action's
line is played out by the network (in combat to the turn's end, out of combat to the next fight over
K determinized worlds) and the act is the argmax of the logits plus ``beta`` times the lines' values.
``--search off|combat|all`` or any other ``--search-kinds`` value (a kind list, ``-KIND`` removing one:
``all,-SHOP``; `search_spec`; Match and Keep is never searched, whatever the value or the export says: the
user, 2026-10-20, `search.kind_names`) (default: the network's own trained setting: its run's ``--search-kinds``
when it trained with the search, else off), ``--search-k`` (the out-of-combat worlds),
``--search-beta`` and ``--search-macro-beta``, ``--search-max-plies`` and
``--search-macro-max-plies`` (the lines' caps; each default the export's, `search.configure`),
``--search-combat-k`` and ``--search-horizon-turns`` (the combat roots' worlds and the lines' turn horizon,
e.g. ``--search-combat-k 24 --search-horizon-turns 2 --search-max-plies 16``, near the deep recipe of
2026-10-10 without its adaptive expansion, which the bridge does not port; every legal option of every
searched out-of-combat root is expanded, the DECK_SELECT top-m and its knobs of before 2026-11-06 retired),
``--search-procs`` (worker processes for a root's lines, default `SEARCH_PROCS`; the same choices
sooner) and ``--search-seed``. ``result.json``'s
``search`` and the summary's header and footer record it. The simulator's prediction of the run (its own play of the seed before the game starts, compared with the
real run at its end) is off unless ``--predict`` (the user, 2026-11-19; until then it was on without the search);
``--predict-auto`` is that older rule, which `sts_bridge.batch` asks for.

**The recovery after losing track** (the user, 2026-12-05; `sts_bridge.recover`, `agent._play`'s docs; the bridge mod's
version 20): when the agent loses track of a run a human plays, it asks the game for its state in the canonical format
and the shadow adopts it, then follows on: with a mod of version 21 at the decision where the game stands (a shop, a
reward screen, a rest site, a chest, the boss relics, a card grid: the user, 2026-12-06), with version 20 at the next
fight's turn or map between rooms. On by default with the advisor (it acts only while a human holds the run);
``--recover`` also at a divergence under autoplay (which is otherwise reported, ``divergence.json``, and ends the run);
``--no-recover`` off everywhere. **The rule** (the user, 2026-12-05): a resync is automatic when a human plays and off
by default under autoplay. **The one exception, its own switch** (issue #13, 2026-12-11; ``--refusal-resync``, on by
default (the user's decision, 2026-12-11): `recover.REFUSAL_RESYNC`; ``--no-refusal-resync`` off): under autoplay a command the
game will not take (a button it shows otherwise than the shadow, a frame-timing race: CommunicationMod's ``Invalid
command``) is answered by adopting the game's state and deciding again (`agent._play`'s ``refusal``), whatever
``--recover`` says; off, the run stops there with its reason (class ``refused``). Launch writes the engine's field list (`sts_env._native.canonical_fields_json`) to
``canonical_fields.json`` in the run's folder and names it to the game's JVM (``-Dselfsts.canon.fields``), and opens
the overlay's port whenever recovery is on. **For verifying the mod's state writer** (off by default; under autoplay,
the game and the shadow in step): ``--recover-check N`` compares the mod's state with the shadow's at every Nth
decision without adopting anything (``recover_check.ndjson``; the result's ``canon_checks`` and ``canon_diffs``),
``--recover-adopt-every N`` adopts it; both at every kind of decision the mod answers at (version 21: every settled
one; each check's line names the decision kind, the screen and the room, with or without a reply, and how many polls
the reply took: ``--recover-check-polls N`` gives it more than the five of the default).

**Resuming a run mid-way** (the user, 2026-12-09: a community request; `sts_bridge.saves`; the bridge mod's version
23): every run keeps a copy of the game's own save each time the game writes it (a room's entry, after a fight, after
Neow's choice) in its folder's ``saves/`` (``floor03_enter_monster.autosave``, ``floor03_after_fight_monster.autosave``, ...,
and ``index.json``: each copy's floor, act, kind, room, HP and gold; a resumed run's folder starts with the saves
before its join, copied from the run it resumed: `inherited_checkpoints`). ``--resume RUN_DIR --floor N [--after-fight]``
plays on from such a copy, ``--resume-save FILE`` from any save file of the game (a standard run of the Ironclad's or the
Silent's: `saves.resumable`; the save's class picks the network, and ``--character`` or ``--model`` of another is refused): launch
puts the save where the game reads it (``saves/IRONCLAD.autosave``, ``saves/THE_SILENT.autosave``, after the folder's wipe), the bridge mod presses the
main menu's Continue once (``-Dselfsts.continue=on``), and the agent joins the loaded run (the job's ``attach``: the
shadow adopts the game's state through the recovery's wire, `agent._play`'s docs), then plays or advises as ever. The
seed, the ascension and the final act are the save's (``--seed``, ``--ascension``, ``--act1``, ``--act3-only``,
``--policy replay`` and the prediction are refused with it: `resume_refusal`); an older mod jar is refused before the
game starts. A save at Neow (floor 0: the run's start, or after Neow's choice) is joined at Neow's dialog. ``--rng-fix``
goes with a resume as with a new run (the game loads the mod, whose ``loadSeeds`` patch reseeds the loaded run's
streams its way, and the shadow adopts them); a bot run recorded with it (its ``job.json``'s ``rng_fix``) resumes with
it unless ``--no-rng-fix`` (`resolve_rng_fix`), and ``--resume-save`` leaves it to the flag; so does a run's ban
(below) unless ``--ban`` is given. A save that opens in an
event room whose dialog the engine's reader does not take (it takes the classes whose labels it rebuilds:
`sts_engine::events::relabels`) ends an autoplay run at once with a note; under ``--advise`` the human plays
it and the bot takes over at the next decision the reader takes. **``--resume`` with no RUN_DIR** (``./play --resume``; the user, 2026-12-09) lists the
runs to resume and then the chosen run's saves in the terminal (`sts_bridge.picker`: the bot's runs, Run Resumer's and
the player's run in progress in their own game folder); the save chosen is parsed as the command line's own
``--resume RUN_DIR --floor N [--after-fight]`` or ``--resume-save FILE`` (`picked`), the other options kept.

**Banned cards** (the user, 2026-12-28; `sts_bridge.ban`): ``--ban "feel no pain,rampage+,second wind-"`` names cards
the bot does not pick, buy, upgrade into or play (``+``: the upgraded version alone, ``-``: the un-upgraded one). The
job's ``ban`` puts them into the shadow's env config and the searches'; a human's own moves are free. A name that is no
card stops the launch with the names it may have meant.

Outputs go to
``runs/bridge/<name>_<unix seconds>/``: ``job.json``, ``result.json``, ``saves/`` (the game's saves, above), the agent's ``agent.log`` (also
printed as it grows, ``[agent]``: Secret Portal's hold on the map, Calling Bell's tip, resyncs) and
``messages.ndjson`` (every command and message, but a poll that showed nothing new: `agent.Record`), ``game.log`` (the
game's and ModTheSpire's output), ``w.ndjson`` (the win-probability series) and ``summary.txt`` (``sts_bridge.summary``'s table of the run, also printed when the game
has closed; ``--no-summary`` skips it). Exit 0 when the agent's result says ok, 1 otherwise, 2 on
a timeout or a launch failure.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import platform
import re
import signal
import socket
import subprocess
import sys
import time
from pathlib import Path

from . import ban, gamedir, networks, rngfix, seeds, startup

# The default --timeout: an Act 1 takes about 4 minutes (about 1 s per engine input with the
# comparisons), a whole run several times that, plus up to about 5 minutes waiting for Secret
# Portal's playtime gate (agent.hold_for_portal).
TIMEOUT = {"act": 600.0, "run": 10800.0}
# The default --timeout under --advise (a human plays at their own pace).
ADVISE_TIMEOUT = 43200.0
# The default --timeout under --search full and lite (one A20 heart run took ~67 min of search on an M1 Max's GPU; the CPU is slower).
SEARCH_FULL_TIMEOUT = 86400.0
# The default --idle-timeout (`IdleWatch`): no engine input for this long and the game is closed (the user, 2026-12-24: a
# stream's loop starts the next run only once the game is gone). A decision takes well under a second without the search. With it
# the Silent's hardest take long (2026-12-30): in 512 of her lite runs with the race the longest was 1.34M simulated moves, 2 minutes on an RTX
# 4070, 17 on an M1 Max, 24 on a GTX 1660 Super with the plain passes, and over an hour on an M1 with a quarter of the Max's GPU, where
# one lite run in fifty has a decision over 30 minutes. So the longer limit wherever the search is not on an NVIDIA card's fast
# passes (`idle_limit`).
# The longest wait by design, Secret Portal's gate without the mod's `portal_open` (above), is about 5 minutes.
IDLE_TIMEOUT = {"greedy": 600.0, "search": 1800.0, "search_slow": 7200.0}

# The advisor's style file, relative to the checkout's root (optional; `sts_bridge.advisor`): read again whenever it
# changes, so the marks' look can be tuned while the game runs.
ADVISOR_STYLE = "runs/bridge/advisor_style.json"

# The networks played without --model, with their panel's W and V (`sts_bridge.networks`, networks.json), and the Ironclad's
# default's exports by name (the tests' and the notes').
NETWORKS = networks.load()
DEFAULT_MODEL, DEFAULT_MODEL_R2 = NETWORKS.of_class("ironclad").model, NETWORKS.of_class("ironclad").model_r2
DEFAULT_W_MODEL, DEFAULT_W_MODEL_R2 = NETWORKS.of_class("ironclad").w, NETWORKS.of_class("ironclad").w_r2
DEFAULT_V_MODEL, DEFAULT_V_MODEL_R2 = NETWORKS.of_class("ironclad").v, NETWORKS.of_class("ironclad").v_r2
# The classes a run can play (``--character``: the env's names, `compare.PLAYER_CLASS`).
CHARACTERS = ("ironclad", "silent", "defect", "watcher")
# The search's worker processes by default (measured on the M1 Max, H1 118M, 300 A20 decisions: 32 s of
# search in the agent's process, 19 s with 2 workers, 12 s with 4, 10 s with 6; the game and the
# advisor's workers share the cores).
SEARCH_PROCS = 4


def fetch_line(r2: str, path: Path) -> str:
    """What to do about a default export missing from the checkout (``path``; ``r2``: where the bucket keeps it)."""
    return f"it ships with the release at {path}: clone or download the release again (README.md)"


def model_path(spec: str | None, cwd: Path | None = None, character: str = "ironclad") -> str:
    """``--model`` as the absolute path the job carries (`net.resolve_model`; the default
    ``character``'s entry of `NETWORKS` in this checkout). Raises SystemExit with what to do when it is missing or the class has none, and
    on a W fit's export (``w_fit``: the display's network, ``--w-model``)."""
    from .net import model_files, resolve_model

    if spec:
        try:
            path = resolve_model(spec, cwd)
        except FileNotFoundError as e:
            raise SystemExit(f"--model {spec}: {e}") from None
        try:
            w_fit = json.loads(model_files(path)[0].read_text()).get("w_fit")
        except (OSError, ValueError):
            w_fit = None  # (unreadable: Net.load says why)
        if w_fit:
            from .wtrack import ROWS

            what, opt = ("a win-probability V's export", ROWS["turn_start"]) if w_fit.get("rows") == "turn_start" else \
                ("a W fit's export", ROWS["map_screen"])
            raise SystemExit(f"--model {spec}: {what} (agent.json's w_fit: its W is a win probability, its policy "
                             f"heads were never fit): pass it as {opt}")
        return str(path)
    net = NETWORKS.of_class(character)
    if net is None:
        raise SystemExit(f"no network plays the {character} yet (networks: {', '.join(sorted(NETWORKS.default))}); pass --model")
    path = gamedir.repo_root() / net.model
    try:
        return str(resolve_model(path))
    except FileNotFoundError:
        raise SystemExit(
            f"the default network {net.model} is not in this checkout: {fetch_line(net.model_r2, path)}\n"
            "or pass --model (README.md)") from None


def w_model_path(spec: str | None, model: str, root: Path | None = None, cwd: Path | None = None,
                 heart_a20: bool = True, character: str = "ironclad") -> tuple[str | None, str | None]:
    """``--w-model`` resolved against the policy's export ``model`` (an absolute path, `model_path`'s): ``(the W export's
    absolute path, or None for no display; a line for the terminal, or None)``. ``none`` turns the display off. A path is
    that export, which must be a W fit's (`wtrack.refusal`; SystemExit naming why) of the run's ``character``
    (`class_refusal`), whatever the run. Not given:
    the ``w`` of ``model``'s table entry (`NETWORKS`, under ``root``, default this checkout: the W fit is P(win) under one
    network's play, its own or, said by the entry's ``w_note``, another's) when the run is a whole A20 heart run
    (``heart_a20``: the runs the fit is P(kill the Heart) of) and the W export is there; missing, no display and the
    ``rclone copy`` line that fetches it (the launch goes on); an entry without a W, no display and a line saying so; a
    network outside the table, or another run, no display."""
    from .net import resolve_model
    from .wtrack import refusal

    if spec is not None and spec.strip().lower() == "none":
        return None, None
    if spec:
        try:
            path = resolve_model(spec, cwd)
        except FileNotFoundError as e:
            raise SystemExit(f"--w-model {spec}: {e}") from None
        why = refusal(path) or class_refusal(path, character)
        if why:
            raise SystemExit(f"--w-model {spec}: {why}")
        return str(path), None
    if not heart_a20:
        return None, None
    root = gamedir.repo_root() if root is None else Path(root)
    net = NETWORKS.of(model, root)
    if net is None:
        return None, None
    if net.w is None:
        return None, f"no win-probability panel: the network {net.name} has none yet"
    try:
        path = resolve_model(root / net.w)
    except FileNotFoundError:
        return None, (f"no win-probability display: its network {net.w} is not in this checkout; "
                      f"{fetch_line(net.w_r2, root / net.w)}")
    why = refusal(path) or class_refusal(path, character)
    if why:
        return None, f"no win-probability display: {net.w}: {why}"
    return str(path), None


def v_model_path(spec: str | None, w_model: str | None, w_default: bool, root: Path | None = None,
                 cwd: Path | None = None, character: str = "ironclad", model: str | None = None) -> tuple[str | None, str | None]:
    """``--v-model`` (the display's points inside a fight) resolved beside the display's W export ``w_model``
    (`w_model_path`'s; None: no display): ``(the V export's absolute path, or None for the map screens alone; a line for
    the terminal, or None)``. ``none`` turns the points inside a fight off. A path is that export, which must be a
    win-probability V's (`wtrack.refusal`; SystemExit naming why) of the run's ``character`` (`class_refusal`) and needs
    the display on (SystemExit). Not given:
    the ``v`` of ``model``'s table entry (`NETWORKS`; ``model`` None: the Ironclad's default) when the display is the default
    one (``w_default``: ``--w-model`` not given: V, like W, is one network's play) and the V export is there (``root``'s,
    default this checkout's); missing, the map screens alone and the ``rclone copy`` line that fetches it; a named
    ``--w-model``, or an entry without a V, no V unless named."""
    from .net import resolve_model
    from .wtrack import refusal

    if spec is not None and spec.strip().lower() == "none":
        return None, None
    if spec:
        if not w_model:
            raise SystemExit(f"--v-model {spec}: the win-probability display is off (--v-model adds a fight's turns to it: "
                             "name its W export with --w-model, or play the default network's whole A20 heart run)")
        try:
            path = resolve_model(spec, cwd)
        except FileNotFoundError as e:
            raise SystemExit(f"--v-model {spec}: {e}") from None
        why = refusal(path, "turn_start") or class_refusal(path, character)
        if why:
            raise SystemExit(f"--v-model {spec}: {why}")
        return str(path), None
    if not w_model or not w_default:
        return None, None
    root = gamedir.repo_root() if root is None else Path(root)
    net = NETWORKS.of_class("ironclad") if model is None else NETWORKS.of(model, root)
    if net is None or net.v is None:
        return None, None
    try:
        path = resolve_model(root / net.v)
    except FileNotFoundError:
        return None, (f"the win-probability display shows the map screens alone: its network inside fights "
                      f"{net.v} is not in this checkout; {fetch_line(net.v_r2, root / net.v)}")
    why = refusal(path, "turn_start") or class_refusal(path, character)
    if why:
        return None, f"the win-probability display shows the map screens alone: {net.v}: {why}"
    return str(path), None


def class_refusal(model: str | Path, character: str) -> str | None:
    """Why the export at ``model`` cannot be the display's W or V of a run of ``character`` (a W or V is P(win) under
    one class's play: `net.export_character`), or None."""
    from .net import export_character

    try:
        theirs = export_character(model)
    except (OSError, ValueError) as e:
        return f"cannot read its agent.json ({e})"
    if theirs != character:
        return f"an export of the {theirs}'s play (its agent.json's env_config), the run plays the {character}"
    return None


def search_spec(value: str) -> str:
    """``--search``'s type: ``off`` or a ``--search-kinds`` value (``combat``, ``all``, a kind list, ``-KIND`` removing
    one: `search.parse_kinds`), checked by name before the game starts and kept as given."""
    from .search import KIND_NAMES, parse_kinds

    if not value.strip():
        raise argparse.ArgumentTypeError("an empty --search: off, combat, all or a --search-kinds value")
    if value not in ("off", *networks.SEARCHES):  # (full, lite: the trainer's own search, `search_torch`)
        try:
            parse_kinds(value, list(KIND_NAMES))
        except ValueError as e:
            raise argparse.ArgumentTypeError(str(e)) from None
    return value


def search_job(model: str, args) -> dict:
    """The job's search keys (`agent.run_shadow`'s docs) from ``--search`` and its knobs: the kinds
    searched resolved against the export (``search``: ``off`` when the network trained without the
    search and none was asked for), the knobs given, the worker processes and the seed. Raises
    ValueError on a setting out of range (before the game starts)."""
    from .net import model_files
    from .search import configure, unsearchable

    if args.search in networks.SEARCHES:
        # The search by the trainer's own code (`search_torch`): the network's torch checkpoints and recipe (its entry's ``search``),
        # the interpreter that has torch (`agent_command`'s ``python``); the numpy search's knobs do not apply. The shadow reads
        # the export, so an export without such an entry would pair a network with another's checkpoints.
        from .search_torch import torch_job, torch_python

        root = gamedir.repo_root()
        net = NETWORKS.of(model, root)
        if net is None or net.search is None:
            have = ", ".join(f"{n.name} (the {n.character})" for n in NETWORKS.entries.values() if n.search)
            raise ValueError(f"--search {args.search} plays a network's own torch checkpoints, and {Path(model).name} has none "
                             f"(networks.json): {have or 'no network'} can; drop --model for the default network")
        out = {**torch_job(root, net, args.search, args.search_torch_dir, args.search_recipe, args.search_device), "search_seed": args.search_seed,
               "search_python": str(Path(args.search_python).absolute() if args.search_python else root / torch_python()),
               "search_ahead": not getattr(args, "no_search_ahead", False),
               **({} if getattr(args, "search_plain", None) is None else {"search_plain": args.search_plain})}
        if not Path(out["search_python"]).exists():
            raise ValueError(f"--search {args.search} runs the agent with an interpreter that has torch, and {out['search_python']} is not "
                             "there: `UV_PROJECT_ENVIRONMENT=.venv-torch uv sync --group bridge-torch` in the checkout (its own "
                             "environment: the main .venv stays torch-free), or --search-python PATH")
        return out
    meta = json.loads(model_files(model)[0].read_text())
    knobs = {"search_k": args.search_k, "search_beta": args.search_beta, "search_macro_beta": args.search_macro_beta,
             "search_max_plies": args.search_max_plies, "search_macro_max_plies": args.search_macro_max_plies,
             "search_combat_k": args.search_combat_k, "search_horizon_turns": args.search_horizon_turns}
    kw, kinds, src = configure(meta, args.search, *knobs.values())
    if args.search_procs < 0:
        raise ValueError(f"--search-procs {args.search_procs}: 0 or more")
    out = {"search": kinds or "off", **{k: v for k, v in knobs.items() if v is not None}}
    if not kinds and args.search in (None, "default"):  # the network searched in training, the bridge cannot: say why
        trained = kw.get("searched_in_training", ((meta.get("model") or {}).get("args") or {}).get("search"))
        why = unsearchable(kw, meta) if trained not in (None, "none") else None
        if why:
            out["search_refused"] = why
    if kinds:
        out.update(search_procs=args.search_procs, search_seed=args.search_seed,
                   search_settings={k: kw.get(k) for k in ("beta", "macro_beta", "macro_k", "horizon", "max_plies",
                                                            "macro_max_plies", "take_free_kills", "close_on_win", "chains",
                                                            "c_w", "macro_hp_scale", "combat_k", "horizon_turns",
                                                            "combat_exit", "combat_exit_const", "combat_exit_reset")},
                   search_source=src)
    return out


def search_line(search: dict) -> str:
    """The launch line's words on the search."""
    if search.get("search") in networks.SEARCHES:
        return (f", search {search['search']} (the trainer's own search in torch on {search.get('search_device')}: recipe "
                f"{search.get('search_recipe')}; {search.get('search_time')})")
    if search.get("search") == "off":
        return ", search off" + (f" (its trained search cannot run in the bridge: {search['search_refused']})"
                                 if search.get("search_refused") else "")
    st = search.get("search_settings") or {}
    chains = f", chains {st['chains']}" if st.get("chains") not in (None, "step") else ""
    if (st.get("combat_exit") or "w") != "w":  # the combat exit term (sts_bridge.search's module docs)
        chains += (f", exit {st['combat_exit']} (C {st.get('combat_exit_const') if st.get('combat_exit_const') is not None else 3.0}"
                   f", resetting {st.get('combat_exit_reset') or 'potions,max_hp'})")
    horizon = f", {st['horizon_turns']} turns, {st.get('max_plies')} plies" if (st.get("horizon_turns") or 1) > 1 else ""
    return (f", search {search['search']} (K {st.get('macro_k')}, combat K {st.get('combat_k') or 1}{horizon}{chains}, beta "
            f"{st.get('beta')}, every legal option, {search.get('search_procs')} worker processes)")


def resumed_line(resume: dict) -> str:
    """The launch line's words on a resumed run (the job's ``resume``): ``, resumed from FILE, floor N (...)``."""
    what = {"enter": "at its room's entry", "after_fight": "after its fight", "after_neow": "after Neow"}.get(resume.get("kind"), "")
    return f", resumed from {resume.get('name')}, floor {resume.get('floor')}" + (f" ({what}, {resume.get('room')})" if what else "")


def window_spec(value: str):
    """``--window``'s value: ``WxH`` as ``(W, H)`` (a size the bridge runs in: `gamedir.window_ok`), or ``default``
    (the pinned profile's size again)."""
    if value.strip().lower() == "default":
        return "default"
    try:
        w, h = (int(x) for x in value.lower().replace("×", "x").split("x"))
    except ValueError:
        raise argparse.ArgumentTypeError(f"{value!r}: a size as WIDTHxHEIGHT (1600x900), or default") from None
    if not gamedir.window_ok(w, h):
        raise argparse.ArgumentTypeError(
            f"{value}: the bridge takes a 16:9 window of at least 800x450 (a screen of another shape: --fullscreen): "
            "1280x720, 1600x900, 1920x1080, 2560x1440, or any WIDTH x WIDTH*9/16")
    return w, h


def short_path(path: str) -> str:
    """Windows' short (8.3) name of an existing ``path`` (``GetShortPathNameW``), which holds no space; ``path`` itself
    where the volume keeps no short names (or the call fails)."""
    import ctypes

    call = ctypes.windll.kernel32.GetShortPathNameW
    call.argtypes, call.restype = [ctypes.c_wchar_p, ctypes.c_wchar_p, ctypes.c_uint], ctypes.c_uint
    n = call(path, None, 0)
    if n == 0:
        return path
    buf = ctypes.create_unicode_buffer(n)
    return buf.value if 0 < call(path, buf, n) < n else path


def command_path(path: str | Path) -> str:
    """``path`` as one word of the agent's command, which CommunicationMod reads from a Java properties file (a
    backslash escapes there) and splits at whitespace: as it is on macOS and Linux; on Windows its short (8.3) name
    when it holds a space (`short_path`), with forward slashes (Windows takes them in a path)."""
    s = str(path)
    if gamedir.windows():
        if any(c.isspace() for c in s):
            s = short_path(s)
        s = s.replace("\\", "/")
    return s


def agent_argv(job: Path, python: str | None = None) -> list[str]:
    """`agent_command` as the list our own mod starts (``-Dselfsts.agent``: a file with it as JSON): a path may hold a space."""
    agent = [str(python or sys.executable), "-m", "sts_bridge.agent", str(job)]
    return ["/usr/bin/arch", "-arm64", *agent] if sys.platform == "darwin" and platform.machine() == "arm64" else agent


def agent_command(job: Path, python: str | None = None) -> str:
    """The agent's command line, which CommunicationMod runs from the game's JVM (`gamedir.prepare` writes it into the
    mod's config), its two paths written by `command_path`. On Apple silicon the game's Java 8 is x86_64 (run by
    Rosetta) and a translated process's children prefer x86_64, while the agent's Python and the engine's native
    module are arm64: there it starts through ``/usr/bin/arch -arm64``; elsewhere (an Intel Mac, Linux, Windows) as
    it is."""
    # (``python``: the interpreter with torch of --search full and lite)
    agent = f"{command_path(python or sys.executable)} -m sts_bridge.agent {command_path(job)}"
    if sys.platform == "darwin" and platform.machine() == "arm64":
        return f"/usr/bin/arch -arm64 {agent}"
    return agent


# The line `search_torch.check` ends with when the search is ready (anything else is a failed check: an interpreter
# whose own sts_bridge has no check would exit 0 and say nothing).
SEARCH_READY = tuple(f"search {name}: ready" for name in networks.SEARCHES)


def agent_env(game: Path, root: Path, rng_fix: bool, environ: dict | None = None) -> dict:
    """The environment the game runs in, and so the agent it starts: `gamedir.game_env`, the RNG Fix mode's variable
    (`rngfix.ask`: the resolved flag, `resolve_rng_fix`, is the launch's whole word on it) and this checkout's ``python/`` first on ``PYTHONPATH``
    (the agent's code is the checkout's, whichever interpreter runs it). The search's check (`search_check`) runs in it too."""
    env = gamedir.game_env(game, environ)
    rngfix.ask(env, rng_fix)
    env["PYTHONPATH"] = str(root / "python") + (os.pathsep + env["PYTHONPATH"] if env.get("PYTHONPATH") else "")
    return env


def search_check(job: Path, python: str | None, env: dict | None = None, timeout: float = 900.0) -> tuple[bool, str]:
    """The check of ``--search full`` and ``--search lite`` before the game starts: `search_torch.check` run by the search's interpreter (``python``,
    the one with torch; None: this one) on the agent's job file, in the agent's environment (``env``: `agent_env`).
    (True, the line to show: one of `SEARCH_READY`'s) or (False, why: the error's text, its traceback's tail)."""
    try:
        r = subprocess.run([python or sys.executable, "-m", "sts_bridge.search_torch", "--check", str(job)],
                           capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=timeout, env=env)
    except (OSError, subprocess.TimeoutExpired) as e:
        return False, f"{type(e).__name__}: {e}"
    said = ((r.stderr or "") + (r.stdout or "")).strip()
    if r.returncode != 0:
        return False, said[-4000:] or f"the check exited with {r.returncode}"
    out = (r.stdout or "").strip().splitlines()
    if not out or not out[-1].startswith(SEARCH_READY):
        return False, (f"the check did not say the search is ready (its interpreter's sts_bridge may be another "
                       f"checkout's): {said[-2000:] or 'no output'}")
    return True, out[-1]


def spaced_path(*paths: str | Path) -> str | None:
    """The first of ``paths`` whose word in the agent's command (`command_path`) holds whitespace, or None:
    CommunicationMod splits the command at whitespace (its ``command`` property, run by ``ProcessBuilder`` word by
    word), so such a path never reaches the agent. On Windows a path with a space passes by its short name, and is
    refused only where the volume keeps none."""
    return next((str(p) for p in paths if any(c.isspace() for c in command_path(p))), None)


def spaced_message(spaced: str) -> str:
    """What to do about `spaced_path`'s find."""
    if gamedir.windows():
        return (f"CommunicationMod splits the agent's command at spaces, and {spaced} has one with no short (8.3) name to "
                "use in its place (this drive keeps none: `fsutil 8dot3name query` says so): move the folder (and its "
                ".venv) to a path without spaces, such as C:\\self-sts")
    return (f"CommunicationMod splits the agent's command at spaces, and {spaced} has one: move the checkout "
            "(and its .venv) to a path without spaces")


def free_udp_port() -> int:
    """A UDP port on 127.0.0.1 that nothing listens on now (the game's overlay binds it
    as it starts)."""
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def ansi_ok(s: str) -> bool:
    """Whether Windows' ANSI code page holds every character of ``s`` (false off Windows, which has no such codec)."""
    try:
        return s.encode("mbcs", "strict").decode("mbcs") == s
    except (LookupError, UnicodeError):
        return False


def jvm_path(path: str | Path) -> str:
    """``path`` as an argument of the game's JVM: as it is, but on Windows Java 8's ``java.exe`` reads its command line
    in the ANSI code page, so a path with a character outside ASCII goes by its short (8.3) name (`short_path`); where
    the volume keeps none and the code page does not hold the path, ValueError saying what to do."""
    s = str(path)
    if gamedir.windows() and not s.isascii():
        s = short_path(s)
        if not s.isascii() and not ansi_ok(s):
            raise ValueError(f"the game's Java (Java 8) cannot read {s} on its command line: the path holds characters "
                             "outside this system's code page and the drive keeps no short (8.3) names; move the folder "
                             "(and the game or the mods, if the path is theirs) to a path of plain letters, such as "
                             "C:\\self-sts")
    return s


# The launcher's main class (java/bridge-mod/src/selfsts/launch/Launch.java, in `gamedir.LAUNCHER`'s jar).
LAUNCH_CLASS = "selfsts.launch.Launch"


def jvm_command(files: gamedir.GameFiles, game: Path, overlay_port: int | None, open_portal: bool = False,
                autoplay: bool = True, rng_fix: bool = False, continue_save: bool = False, hints: bool = True,
                panels: dict | None = None, animation_speed: float = 1.0, watch: bool = False, say: bool = False,
                own_hands: bool = False, quick_logging: Path | None = None, agent_file: Path | None = None) -> list[str]:
    """The game's JVM command: the game's own Java by its path, ModTheSpire's jar and the launcher's on the class path,
    and the launcher (`LAUNCH_CLASS`) told where the game's jar and the game folder's ``mods/`` are: it sets
    ModTheSpire's ``Loader.STS_JAR`` and ``Loader.MOD_DIR`` and calls ``Loader.main`` with the arguments after
    ``--`` (ModTheSpire with BaseMod, CommunicationMod and our bridge mod), so nothing is linked into the game's
    folder (`gamedir`). The profile's home redirected (`gamedir`), the overlay's port when a panel needs it, Secret Portal's
    gate open (``open_portal``: the bridge mod's `PortalGatePatch`, version 8), and the run starting with the
    human playing (``autoplay`` off: the bridge mod's `Advisor`, version 13; ``--advise``), the network's hints hidden
    (``hints`` off: `Advisor`, version 26; ``--no-hints``), the log and the deck panel as the last run left them (``panels``: ``log`` and
    ``deck``, each shown or not where it is named, the mod's own default elsewhere; version 27), how fast the fights go
    (``animation_speed``: `AnimationSpeed`, version 31; ``--animation-speed``), the mod's own view of the game sent beside
    CommunicationMod's (``watch``: `Watch`, version 32; `sts_bridge.watch`), and the main menu's
    Continue pressed once (``continue_save``: `CONTINUE_PROPERTY`, the bridge mod's `ContinuePress`, version 23; a
    resumed run, whose save launch put in the game folder's ``saves/``), the game's logging settings without their slow search
    (``quick_logging``: `gamedir.quick_logging`; an address, which every Java reads). Every path by `jvm_path`
    (ValueError where Windows' Java cannot read one; the paths exist by then: `gamedir.prepare` ran). On Windows also
    ``-Dfile.encoding=UTF-8``: CommunicationMod writes the game's state to the agent in the JVM's default charset
    (``String.getBytes()``), which is UTF-8 on macOS and Linux and the system's code page on Windows, while the agent
    reads and logs UTF-8 there (`gamedir.game_env`'s ``PYTHONUTF8``): the two ends agree, as where the bridge was
    tested."""
    return [
        jvm_path(files.java),
        "-Xmx1G",
        "-Dsun.java2d.dpiaware=true",
        *(["-Dfile.encoding=UTF-8"] if gamedir.windows() else []),
        f"-Duser.home={jvm_path(game / 'home')}",
        *([f"-Dselfsts.hud.port={overlay_port}"] if overlay_port else []),
        *(["-Dselfsts.portal=open"] if open_portal else []),
        *([] if autoplay else ["-Dselfsts.autoplay=off"]),
        *([] if hints else ["-Dselfsts.hints=off"]),
        *(f"-Dselfsts.{k}={'on' if shown else 'off'}" for k, shown in (panels or {}).items()),
        *(["-Dselfsts.watch=on"] if watch else []),
        *(["-Dselfsts.say=beside"] if say else []),
        *(["-Dselfsts.hands=own"] if own_hands else []),
        *([f"-Dselfsts.agent={jvm_path(agent_file)}"] if agent_file else []),
        *([f"-Dselfsts.animation.speed={animation_speed}"] if animation_speed != 1.0 else []),
        *([f"-Dlog4j.configurationFile={quick_logging.absolute().as_uri()}"] if quick_logging else []),
        *([CONTINUE_PROPERTY] if continue_save else []),
        "-cp",
        f"{jvm_path(files.modthespire)}{os.pathsep}{jvm_path(files.launcher)}",
        LAUNCH_CLASS,
        "--sts-jar",
        jvm_path(files.game_jar),
        "--mod-dir",
        jvm_path(game / "mods"),
        "--",
        "--skip-intro",
        "--mods",
        "basemod," + ("" if agent_file else "CommunicationMod,") + "selfstsbridge" + (",rngFix" if rng_fix else ""),  # (--rng-fix: the RNG Fix mod)
    ]


# The engine's field list for the bridge mod's state writer (the recovery: `sts_bridge.recover`), in the run's folder.
CANON_FIELDS = "canonical_fields.json"


def with_canon_fields(cmd: list[str], path: Path) -> list[str]:
    """The game's JVM command ``cmd`` (`jvm_command`'s) with ``-Dselfsts.canon.fields=PATH`` (the field list the bridge
    mod's state writer writes: the engine's, `CANON_FIELDS`) among the JVM's options, before its class path."""
    k = cmd.index("-cp")
    return [*cmd[:k], f"-Dselfsts.canon.fields={jvm_path(path)}", *cmd[k:]]


# The bridge mod's first version that presses the main menu's Continue under ``-Dselfsts.continue=on`` (its
# ``ContinuePress``): a resumed run (``--resume``, ``--resume-save``) needs it.
RESUME_MOD_VERSION = 23
# The same for a class other than the Ironclad: before it the mod looked for the Ironclad's save alone.
RESUME_ANY_MOD_VERSION = 31
# The JVM property that has the bridge mod press Continue once at the main menu (a resumed run).
CONTINUE_PROPERTY = "-Dselfsts.continue=on"


def resume_refusal(args: argparse.Namespace) -> str | None:
    """Why the command line cannot resume a run (a text), or None: ``--floor`` and ``--after-fight`` belong to
    ``--resume``, which needs ``--floor``; a resumed run's seed, ascension, place in the run and final act are its save's
    (no ``--seed``, ``--seed-long``, ``--ascension``, ``--act1``, ``--act3-only``); it plays the shadow (no ``--mode log``)
    from where the save stands (no ``--policy replay``, no simulator's prediction, which plays from Neow). (The RNG Fix
    mod goes with a resume: `resolve_rng_fix`.)"""
    resuming = bool(args.resume or args.resume_save)
    if not args.resume and (args.floor is not None or args.after_fight):
        return "--floor and --after-fight go with --resume RUN_DIR"
    if args.resume and args.floor is None:
        return "--resume RUN_DIR needs --floor N (the floor to play on from)"
    if not resuming:
        return None
    given = [o for o, v in (("--seed", args.seed), ("--seed-long", args.seed_long), ("--ascension", args.ascension))
             if v is not None]
    given += [o for o, v in (("--act1", args.act1), ("--act3-only", args.act3_only)) if v]
    if given:
        return f"a resumed run's seed, ascension and final act are its save's: drop {', '.join(given)}"
    if args.mode != "shadow" or args.policy == "replay":
        return "a resumed run is played by the shadow (--mode shadow) with the network or a random policy, not --policy replay"
    if args.predict or args.predict_auto:
        return "the simulator's prediction plays the seed from Neow: not for a resumed run"
    return None


# ``--resume`` with no RUN_DIR (its ``const``): the picker chooses the run and the save (`picked`). No path holds a NUL.
PICK = "\0pick"


def picked(ap: argparse.ArgumentParser, args: argparse.Namespace) -> argparse.Namespace:
    """``--resume`` with no RUN_DIR: the run and the save chosen in the terminal (`sts_bridge.picker.choose`), parsed
    into ``args`` as the command line's own ``--resume RUN_DIR --floor N [--after-fight]`` or ``--resume-save FILE``
    would be (so every rule of theirs holds: `resume_refusal`, `resolve_rng_fix`); Neow's row of a run with no save at
    floor 0 is a new run of its seed (``--seed SEED --ascension A``, ``--character``, ``--act3-only``, ``--rng-fix`` and
    ``--ban`` as the run played), where ``--character``, ``--rng-fix``, ``--no-rng-fix`` or ``--ban`` on the command line
    still wins, as over a resumed run's record (a resume's ``--character`` must be the save's: `main`).
    Exits 0 when the player quits the lists, 2 when there is nothing to resume."""
    if args.floor is not None or args.after_fight:
        ap.error("--floor and --after-fight go with --resume RUN_DIR (--resume alone lists the runs to choose from)")
    # What a resume refuses whatever is chosen, said before the lists show (`resume_refusal` of a stand-in choice).
    why = resume_refusal(argparse.Namespace(**{**vars(args), "resume": "RUN_DIR", "floor": 0}))
    if why:
        ap.error(f"--resume: {why}")
    from . import picker

    try:
        chosen = picker.choose()
    except picker.NothingToResume as e:
        print(f"[launch] cannot resume: {e}", flush=True)
        raise SystemExit(2) from None
    except KeyboardInterrupt:
        print(flush=True)
        raise SystemExit(130) from None
    if chosen is None:
        print("[launch] no save chosen: nothing launched", flush=True)
        raise SystemExit(0)
    print(f"[launch] chosen: {picker.command_line(picker.shown(chosen))}", flush=True)
    given, banned, character, args.resume = args.rng_fix, args.ban, args.character, None
    args = ap.parse_args(chosen, namespace=args)
    if character is not None:
        args.character = character
    if given is not None:
        args.rng_fix = given
    if banned is not None:
        args.ban = banned
    return args


# What the launch says beside a resumed run's RNG Fix mod turned on by its record (`resolve_rng_fix`).
RNG_FIX_OPT_OUT = "--no-rng-fix resumes it without the mod"


def recorded_rng_fix(run: str | Path) -> bool:
    """Whether the bridge run in the folder ``run`` played with the RNG Fix mod: its ``job.json``'s ``rng_fix``. False
    for a folder without a job that reads (a folder of Run Resumer's saves)."""
    return _job_of(run).get("rng_fix") is True


def _job_of(run: str | Path) -> dict:
    """The ``job.json`` of the bridge run in the folder ``run``; empty where none reads (a folder of Run Resumer's saves)."""
    try:
        job = json.loads((Path(run) / "job.json").read_text())
    except (OSError, ValueError):
        return {}
    return job if isinstance(job, dict) else {}


def resolve_rng_fix(args: argparse.Namespace) -> bool:
    """``args.rng_fix`` made a bool: as given (``--rng-fix``, ``--no-rng-fix``); not given, on for ``--resume RUN_DIR``
    when that run played with the RNG Fix mod (`recorded_rng_fix`: only a game that runs the mod goes on from the save
    as the recorded run would have), else off (a new run; ``--resume-save FILE`` and a Run Resumer folder, which record
    no mods). Returns whether it was taken from the recorded run (the launch says so).

    Either way round works: the game's load reseeds every stream from the save's counters by the rules of the mods it
    runs now (``AbstractDungeon.loadSeeds`` and the RNG Fix mod's postfix of it, then ``nextRoomTransition``'s per-floor
    reseed), and the shadow adopts the loaded streams; a run resumed the other way than it was recorded plays on as
    another run of the seed from the save on."""
    if args.rng_fix is not None:
        return False
    args.rng_fix = bool(args.resume) and recorded_rng_fix(args.resume)
    return args.rng_fix


def resolve_ban(args: argparse.Namespace) -> bool:
    """``args.ban`` made ``sts.banned_cards``' entries (`sts_bridge.ban`): as given (``--ban CARDS``; ``--ban=``: none); not
    given, a ``--resume RUN_DIR``'s own (its ``job.json``'s ``ban``), else none (a new run; ``--resume-save FILE`` and a Run
    Resumer folder, which record no ban). Returns whether it was taken from the recorded run (the launch says so).
    ValueError for a name that is no card, or a ban the engine does not take."""
    given = args.ban is not None
    if given:
        args.ban = ban.parse(args.ban)
    else:
        args.ban = ban.recorded(_job_of(args.resume)) if args.resume else []
    ban.check(args.ban)
    return bool(args.ban) and not given


def resume_save(args: argparse.Namespace, cwd: Path | None = None) -> dict:
    """The save a resumed run plays on from (``--resume RUN_DIR --floor N [--after-fight]``: that run's checkpoint,
    `saves.checkpoint`; ``--resume-save FILE``: the file), read and checked (`saves.refusal`): its path, its bytes
    (``raw``), its `saves.facts` and, from a run's checkpoints, that run's folder. ValueError (or OSError) saying why
    it cannot be played."""
    from . import saves

    base = Path(cwd) if cwd is not None else Path.cwd()
    entry = None
    if args.resume:
        run = Path(args.resume)
        run = run if run.is_absolute() else base / run
        path, entry = saves.checkpoint(run, args.floor, args.after_fight)
    else:
        path = Path(args.resume_save)
        path = path if path.is_absolute() else base / path
        run = None
    raw, save = saves.read(path)
    # (A checkpoint's own name is ours: the class is the name the game wrote it under, kept in the index.)
    name = entry["source"] if entry else path.name
    why = saves.refusal(save, name)
    if why:
        raise ValueError(f"{path}: {why}")
    facts = saves.facts(save, name)
    return {"path": path, "raw": raw, "run": run, "facts": facts, "entry": entry}


def inherited_checkpoints(resume: dict | None, dest: Path) -> list[dict]:
    """A resumed run's folder made whole (the user, 2026-12-09): from a bot run or a Run Resumer folder (``--resume
    RUN_DIR --floor N [--after-fight]``), the checkpoints before the chosen save copied into the new run's ``saves/``
    (``dest``), marked inherited and labelled from the source's records (`saves.inherit`, `picker.labeler`), so that a
    run resumed from a resumed run holds every floor from the first run's start. ``--resume-save FILE`` of a save the
    game reads (``saves/[N_]IRONCLAD.autosave``, the player's run in progress): Run Resumer's copies of that run's
    earlier floors beside it, if any (`saves.copies_beside`). Only the chosen save's seed's. The entries seed
    `saves.Checkpoints`; whatever fails is said (no home folder in it) and the run goes on with its own saves."""
    if resume is None:
        return []
    from . import picker, saves

    source, chosen = resume.get("run"), resume.get("entry")
    if source is None:
        source = saves.copies_beside(resume["path"])
        chosen = {"floor": resume["facts"]["floor"], "kind": resume["facts"]["kind"]}
    if source is None or chosen is None:
        return []
    try:
        return saves.inherit(source, chosen, dest, label=picker.labeler(source), seed=resume["facts"]["seed"])
    except Exception as e:  # noqa: BLE001 - the copies are a convenience: never the run's problem
        print(f"[launch] the earlier floors' saves were not copied into this run's folder: {picker.tidy_text(str(e))}",
              flush=True)
        return []


def refusal_default() -> bool:
    """The refusal's resync when launch is given neither ``--refusal-resync`` nor ``--no-refusal-resync``
    (`recover.REFUSAL_RESYNC`: the one line that changes it)."""
    from .recover import REFUSAL_RESYNC

    return REFUSAL_RESYNC


def refusal_mode(args: argparse.Namespace) -> bool:
    """The job's ``refusal_resync`` (`agent._play`'s ``refusal``): the flag as given, else `refusal_default`; never
    outside the shadow's mode."""
    if args.mode != "shadow":
        return False
    return refusal_default() if args.refusal_resync is None else bool(args.refusal_resync)


def recover_mode(args: argparse.Namespace) -> str | None:
    """The job's ``recover`` (`agent._play`'s docs): ``always`` with ``--recover``, None (off) with ``--no-recover``,
    else ``human`` when the advisor is on (a human can take the run: the user's default) and None without it."""
    if args.recover is False or args.mode != "shadow":
        return None
    if args.recover:
        return "always"
    return "human" if args.advisor else None


def popen_kwargs() -> dict:
    """How the game's process starts so that `stop_game` can end it with its children (the agent, its workers): a
    session of its own on macOS and Linux, a process group of its own on Windows."""
    if gamedir.windows():
        return {"creationflags": getattr(subprocess, "CREATE_NEW_PROCESS_GROUP", 0x00000200)}
    return {"start_new_session": True}


def taskkill_command(pid: int) -> list[str]:
    """Windows' command that ends the process ``pid`` and every process it started."""
    return ["taskkill", "/PID", str(pid), "/T", "/F"]


def stop_game(proc) -> None:
    """Ends the game's process and its children: SIGTERM to its session, SIGKILL after 15 s; on Windows `taskkill` of
    its tree."""
    if gamedir.windows():
        subprocess.run(taskkill_command(proc.pid), capture_output=True)
        try:
            proc.wait(timeout=15)  # (the handle reaped, the game's files released before the summary reads them)
        except subprocess.TimeoutExpired:
            pass
        return
    os.killpg(proc.pid, signal.SIGTERM)
    try:
        proc.wait(timeout=15)
    except subprocess.TimeoutExpired:
        os.killpg(proc.pid, signal.SIGKILL)


def wait_for(proc, seconds: float) -> None:
    try:
        proc.wait(timeout=seconds)
    except subprocess.TimeoutExpired:
        pass


def clear(out: Path, but: set[str]) -> None:
    """The run's folder as it was before a start that failed (``but``: the names that stay). A file the agent left behind still holds open
    does not go on Windows before it has ended: tried for 10 s, then left (its result is none: `agent.main` looks whose run it is)."""
    for _ in range(100):
        left = [p for p in out.iterdir() if p.name not in but and p.is_file()]
        for p in left:
            try:
                p.unlink(missing_ok=True)
            except OSError:
                pass
        if not any(p.exists() for p in left):
            return
        time.sleep(0.1)


def end_all(proc, out: Path) -> None:
    """`stop_game` for a game that may have ended already and left its children (the agent): all of them gone, for the next start.
    (Windows finds no children of a process that is gone: there the agent is ended by the number it wrote down.)"""
    if gamedir.windows():
        try:
            subprocess.run(taskkill_command(int((out / startup.AGENT).read_text())), capture_output=True)
        except (OSError, ValueError):
            pass  # (none yet, or gone)
    try:
        stop_game(proc)
    except (ProcessLookupError, PermissionError):
        return  # (nobody left)
    if not gamedir.windows():
        for _ in range(50):  # (the children are nobody's to wait for: 5 s, then the hard way)
            try:
                os.killpg(proc.pid, 0)
            except (ProcessLookupError, PermissionError):
                return
            time.sleep(0.1)
        try:
            os.killpg(proc.pid, signal.SIGKILL)
        except (ProcessLookupError, PermissionError):
            pass


class AgentLog:
    """Prints the agent's ``agent.log`` lines to the terminal as they arrive (``[agent]``), so that
    a watcher sees why the game sits still, e.g. on the map for Secret Portal's gate. The ``result``
    line is left out (launch prints the result itself), and so are the ``watch`` ones (`sts_bridge.watch`: a check of
    ours, which says nothing of the run)."""

    def __init__(self, path: Path):
        self.path, self.pos, self.part = path, 0, b""

    def poll(self) -> None:
        try:
            with open(self.path, "rb") as f:
                f.seek(self.pos)
                data = f.read()
                self.pos = f.tell()
        except FileNotFoundError:
            return
        *lines, self.part = (self.part + data).split(b"\n")
        for line in lines:
            text = line.decode("utf-8", "replace")
            if not text.split("] ", 1)[-1].startswith(("result: ", "watch: ")):
                print(f"[agent] {text}", flush=True)


def _actions(spec: str | None) -> list[int]:
    """``--actions``: a JSON list, or a file holding one (or an object with ``actions``)."""
    if not spec:
        return []
    text = Path(spec).read_text() if Path(spec).exists() else spec
    v = json.loads(text)
    return [int(a) for a in (v["actions"] if isinstance(v, dict) else v)]


# What a run says that ended before the game's first word to the agent (the user, 2027-01-02: no second start by itself; a line anybody can act on,
# or hand to whoever helps them).
WAY_BACK = ("[launch] the game never reached the bot. If this happens again, play through CommunicationMod, as before version 2.2: add "
            "--bridge communicationmod to the same command (CommunicationMod 1.2.1 has to be installed, and setup_game.py run again after that)")


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    """The command line, with the run's mode resolved: ``stop`` (``none``, the whole run, unless
    ``--act1``), ``final_act`` (unless ``--act3-only``), the timeout's default, ``rng_fix`` (`resolve_rng_fix`;
    ``rng_fix_recorded`` when the resumed run's own) and ``ban`` (`resolve_ban`; ``ban_recorded`` likewise); ``--resume`` with no RUN_DIR asks the picker first (`picked`)."""
    ap = argparse.ArgumentParser(prog="python -m sts_bridge.launch", description=__doc__.split("\n\n")[0])
    ap.add_argument("--mode", default="shadow", choices=["log", "shadow"],
                    help="the agent's job (log: start the run and stop; shadow: play it against the shadow engine)")
    ap.add_argument("--policy", default="random", choices=["random", "biased", "net", "replay"],
                    help="the shadow's policy (replay: --actions, then biased random)")
    ap.add_argument("--actions", default=None, help="for --policy replay: a JSON list of env actions, or a file holding one")
    ap.add_argument("--model", default=None,
                    help=f"the numpy network for --policy net: an export directory or a PREFIX.{{json,npz}}, relative to the "
                         "current directory (default: the class's network in the table sts_bridge/networks.json: "
                         f"{', '.join(f'{c} {n}' for c, n in NETWORKS.default.items())})")
    ap.add_argument("--policy-seed", type=int, default=0)
    ap.add_argument("--character", default=None, choices=list(CHARACTERS),
                    help="the class the run plays (the game's `start`, the shadow's sts.character): with --policy net and no "
                         "--model, that class's network (the table sts_bridge/networks.json; with --model the network's own "
                         "class, and naming another is refused). Default: the Ironclad")
    seed = ap.add_mutually_exclusive_group()
    seed.add_argument("--seed", help="the game's seed string (SeedHelper, as shown in game); required unless resuming")
    seed.add_argument("--seed-long", type=int, help="the seed as the game's long")
    ap.add_argument("--ascension", type=int, default=None, help="the run's ascension (default 0; a resumed run's is its save's)")
    resume = ap.add_mutually_exclusive_group()
    resume.add_argument("--resume", default=None, nargs="?", const=PICK, metavar="RUN_DIR",
                        help="with no RUN_DIR: choose the run and its save in a list in the terminal (the bot's runs, "
                             "Run Resumer's and your run in progress in your game's folder). With RUN_DIR: "
                             "play on from a floor of an earlier bridge run (its folder under runs/bridge/, whose saves/ "
                             "holds a copy of the game's save at each floor): --floor N picks the save at that floor's "
                             "room entry, with --after-fight the one after its fight (the reward screen). The seed, the "
                             "ascension and the final act are the save's. RUN_DIR may also be a run's folder of the Run "
                             "Resumer mod's saves (runresumer/IRONCLAD/<the run's timestamp>/ in the game's folder, "
                             "THE_SILENT/ for the Silent: room entries only). The character is the save's. Needs the bridge "
                             "mod's version 23 (a Silent run: 31)")
    resume.add_argument("--resume-save", default=None, metavar="FILE",
                        help="play on from any save file of the game (saves/IRONCLAD.autosave, saves/THE_SILENT.autosave, or a "
                             "copy of one, such as Run Resumer's per-floor copies): the run as the save left it, with its "
                             "character. Needs the bridge mod's version 23 (a Silent run: 31)")
    ap.add_argument("--floor", type=int, default=None, help="with --resume: the floor to play on from")
    ap.add_argument("--after-fight", action="store_true",
                    help="with --resume: the save after the floor's fight (its reward screen), not the one at its entry")
    ap.add_argument("--name", default="bridge")
    mode = ap.add_mutually_exclusive_group()
    mode.add_argument("--act1", action="store_true",
                      help="play Act 1 only: Neow to the boss relic, or a death (default: the whole run, Neow to the Heart "
                           "with the three keys or to the Act 3 boss's VictoryRoom, both bosses at A20, or a death)")
    mode.add_argument("--full-run", action="store_true",
                      help="the whole run: the default since 2026-10-07 (accepted so older commands work)")
    ap.add_argument("--act3-only", action="store_true",
                    help="the final act off (the pinned profile alone, no keys; a full run ends at Act 3's VictoryRoom): the "
                         "bridge as before heart runs (default: heart runs, the final act on)")
    ap.add_argument("--timeout", type=float, default=None,
                    help=f"seconds before the game is closed (default {TIMEOUT['run']:.0f}, {TIMEOUT['act']:.0f} with --act1)")
    ap.add_argument("--idle-timeout", type=float, default=None, metavar="SECONDS",
                    help="close the game when nothing has been played for this long, a frozen game say, however long the run "
                         f"has been (default {IDLE_TIMEOUT['greedy']:.0f}; {IDLE_TIMEOUT['search']:.0f} with a --search, "
                         f"{IDLE_TIMEOUT['search_slow']:.0f} where --search full or lite runs on a Mac, the CPU or a GTX card; 0: never). Off while you play "
                         "(P, --advise); with --keep-open the launch ends and the game stays")
    ap.add_argument("--keep-open", action="store_true", help="leave the game running after the result")
    ap.add_argument("--verbose-game-log", action="store_true",
                    help="with --bridge communicationmod: it logs every message it sends and receives into game.log (its 'verbose' option; "
                         "off by default since 2026-12-05). For a short diagnosis only: the mod loader keeps the whole "
                         "log in the game's memory, and about 168 MB of it exhausts the game's 1 GB. A run you play "
                         "yourself (--advise, P) gets there in under half an hour, then the game freezes or dies. "
                         "messages.ndjson in the run's folder holds every message without it")
    ap.add_argument("--turn-on-screen-shake", action="store_true",
                    help="the game's screen shake on (off by default since 2026-12-07; the game's own options screen "
                         "turns it on or off for the rest of a launch, and the next launch starts with it off again)")
    ap.add_argument("--no-check-jar", dest="check_jar", action="store_false",
                    help="play on any game jar (desktop-1.0.jar). Without it a build other than the one the engine was "
                         "checked against (V2.2, data/profile/jar.sha256) plays with a note when it is V2.2 or newer, and "
                         "an older or unreadable one is refused; the agent compares every step with the simulator "
                         "either way and stops the run at the first difference")
    ap.add_argument("--pause", type=float, default=0.0,
                    help="seconds to hold card choice screens and potion uses on screen (for watching)")
    ap.add_argument("--delay", type=float, default=None, metavar="SECONDS",
                    help="while the network plays, at least this many seconds between its actions in a fight, and each of its "
                         "decisions out of combat up that long, unless --macro-delay sets those (for watching; default: what the "
                         "control panel was left at in the last run, 0 at first: as fast as the game takes them). In the game "
                         "window the control panel's sliders set both (0, 0.25, 0.5, 1, 2 s; the bridge mod's version 27), and [ "
                         "and ] the fights'. Your own moves are never delayed; a slowed-down run gets the --advise timeout "
                         f"({ADVISE_TIMEOUT:.0f} s)")
    ap.add_argument("--macro-delay", type=float, default=None, metavar="SECONDS",
                    help="while the network plays, each of its decisions out of combat (a reward, the map, an event, a shop, a "
                         "campfire) stays up at least this long before it acts (for watching and recording; default: --delay's "
                         "where that is given, else what the control panel was left at). It slows no fight")
    ap.add_argument("--window", type=window_spec, default=None, metavar="WxH",
                    help="the game window's size, 16:9 (e.g. 1600x900); it is remembered: later launches keep it, as they "
                         "keep a 16:9 size chosen in the game's own settings; 'default' goes back to the pinned "
                         "profile's 1280x720")
    ap.add_argument("--fullscreen", action="store_true",
                    help="the game in full screen, at the screen's own size, for this launch (the window's size is kept for "
                         "the next one); quit the game or let the run end to leave it")
    ap.add_argument("--language", type=str.lower, choices=gamedir.LANGUAGES, default="eng",
                    help="the game's language: eng, zhs (simplified Chinese) or zht (traditional Chinese); the panels in the "
                         "game window follow it. The bot plays the same in each")
    ap.add_argument("--fps", type=int, default=None,
                    help="the game's frame cap (vsync off); 10 matches the engine's tick (default: the profile's 60)")
    ap.add_argument("--summary", action=argparse.BooleanOptionalAction, default=True,
                    help="print the run's table (sts_bridge.summary) at the end and write summary.txt")
    ap.add_argument("--open-portal", action=argparse.BooleanOptionalAction, default=True,
                    help="open Secret Portal's 800 s playtime gate in the game, as the simulator assumes (the bridge "
                         "mod's version 8; no hold on the Act-3 map); --no-open-portal keeps the game's gate and "
                         "the hold")
    ap.add_argument("--show-packs", action=argparse.BooleanOptionalAction, default=True,
                    help="open the card rewards the bot does not want before it leaves them, so that viewers see what it skipped "
                         "(it reads the cards without opening them; each stays up for the delay out of fights; its play is the "
                         "same); --no-show-packs: leave them closed")
    ap.add_argument("--animation-speed", type=float, default=None, metavar="SPEED",
                    help="how fast the fights go, everything in them together: 1 is the game's own pace, 1.5 half as fast again, at "
                         f"most {gamedir.ANIMATION_SPEED_MAX:g}. Maps, rewards and shops keep their pace. The control panel's slider "
                         "moves it in the game, to 2 at most. Default: where the slider was left, 1 at first")
    ap.add_argument("--rng-fix", action=argparse.BooleanOptionalAction, default=None,
                    help="play with the RNG Fix mod (game.json's \"rngfix\": its rngFix.jar): the game loads it, and "
                         "the shadow engine seeds its random streams as the mod does (sts_engine::rng::fix). Off by "
                         "default, but --resume RUN_DIR of a run that played with it resumes with it (its job.json); "
                         "--no-rng-fix resumes that one without")
    ap.add_argument("--ban", default=None, metavar="CARDS",
                    help="cards the bot does not pick, buy, upgrade into or play, by name, separated by commas: "
                         "--ban \"feel no pain,rampage+,second wind-\" (a name alone: both versions; with +: the upgraded one "
                         "only; with -: the un-upgraded one only). One that gets into the deck anyway stays there, and what "
                         "plays cards off the draw pile by itself (Havoc, Mayhem, Distilled Chaos) may still play it. Your own moves are "
                         "free. --resume RUN_DIR keeps that run's ban unless --ban is given (--ban= resumes without one)")
    ap.add_argument("--search", default=None, type=search_spec,
                    help="with --policy net: the play-time search (sts_bridge.search: the trainer's lookahead with the numpy "
                         "network on copies of the shadow's env): combat (the four in-combat decision kinds), all (every "
                         "kind but MATCH_GAME: Match and Keep is never searched, and naming it is refused), off, or any "
                         "--search-kinds value (kind names, -KIND removing one: all,-SHOP); or full, the full-strength "
                         "search by the trainer's own code in torch, or lite, the same search made cheaper (sts_bridge.search_torch; "
                         "--search-recipe, --search-torch-dir, --search-python, --search-device; the launch line says what a run costs). "
                         "Default: the network's own trained setting (its run's --search-kinds when it "
                         "trained with the search, else off)")
    ap.add_argument("--search-k", type=int, default=None,
                    help="the search's determinizations (worlds) per out-of-combat root (default: the export's, 4)")
    ap.add_argument("--search-beta", type=float, default=None,
                    help="the search's sigma(q) = beta * q at combat roots, and at out-of-combat ones unless "
                         "--search-macro-beta (default: the export's, 10)")
    ap.add_argument("--search-macro-beta", type=float, default=None,
                    help="the out-of-combat roots' beta (default: the export's, else the search's beta)")
    ap.add_argument("--search-max-plies", type=int, default=None,
                    help="a combat line's plies at most (END TURN forced at the last; default: the export's, 8)")
    ap.add_argument("--search-macro-max-plies", type=int, default=None,
                    help="an out-of-combat line's plies at most before the critic (default: the export's; 24 where it records none)")
    ap.add_argument("--search-combat-k", type=int, default=None,
                    help="the search's determinizations (worlds) per combat root, q their mean (default: the export's, "
                         "its run's --search-combat-k; the adaptive expansion to more worlds is not ported)")
    ap.add_argument("--search-horizon-turns", type=int, default=None,
                    help="a combat line closes at the first decision whose turn exceeds the root's by N (default: the "
                         "export's, its run's --search-horizon-turns, else 1); raise --search-max-plies with it")
    ap.add_argument("--search-procs", type=int, default=SEARCH_PROCS,
                    help=f"worker processes for a root's lines (default {SEARCH_PROCS}; 0: in the agent's process; the "
                         "choices are the same, only the time differs)")
    ap.add_argument("--search-seed", type=int, default=0, help="the search's determinization seed (default 0)")
    ap.add_argument("--search-recipe", default=None,
                    help="--search full, lite: the recipe's search settings as JSON (critic_rows --search-kw's keys; default "
                         "the network's own in models/torch; its W is --search-torch-dir's file, a V the file it names)")
    ap.add_argument("--search-torch-dir", default=None,
                    help="--search full, lite: the directory of the network's two torch checkpoints (default "
                         "models/torch)")
    ap.add_argument("--search-python", default=None,
                    help="--search full, lite: the interpreter the agent runs with, one that has torch (default .venv-torch/bin/python "
                         "in the checkout, .venv-torch\\Scripts\\python.exe on Windows: its own environment, never the "
                         "main .venv)")
    ap.add_argument("--no-search-ahead", action="store_true",
                    help="--search full, lite: start each decision's search only once the game has reached it (default: while the game "
                         "still plays out the move before it; the moves are the same)")
    ap.add_argument("--search-plain", action=argparse.BooleanOptionalAction, default=None,
                    help="--search full, lite on an NVIDIA card: the plain float32 passes in place of the fast ones (recorded CUDA graphs in "
                         "half precision), some two to three times slower: for a driver the fast ones do not work with (the search falls back "
                         "by itself where they fail). Default: fast on RTX cards, plain on the GTX 16 series; --no-search-plain: fast there too")
    ap.add_argument("--search-device", default="auto", help="--search full, lite: auto (cuda, else mps, else cpu), or a torch device")
    ap.add_argument("--predict", action=argparse.BooleanOptionalAction, default=None,
                    help="the simulator's prediction of the run before the game starts, compared with the real run at "
                         "its end (default: off; it plays the whole run in the simulator first, and with the search it "
                         "would search the whole run)")
    ap.add_argument("--predict-auto", action="store_true",
                    help="without --predict or --no-predict: the prediction on without the search and off with it (the "
                         "default until 2026-11-19; sts_bridge.batch's)")
    ap.add_argument("--w-model", default=None,
                    help="the win-probability display (sts_bridge.wtrack; the bridge mod's version 10 draws it): a W fit's "
                         "export (sts_train.export_numpy --w-fit) evaluated at each map selection screen, drawn as a "
                         "sparkline with the latest value; 'none' turns it off. Default: the W beside the network in the table "
                         "sts_bridge/networks.json, in a whole A20 heart run (P(kill the Heart) in those runs under the play it "
                         "was fit to: the network's own, or another's when the launch line says so); none with a network that "
                         "has no W there, or another run; a path is shown whatever the run")
    ap.add_argument("--v-model", default=None,
                    help="the win-probability display inside a fight (sts_bridge.wtrack): a win-probability V's export "
                         "(sts_train.export_numpy --w-fit on a vpfit checkpoint) evaluated at the start of each of the "
                         "player's turns, its points added to the sparkline; 'none' turns them off. Default: the V beside the "
                         "network in the table sts_bridge/networks.json, with the default display; none with a named "
                         "--w-model; a path needs the display on")
    ap.add_argument("--advisor", action=argparse.BooleanOptionalAction, default=True,
                    help="the advisor (sts_bridge.advisor; the bridge mod's version 13): the P key in the game window "
                         "hands the run to you and back; while you play, the network's choice is marked on the game's own "
                         "UI with the policy's probability, and the alternatives it gives 10%% or more fainter (default on; "
                         "--no-advisor: the bridge as before, the key does nothing)")
    ap.add_argument("--advise", action="store_true",
                    help="start the run with you playing (the advisor's key, P, gives it to the network); raises the "
                         f"default --timeout to {ADVISE_TIMEOUT:.0f} s")
    ap.add_argument("--hints", action=argparse.BooleanOptionalAction, default=True,
                    help="show what the network would do on the cards, while you play and before its own moves; --no-hints starts "
                         "without them, so only the win probability is left (no spoilers: try --advise --no-hints). The T key "
                         "in the game window hides and shows them")
    ap.add_argument("--bridge", choices=["direct", "communicationmod"], default="direct",
                    help="what connects the network and the game: direct (the default), our own mod alone, each move held against the whole "
                         "state of the game; or communicationmod, the way before version 2.2, for where the other does not start "
                         "(CommunicationMod 1.2.1 has to be installed)")
    ap.add_argument("--fast-start", action=argparse.BooleanOptionalAction, default=None,
                    help="start the game without its logging library's search through the whole game file, and from the classes ModTheSpire "
                         "patched at the last start while the game, the mods and their settings are the same (--no-fast-start: neither, the "
                         "start as the game and ModTheSpire have it)")
    ap.add_argument("--pipe", action="store_true", help=argparse.SUPPRESS)  # (--bridge direct's name while it was being built)
    ap.add_argument("--say-beside", action="store_true",
                    help=argparse.SUPPRESS)  # (a test: our mod's own message beside each of CommunicationMod's, which then speaks; 66 KB each)
    ap.add_argument("--watch", action=argparse.BooleanOptionalAction, default=True,
                    help="the bridge mod works out by itself where the game stands and what is legal there, and the run's "
                         "watch.ndjson holds it against the engine (sts_bridge.watch prints it; the bridge mod's version 32; it "
                         "changes no play); --no-watch: off")
    ap.add_argument("--recover", action=argparse.BooleanOptionalAction, default=None,
                    help="the recovery after losing track (sts_bridge.recover; the bridge mod's version 20): the agent asks "
                         "the game for its state and follows on from it. Default: on while you play (with the advisor), "
                         "off under autoplay, where a divergence ends the run with its report; --recover: under autoplay "
                         "too; --no-recover: off everywhere (the one exception under autoplay, a command the game refuses, "
                         "has its own switch: --refusal-resync)")
    ap.add_argument("--refusal-resync", action=argparse.BooleanOptionalAction, default=None,
                    help="under autoplay, a command the game will not take (a button it shows otherwise than the shadow: "
                         "a frame-timing race) is answered by taking the game's state and deciding again, whatever "
                         f"--recover says (default {'on' if refusal_default() else 'off'}; --no-refusal-resync: the run "
                         "stops there and says why)")
    ap.add_argument("--recover-check", type=int, default=0, metavar="EVERY",
                    help="for verifying the bridge mod's state writer: under autoplay, at every EVERY-th decision, ask the "
                         "game for its state and compare it with the shadow's without adopting it (recover_check.ndjson; "
                         "the result's canon_checks and canon_diffs). The play is unchanged. Default 0: off")
    ap.add_argument("--recover-adopt-every", type=int, default=0, metavar="EVERY",
                    help="for verifying the bridge mod's state writer: under autoplay, at every EVERY-th decision, ask the "
                         "game for its state and adopt it though the shadow is in step (a state outside the reader's scope "
                         "is recorded and play goes on). Default 0: off")
    ap.add_argument("--recover-check-polls", type=int, default=None, metavar="N",
                    help="how many polls (a tenth of a second each) --recover-check and --recover-adopt-every give the "
                         "game's reply at a decision before they record no reply (default 5). A real-game run that "
                         "waits longer tells a reply that comes a little later from a moment the mod never answers at; "
                         "each line of recover_check.ndjson says how many polls its reply took")
    args = ap.parse_args(argv)
    if args.pipe:
        args.bridge = "direct"
    args.pipe = args.bridge == "direct" and not args.say_beside  # (our own mod starts the agent and carries the lines)
    if args.resume == PICK:
        args = picked(ap, args)
    resume_error = resume_refusal(args)
    if resume_error:
        ap.error(resume_error)
    args.rng_fix_recorded = resolve_rng_fix(args)
    try:
        args.ban_recorded = resolve_ban(args)
    except ValueError as e:
        print(f"[launch] --ban: {e}", flush=True)
        raise SystemExit(2) from None
    if not (args.resume or args.resume_save) and args.seed is None and args.seed_long is None:
        ap.error("one of the arguments --seed --seed-long is required (or --resume to choose a run and a save, --resume "
                 "RUN_DIR --floor N, or --resume-save FILE)")
    if args.ascension is None:
        args.ascension = 0  # (a resumed run's is its save's: `main`)
    args.stop = "act_end" if args.act1 else "none"
    args.final_act = not args.act3_only
    if args.advise and not args.advisor:
        ap.error("--advise needs the advisor (not --no-advisor)")
    if args.fullscreen and args.window is not None:
        ap.error("--fullscreen takes the screen's own size: not with --window")
    if args.recover_check < 0 or args.recover_adopt_every < 0:
        ap.error("--recover-check and --recover-adopt-every take a count of decisions (0: off)")
    if args.recover_check_polls is not None and args.recover_check_polls < 1:
        ap.error("--recover-check-polls takes a count of polls (1 or more)")
    if args.timeout is None:
        args.timeout = ADVISE_TIMEOUT if args.advise else TIMEOUT["act" if args.act1 else "run"]
        if args.search in networks.SEARCHES:  # (a search run lasts hours on a slow device: fake_game's cap for it, 24 h)
            args.timeout = max(args.timeout, SEARCH_FULL_TIMEOUT)
    if args.idle_timeout is not None and not args.idle_timeout >= 0:
        ap.error("--idle-timeout takes a number of seconds (0: never)")
    return args


def idle_limit(given: float | None, job: dict, ready: str = "") -> float:
    """The run's ``--idle-timeout`` in seconds (0: never): ``given``, else `IDLE_TIMEOUT`'s by the job's search and the device
    it runs on (``ready``: `search_check`'s line). Never in a mode that writes no steps, and by default not where
    ``--predict`` searches the whole run before its first step."""
    if job.get("mode") != "shadow":
        return 0.0
    if given is not None:
        return given
    if job.get("search") in (None, "off"):
        return IDLE_TIMEOUT["greedy"]
    if job.get("predict"):
        return 0.0
    slow = re.search(r" on (cpu|mps)\b|plain float32 passes", ready)  # (a device's number too, mps:0; `TorchPlayer.passes`)
    return IDLE_TIMEOUT["search_slow" if job["search"] in networks.SEARCHES and slow else "search"]


class IdleWatch:
    """Whether a run stands still (``--idle-timeout``): no engine input written to ``steps.ndjson`` for ``limit`` seconds,
    whatever the reason (the game frozen or gone quiet, still at its main menu, the agent hung), while the network plays.
    While a human holds the run (the agent's marker ``held``, `agent.Link`) the clock stands at 0. The clock is the launch
    loop's own: one look adds at most `STEP` seconds, so a computer that slept has not idled. ``limit`` 0: never."""

    STEP = 5.0

    def __init__(self, out: Path, limit: float, clock=time.monotonic):
        self.steps, self.held, self.limit, self.clock = out / "steps.ndjson", out / "held", limit, clock
        self.size, self.idle, self.t = 0, 0.0, clock()

    def over(self) -> bool:
        now = self.clock()
        dt, self.t = min(now - self.t, self.STEP), now
        try:
            held = self.held.exists()
        except OSError:  # (it cannot be read: as if a human held the run)
            held = True
        try:
            size = self.steps.stat().st_size
        except OSError:  # (not there yet: the game is starting)
            size = 0
        if size != self.size or held:
            self.size, self.idle = size, 0.0
            return False
        self.idle += dt
        return 0 < self.limit < self.idle


def delays(delay: float | None, macro: float | None, kept: dict) -> tuple[float, float]:
    """The run's two delays (a fight's, out of combat) from ``--delay``, ``--macro-delay`` (None: not given) and what the control
    panel was left at (`gamedir.kept_controls`): ``--delay`` alone sets both, as before there were two."""
    if macro is None:
        macro = delay if delay is not None else kept.get("macro_delay", 0.0)
    return delay if delay is not None else kept.get("delay", 0.0), macro


def main(argv: list[str] | None = None) -> int:
    for s in (sys.stdout, sys.stderr):
        # (On Windows a console takes every letter, but a file or a pipe only those of the system's code page: a path it does not hold, in a
        # message, ended the launch with a UnicodeEncodeError in place of the message.)
        if hasattr(s, "reconfigure"):
            s.reconfigure(errors="backslashreplace")
    args = parse_args(argv)
    if args.rng_fix_recorded:
        print(f"[launch] the RNG Fix mod on: the run resumed played with it (its job.json); {RNG_FIX_OPT_OUT}", flush=True)
    # The RNG Fix mod (sts_bridge.rngfix: play only): no game starts on an engine that cannot follow it. (This
    # interpreter's engine: the agent's own, another environment's under --search full or lite, stops by itself and says so
    # in its result.)
    if args.rng_fix and not rngfix.compiled():
        what = "the RNG Fix mod (the resumed run's record)" if args.rng_fix_recorded else "--rng-fix"
        print(f"[launch] {what}: {rngfix.NO_MODE}"
              f"{f' ({RNG_FIX_OPT_OUT})' if args.rng_fix_recorded else ''}", flush=True)
        return 2
    from .advisor import MAX_DELAY

    # What the player set in the game window in the last runs (`gamedir.CONTROLS_KEPT`), where the command line says nothing.
    try:
        kept_file = gamedir.game_files(gamedir.repo_root()).game_dir / gamedir.CONTROLS_KEPT
        kept = gamedir.kept_controls(kept_file) if args.advisor and args.mode == "shadow" else {}  # (no panel: as before it)
    except SystemExit:  # (no game files: said below, where they are needed)
        kept_file, kept = None, {}
    args.delay, args.macro_delay = delays(args.delay, args.macro_delay, kept)
    if args.animation_speed is None:
        args.animation_speed = kept.get("animation_speed", 1.0)
    if not 1.0 <= args.animation_speed <= gamedir.ANIMATION_SPEED_MAX:  # (NaN too)
        print(f"[launch] --animation-speed {args.animation_speed}: from 1 to {gamedir.ANIMATION_SPEED_MAX:g}", flush=True)
        return 2
    if not 0.0 <= args.delay <= MAX_DELAY:  # (NaN too)
        print(f"[launch] --delay {args.delay}: seconds from 0 to {MAX_DELAY:g}", flush=True)
        return 2
    if not 0.0 <= args.macro_delay <= MAX_DELAY:  # (NaN too)
        print(f"[launch] --macro-delay {args.macro_delay}: seconds from 0 to {MAX_DELAY:g}", flush=True)
        return 2
    resume = None
    if args.resume or args.resume_save:
        # A resumed run (`resume_save`): the seed, the ascension, the final act and the class are its save's.
        from . import saves

        try:
            resume = resume_save(args)
        except (ValueError, OSError) as e:
            print(f"[launch] cannot resume: {e}", flush=True)
            return 2
        facts = resume["facts"]
        played = saves.CLASSES[facts["class"]]
        if args.character not in (None, played):
            print(f"[launch] cannot resume: --character {args.character}, and the save is the {played}'s run (drop "
                  "--character: a resumed run plays its save's)", flush=True)
            return 2
        args.character = played
        if facts["room"] == "VictoryRoom" and not args.advise:
            # The game's state holds nothing of that room's dialog (the Spire Heart's four clicks): said before the game starts.
            how = (f"whose dialog the bot cannot read. Nothing is chosen there: resume from the next floor ({facts['floor'] + 1}, "
                   "Act 4) instead, or add --advise and click through it yourself") if facts["door"] else (
                   "where this run ends: it goes on to Act 4 only with the three keys"
                   f"{'' if facts['final_act'] else ', and it was played without the final act'}. Resume from an earlier floor")
            print(f"[launch] cannot resume: the save stands in the room after the Act 3 boss, {how}", flush=True)
            return 2
        # (A save at floor 0 opens at Neow's dialog, which the engine's reader takes at both of its save points. An event
        # room's save is not refused either: a `?` room's roll is redone on load and may come out a fight or a shop, or an
        # event whose dialog the reader takes; one it does not take ends an autoplay run at the attach, `agent`'s
        # `UNREADABLE`.)
        args.ascension, args.final_act = facts["ascension"], facts["final_act"]
        seed_str = facts["seed"]
    else:
        seed_str = args.seed.upper() if args.seed else seeds.get_string(args.seed_long)
    if not seed_str:
        # Seed 0's string is empty: `start` would get no seed and the game would pick one.
        raise SystemExit("seed 0 has no seed string; pick another")
    seed_long = seeds.get_long(seed_str)
    final_act = args.final_act
    if args.policy == "net":
        from .net import export_character

        try:
            model = model_path(args.model, character=args.character or "ironclad")
        except SystemExit as e:
            print(f"[launch] {e}", flush=True)
            return 2
        try:
            character = export_character(model)  # the network's class (its agent.json's env_config)
        except (OSError, ValueError) as e:
            print(f"[launch] --model {args.model or model}: cannot read its agent.json ({e})", flush=True)
            return 2
        if resume is not None and args.character != character:
            print(f"[launch] cannot resume: the save is the {args.character}'s run, and the network {Path(model).name} plays "
                  f"the {character} (its agent.json's env_config.sts.character)", flush=True)
            return 2
        if args.character not in (None, character):
            print(f"[launch] --character {args.character}: the network {Path(model).name} plays the {character} (its "
                  "agent.json's env_config.sts.character)", flush=True)
            return 2
    else:  # not loaded: as given, absolute
        model = str(Path(args.model).absolute()) if args.model else str(gamedir.repo_root() / DEFAULT_MODEL)
        character = args.character or "ironclad"
    if args.policy == "net" and final_act and args.mode == "shadow":
        from .net import heart_run_refusal

        why = heart_run_refusal(model)
        if why:
            print(f"[launch] refusing a heart run: {why}", flush=True)
            return 2
    search = None
    if args.policy == "net" and args.mode == "shadow":
        try:
            search = search_job(model, args)
        except (ValueError, OSError) as e:
            print(f"[launch] --search: {e}", flush=True)
            return 2
    w_model = None
    if args.mode == "shadow" and (args.policy == "net" or args.w_model):
        try:
            w_model, note = w_model_path(args.w_model, model,
                                         heart_a20=args.ascension == 20 and args.final_act and args.stop == "none",
                                         character=character)
        except SystemExit as e:
            print(f"[launch] {e}", flush=True)
            return 2
        if note:
            print(f"[launch] {note}", flush=True)
    v_model = None
    if args.mode == "shadow" and (w_model or args.v_model):  # (another mode has no display: both options ignored)
        try:
            v_model, note = v_model_path(args.v_model, w_model, w_default=not args.w_model, character=character,
                                         model=model)
        except SystemExit as e:
            print(f"[launch] {e}", flush=True)
            return 2
        if note:
            print(f"[launch] {note}", flush=True)
    if args.mode == "shadow":
        # Each numpy export against this engine's observation schema, before the game starts (`net.schema_refusal`: an
        # export reads columns by the offsets it was exported with; the agent's `Net.load` refuses the same).
        from .net import schema_refusal

        for opt, path in (("--model", model if args.policy == "net" else None), ("--w-model", w_model),
                          ("--v-model", v_model)):
            why = schema_refusal(path) if path else None
            if why:
                print(f"[launch] {opt} {Path(path).name}: {why}", flush=True)
                return 2
    root = gamedir.repo_root()
    out = root / "runs/bridge" / f"{args.name}_{int(time.time())}"
    out.mkdir(parents=True)
    job = {
        "mode": args.mode,
        "seed": seed_str,
        "seed_long": seed_long,
        "ascension": args.ascension,
        "policy": args.policy,
        "policy_seed": args.policy_seed,
        "model": model,
        "fps": args.fps or 60,
        "pause": args.pause,
        "delay": args.delay,
        "macro_delay": args.macro_delay,
        **({"animation_speed": args.animation_speed} if args.animation_speed != 1.0 else {}),  # (a record: the game's timing alone)
        "actions": _actions(args.actions),
        "out": str(out),
    }
    played = NETWORKS.of(model, root) if model else None
    if played is not None and played.caps:
        job["caps"] = played.caps  # (`networks.Network.caps`)
    if character != "ironclad":
        job["character"] = character  # the class the game starts and the shadow plays; left out for the Ironclad, as before
    if args.stop == "none":
        job["stop"] = "none"  # the shadow's run episode (agent.run_shadow); left out under --act1, as before
    if final_act:
        job["final_act"] = True  # a heart run (agent.run_shadow); left out under --act3-only, as before
    if args.open_portal:
        job["open_portal"] = True  # the JVM opens Secret Portal's gate (agent.run_shadow logs an older jar)
    if args.bridge == "direct":
        job["own_hands"] = True
        if args.pipe:
            job["pipe"] = True  # (our own mod starts the agent and carries the lines: `say.Ours`)
    if args.show_packs and args.policy == "net":
        job["show_packs"] = True  # (`sts_bridge.packs`)
    if args.rng_fix:
        # The game runs the RNG Fix mod and the shadow seeds as it does (agent.main); a resumed run's shadow adopts the
        # streams the mod's load left, and seeds the later floors' as the mod does.
        job["rng_fix"] = True
    if args.ban:
        job["ban"] = args.ban  # the banned cards (`sts_bridge.ban`): the shadow's rule and the searches', never a human's
    if search is not None:
        job.update(search)  # sts_bridge.search: the kinds searched ("off" too) and the knobs given
    if resume is not None:
        # The bridge mod presses Continue on the save launch puts in the game folder, and the agent joins the loaded run
        # (`agent._play`'s attach): no `start`, the shadow adopts the game's state. The simulator's prediction plays the
        # seed from Neow: off.
        f = resume["facts"]
        job["attach"] = True
        job["resume"] = {"file": str(resume["path"]), "name": resume["path"].name,
                         **({"run": str(resume["run"])} if resume["run"] is not None else {}),
                         **{k: f[k] for k in ("floor", "act", "kind", "room", "hp", "gold", "class")},
                         "sha256": hashlib.sha256(resume["raw"]).hexdigest()}
        job["predict"] = False
    elif args.predict is not None:
        job["predict"] = args.predict
    elif args.advise or not args.predict_auto:
        # Off unless asked for (the user, 2026-11-19); under --advise whatever the rule (the simulator's own run of the
        # seed says nothing of a run a human plays). --predict-auto leaves the choice to the agent (`run_shadow`).
        job["predict"] = False
    advisor = args.advisor and args.mode == "shadow"
    # The recovery and the state checks (`sts_bridge.recover`): their requests go to the overlay's port too.
    recovery = recover_mode(args)
    refusal = refusal_mode(args)  # (the refusal's resync under autoplay: its own switch, `refusal_mode`)
    # (A resumed run joins the game through the same wire: `agent._play`'s attach.)
    canon = args.mode == "shadow" and bool(recovery or args.recover_check or args.recover_adopt_every or resume or refusal)
    # The overlay's one port (the JVM's -Dselfsts.hud.port): the W display's packets, the advisor's and the recovery's
    # requests go there (`sts_bridge.overlay`).
    port = free_udp_port() if (w_model or advisor or canon) and args.mode == "shadow" else None
    if advisor:
        job["advisor"] = True  # sts_bridge.advisor; left out under --no-advisor, the bridge as before
        job["advisor_port"] = port
        job["advisor_style"] = str(root / ADVISOR_STYLE)
        if args.language != "eng":
            job["language"] = args.language  # (the panels' own words: `names.words`)
        if kept_file is not None:
            job["controls_file"] = str(kept_file)  # (`advisor.Kept`: what the player sets in the game window)
    if w_model:
        job["w_model"] = w_model  # sts_bridge.wtrack (--w-model, or the default display's)
        job["w_port"] = port
        if v_model:
            job["v_model"] = v_model  # its points inside a fight (--v-model, or the default display's)
    if args.mode == "shadow":
        job["refusal_resync"] = refusal  # agent._play's `refusal` (a job without the key: off, the agent of before)
    if canon:
        if recovery:
            job["recover"] = recovery  # agent._play's recovery; left out under --no-recover (and without the advisor)
        if args.recover_check:
            job["recover_check"] = args.recover_check
        if args.recover_adopt_every:
            job["recover_adopt_every"] = args.recover_adopt_every
        if args.recover_check_polls is not None and (args.recover_check or args.recover_adopt_every):
            job["recover_check_polls"] = args.recover_check_polls
        job["canon_port"] = port
        try:
            from sts_env._native import canonical_fields_json

            (out / CANON_FIELDS).write_text(canonical_fields_json()[0])  # (the mod's writer reads it: -Dselfsts.canon.fields)
        except (ImportError, AttributeError) as e:  # (a native build older than the reader's: the run plays without)
            if resume is not None:
                print(f"[launch] cannot resume: the engine's build has no canonical_fields_json ({type(e).__name__}): "
                      "a resumed run needs the engine's state reader (rebuild: uv sync)", flush=True)
                return 2
            print(f"[launch] the engine's build has no canonical_fields_json ({type(e).__name__}): the recovery and the "
                  "state checks are off (rebuild: uv sync)", flush=True)
            canon, recovery = False, None
            args.recover_check = args.recover_adopt_every = 0
            for k in ("recover", "recover_check", "recover_adopt_every", "canon_port"):
                job.pop(k, None)
    # Where the game's files are (`gamedir.game_files`: game.json, else a development checkout's ext-tools/), with a
    # development checkout's own game directory and bridge mod jar (SELFSTS_GAME_DIR, SELFSTS_MOD_JAR,
    # SELFSTS_LAUNCH_JAR): a worktree tries a mod build without touching the installed jar or a game the main checkout runs.
    try:
        files = gamedir.game_files(root)
    except SystemExit as e:
        print(f"[launch] {e}", flush=True)
        return 2
    if advisor:
        job["game_jar"] = str(files.game_jar)  # (the game's own names, read where they are: `names.Names`)
    (out / "job.json").write_text(json.dumps(job, indent=2) + "\n")
    game = files.game_dir
    mod_jar = files.bridge_mod if os.environ.get("SELFSTS_MOD_JAR") else None
    if resume is not None:
        # The jar the game will load (`gamedir.prepare` copies it in): a version older than 23 (another class's save: 31)
        # never presses Continue, and the run would wait at the main menu.
        got = gamedir.mod_version(mod_jar or files.bridge_mod)
        need = RESUME_MOD_VERSION if character == "ironclad" else RESUME_ANY_MOD_VERSION
        if got is None or got < need:
            print(f"[launch] cannot resume: the bridge mod {mod_jar or files.bridge_mod} is "
                  f"{'older than version ' + str(RESUME_MOD_VERSION) if got is None else f'version {got}'}; a resumed run"
                  f"{'' if character == 'ironclad' else f' of the {character}'} needs version {need} (it presses the main "
                  "menu's Continue): rebuild it with java/bridge-mod/build.sh", flush=True)
            return 2
    if args.fullscreen or (advisor and not args.hints):
        # (An older jar would show the hints it was asked to hide, and cannot press a first-time tip's button on a screen
        # that is not 16:9: `advisor.HINTS_MOD_VERSION`.)
        from .advisor import HINTS_MOD_VERSION

        got = gamedir.mod_version(mod_jar or files.bridge_mod)
        if got is None or got < HINTS_MOD_VERSION:
            print(f"[launch] {'--fullscreen' if args.fullscreen else '--no-hints'} needs version {HINTS_MOD_VERSION} of the bridge "
                  f"mod, and {mod_jar or files.bridge_mod} is {'an older one' if got is None else f'version {got}'}: rebuild it "
                  "with java/bridge-mod/build.sh", flush=True)
            return 2
    agent_python = job.get("search_python")  # (--search full, lite: the interpreter that has torch; None: this one)
    spaced = spaced_path(agent_python or sys.executable, out / "job.json")
    if spaced and not args.pipe:  # (CommunicationMod splits its command at spaces; our own mod is given a list, `agent_argv`)
        print(f"[launch] {spaced_message(spaced)}", flush=True)
        return 2
    agent = "" if args.pipe else agent_command(out / "job.json", agent_python)
    ready = ""
    if (name := job.get("search")) in networks.SEARCHES:
        # The search built before the game starts, as the agent will build it (`search_torch.check`, in the search's
        # own interpreter): a setup that cannot run it stops here, never a run that plays on without it.
        print(f"[launch] --search {name}: checking the search (torch, the device, its networks) ...", flush=True)
        ok, line = search_check(out / "job.json", agent_python, env=agent_env(game, root, args.rng_fix))
        if not ok:
            print(f"[launch] --search {name} cannot run, so the game does not start:\n{line}", flush=True)
            return 2
        print(f"[launch] {line}", flush=True)
        ready = line
    pinned = tuple(int(x) for x in json.loads((root / "data/profile/profile.json").read_text())["display_config"][:2]) \
        if args.window == "default" else None
    sized = gamedir.prepare(game, files, agent, check_jar=args.check_jar, fps=args.fps, final_act=final_act,
                            mod_jar=mod_jar, window=pinned if args.window == "default" else args.window,
                            verbose=args.verbose_game_log, rng_fix=args.rng_fix,
                            screen_shake=args.turn_on_screen_shake, **({"fullscreen": True} if args.fullscreen else {}),
                            **({"language": args.language} if args.language != "eng" else {}), **({"alone": True} if args.pipe else {}))
    agent_file = None
    if args.pipe:
        agent_file = game / "agent.json"
        game.mkdir(parents=True, exist_ok=True)
        agent_file.write_text(json.dumps(agent_argv(out / "job.json", agent_python)) + "\n", encoding="utf-8")
    if resume is not None:
        # (After `prepare` emptied saves/: the name the game reads for the save's class, slot 0.)
        saves.place(resume["raw"], game, resume["facts"]["class"])

    # The resolved flag (`resolve_rng_fix`: the flag, else a resumed run's record) is this launch's whole word on the RNG Fix mod: the bridge's variable goes into the game's environment
    # (and so the agent's and its workers') with the flag, and one left in the shell is removed without it. Only the
    # game's: this process makes no game, and the engine itself reads no environment (`agent_env`).
    env = agent_env(game, root, args.rng_fix)
    quick = gamedir.quick_logging(files.game_jar, game) if args.fast_start is not False else None
    try:
        cmd = jvm_command(files, game, port, args.open_portal, autoplay=not args.advise, rng_fix=args.rng_fix,
                          **({"continue_save": True} if resume is not None else {}), **({} if args.hints else {"hints": False}),
                          panels={k: kept[k] for k in ("log", "deck") if k in kept} if advisor else None,
                          **({"watch": True} if args.watch and args.mode == "shadow" else {}),
                          **({"say": True} if args.say_beside else {}),
                          **({"own_hands": True} if args.bridge == "direct" else {}),
                          **({"agent_file": agent_file} if agent_file else {}),
                          **({"quick_logging": quick} if quick else {}),
                          **({"animation_speed": args.animation_speed} if args.animation_speed != 1.0 else {}))
        if canon:
            cmd = with_canon_fields(cmd, out / CANON_FIELDS)
    except ValueError as e:
        print(f"[launch] {e}", flush=True)
        return 2
    # A default fit of another network's play is said beside it (the entry's ``w_note``, ``v_note``); a named one is not.
    # (A default V comes with a default W alone: `v_model_path`.)
    entry = NETWORKS.of(model, gamedir.repo_root()) if w_model else None
    w_note = entry.w_note if entry and not args.w_model else None
    v_note = entry.v_note if entry and v_model and not args.w_model and not args.v_model else None
    print(f"[launch] {out.name}: seed {seed_str} ({seed_long}), A{args.ascension}, mode {args.mode}"
          f"{f', the {character}' if character != 'ironclad' else ''}"
          f"{', full run' if args.stop == 'none' else ''}{', heart run (the final act on)' if final_act else ''}"
          f"{', the RNG Fix mod on' if args.rng_fix else ''}"
          f"{' (as the resumed run played)' if args.rng_fix_recorded else ''}"
          f"{f', banned cards: {ban.say(args.ban)}' if args.ban else ''}"
          + (" (as the resumed run played; --ban= resumes without)" if args.ban_recorded else "") +
          f"{resumed_line(job['resume']) if resume is not None else ''}"
          f"{f', network {Path(model).name}' if args.policy == 'net' else ''}"
          f"{f', win probability from {Path(w_model).name} at each map screen' if w_model else ''}"
          f"{f' ({w_note})' if w_note else ''}"
          f"{f' and from {Path(v_model).name} at each turn of a fight' if v_model else ''}"
          f"{f' ({v_note})' if v_note else ''}"
          f"{search_line(search) if search else ''}"
          f"{', the advisor on (keys in the game window: P you play / the network plays, T its hints, L the last rooms, C the deck, H the controls)' if advisor else ''}"
          f"{', starting with you playing' if args.advise else ''}"
          f"{', the hints hidden' if advisor and not args.hints else ''}"
          f"{f', a pace of {args.delay:g} s in fights and {args.macro_delay:g} s out of them' if args.delay or args.macro_delay else ''}"
          f"{', full screen' if args.fullscreen else ''}"
          f"{'' if args.bridge == 'direct' else ', through CommunicationMod'}"
          f"{', the recovery after losing track on' + (' under autoplay too' if recovery == 'always' else '') if recovery else ''}"
          f"{f', the mod state checked every {args.recover_check} decisions' if args.recover_check else ''}"
          f"{f', the mod state adopted every {args.recover_adopt_every} decisions' if args.recover_adopt_every else ''}"
          + (f", window {sized[0][0]}x{sized[0][1]}" + {"kept": " (kept from the last launch; --window WxH changes it)",
                                                        "asked": " (remembered for the next launches)"}.get(sized[1], "")
             if sized and (sized[1] != "pinned" or args.window) and not args.fullscreen else ""),
          flush=True)
    # A copy of the game's save each time it writes one (room entries, after fights, after Neow) in the run's saves/,
    # with their index (`saves.Checkpoints`): what --resume RUN_DIR --floor N plays on from.
    # A resumed run starts with the saves before its join (`inherited_checkpoints`), the index's head.
    from .saves import Checkpoints

    checkpoints = Checkpoints(game / "saves", out / "saves", inherited=inherited_checkpoints(resume, out / "saves")).start()
    # The patched classes of the last start with the same game and mods (`sts_bridge.startup`), else ModTheSpire's own way.
    keep = args.fast_start is not False
    classes = startup.ready(files, game, cmd, LAUNCH_CLASS, env, jvm_path) if keep else None
    if classes is not None and classes.why:
        print(f"[launch] the game starts ModTheSpire's way: {classes.why}", flush=True)
    quickly = startup.command(cmd, LAUNCH_CLASS, "start", jvm_path(classes.path)) if classes is not None and classes.path else None
    there = {p.name for p in out.iterdir()}  # (what the run's folder holds before the game: a start begun again begins with it)
    with open(out / "game.log", "wb") as log:
        proc = subprocess.Popen(quickly or cmd, cwd=game, env=env, stdout=log, stderr=subprocess.STDOUT, **popen_kwargs())
    result_path = out / "result.json"
    started = time.monotonic()
    deadline = started + args.timeout
    human = False
    rc = 2
    idle = IdleWatch(out, idle_limit(args.idle_timeout, job, ready))
    agent_log = AgentLog(out / "agent.log")
    try:
        while True:
            if quickly:
                # Until the game's first message a start from the kept classes is unproven. This comes before the result: a mod that fails
                # as it starts leaves an agent that was up already, and its "the game closed stdin" is no result of a run.
                heard = (out / startup.HEARD).exists()
                if not heard and result_path.exists():
                    wait_for(proc, 5.0)
                why = startup.failed(proc.poll(), heard, time.monotonic() - started)
                if heard:
                    quickly = None
                elif why:
                    quickly = None
                    classes.give_up(why)
                    print(f"[launch] {classes.why}: started again ModTheSpire's way", flush=True)
                    end_all(proc, out)
                    clear(out, there | {"game.log"})
                    if resume is not None:
                        # (The game deletes a save it cannot load, and a start with a mod that failed can be that.)
                        saves.place(resume["raw"], game, resume["facts"]["class"])
                    agent_log = AgentLog(out / "agent.log")
                    idle = IdleWatch(out, idle_limit(args.idle_timeout, job, ready))
                    started = time.monotonic()
                    deadline = started + args.timeout
                    with open(out / "game.log", "ab") as log:
                        proc = subprocess.Popen(cmd, cwd=game, env=env, stdout=log, stderr=subprocess.STDOUT, **popen_kwargs())
                    continue
            agent_log.poll()
            if result_path.exists():
                agent_log.poll()  # the lines logged since the loop's last poll, before the result
                result = json.loads(result_path.read_text())
                print(f"[launch] result: {json.dumps(result)}", flush=True)
                if not result.get("ok") and classes is not None and classes.path:
                    wait_for(proc, 2.0)  # (a game that crashed ends a moment after its agent)
                    if proc.poll():
                        print(f"[launch] the game crashed (rc {proc.returncode}; see {out / 'game.log'}): if it does so again, try --no-fast-start", flush=True)
                rc = 0 if result.get("ok") else 1
                break
            if proc.poll() is not None:
                agent_log.poll()
                print(f"[launch] the game exited (rc {proc.returncode}) without a result; see {out / 'game.log'}"
                      + (" (if it does so again, try --no-fast-start)" if classes is not None and classes.path and proc.returncode else ""))
                break
            if not human and ((out / "human").exists() or (out / "paced").exists()):
                # The key handed the run to a human, or the network plays slowed down for watching (--delay, the game's
                # [ and ] keys; the agent's markers): the timeout is a watcher's from here.
                human, deadline = True, max(deadline, started + ADVISE_TIMEOUT)
            if time.monotonic() > deadline:
                agent_log.poll()
                print(f"[launch] timeout after {max(args.timeout, ADVISE_TIMEOUT) if human else args.timeout:.0f} s; see {out}")
                break
            if idle.over():
                agent_log.poll()
                why = f"nothing was played for {idle.limit:.0f} s (--idle-timeout): the run ends here"
                print(f"[launch] {why}; see {out}")
                try:
                    with open(out / "agent.log", "a") as f:  # (the run's folder says it too)
                        f.write(f"[launch] {why}\n")
                except OSError:
                    pass
                break
            time.sleep(0.5)
    finally:
        agent_log.poll()
        # (The game's own end, before this launch closes it: a player who closed it, or an agent that stopped with a reason of its own, is no
        # fault of the connection's. That the game closed its line is no reason of its own: a crash before the first word leaves that.)
        try:
            reason = str(json.loads(result_path.read_text(encoding="utf-8")).get("why"))
        except (OSError, ValueError, AttributeError):
            reason = ""
        unheard = args.pipe and not (out / startup.HEARD).exists() and (not reason or reason.startswith("the game closed stdin")) \
            and proc.poll() not in startup.BY_HAND
        if not args.keep_open and proc.poll() is None:
            stop_game(proc)
        checkpoints.stop()
    if unheard:
        print(WAY_BACK, flush=True)
    if args.summary:
        try:
            from . import summary

            summary.report(out)
        except Exception as e:  # the table is for watching: never fail the run over it
            print(f"[launch] no summary: {type(e).__name__}: {e}", flush=True)
    return rc


if __name__ == "__main__":
    sys.exit(main())
