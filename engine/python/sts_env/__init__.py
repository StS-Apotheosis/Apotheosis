"""Slay the Spire RL environment: the Python side (numpy only; runs on the Mac and on Linux).

The native core ``sts_env._native`` (crates/sts-py) steps a batch of envs per call with the GIL
released and writes raw public observation tables into Python-owned buffers. The env drives the
real Rust engine (``schema().game == "sts"``): one Ironclad starter-deck combat per episode
against a mini-slice encounter (Cultist or Jaw Worm by default), terminal when the combat ends.
``config={"game": "toy"}`` selects the placeholder toy game, kept as a test fixture of the env
machinery. ``vocab_names()`` names the ids of the real game's vocabularies. ``replay_games`` replays
recorded games (seeds and actions) in Rust and writes their decisions' observation tables;
``replay_episodes`` replays them to a stop each and returns the live ``EnvEpisode``s. ``force_dome_selected(seed, fraction)``
is the env's own selection of ``"sts": {"force_runic_dome": fraction}`` (which games force Runic Dome at a boss chest that
offers it). ``scenario_classes(path)`` names the classes a scenario file's rows play (what a file config's
``"character"`` asserts). ``run_decision_cap(name)`` is the decision cap of a run episode of that character when its
config names none (the env's one rule, per character since 2026-12-15: the Silent's her own, higher; ``RUN_DECISION_CAP``, 3,000, is the
Ironclad's); ``run_turn_cap(name)`` the turn cap of that character's run episodes' combats, by the same rule
(``RUN_TURN_CAP``, 30, is the Ironclad's; the Silent's is her own, higher, since 2026-12-15: the number lives in the env's
``run_turn_cap`` alone); ``config_caps(config)`` the ``(decision_cap, turn_cap)`` a config plays under as the env's parser
resolves them. ``PREVIEW`` is the
S tokens' contract as the Rust diff exports it (``sts_env.preview``; ``VecEnv.pool_tally`` and
``VecEnv.preview_differ`` are the pool's side of it).
"""

from . import layout, preview, rollout
from ._native import (
    EVAL_BIT,
    MAX_SPEC_DECK,
    MAX_SPEC_RELICS,
    RUN_DECISION_CAP,
    RUN_TURN_CAP,
    IllegalActionError,
    config_caps,
    eval_seed,
    eval_seeds,
    export_episode,
    force_dome_selected,
    run_decision_cap,
    run_turn_cap,
    scenario_classes,
    splitmix64,
    train_seed,
    vocab_names,
)
from .layout import candidates
from .preview import PREVIEW
from .replay import replay_episodes, replay_games
from .schema import Column, Schema, Table
from .vec_env import VecEnv

__all__ = [
    "EVAL_BIT",
    "MAX_SPEC_DECK",
    "MAX_SPEC_RELICS",
    "PREVIEW",
    "RUN_DECISION_CAP",
    "RUN_TURN_CAP",
    "Column",
    "IllegalActionError",
    "Schema",
    "Table",
    "VecEnv",
    "candidates",
    "config_caps",
    "eval_seed",
    "eval_seeds",
    "export_episode",
    "force_dome_selected",
    "layout",
    "preview",
    "replay_episodes",
    "replay_games",
    "rollout",
    "run_decision_cap",
    "run_turn_cap",
    "scenario_classes",
    "splitmix64",
    "train_seed",
    "vocab_names",
]
