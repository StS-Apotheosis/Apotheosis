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
offers it). ``PREVIEW`` is the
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
    eval_seed,
    eval_seeds,
    export_episode,
    force_dome_selected,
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
    "eval_seed",
    "eval_seeds",
    "export_episode",
    "force_dome_selected",
    "layout",
    "preview",
    "replay_episodes",
    "replay_games",
    "rollout",
    "splitmix64",
    "train_seed",
    "vocab_names",
]
