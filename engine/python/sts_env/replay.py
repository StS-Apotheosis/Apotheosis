"""``replay_games``: recorded games replayed in Rust, their decisions' observation tables written
into caller-owned rows (the trace format's observation path, docs/research/2026-10-21-trace-format-design.md
§3-§4; ``crates/sts-env/src/sts/replay.rs``).

::

    out = env.schema().alloc_rows(R, ("scalars", "mask", "cards"))  # [R, ...] per table
    res = replay_games(config, seeds, actions, offsets, want, out)
    res["status"], res["t"], res["first_row"], res["outcome"], res["terminated"], res["truncated"]

    # a derived world: the base's first base_t actions, edits, a determinization, then its own actions
    res = replay_games(config, [base_seed], world_actions, [0, n], None, out, prefix=base_actions[:base_t],
                       prefix_offsets=[0, base_t], edits=[json.dumps(ops)], det_seeds=[det])
"""

from __future__ import annotations

import json
from typing import Any

import numpy as np

from . import _native

#: ``status`` codes: every action applied and the episode ended at the last one; action ``t`` not
#: legal at its decision; the engine panicked applying action ``t``; the episode ended before the
#: actions did (``t`` the first action past its end); the seed refused (a trial-name seed) or the start
#: broken; the actions ended before the episode did (a partial record, still running); a world's prefix
#: could not be played (``t`` the prefix action); a world's edits or determinization failed (``t`` the op).
OK, ILLEGAL, ENGINE_ERROR, ENDED_EARLY, NO_START, UNFINISHED, PREFIX_FAILED, EDIT_FAILED = range(8)


def replay_games(
    config: dict[str, Any] | None,
    seeds,
    actions,
    offsets,
    want,
    out: dict[str, np.ndarray],
    *,
    num_threads: int | None = None,
    prefix=None,
    prefix_offsets=None,
    edits=None,
    det_seeds=None,
) -> dict[str, np.ndarray]:
    """Replays games ``g`` = (``seeds[g]``, ``actions[offsets[g]:offsets[g + 1]]``) under ``config`` (the
    ``VecEnv`` config, the real game only; the env forced to one start attempt, to refuse illegal actions and
    to write no crash repros (``crash_dir`` off), as ``export_episode`` plays) in parallel, and writes each
    wanted decision's observation tables into ``out``.

    The config is followed as given, observation-only flags included: ``sts.free_kill`` (the free-kill
    words, ``scalars`` 53-59; ~40% of a run decision's replay cost, 11.05 against 6.75 us measured) and
    ``hand_dmg``. Neither changes the trajectory: a caller whose consumer never reads those columns may turn
    them off (the replayed rows then differ from the recording's there and in the derived ``hashes``); a
    loader for a network trained with the free-kill words must keep them.

    - ``seeds`` uint64 ``[G]``; ``actions`` int32, flat; ``offsets`` int64 ``[G + 1]``, nondecreasing
      (a list column's layout: game ``g``'s actions are ``actions[offsets[g]:offsets[g + 1]]``).
    - Decision ``t`` of game ``g`` is the state before ``actions[offsets[g] + t]`` is applied, so a decision
      index is an action index. ``want`` (one per action, nonzero = wanted, passed as uint8; or None for
      all) selects the decisions whose rows are written. v1 has no row for the state after a game's last
      action.
    - ``out``: observation table name -> array ``[R, *table shape]`` in the env's dtype, C-contiguous,
      ``R`` the wanted decisions in all (``Schema.alloc_rows``); ``scalars`` and ``mask`` are required,
      the other tables (``counts`` and ``hashes`` included) optional. Rows are ordered by game (the
      order of ``seeds``), then by ``t``.
    - ``num_threads``: the pool's size (default: the machine's available parallelism); the output is
      the same for any value. The pool is kept between calls (rebuilt when the count changes).

    **Worlds** (a derived game: ``sts_train.heart_perturb``'s and ``sts_train.decision_branches``' worlds, a
    base game's state at its decision ``base_t`` edited, settled and determinized, then played on). Three
    optional per-game inputs; a game with none of them (an empty prefix, no edits, no seed) is a natural game,
    replayed as above. The recipe, in this order:

    1. ``prefix`` int32, flat, with ``prefix_offsets`` int64 ``[G + 1]`` (both or neither; ``actions``'
       layout: game ``g``'s are ``prefix[prefix_offsets[g]:prefix_offsets[g + 1]]``): the base's first
       ``base_t`` actions, played after the reset from ``seeds[g]`` (a world's seed is its base's: the played
       one), each checked and stepped as the world's own actions are, **no rows written** (they are the base's
       decisions; ``want`` and the rows count the world's own actions alone).
    2. ``edits``: a list of ``G`` items, each ``None`` or a JSON string (``None``, ``""``: no edits) holding a
       **list of ops** (a list of op dicts is serialized for you), applied in order. Each op is an object with
       ``"op"`` and its keys (other keys, e.g. ``"desc"`` or ``"kind"``, are ignored); ids are Java ids. After every op but ``settle`` the decision is
       re-read (the mask and the observation, as ``EnvEpisode``'s edits re-read it). The ops (``EnvEpisode``'s
       edits, ``sts_env::sts::edit``; deck and HP edits refuse a combat, deck edits an open grid):

       - ``{"op": "set_hp", "hp": N}``: the current HP set to ``N``, clamped to ``1..max HP`` (``EnvEpisode.set_hp``);
       - ``{"op": "set_max_hp", "max_hp": N}``: the max HP (at least 1), the HP clamped (``set_max_hp``);
       - ``{"op": "remove_potion", "slot": i}``: potion slot ``i`` emptied (an empty slot is no error);
       - ``{"op": "obtain_potion", "id": "<Java potion id>"}``: into the first free slot (a full belt is no
         error; Sozu not consulted);
       - ``{"op": "add_card", "id": "<Java card id>", "upgrades": k}``: obtained as a card reward's pick
         (``upgrades`` optional, default 0; Omamori's negation of a curse is no error);
       - ``{"op": "remove_card", "index": i}``, ``{"op": "upgrade_card", "index": i}``,
         ``{"op": "downgrade_card", "index": i}``: the master deck's card ``i`` (``EnvEpisode.deck()``'s order);
       - ``{"op": "clear_potions"}``: every potion slot emptied;
       - ``{"op": "set_next_monsters", "names": ["<encounter key>", ...]}``: the hidden next hallway fights
         (a determinization regenerates the list, so it holds in a world without ``det_seeds`` only);
       - ``{"op": "settle"}``: the env's auto chain at the edited decision (``EnvEpisode.settle``;
         heart_perturb settles after its edits). A settle that ends the episode leaves the world no decision:
         its end is the game's (``outcome`` and the done flags), so a world with actions is then
         ``ENDED_EARLY`` at ``t`` 0 and one without is ``OK``; a later op or a determinization fails.
    3. ``det_seeds``: a list of ``G`` items, each ``None`` (the true hidden state) or an int (u64): the hidden
       state resampled with it after the edits (``EnvEpisode.determinize``; the observation is not re-read:
       nothing public moves).
    4. The world's own actions ``actions[offsets[g]:offsets[g + 1]]``, with ``want`` and the rows as above.

    So heart_perturb's world (``base.copy()``, its edits, ``settle()``, ``copy()``, ``determinize(det)``, then
    played in a ``VecEnv``) replays as ``prefix`` = the base's first ``base_t`` actions, ``edits`` = its ops
    then ``{"op": "settle"}`` (none for variant 0, which is not settled), ``det_seeds`` = ``det`` (``None``
    under ``--true-worlds``); decision_branches' world as the prefix and ``det`` alone (no edits; ``None``
    where its op says ``"true_world": true``), its actions starting with the branch action. The producers
    edit and settle on an ``EnvEpisode.copy()``, which runs the free-kill detector off until the world is
    loaded into a ``VecEnv``: the replay runs the config throughout, so a world whose first decision is a
    COMBAT_TURN re-read by an edit or a settle replays with the free-kill words (``scalars`` 53-59) where the
    producer's first row has zeros; an out-of-combat start (every producer's today) replays byte for byte.

    Returns ``status`` int8 ``[G]`` (``OK`` 0, ``ILLEGAL`` 1, ``ENGINE_ERROR`` 2, ``ENDED_EARLY`` 3,
    ``NO_START`` 4, ``UNFINISHED`` 5, ``PREFIX_FAILED`` 6, ``EDIT_FAILED`` 7: the module constants), ``t``
    int32 ``[G]`` (the action index the status refers to; the game's action count for ``OK`` and
    ``UNFINISHED``; 0 for ``NO_START``), ``first_row`` int64 ``[G]`` (each game's first row in ``out``),
    ``outcome`` int8 ``[G]`` (the env's outcome code where the episode ended, 0 if it did not),
    ``terminated``/``truncated`` bool ``[G]``. An engine panic ends its game as the env's ``ENGINE_ERROR``
    row does: outcome ``ENGINE_ERROR``, truncated. A failing game never stops the others: the rows of the
    decisions it reached are written (decision ``t``'s included for ``ILLEGAL`` and ``ENGINE_ERROR``: the
    state the action was tried at), its later rows are zeros.

    A world that fails before its first decision writes no row (zeros) and reports no end (outcome 0, no
    done flag): ``PREFIX_FAILED`` (``t`` the prefix action that was illegal, panicked or came after the
    episode's end; the prefix's length when its last action ended the episode) and ``EDIT_FAILED`` (``t`` the
    failing op's index: malformed JSON or text that is not a list is 0; an unknown op, a missing or
    ill-typed key, an unknown id, an edit's refusal (``ValueError``/``IndexError`` in ``EnvEpisode``), an op
    after the episode's end, a panic; the determinization's refusal (Runic Dome in combat) or panic is op
    ``len(ops)``, 0 with no edits). A refused seed stays ``NO_START``.
    """
    seeds = np.ascontiguousarray(seeds, dtype=np.uint64)
    actions = np.ascontiguousarray(actions, dtype=np.int32)
    offsets = np.ascontiguousarray(offsets, dtype=np.int64)
    if want is not None:
        want = np.ascontiguousarray(want, dtype=np.uint8)
    if prefix is not None:
        prefix = np.ascontiguousarray(prefix, dtype=np.int32)
    if prefix_offsets is not None:
        prefix_offsets = np.ascontiguousarray(prefix_offsets, dtype=np.int64)
    if edits is not None:  # (a list of op dicts is serialized here)
        edits = [e if e is None or isinstance(e, str) else json.dumps(e) for e in edits]
    if det_seeds is not None:
        det_seeds = [None if d is None else int(d) for d in det_seeds]
    return dict(_native.replay_games(config, seeds, actions, offsets, want, out, num_threads, prefix, prefix_offsets,
                                     edits, det_seeds))


def replay_episodes(
    config: dict[str, Any] | None,
    seeds,
    actions,
    offsets,
    stops=None,
    *,
    num_threads: int | None = None,
) -> tuple[list, dict[str, np.ndarray]]:
    """Replays games ``g`` = (``seeds[g]``, the first ``stops[g]`` of ``actions[offsets[g]:offsets[g + 1]]``; ``stops``
    None: all of them) under ``config`` in parallel, as `replay_games` replays natural games (the same pool, threads and
    statuses; no rows written), and returns each game's live episode where it stopped: ``(episodes, result)``.

    ``episodes[g]`` is an ``EnvEpisode`` equal to ``EnvEpisode(config, seeds[g])`` stepped through those actions (the
    same observation and mask, the same steps on, the same ``inputs()``), ready for ``VecEnv.load_episode``; ``None``
    where the game is not live at its stop: ``result["status"][g]`` is then not ``UNFINISHED`` (``OK``: the episode ended
    at the stop's last action; ``ILLEGAL``, ``ENGINE_ERROR``, ``ENDED_EARLY``, ``NO_START`` at ``result["t"][g]``, as
    `replay_games` reports them). ``UNFINISHED`` is the live case: the actions ran out before the episode did.

    - ``seeds`` uint64 ``[G]``; ``actions`` int32, flat; ``offsets`` int64 ``[G + 1]`` (a list column's layout, e.g. a
      trace set's ``games.actions`` whole); ``stops`` int64 ``[G]``, each in ``0..=len(game g's actions)`` (inclusive):
      the decision index to stop at (the episode holds decision ``stops[g]``, the state before action ``stops[g]``; the
      length: after its last action, live only when the actions end before the game does).
    - The replay runs in Rust with the GIL released (the env forced to one start attempt, illegal actions refused, no
      crash repros, as ``EnvEpisode`` plays); the ``EnvEpisode`` objects are made on the calling thread, and are
      unsendable: use them on that thread (a prefetch thread loads them into its own ``VecEnv`` there).

    Returns ``(episodes, result)``, ``result`` with ``status`` int8, ``t`` int32, ``outcome`` int8, ``terminated`` and
    ``truncated`` bool, each ``[G]``.
    """
    seeds = np.ascontiguousarray(seeds, dtype=np.uint64)
    actions = np.ascontiguousarray(actions, dtype=np.int32)
    offsets = np.ascontiguousarray(offsets, dtype=np.int64)
    if stops is not None:
        stops = np.ascontiguousarray(stops, dtype=np.int64)
    eps, res = _native.replay_episodes(config, seeds, actions, offsets, stops, num_threads)
    return list(eps), dict(res)
