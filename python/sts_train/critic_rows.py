"""Critic rows: every agent decision of a checkpoint's evaluation episodes, with both critics and
the returns that followed, for a calibration analysis (`sts_train.critic_calibration`, its manual
says how to read them). One GPU process (torch); the analysis is numpy and runs anywhere::

    CUDA_VISIBLE_DEVICES=0 uv run --group train python -m sts_train.critic_rows \\
        --ckpt runs/ts_shared_k4_r8b_1791570872/ckpt_249036800.pt --n 10000 --num-envs 1024 --num-threads 32 --push 1
    uv run python -m sts_train.critic_calibration runs/critic/ts_shared_k4_r8b_1791570872/ckpt_249036800_greedy_10000

**Episodes.** ``--seeds val`` (the side evaluations' set and order: ``eval.seed_set``, env ``i`` the
seeds ``i, i + N, ...``) under the checkpoint's evaluation config, as ``eval.py`` builds it
(``eval.with_stall``, ``eval.with_final_act``: for the two-stack runs the VALN config, A20 heart runs
from Neow) unless ``--env-config`` names another; so the rows pair across checkpoints by seed, and
a greedy file's episodes are the side evaluation's (`eval.run_episodes` with ``torch_policy``: the
same actions; the free-kill export, which the side evaluations turn on, changes no episode).
``--mode greedy`` (the default: the agent, notes/research.ideas.md "Evaluate greedy"), ``sampled``
(``--seed`` seeds torch's generator right before the episodes), ``lookahead`` (the argmax of the
checkpoint's search as eval.py plays it, ``eval.search_kw_of``, ``--search-kw`` over it: expensive) or
``lookahead_sampled`` (a sample of the search's acting scores under the run's own settings: its
``--search-macro-act-temp``, ``--search-kw`` over it; the training's behaviour policy, so the rows score the critics on the
policy whose returns they are trained on), ``advantage`` or
``advantage_sampled`` (eval.py's advantage modes, module docs "The advantage modes": a checkpoint with the advantage
head acts by ``l / T + beta * A_c`` at the ``--adv-kinds`` rows, under ``--adv-temp``, ``--adv-beta`` and ``--adv-kinds``,
which the meta records as ``advantage``; with beta 0 and T 1 the greedy and sampled files' episodes); the rows' values
are the network's at every root.

**Rows** (``eval.play_decisions``, the value report's machinery): one per agent decision of every
episode of a wanted seed, episode after episode in the order they ended, each in time order.
Per row: ``ep`` (the episode's index in the ``ep_*`` arrays), ``t`` (the decision's index in its
episode), the observation's ``act``, ``floor``, ``kind`` (``scalars.decision_kind``; names in the
meta), ``turn`` (0 out of combat), ``room`` (``room_kind``), ``hp``, ``max_hp``, ``gold``, the keys
``ruby``, ``emerald``, ``sapphire`` (held), the ``action`` taken; ``value``, the routed value the
agent returns (V in combat, W out of it); **``V``** and **``W``**, the combat and macro critics at
every row (two passes, ``stack="combat"`` and ``stack="macro"``; W NaN under ``--stacks one``;
under ``shared`` the policy's logits and ``value`` are the routed pass's to the bit, under
``two`` up to batch composition; under ``--root-values routed``, a lookahead mode's speed setting, no pass of
either stack: the search's own routed root pass's values, so ``V`` at the combat rows alone and ``W`` at the others
alone, NaN elsewhere, the search and the actions the same to the bit on the CPU and under ``--compile 0`` (on the
compiled CUDA path a batch-shape numerics flag: `critics_step`'s ``root_values``); the manifest's ``notes.critic.root_values``
says so and `distill_train` reads such a set as ``w_rows`` ``macro``); ``r`` and ``rm``, the step's run reward and macro reward;
**``G``** the realised full return from the row to the episode's end (the run reward with its HP
term: what ``value_report`` scores V against), **``R``** the realised macro return (the macro
reward: the run reward without its HP term, or with the run's ``--macro-hp-scale``; what W
targets; under the run's ``--floor-refund``, recorded in the meta's ``reward``, R pays the floor credit
back at a lost end, and G where V's chain does: `rewards.combat_refund`), **``Gc``** at the combat rows the realised return of V's own chain (under ``--chains
semi``: the run reward through the fight, then ``c_w`` times R from the first decision out of
combat after it, or G when the episode ends in the fight; under ``--combat-exit const_diff`` the run
reward through the fight, then the exit term ``C + W(y') - W(y°)`` at that first decision out of combat,
a bootstrap as V's chain has it, with **``Wc``** = W(y°) recorded at those decisions (NaN elsewhere;
`combat_exit`: y° is the decision with the run's reset items, the potions and max HP by default, at
their pre-fight values); under ``step`` G itself; NaN
out of combat); the flags ``in_combat`` (``turn > 0``), **``macro``** (``turn == 0`` and a kind of
``search.MACRO_KINDS``: value_report's macro rows) and ``x0`` (a fight's first decision: in combat,
the episode's first decision or the previous one out of combat; W is trained there too, but not under
``--macro-x0-node 0``, whose W at the ``x0`` rows, and at every combat row, is untrained: the martingale
checks that read W(x0) do not apply to such a checkpoint).

Why ``Gc``: under the two chains V bootstraps into ``c_w * W`` where a fight ends, and W targets
the macro return, which has no HP term; so V's target is G less the HP term earned after the fight,
``(HP at the end - HP leaving the fight) / 80``, which is ``-HP leaving / 80`` for a run that dies
later. V against G therefore reads optimistic by that amount even for a critic that is exact for
its own target; V against Gc does not. Gc leaves out two small terms the trainer adds to V's
reward on combat rows (``ppo.py``'s free-kill penalty, 0.5 a miss, and its combat turn cost, 0.001
a turn): on the K 4 run at 249M about 0.0046 per combat row and 0.012 per run, ~0.005 in all.

**Episodes** (``ep_*``, one per seed played): ``seed``, ``start`` and ``n`` (its rows), ``win``,
``heart_killed``, ``act`` and ``floor`` at the end (``ep_stats``), ``outcome`` (names in the meta),
``death``, ``capped`` (TURN_CAP or DECISION_CAP: terminated under the trained ``caps_lose``, a loss
as a death), ``stalled``, ``terminated``, ``truncated`` and ``engine_error`` (an episode the engine
cut). **Nothing is dropped**: a truncated episode's returns stop at the cut, so the analysis leaves
its rows out by default (``complete`` = terminated) and says how many; ``ep_missing`` lists the
wanted seeds that produced no episode.

**Output:** ``runs/critic/<run>/<ckpt>_<mode>_<N>`` by default, a trace set (`sts_trace`; 2026-10-21: the one
format for played games; its ``games.parquet`` the episodes with ``game`` = the seed, its decisions the rows above
with ``legal``, the mask's count, besides, and the returns NaN at an episode the env cut (the format's rule; the npz keeps
their partial sums); the npz's whole ``meta`` under the manifest's ``notes.critic``; the manifest's ``checkpoint`` names the
checkpoint's path, sha256, step and its training ``args``, which `distill_train.trace_meta` reads to train on the set: a
set of before 2026-11-21 lacks them, and the macro chapter's kit wrote them in afterwards), which
`sts_train.critic_calibration` and `sts_trace.compat.critic_arrays` read as the npz; an existing non-empty output is
refused before the play; ``--format npz`` (the default
when ``--out`` ends in ``.npz``) writes the rows file of before, ``<ckpt>_<mode>_<N>.npz`` (compressed; ``meta`` a JSON
string: the checkpoint, its step, the run's reward and chains settings, the env config, the seed set, the mode, the
enum names, the engine's source, timing and the host's load). ``--push 1`` copies the output to
``r2:xxxxxx/runs/<run>/critic/``. The line printed at the end has the timing and the
value report's numbers on these rows (EV and bias of the routed value at the combat and macro rows).

**The search's numbers** (the lookahead modes' trace sets, 2026-10-24; ``--search-trace 0`` leaves them out; the npz and
the other modes have none): as the trainer's rollout traces hold them (`rollout_trace`'s module docs, notes/sts-trace-HOWTO.md
§7b), so a play-time search eval keeps what its search saw. The decisions add ``step`` (the play's step: the search's call),
``env``, ``searched`` (the rows the search's kinds name, less the roots the determinizer refused, `search.Lookahead.last_unsearched`
and its ``_refused`` combat roots (Runic Dome), and the finished envs' rows under ``--search-skip-finished``: the trainer's loss
rule, besides the refused combat roots, which it trains on) and ``v_root`` (the improved root value,
NaN where unsearched); the policy (the format's: a row per decision) holds ``prior`` the network's ``log_softmax(ml)``, ``pi``
the target's ``log_softmax`` (`search.Lookahead.improve`'s scores: ``prior`` itself at an unsearched row; the acting scores
differ from them at the macro roots under the checkpoint's ``--search-macro-act-temp``, which ``lookahead`` takes the argmax
of and ``lookahead_sampled`` samples) and ``q`` the root options' values (`search.Lookahead.q_legal`; NaN at the unsearched
rows); and ``search-NNNNN.parquet`` per searched root its options and their value on each of the root's worlds, the macro
roots' (`rollout_trace.compact_macro`) and, under combat K above 1, the combat roots' (`rollout_trace.compact_combat`).
Kept per call (`SearchTrace`) until the play ends (~2.4 MB a game at x260's K: shard a long eval), then keyed by the rows'
``(step, env)``; the unread games' are dropped. Under ``--seed-shard`` a game's ``seed_index`` is its index in the whole set.
``--search-kw JSON`` sets the search over the checkpoint's (`search_kw_with`; ``policy.search`` in the manifest is the
result), e.g. the x260 eval of 2026-10-16 (``r2:xxxxxx/runs/analysis/2026-10-16-recipe-eval/scripts/eval_recipe.sh``)::

    --mode lookahead --search-skip-finished 1 --search-kw '{"kinds": "all,-MATCH_GAME", "combat_k": 12, "horizon_turns": 2,
      "max_plies": 16, "macro_k": 60, "macro_k_max": 260, "macro_k_c": 2, "expand_rule": "score", "expand_se": "paired",
      "macro_leaf": "fight_end", "macro_fights": 4, "macro_rollout_rooms": "to_elite_boss"}'

**The staged macro search** (``--mode lookahead`` with ``--search-kw``'s key ``macro_staged``; 2026-11-15; `search`'s module
docs of that name; absent, nothing changes: the search of before, its recorded settings and its production id). The other
keys give **stage 1** (the production search of a self-play round) and the combat search; ``macro_staged`` is a JSON object
of the later stages' settings, ``{}`` their defaults (`search.STAGED_DEFAULTS`: the send rule's ``cut``, ``send_kinds``
and ``send_acts``, ``leaders``, the screen's ``screen_k``, ``screen_ahead``, ``screen_beta``, the confirmation's
``confirm_k``, ``confirm_ahead``, ``confirm_beta``, and the test switches ``send`` and ``screen``), which the manifest's
``policy.search`` holds with every default written out. Each macro decision then goes stage 1 -> the screen (if sent) ->
the confirmation (if a challenger leads), and the game plays the policy's greedy action unless a switch is confirmed. The
set's search numbers at a macro row (``pi``, ``q``, ``v_root``, the search table) are **stage 1's**; its ``action`` is
the staged rule's; no column is added. Likewise the meta's ``search_stats`` of the target (``q_gain``, ``agreement``,
``act_agreement``, ``target_entropy``, ``macro/moved_share``, ``macro/override_share``) describe stage 1's target, whose
argmax is never played, not the play: the play's share of macro roots off the policy's pick is ``staged``'s
``confirmed`` over ``roots``. The play's progress line ends with the counts so far, and the meta (the manifest's
``notes.critic.staged``) and the final line hold them (``staged``: the macro roots, each outcome's, the roots sent, each
later stage's roots, lines and line rows, and stage 1's lines and rows; `search.Staged.totals`). A journal's resume
restores every stage's stream and the counts' sums. With the combat search of the 95.4% play (2026-11-13)::

    --mode lookahead --search-skip-finished 1 --search-kw '{"kinds": "all,-MATCH_GAME", "combat_k": 12, "horizon_turns": 2,
      "max_plies": 16, "combat_hard": "k=52,turns=3,plies=24", "macro_k": 32, "macro_k_max": 0, "macro_beta": 320.0,
      "macro_prior_temp": 1.0, "macro_act_temp": 1.0, "macro_delta": 0.0, "macro_leaf": "fight_end", "macro_rollout_rooms": "all",
      "macro_waypoint": false, "macro_one_room": true, "macro_one_world": true, "macro_w_net": "W.pt", "macro_w_net_pass": "call",
      "macro_one_pass": true, "pool_ahead": 1, "macro_staged": {}}'

**The journal and the resume** (2026-11-13, after a search shard died of a CUDA error 2 h 37 min in with nothing on disk;
`sts_train.play_journal`, its module docs the files and the safety argument). The play is recorded as it goes, on by
default for both formats (``--journal 0`` turns it off): beside ``--out OUT``,
``OUT.journal`` gets one record per play step, written in one write right after the step's decisions are made (the
actions of every env, every recorded number of the step, the search's numbers of the call, the random streams' states),
and ``OUT.episodes.ndjson`` (eval.py's checkpoint file) a line per finished game as it finishes. So a process that dies
loses the step it was computing; a machine that dies, at most ``--journal-sync`` seconds of play more (10 by default:
the seconds between fsyncs). ``python -m sts_train.play_journal OUT
[OUT2 ...]`` reads the games finished so far (their Heart rate) while the run plays or after it stopped. At the end the
output is forced to the disk (its files, its directory, the directory that holds it: `play_journal.sync_tree`) and only
then are both files removed: a finished run leaves the set (or the npz) it left before, the same bytes (the tests
compare the files), and an uninterrupted run with the journal plays what it plays without it (the journal reads the
play and draws nothing).

**The same command run again continues a stopped run** (``--resume auto``, the default: no flag to remember). A journal
beside ``--out`` that recorded a step is this run's to continue when its identity is this run's (`journal_identity`),
and refused otherwise, each differing setting named, as eval.py's ``--resume`` refuses a header: another checkpoint
(by its sha256), env config, mode, seed set or shard, env count, device (a card's run is not continued on the CPU,
which ``--device cuda`` falls back to without one), search setting, W network (``macro_w_net``, by its file's sha256:
the same file at another path is the same run, another file at the same path is not), compile or kernel setting, torch
seed or engine schema; the speed-only search settings, the thread count and the sync cadence may change. Then every
recorded step is replayed: the envs are stepped through the recorded actions (the engine alone: no pass, no search;
each row's scalars, legal mask and observation tables' hashes checked against the record), which puts every env where
it was (finished games, games in flight, the unread games of finished queues) and rebuilds the play's own state by the
code that built it, and the play goes on with the same envs. With no journal there, or one that recorded no step
(whatever its settings: it holds no work), the run starts afresh. ``--resume 1`` is the same and says a fresh start on
stderr; ``--resume 0`` refuses a journal that recorded a step (a run that must not be a continuation). A journal
another live process holds is refused under every value, and of two runs started on one output at once exactly one
goes on. A finished output is refused as before, with one exception: a stop after the output was put in place and
before the journal's files were removed leaves them beside a whole set; ``auto`` and ``1`` then check that the set is
this run's finished one (the journal's identity; a finalized set of this checkpoint and mode holding exactly this
run's seeds), remove the files and exit 0 with a line that says so (``already_complete``). What lives across decisions
besides the engine state, and how the resume has it:

- the envs, their seed queues and the unread games: the recorded actions through `VecEnv.step`, every row checked;
- `eval.play_decisions`' own: the two rewarders' fight state, the open episodes' row window, the finished episodes and
  their rows, the counts: rebuilt by the same loop from the recorded actions and values;
- this step's combat exit tracker (`combat_exit.ExitSnapshots`, the previous rows' in-combat flags and potions, which
  ``Wc`` reads): rebuilt, by observing each replayed row (`critics_step`'s ``replay``);
- the search's trackers (`search.search_policy`'s ``observe``: the roots' reward state, its own exit snapshots, the
  combat charges' fights and price tables, whose W passes run again at the replayed fight starts): rebuilt likewise;
- the search's random streams (`search.Lookahead.rng_state`: the combat roots' and the macro roots' determinization
  streams, an expert search's), its statistics' sums and call count, and torch's generators (a sampled mode's draws; a
  two-ply search's Gumbel draws): journaled with every step, set back after the last replayed one;
- the search's numbers per call (`SearchTrace`): journaled with every step, kept again as the live calls keep them;
- the preview provider (``--preview 1``) carries nothing but its statistics, which after a resume are the last part's.

**What a resume gives.** The engine state at the resume point, every row recorded before the stop and every game
finished before it are the stopped run's exactly, and the set validates and replays (`sts_trace.replay`): this holds
everywhere. What is played after the resume point depends on the passes:

- **Greedy, sampled and the advantage modes: the uninterrupted run's set, file for file** (the same passes on the same
  batches; the sampled draws from the restored generator), on the CPU and on a card (the tests; a 256-game greedy run
  on a 5090).
- **The search on the CPU: the uninterrupted run's set, file for file.** The worlds are seeded from two numpy streams
  of the search's ``det_seed`` (0), one draw of N per call with a combat root and N x macro_k per call, so the streams'
  states are all that a later call inherits; with them and the trackers restored a resumed search draws the worlds the
  uninterrupted run would have drawn and searches them the same (the tests: ``lookahead`` killed twice,
  ``lookahead_sampled``, ``--root-values routed``, the W network; the review's 3 of 3 with the production features).
- **The search on the compiled CUDA path (``--compile 1``): NOT the uninterrupted run's set after the resume point.**
  Exact up to it; after it, another valid sample of the same search on the same worlds. Measured by the review
  (2026-11-13: pi2_route.pt with the W network, the production search at reduced K, ``--compile 1 --tuned 1``, 32
  envs, 40 games, kills near steps 180 and 422): every row before the first kill equal; at the first live step the
  root pass's W differed in 13 of the 32 rows by up to 2.4e-6, one env took another action at equal ``v_root``, and by
  the end 26 of the 40 games differed somewhere; the set validated and replayed. The same features on the CPU resumed
  byte-identical, so the cause is rounding in the compiled passes after a restart, not something the resume fails to
  restore (which graphs the new process captures, and in what order, is the likely source, not verified: the class of
  batch-shape numerics ``--root-values`` above describes); a near tie then falls the other way and the games part, as
  two uninterrupted runs at different env counts part. One small compiled case did come out byte-identical (xxxxxx's
  5090, a real checkpoint, 4 envs, K 4 / 8, a kill at step 80 of 179): it is not representative (four envs and a tiny
  K, far from a production run's batches) and promises nothing.

So: a resumed greedy run, and any resumed run on the CPU, pairs with an uninterrupted one bit for bit; a resumed
compiled search run pairs with it by seed as two runs of the same search do. The output says whether the run resumed:
the manifest's ``notes.critic.resumed`` (false on a run that never stopped) and, when it did, ``notes.critic.resume``
(the parts; per resume point its play step, time, the recorded seconds and the games in flight with their decisions so
far; ``hosts`` and ``sources``, each part's host and engine source), the line printed at the end (``resumed``: false,
or the parts and the steps) and, while the journal lives, each such game's line (``resumed``); ``seconds`` is the
parts' sum.

**The leaf passes' kernels** (``--tuned {auto,0,1}``; eval.py's module docs of that name, `eval.resolve_kernels`; the
user's decision of 2026-11-12: the tuned set is the default wherever games are played): under ``--compile 1`` on CUDA the
default, ``auto``, turns on each kernel of `eval.TUNED` that acts: the tuned attention kernel, the combo kernels and the fused
featurizer in every compiled pass (the float32 root passes included: the recorded values, the roots' prior and the policy's
own picks move by float noise), and the encoder's, the GELU's and the blocks' kernels where a bfloat16 pass exists (a
lookahead mode whose search runs amp_leaf, a checkpoint trained under ``--amp 1``); without the compiled path nothing (the
eager passes of before). Never a refusal; a line on stderr says what it turned on, and the set's compile block
(``policy.compiled``) holds the six keys flat when one is on (the production id follows it). ``--tuned 0`` plays and records
as before the default (the same compile block, the same production id): for a set that must stay comparable with earlier
ones. ``--tuned 1`` asks for the whole set and is refused where it cannot all act.

**The S tokens** (2026-10-31; eval.py's module docs "The preview provider", `preview.PreviewProvider`): a checkpoint trained
with the S tokens (``--enc s=1``, the entity/action network's per-action previews) is read with S at the root under
``--preview 1``: at every decision of the greedy or sampled play the batch's ``preview`` array is computed on the play's own
``VecEnv`` (``--preview-k`` worlds per legal action, at most ``--preview-plies`` picks through selection screens, the picks
the agent's own in its S-less mode or ``--preview-picker CKPT``'s: the clean roots' side tables were made with k12's picks)
and enters the obs dict of every pass (the routed logits, V and W are the S network's with S), as eval.py's ``--preview 1``
plays it (the same provider, the same deterministic kernels: `preview.deterministic_torch`; the same games on the same
seeds). ``--s-off 1`` reads such a checkpoint in its S-less mode (no ``preview`` key). Refused as eval.py refuses them: either
flag on a checkpoint without S, both together, ``--preview 1`` beside another mode, the settings without the flag, and an
``s`` checkpoint under ``--compile 1`` (the padded eager layout alone; a v2 checkpoint without S keeps the eager fallback of
before). Under ``--search-skip-finished 1`` the finished envs' rows are not previewed (eval.py's rule). The meta adds
``preview`` (``k``, ``max_plies``, ``picker``: ``agent`` or the picker's path as given, its ``picker_path``, ``picker_sha256``
and ``picker_identity``, `eval.checkpoint_identity`; the trace's production id hashes the identity, `preview_identity`) and
``preview_stats`` (`preview.PreviewProvider.stats`: the roots previewed, the tokens, the seconds), or ``s_off``; the line printed
at the end adds ``preview`` (the stats); the trace manifest's ``policy`` adds ``preview`` / ``s_off``. Without the flags
nothing changes (the meta's keys, the passes, the games). The 10k readout of an ``s`` checkpoint with k12's picks::

    ... python -m sts_train.critic_rows --ckpt S.pt --n 10000 --seed-shard i/8 --num-envs 1250 --num-threads 28 \\
        --env-config "$CFG" --format npz --out D/TAG_si.npz --preview 1 --preview-picker K12.pt
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import socket
import subprocess
import sys
import time

import numpy as np

import sts_env

from . import character as characters
from . import eval as evaluation
from . import play_journal, rewards

MODES = ("greedy", "sampled", "lookahead", "lookahead_sampled") + evaluation.ADV_MODES

# The observation's columns recorded per decision (``scalars``), as stored: name in the rows ->
# (schema column, dtype). The keys exist from schema 1.16; a schema without them stores none.
SCALARS = {
    "act": ("act", np.int8), "floor": ("floor", np.int16), "room": ("room_kind", np.int8), "hp": ("hp", np.int16),
    "max_hp": ("max_hp", np.int16), "gold": ("gold", np.int32), "ruby": ("ruby_key", np.int8),
    "emerald": ("emerald_key", np.int8), "sapphire": ("sapphire_key", np.int8),
}

# The rows' format: bumped when a column changes meaning (the analysis checks it).
FORMAT = 1

# eval.py's speed settings of the search (``--search-pool-ahead``, ``--search-macro-one-pass``, ``--search-chunk``,
# ``--search-macro-w-net-pass``, ``--search-macro-one-world``: `eval.search_kw_of_flags`), which ``--search-kw`` takes beside
# `eval.search_kw_of`'s keys, with their types.
SPEED_KW = {"pool_ahead": int, "macro_one_pass": bool, "chunk": int, "macro_w_net_pass": str, "macro_one_world": bool}
# The staged macro search (`search`'s module docs "The staged macro search"): ``--search-kw``'s key ``macro_staged``, a JSON
# object of its settings (``{}``: the defaults), taken beside them: no eval.py flag, never a checkpoint's nor
# `eval.search_kw_of`'s. Absent (or null), the key is left out: the search of before, its recorded settings and production id.
STAGED_KW = {"macro_staged": dict}
# The win-probability mode of the combat search (`search`'s module docs of that name; eval.py's ``--search-combat-v-net``,
# ``--search-combat-w-net``, ``--search-combat-rerolls``): ``--search-kw``'s keys ``combat_v_net`` and ``combat_w_net`` (the
# two networks' checkpoint paths) and ``combat_rerolls`` (N), taken beside them: play-time settings, never a checkpoint's nor
# `eval.search_kw_of`'s. Absent (or null), a key is left out: the search of before, its recorded settings and production id.
COMBAT_V_KW = {"combat_v_net": str, "combat_w_net": str, "combat_rerolls": int}
# The sure roots of the combat search (`search`'s module docs of that name): ``--search-kw``'s key ``combat_sure``, a JSON
# object ``{"above": P, "k": k}`` (k optional), taken beside them: play time only, no eval.py flag, never a checkpoint's nor
# `eval.search_kw_of`'s. Absent (or null), the key is left out: the search of before, its recorded settings and production id.
COMBAT_SURE_KW = {"combat_sure": dict}
# The race of the combat search (`search`'s module docs of that name; it changes scores): ``--search-kw``'s key ``combat_race``, a
# JSON object ``{"at": [k, ...], "c": c, "rare": r}`` (c and rare optional), taken as ``combat_sure`` is.
COMBAT_RACE_KW = {"combat_race": dict}
# The pre-fight bound of the combat search (`search`'s module docs of that name; it changes what is played): ``--search-kw``'s key
# ``combat_prefight``, a JSON object ``{"above": X, "heart_above": Y}`` (heart_above optional), taken likewise.
COMBAT_PREFIGHT_KW = {"combat_prefight": dict}
# The combat search's beta by room (`search`'s module docs of that name; it changes what is played): ``--search-kw``'s key ``combat_beta``,
# a JSON object ``{"elite": B, "boss": B, "act4": B}`` (each optional), taken likewise.
COMBAT_BETA_KW = {"combat_beta": dict}
# The separate W in the combat exit term (`search`'s module docs of that name; eval.py's ``--search-combat-exit-w-net``,
# ``--search-combat-exit-w-scale``): ``--search-kw``'s keys ``combat_exit_w_net`` (a W fit's checkpoint path) and
# ``combat_exit_w_scale`` (the multiplier, the user's 4), taken beside them: play-time settings, never a checkpoint's nor
# `eval.search_kw_of`'s. Absent (or null), a key is left out: the search of before, its recorded settings and production id.
EXIT_W_KW = {"combat_exit_w_net": str, "combat_exit_w_scale": float}

# The rows a `write_trace` call hands the writer at once when it writes the policy (dense [rows, A] arrays: ~110 MB), and
# the (root, option) pairs of a search frame (`SearchTrace.frames`: at most ~70 MB padded to 260 worlds).
POLICY_CHUNK = 1 << 15
FRAME_PAIRS = 1 << 16


def search_kw_with(run_args: dict, kinds: str | None = None, override: dict | None = None, own: bool = False) -> dict:
    """The lookahead modes' search: `eval.search_kw_of` of the checkpoint's arguments under ``--search-kinds`` (``kinds``)
    and ``--search-kw`` (``override``); ``own`` (``lookahead_sampled``: the training's behaviour policy) is kept for its
    callers and changes nothing since 2026-11-06 (the run's own DECK_SELECT completion settings it once restored are
    retired: every option is searched). The override's keys are `eval.search_kw_of`'s: those it takes as overrides (eval.py's
    ``--search-*`` flags: ``macro_k``, ``combat_k``, ``expand_rule``, ...) go through it as eval.py passes its flags, so the
    same values give eval.py's dict (`eval.search_kw_of_flags`: tested); the others (the run's own settings: ``horizon``,
    ``dedup``, ...) replace its values; and `SPEED_KW`; and `STAGED_KW`'s ``macro_staged`` (the staged macro search: a JSON
    object of its settings, which the dict holds **with every default written out**, `search.parse_staged`'s, so the
    manifest's ``policy.search`` and a journal's identity name each stage's settings); and `COMBAT_V_KW` (the
    win-probability mode of the combat search: its two networks' paths and its rerolls, in the dict only when given; and
    `EXIT_W_KW`, the separate W in the combat exit term: its network's path and its multiplier, likewise; and `COMBAT_SURE_KW`,
    the sure roots of the combat search, its default written out;
    with the mode on ``combat_rerolls`` is always written, eval's default `eval.COMBAT_REROLLS` when absent, so
    the manifest and a journal's identity name the N played). A null is the key left out (the run's value: eval.py's absent
    flag); any other value must be of its key's type (`_typed`: a boolean a JSON boolean or 0/1, never a string). Raises
    ValueError on an unknown key or a value of another type."""
    import inspect

    override = {k: v for k, v in (override or {}).items() if v is not None}
    base = evaluation.search_kw_of(run_args)
    extra = {**SPEED_KW, **STAGED_KW, **COMBAT_V_KW, **EXIT_W_KW, **COMBAT_SURE_KW, **COMBAT_RACE_KW, **COMBAT_PREFIGHT_KW, **COMBAT_BETA_KW}
    bad = sorted(set(override) - set(base) - set(extra))
    if bad:
        raise ValueError(f"--search-kw: unknown keys {bad} (eval.search_kw_of's are {sorted(base)}; the speed settings "
                         f"{sorted(SPEED_KW)}; the staged macro search's {sorted(STAGED_KW)}; the combat search's "
                         f"win-probability mode's {sorted(COMBAT_V_KW)}; the separate W in the combat exit term's "
                         f"{sorted(EXIT_W_KW)}; the sure roots of the combat search's {sorted(COMBAT_SURE_KW)})")
    if "kinds" in override and kinds is not None:
        raise ValueError("--search-kw names the kinds and --search-kinds is given: one or the other")
    typed = {k: _typed(k, v, extra.get(k) or (None if base[k] is None else type(base[k]))) for k, v in override.items()}
    if "macro_staged" in typed:  # (its settings checked and its defaults written out; `eval.search_kw_refusal` has the combinations)
        from .search import parse_staged

        try:
            typed["macro_staged"] = parse_staged(typed["macro_staged"])
        except ValueError as e:
            raise ValueError(f"--search-kw: {e}") from None
    if any(k in typed for k in ("combat_sure", "combat_race", "combat_prefight", "combat_beta")):  # (likewise: their defaults written out)
        from .search import parse_combat_beta, parse_combat_prefight, parse_combat_race, parse_combat_sure

        for key, parse in (("combat_sure", parse_combat_sure), ("combat_race", parse_combat_race), ("combat_prefight", parse_combat_prefight),
                           ("combat_beta", parse_combat_beta)):
            try:
                if key in typed:
                    typed[key] = parse(typed[key])
            except ValueError as e:
                raise ValueError(f"--search-kw: {e}") from None
    takes = set(inspect.signature(evaluation.search_kw_of).parameters) - {"args", "kinds"}
    given = {k: typed.pop(k) for k in list(typed) if k in takes}
    kw = evaluation.search_kw_of(run_args, kinds=typed.pop("kinds", kinds), **given)
    kw.update(typed)
    if kw.get("macro_w_net_pass") == "wave":  # (the default named: left out, as eval.py's dict leaves it: the search of before)
        del kw["macro_w_net_pass"]
    if "macro_one_world" in kw and not kw["macro_one_world"]:  # (off named: left out likewise)
        del kw["macro_one_world"]
    for key in ("combat_v_net", "combat_w_net", "combat_exit_w_net"):  # ("none" or empty named: left out, as eval.py's flags leave it)
        if key in kw and evaluation._w_net_spec(kw[key]) is None:
            del kw[key]
    if ("combat_v_net" in kw or "combat_w_net" in kw) and kw.get("combat_rerolls") is None:  # (the mode on without an N: the default, named in the record)
        kw["combat_rerolls"] = evaluation.COMBAT_REROLLS
    return kw


def _typed(key: str, v, typ):
    """``v`` as ``typ`` (`search_kw_with`'s check; ``typ`` None, a key the run's dict holds as None: as it is, for
    `eval.search_kw_of` to read): a bool from a JSON boolean or 0/1, an int from an integer, a float from a number, any
    other type from an instance of it; else ValueError."""
    if typ is None:
        return v
    if typ is bool and (isinstance(v, bool) or (type(v) is int and v in (0, 1))):
        return bool(v)
    if typ is int and (type(v) is int or (type(v) is float and v.is_integer())):
        return int(v)
    if typ is float and type(v) in (int, float):
        return float(v)
    if typ not in (bool, int, float) and isinstance(v, typ):
        return v
    raise ValueError(f"--search-kw: {key} = {json.dumps(v)} is not a {typ.__name__}")


class SearchTrace:
    """The search's numbers at every call of a lookahead mode (module docs "The search's numbers"), kept until the play
    ends: per call each env's ``prior``, ``pi`` and ``q`` at its legal actions (flat, env-major) and the call's roots
    compacted (`rollout_trace.compact_macro`, `compact_combat`), keyed by ``(call, env)``; `step`'s values put the key on
    the rows (``step``, ``env``), and `policy` and `frames` read the rows' numbers back by it."""

    def __init__(self, n_actions: int):
        self.A = n_actions
        self.n = 0  # the envs (the first call's)
        self.calls = 0
        self.legal: list[np.ndarray] = []  # per call: each env's legal count
        self.idx: list[np.ndarray] = []    # per call: the legal actions, flat
        self.vals: list[np.ndarray] = []   # per call: [3, legal] prior, pi and q at them
        self.roots: list[tuple] = []       # (combat, a compacted item: (call, envs, root, act, q, worlds))
        self._flat = None

    def step(self, ring: dict, slot: int, search, skip=None) -> dict:
        """After the search's call at ``slot`` (``search`` a `search.search_policy`; ``skip`` its skip mask): the call's
        numbers kept; returns the rows' values ``step`` (the call), ``env``, ``searched`` and ``v_root``."""
        import torch

        from .rollout_trace import compact_combat, compact_macro

        la, ml, target = search.last_call()
        qv, ql = la.q_legal()
        mask = ring["mask"][slot].astype(bool)
        dense = torch.stack([torch.log_softmax(ml, -1), torch.log_softmax(target, -1),
                             torch.where(ql, qv, torch.full_like(qv, float("nan")))]).float().cpu().numpy()
        # The combat roots the determinizer refused (Runic Dome): acted by the policy, no searched q (`q_legal` holds 0 at
        # their legal actions; `Lookahead._root_value` leaves them out), unsearched (flagged in `last_unsearched` only under
        # the trainer's refused_surrogate).
        refused = la._refused if la._refused is not None else np.zeros(0, dtype=np.int64)
        dense[2, refused] = np.nan
        rows, cols = np.nonzero(mask)
        self.n, c = len(mask), self.calls
        self.legal.append(mask.sum(1))
        self.idx.append(cols.astype(np.int16))
        self.vals.append(dense[:, rows, cols])
        lm, ck = la.last_macro, la.last_combat_k
        if lm is not None:
            item = compact_macro(c, lm["envs"], lm["expand"], lm["q_k"], lm.get("worlds"), lm["lines"], self.A)
            if item is not None:
                self.roots.append((False, item))
        if ck is not None:
            self.roots.append((True, compact_combat(c, ck["par"], ck["act"], ck["q"], ck["worlds"], ck["err"])))
        searched = la.searched(ring, slot)  # (`ppo.searched_rows`' rule)
        unsearched = la.unsearched_rows()  # (the determinizer's refusals and the forced rows under the afterstate nodes)
        if unsearched is not None:
            searched = searched & ~unsearched
        if skip is not None:
            searched = searched & ~np.asarray(skip, dtype=bool)
        searched[refused] = False
        self.calls += 1
        self._flat = None
        return {"step": np.full(self.n, c), "env": np.arange(self.n), "searched": searched,
                "v_root": la.last_root_value.float().cpu().numpy()}

    # The names of a compacted roots item's arrays in a call's record (`record`; the item's call is the record's own).
    _ITEM = ("envs", "root", "act", "q", "w")

    def record(self) -> dict[str, np.ndarray]:
        """The last call's numbers as plain arrays (the play journal's record of it, module docs "The journal and the
        resume"): the legal counts, the legal actions and their three values, and the call's compacted roots (``m_*`` the
        macro roots', ``c_*`` the combat roots'). `restore` appends them back as `step` kept them."""
        c = self.calls - 1
        out = {"legal": self.legal[-1], "idx": self.idx[-1], "vals": self.vals[-1]}
        for combat, item in reversed(self.roots):  # (the call's own items: the list's last, at most the two)
            if item[0] != c:
                break
            out.update({("c_" if combat else "m_") + k: np.asarray(v) for k, v in zip(self._ITEM, item[1:])})
        return out

    def restore(self, rec: dict[str, np.ndarray]) -> None:
        """A recorded call (`record`'s arrays) kept as `step` keeps a live one: the next call."""
        c = self.calls
        self.n = len(rec["legal"])
        self.legal.append(rec["legal"])
        self.idx.append(rec["idx"])
        self.vals.append(rec["vals"])
        for combat, p in ((False, "m_"), (True, "c_")):  # (`step`'s order: the macro roots' item, then the combat roots')
            if p + "envs" in rec:
                self.roots.append((combat, (c, *(rec[p + k] for k in self._ITEM))))
        self.calls += 1
        self._flat = None

    def policy(self, step: np.ndarray, env: np.ndarray) -> tuple[np.ndarray, ...]:
        """The rows' policy (``step``/``env`` each row's call and env): ``(mask, prior, pi, q)``, dense ``[rows, A]`` as
        `sts_trace.TraceWriter.add_rows` takes them (stored sparse at the mask)."""
        if self._flat is None:
            counts = np.concatenate(self.legal).astype(np.int64)  # (call, env) order
            self._flat = (counts, np.cumsum(counts) - counts, np.concatenate(self.idx), np.concatenate(self.vals, 1))
        counts, starts, idx, vals = self._flat
        key = np.asarray(step, dtype=np.int64) * self.n + np.asarray(env, dtype=np.int64)
        k = counts[key]
        row = np.repeat(np.arange(len(key)), k)
        at = np.repeat(starts[key] - (np.cumsum(k) - k), k) + np.arange(int(k.sum()))  # each row's slice of the flat arrays
        mask = np.zeros((len(key), self.A), dtype=bool)
        mask[row, idx[at]] = True
        out = [mask]
        for j, fill in ((0, -np.inf), (1, -np.inf), (2, np.nan)):
            d = np.full((len(key), self.A), fill, dtype=np.float32)
            d[row, idx[at]] = vals[j, at]
            out.append(d)
        return tuple(out)

    def frames(self, step: np.ndarray, env: np.ndarray, game: np.ndarray, t: np.ndarray):
        """The search frames (`sts_trace.writer.search_frame`; the macro roots', then the combat roots', in frames of about
        `FRAME_PAIRS` (root, option) pairs, each padded to its own most worlds) of the rows' roots: ``step``/``env`` each
        row's key, ``game``/``t`` its trace key; the roots of rows not given (the unread games) are left out. A generator."""
        from sts_trace.writer import search_frame

        key = np.asarray(step, dtype=np.int64) * self.n + np.asarray(env, dtype=np.int64)
        order = np.argsort(key)
        sk = key[order]
        if not len(sk):
            return
        for combat in (False, True):
            parts: list[tuple] = []
            items = [it for c, it in self.roots if c == combat]
            for i, (c, envs, root, act, q_k, w) in enumerate(items):
                want = c * self.n + envs
                p = np.minimum(np.searchsorted(sk, want), len(sk) - 1)
                ok = sk[p] == want  # the roots of recorded rows
                if ok.any():
                    r, keep = order[p[ok]], ok[root]
                    parts.append((game[r], t[r], w[ok], (np.cumsum(ok) - 1)[root[keep]], act[keep], q_k[keep]))
                if parts and (i == len(items) - 1 or sum(len(x[4]) for x in parts) >= FRAME_PAIRS):
                    wmax = max(x[5].shape[1] for x in parts)
                    offs = np.cumsum([0] + [len(x[2]) for x in parts[:-1]])
                    yield search_frame(np.concatenate([x[0] for x in parts]), np.concatenate([x[1] for x in parts]),
                                       np.concatenate([x[3] + o for x, o in zip(parts, offs)]), np.concatenate([x[4] for x in parts]),
                                       np.concatenate([np.pad(x[5], ((0, 0), (0, wmax - x[5].shape[1])), constant_values=np.nan)
                                                       for x in parts]),
                                       np.concatenate([x[2] for x in parts]), combat=combat)
                    parts = []


def rewarders_of(args: dict, schema, config: dict) -> tuple[rewards.Rewarder, rewards.Rewarder]:
    """Fresh ``(run reward, macro reward)`` rewarders of a run's arguments (``ppo.py``'s ``fresh``
    and ``fresh_macro`` of its value report: the macro reward is the run reward without its HP term,
    or with the run's ``--macro-hp-scale``), on ``config``'s episodes (heart runs pay B for the
    Heart alone; its class's HP scale, `rewards.hp_scale_of`), with the run's ``--floor-refund`` where its chains paid it
    (the macro reward always, the run reward as
    V's chain: `rewards.combat_refund`; off for a checkpoint from before the flag). Built for every run, ``--chains step`` too: R is defined whatever trained W. The
    macro reward is the act or run reward's (`rewards.make_rule`): a checkpoint trained with
    another reward is refused here, with a message, rather than by the rule's ValueError."""
    mode = args.get("reward", "combat")
    if mode not in rewards.PLAYS_ON:
        raise SystemExit(f"critic_rows: the checkpoint trained with --reward {mode}: the macro return R is the run or act "
                         f"reward's (without its HP term), so critic rows need a run or act checkpoint")
    win_bonus = rewards.default_win_bonus(mode) if args.get("win_bonus") is None else float(args["win_bonus"])
    common = (schema, mode, rewards.parse_weights(args.get("rewards")), win_bonus, float(args.get("progress", 0.3)),
              float(args.get("act_bonus") or 0.0))
    heart = rewards.plays_final_act(config)
    hp_scale = rewards.hp_scale_of(config)  # (`rewards`' module docs "The HP scale per class": config's class; 80 the Ironclad's)
    # The run's --floor-refund (0 for a checkpoint from before it), where each chain paid it: R always, G as V's chain
    # (`rewards.combat_refund`: not under --chains semi with the const_diff exit).
    refund = bool(int(args.get("floor_refund") or 0))
    g_refund = rewards.combat_refund(refund, args.get("chains") or "step", args.get("combat_exit") or "w")
    return (rewards.Rewarder(*common, heart=heart, floor_refund=g_refund, hp_scale=hp_scale),
            rewards.Rewarder(*common, heart=heart, hp_term=float(args.get("macro_hp_scale") or 0.0), floor_refund=refund,
                             hp_scale=hp_scale))


def critics_step(agent, tables: list[str], device, mode: str = "greedy", search=None, exit_cfg: tuple | None = None, schema=None,
                 adv_kw: dict | None = None, trace: SearchTrace | None = None, preview=None, root_values: str = "stacks"):
    """``eval.play_decisions``'s ``act``: the actions (greedy or sampled from the routed logits,
    or ``search``'s, a `search.search_policy` in either of its modes, which runs its own routed pass, or under the
    advantage modes, ``adv_kw`` `eval.adv_kw_of`'s settings, the argmax or a sample of `eval.advantage_score` over the
    routed logits and the advantage head's A, which the ``stack="macro"`` pass gives beside W under two stacks, the one
    pass under one; the logits, values and A of one network either way) and per env the
    routed ``value``, ``V`` (the combat critic) and ``W`` (the macro critic; None under
    ``stacks="one"``) at the decision. Under ``stacks="shared"`` two passes, ``stack="combat"``
    and ``stack="macro"``, whose logits are the routed pass's (one policy head) and whose values
    the routing selects between (`TransformerAgent.route`), so the actions and ``value`` are the
    routed pass's to the bit; under ``"two"`` each stack's whole-batch pass, the logits and the
    value taken from the row's own stack (the routed pass up to batch composition). ``exit_cfg``
    ``(C, reset items[, auto_potions])`` (a ``--combat-exit const_diff`` run; ``schema`` the env's; ``auto_potions`` the
    env's reward-potion rule, `combat_exit.ExitSnapshots`): ``Wc``, W(y°) at
    each first decision out of combat after a fight left alive (NaN elsewhere; `combat_exit`'s y°
    from the pre-fight snapshot this step's own tracker keeps, `combat_exit.w_circ`), for ``Gc``. ``trace`` (a
    `SearchTrace`, with ``search``) keeps the search's numbers at each call and adds its values (``step``, ``env``,
    ``searched``, ``v_root``). ``preview`` (a `preview.PreviewProvider`; module docs "The S tokens"; greedy or sampled, no
    search, no advantage mode) puts the batch's ``preview`` array in the obs dict of every pass (bound with the play's env;
    a skip mask's rows not previewed). ``root_values`` (``--root-values``): "stacks" (the default: the passes above); "routed"
    (a lookahead mode): no pass of a stack here: the recorded values are the search's own routed root pass's
    (`search.search_policy`'s ``last_values``): ``value`` at every row, ``V`` at the combat rows and ``W`` at the others,
    NaN elsewhere (under ``stacks`` "one" the routed value is V at every row, so ``V`` is held everywhere and ``W`` nowhere,
    as the stacks passes record them). The search, its numbers and the actions are the same either way on the CPU and
    under ``--compile 0`` (the search ran that pass already); on the compiled CUDA path "routed" is a batch-shape numerics
    flag: the search's root pass rounds differently when the two stack passes have not run before it, so ties between
    identical cards flip and the games part (at 4,096 envs the search's digests differ at 296 of 300 play steps; each setting
    reproduces itself; notes/design.md "`critic_rows --root-values routed` as built", its CORRECTION). Under the combat exit
    term `combat_exit.w_circ` still makes its own macro pass at the y' rows
    whose y° differs. A set made so has no W at its combat rows: `distill_train.trace_meta` reads it as ``w_rows``
    "macro"."""
    import torch
    from sts_env import rollout

    from . import combat_exit
    from .models import masked_logits, sample
    from .search import MACRO_KINDS

    names = list(dict.fromkeys(list(tables) + ["mask"]))
    stacks = getattr(agent, "stacks", "one")
    if preview is not None and (search is not None or mode not in ("greedy", "sampled")):
        raise ValueError("the preview provider reads one network greedy or sampled: no search, no advantage mode")
    exit_state: dict = {}
    lean = root_values == "routed"
    col_turn = (schema or evaluation._schema()).col("scalars", "turn") if exit_cfg is not None or lean else None
    adving = mode in evaluation.ADV_MODES
    if adving:  # (eval.py's advantage modes: the head, the settings, the kinds' codes on the device)
        evaluation.check_adv_head(agent)
        if adv_kw is None:
            raise ValueError(f"mode {mode!r} needs its settings (adv_kw: eval.adv_kw_of)")
        sch = schema or evaluation._schema()
        col_kind = sch.col("scalars", "decision_kind")
        adv_codes = torch.as_tensor(sorted(evaluation.parse_adv_kinds(",".join(adv_kw["kinds"]), sch, combat_ok=True)), device=device)  # (checked by adv_kw_of)

    def exit_w(ring: dict, slot: int, obs: dict | None, w, replayed: bool = False):
        """W(y°) at this slot's y' rows (the previous decision in combat, this one out of combat, the
        episode going on) from the snapshots before this row, then the row observed. ``obs`` None (``root_values``
        "routed": no pass made the device tables): the y' rows' own tables are copied from the ring; ``w`` is then the
        routed values, which at a y' row (out of combat) are W. ``replayed`` (a play journal's replayed step, `replay`
        below): the row is observed alone (the snapshots, the previous rows' flags and potions), no W(y°) computed: the
        journal holds the step's."""
        sc = ring["scalars"][slot]
        n = sc.shape[0]
        if not exit_state:
            auto = len(exit_cfg) > 2 and bool(exit_cfg[2])
            drule = len(exit_cfg) > 3 and bool(exit_cfg[3])  # (the env's discard rule: y°'s DISCARD bits)
            exit_state.update(snaps=combat_exit.ExitSnapshots(schema, n, exit_cfg[1], macro_kinds=MACRO_KINDS, auto_potions=auto,
                                                              discard_rule=drule),
                              prev=np.zeros(n, dtype=bool), ppot=np.zeros_like(ring["potions"][slot]))
        snaps, done = exit_state["snaps"], rollout.done(ring)[slot]
        turn = sc[:, col_turn]
        wc = np.full(n, np.nan)
        y = exit_state["prev"] & (turn == 0) & ~done
        if y.any() and not replayed:
            idx = np.flatnonzero(y)
            idx_t = torch.from_numpy(idx).to(device)
            snap, has = snaps.current(idx)
            sub = ({k: v.index_select(0, idx_t) for k, v in obs.items()} if obs is not None
                   else {k: torch.from_numpy(np.ascontiguousarray(ring[k][slot][idx])).to(device) for k in names})
            wc_t, _ = combat_exit.w_circ(agent, snaps, {k: ring[k][slot][idx] for k in snaps.needs}, snap, has,
                                         sub, w.index_select(0, idx_t),
                                         # the reward-potion rule: the previous (last combat) rows' potions
                                         **({"before": exit_state["ppot"][idx]} if snaps.auto_potions else {}))
            wc[idx] = wc_t.cpu().numpy()
        snaps.observe(ring, slot, done)
        exit_state["prev"] = turn > 0
        exit_state["ppot"][:] = ring["potions"][slot]
        return wc

    if lean and (search is None or preview is not None or adving):
        raise ValueError("root_values 'routed' records the search's own root pass's values: a lookahead mode (no preview "
                         "provider, no advantage mode)")

    @torch.no_grad()
    def act(ring: dict, slot: int, skip=None):
        if lean:  # the search's own routed root pass alone (``root_values`` "routed")
            a = np.asarray(search(ring, slot) if skip is None else search(ring, slot, skip=skip), dtype=np.int32)
            routed_t = search.last_values().float()
            routed = routed_t.cpu().numpy()
            combat = ring["scalars"][slot][:, col_turn] > 0
            nan = np.full(len(a), np.nan, dtype=routed.dtype)
            # (one stack: the routed value is V at every row and there is no W, as the stacks passes record them)
            out = {"value": routed, "V": routed if stacks == "one" else np.where(combat, routed, nan),
                   "W": nan if stacks == "one" else np.where(combat, nan, routed), "legal": ring["mask"][slot].astype(bool).sum(1)}
            if exit_cfg is not None:  # the combat exit term's W(y°): W(y') is the routed value at a y' row (out of combat)
                out["Wc"] = exit_w(ring, slot, None, routed_t)
            if trace is not None:
                out.update(trace.step(ring, slot, search, skip))
            return a, out
        obs = {k: torch.from_numpy(ring[k][slot]).to(device, non_blocking=True) for k in names}
        if preview is not None:  # the S tokens at the root (module docs "The S tokens"): every pass reads them
            obs["preview"] = preview(ring, slot, skip)
        adv = None
        # (A read at the scored rows alone, the kinds of adv_kw: the option head computes it there alone)
        adv_rows = torch.isin(obs["scalars"][:, col_kind].long(), adv_codes) if adving else None
        if stacks == "one":
            if adving:
                logits, v, adv = agent(obs, adv=True, adv_rows=adv_rows)
            else:
                logits, v = agent(obs)
            w, routed = None, v
        else:
            logits, v = agent(obs, stack="combat")
            if adving:  # (A where the macro rows' logits come from: one trunk under shared, the macro stack's under two)
                logits_m, w, adv = agent(obs, stack="macro", adv=True, adv_rows=adv_rows)
            else:
                logits_m, w = agent(obs, stack="macro")
            combat = agent.turns(obs) > 0
            if stacks == "two":
                logits = torch.where(combat[:, None], logits, logits_m)
            routed = torch.where(combat, v, w)
        if search is not None:
            a = np.asarray(search(ring, slot) if skip is None else search(ring, slot, skip=skip), dtype=np.int32)
        elif adving:
            score, _ = evaluation.advantage_score(logits, adv, obs["mask"], obs["scalars"][:, col_kind], adv_codes,
                                                  float(adv_kw["temp"]), float(adv_kw["beta"]))
            a = (score.argmax(-1) if mode == "advantage" else sample(score)).to(torch.int32).cpu().numpy()
        else:
            ml = masked_logits(logits, obs["mask"])
            a = (ml.argmax(-1) if mode == "greedy" else sample(ml)).to(torch.int32).cpu().numpy()
        vals = torch.stack([routed.float(), v.float(), (w if w is not None else v).float()]).cpu().numpy()
        out = {"value": vals[0], "V": vals[1], "W": vals[2] if w is not None else np.full(len(a), np.nan),
               "legal": ring["mask"][slot].astype(bool).sum(1)}  # the legal count (the trace's ``legal``; in the npz too)
        if exit_cfg is not None:  # the combat exit term's W(y°) (Gc's exit under --combat-exit const_diff)
            out["Wc"] = exit_w(ring, slot, obs, w.float())
        if trace is not None:  # the search's numbers at this call (module docs "The search's numbers")
            out.update(trace.step(ring, slot, search, skip))
        return a, out

    # The play journal's hooks (`eval.play_decisions`' ``journal``; module docs "The journal and the resume"). What this step
    # carries from one decision to the next besides the env: its own combat exit tracker (`exit_state`), the search's
    # trackers, random streams and statistics (`search.search_policy`'s ``observe`` and ``journal_state``), the search
    # trace's calls (`SearchTrace`) and torch's generators, which a sampled mode and a search (its second ply's Gumbel
    # draws) draw from. The trackers are rebuilt by observing the replayed rows; the rest is journaled.
    dev = torch.device(device)
    draws = mode not in ("greedy", "advantage")
    s_observe, s_state, s_set = (getattr(search, k, None) for k in ("observe", "journal_state", "set_journal_state"))

    def journal() -> dict:
        """After a call, its record for the journal: arrays (written with the step: the search trace's numbers of the call,
        ``st_*``; torch's generator states) and JSON (``search``: the search's stream states and statistics so far)."""
        rec: dict = {}
        if trace is not None:
            rec.update({"st_" + k: v for k, v in trace.record().items()})
        if s_state is not None:
            rec["search"] = s_state()
        if draws:
            rec["torch_cpu"] = torch.get_rng_state().numpy()
            if dev.type == "cuda":
                rec["torch_cuda"] = torch.cuda.get_rng_state(dev).numpy()
        return rec

    @torch.no_grad()
    def replay(ring: dict, slot: int, rec: dict, last: bool = False) -> None:
        """A recorded step of a resumed play (``rec`` its `journal` record): the trackers observe the row as a live call's
        do (the search's reward state, exit snapshots and combat charges; this step's exit tracker), the search trace
        keeps the call's numbers, and at the ``last`` recorded step the streams and statistics are set to the record's,
        so the next call draws what the recorded run's next call would have drawn. No pass of the policy, no search."""
        if s_observe is not None:
            s_observe(ring, slot)
        if exit_cfg is not None:
            exit_w(ring, slot, None, None, replayed=True)
        if trace is not None:
            trace.restore({k[3:]: v for k, v in rec.items() if k.startswith("st_")})
        if last:
            if s_set is not None and rec.get("search") is not None:
                s_set(rec["search"])
            if "torch_cpu" in rec:
                torch.set_rng_state(torch.from_numpy(rec["torch_cpu"].copy()))
            if "torch_cuda" in rec and dev.type == "cuda":
                torch.cuda.set_rng_state(torch.from_numpy(rec["torch_cuda"].copy()), dev)

    act.journal = journal  # type: ignore[attr-defined]
    act.replay = replay  # type: ignore[attr-defined]
    if search is not None:
        act.bind = search.bind  # type: ignore[attr-defined]
        act.takes_skip = bool(getattr(search, "takes_skip", False))  # type: ignore[attr-defined]  (--search-skip-finished)
        if getattr(search, "progress", None) is not None:  # (the search's own part of the progress line: the staged search's counts)
            act.progress = search.progress  # type: ignore[attr-defined]
    elif preview is not None:
        act.bind = preview.bind  # type: ignore[attr-defined]
        act.takes_skip = True  # type: ignore[attr-defined]  (--search-skip-finished: the finished envs' rows not previewed)
    return act


def derive(rows: dict, episodes: dict, macro_codes: np.ndarray, chains: str, c_w: float, exit_const: float | None = None,
           const_alone: float | None = None) -> dict:
    """The derived row columns of a `eval.play_decisions` result: ``ep``, ``t``, ``in_combat``,
    ``macro``, ``x0`` and ``Gc`` (module docs), from the rows' ``turn``, ``decision_kind``, ``G``
    and ``R`` and the episodes' ``start`` and ``n``. ``exit_const`` C (a ``--combat-exit const_diff``
    run; the rows carry ``W`` and ``Wc``): Gc's exit is ``C + W(y') - W(y°)`` at the first decision out
    of combat, not ``c_w`` times R from there. ``const_alone`` C (a ``--combat-exit const`` run: ppo.py's module docs "The exit
    term as the constant alone"): Gc's exit is ``C`` there, no W read. Numpy alone."""
    turn, kind = rows["turn"], rows["decision_kind"]
    N = len(turn)
    ep = np.zeros(N, dtype=np.int32)
    t = np.zeros(N, dtype=np.int32)
    x0 = np.zeros(N, dtype=bool)
    gc = np.full(N, np.nan)
    in_combat = turn > 0
    for e, (s, k) in enumerate(zip(episodes["start"], episodes["n"])):
        s, k = int(s), int(k)
        sl = slice(s, s + k)
        ep[sl] = e
        t[sl] = np.arange(k)
        tu = turn[sl]
        prev_out = np.concatenate([[True], tu[:-1] == 0])
        x0[sl] = (tu > 0) & prev_out
        g = rows["G"][sl]
        if chains != "semi":
            gc[sl] = np.where(tu > 0, g, np.nan)
            continue
        # Each row's first decision out of combat at or after it (k: none, the episode ends first).
        nxt = np.minimum.accumulate(np.where(tu == 0, np.arange(k), k)[::-1])[::-1]
        g_end = np.append(g, 0.0)
        if const_alone is not None:  # the constant alone at y' (0 where the episode ends in the fight: no exit)
            chain = g - g_end[nxt] + np.where(nxt < k, const_alone, 0.0)
        elif exit_const is None:
            r_end = np.append(rows["R"][sl], 0.0)
            chain = g - g_end[nxt] + c_w * r_end[nxt]
        else:  # the exit term, a bootstrap at y' (0 where the episode ends in the fight: no exit)
            w_end, wc_end = np.append(rows["W"][sl], 0.0), np.append(rows["Wc"][sl], 0.0)
            chain = g - g_end[nxt] + np.where(nxt < k, exit_const + (w_end[nxt] - wc_end[nxt]), 0.0)
        gc[sl] = np.where(tu > 0, chain, np.nan)
    return {"ep": ep, "t": t, "in_combat": in_combat, "macro": (turn == 0) & np.isin(kind, macro_codes), "x0": x0, "Gc": gc}


def default_out(ckpt: str, mode: str, n: int, run: str | None = None, fmt: str = "trace") -> str:
    """``runs/critic/<run>/<ckpt>_<mode>_<N>`` (a trace set directory; ``.npz`` under ``fmt="npz"``), ``run`` the
    checkpoint's run (`eval.run_of`: its directory's name, ``<run>/ema`` for the averaged weights of ``ppo.py --ema-decay``)."""
    run = run or evaluation.run_of(os.path.dirname(os.path.abspath(ckpt)))
    name = os.path.splitext(os.path.basename(ckpt))[0]
    return os.path.join("runs", "critic", run, f"{name}_{mode}_{n}" + (".npz" if fmt == "npz" else ""))


def rows_arrays(play: dict, derived: dict, scalars: dict, exit_cfg, seeds: np.ndarray) -> dict[str, np.ndarray]:
    """The npz's arrays (module docs "Rows", "Episodes") of a `eval.play_decisions` result and its `derive`."""
    s, rows, eps = play["schema"], play["rows"], play["episodes"]
    outcomes = s.enums["outcome"]
    out_eps = {
        "seed": eps["seed"], "start": eps["start"].astype(np.int64), "n": eps["n"].astype(np.int32),
        "win": eps["win"].astype(bool), "heart_killed": eps["heart_killed"].astype(bool), "act": eps["act"].astype(np.int8),
        "floor": eps["floor"].astype(np.int16), "outcome": eps["outcome"].astype(np.int8),
        "death": eps["outcome"] == outcomes.index("DEATH"),
        "capped": np.isin(eps["outcome"], [outcomes.index("TURN_CAP"), outcomes.index("DECISION_CAP")]),
        "stalled": eps["outcome"] == outcomes.index("STALLED"),
        "terminated": eps["terminated"], "truncated": eps["truncated"], "engine_error": eps["engine_error"],
    }
    played = {int(x) for x in eps["seed"]}
    missing = np.asarray([int(x) for x in seeds if int(x) not in played], dtype=np.uint64)
    return {
        "ep": derived["ep"], "t": derived["t"].astype(np.int32),
        **{k: rows[col].astype(dt) for k, (col, dt) in scalars.items()},
        "kind": rows["decision_kind"].astype(np.int8), "turn": rows["turn"].astype(np.int16),
        "action": rows["action"].astype(np.int16),
        **{k: rows[k].astype(np.float32) for k in ("value", "V", "W", "r", "rm", "G", "R")},
        "Gc": derived["Gc"].astype(np.float32),
        **({"Wc": rows["Wc"].astype(np.float32)} if exit_cfg is not None else {}),
        **({"legal": rows["legal"].astype(np.int16)} if "legal" in rows else {}),
        "in_combat": derived["in_combat"], "macro": derived["macro"], "x0": derived["x0"],
        **{f"ep_{k}": v for k, v in out_eps.items()}, "ep_missing": missing,
    }


def preview_identity(rec: dict) -> dict:
    """What decides a ``--preview 1`` play (the trace's production id): ``k``, ``max_plies`` and the picker, ``agent`` or the
    picker checkpoint's `eval.checkpoint_identity` (its sha256, step and commit: a path differs across boxes, as eval.py's
    identity has it)."""
    return {"k": rec["k"], "max_plies": rec["max_plies"], "picker": rec["picker_identity"] if "picker_identity" in rec else rec["picker"]}


def journal_identity(args, cfg: dict, checkpoint: dict, seeds: np.ndarray, schema, search_kw: dict | None, skip_finished: int,
                     compiled: dict | None, kernels: dict, adv_kw: dict | None, preview_rec: dict | None, search_trace: bool,
                     device: str = "cpu") -> dict:
    """What decides a run's play and its journal's records (module docs "The journal and the resume"): a resume refuses a
    journal whose identity differs. eval.py's identity (`eval.eval_identity`: the checkpoint by its sha256, step and
    commit, the mode and its env config, the seed set, the episode kind, the search's settings without the speed-only
    ones, ``--search-skip-finished``, the compile settings that decide a pass, the advantage and preview settings) and
    this tool's own: the seeds played (``--n``, ``--seed-shard``, their count and a hash of the list), the env count (a
    step's record is one row per env), torch's seed, ``--root-values``, ``--s-off``, whether the search's numbers are
    kept (the records hold them), the leaf passes' kernels (numerics flags: one run, one kernel set, as eval.py's resume
    has it), the engine's schema hash, the search's W network (``macro_w_net``) by its file's sha256 in its path's place
    (as the policy checkpoint: the same file at another path is the same run, another file at the same path is not; the
    win-probability mode of the combat search's two networks, ``combat_v_net`` and ``combat_w_net``, and the separate W in
    the combat exit term, ``combat_exit_w_net``, likewise),
    and the ``device`` type the run plays on (``--device cuda`` falls back to the CPU where there is no card: a run
    recorded on a card is not continued on the CPU, whose passes round otherwise and whose generator is another)."""
    ident = evaluation.eval_identity(
        "checkpoint", {args.mode: cfg}, args.seeds, evaluation.episode_of_config(cfg), checkpoint=checkpoint, search_kw=search_kw,
        skip_finished=skip_finished, compiled=compiled, advantage=adv_kw,
        preview=None if preview_rec is None else preview_identity(preview_rec))
    for key in ("macro_w_net", "combat_v_net", "combat_w_net", "combat_exit_w_net"):
        if (ident.get("search") or {}).get(key):
            ident["search"][key] = {"sha256": evaluation.file_sha256(ident["search"][key])}
    seeds = np.ascontiguousarray(seeds, dtype=np.uint64)
    ident.update({
        "producer": "critic_rows",
        "seed_list": {"n": int(args.n), "shard": args.seed_shard, "count": int(len(seeds)), "sha256": hashlib.sha256(seeds.tobytes()).hexdigest()[:16]},
        "num_envs": max(1, min(int(args.num_envs), len(seeds))), "torch_seed": int(args.seed), "root_values": args.root_values,
        "s_off": bool(args.s_off), "search_trace": bool(search_trace),
        "kernels": None if kernels == evaluation.UNTUNED else dict(kernels), "schema_hash": schema.schema_hash,
        "device": str(device), **{k: getattr(args, k) for k, off in (("search_worlds", "call"), ("leaf_kernels", "tuned")) if getattr(args, k, off) != off},
    })
    return json.loads(json.dumps(ident, default=str))


def finished_set(out: str, seeds, checkpoint_sha256: str, mode: str) -> tuple[dict | None, str | None]:
    """Whether the directory ``out`` holds this run's finished output (module docs "The journal and the resume": the one
    case in which a run finds its output there and is not refused, a stop between the output's rename and the journal's
    removal): a finalized trace set of this checkpoint (its sha256) and mode whose games, with the seeds its notes list
    as missing, are exactly ``seeds``. Returns ``(its manifest's notes.critic, None)``, or ``(None, why not)``."""
    import sts_trace

    try:
        tr = sts_trace.Trace(out)
        m = tr.manifest
        have = {int(x) for x in tr.games["seed"].to_list()}
    except Exception as e:  # (anything that is not a readable set)
        return None, f"it does not read as a trace set ({type(e).__name__}: {e})"
    notes = (m.get("notes") or {}).get("critic")
    if not m.get("finalized") or not isinstance(notes, dict):
        return None, "it is not a finalized critic_rows set"
    if (m.get("checkpoint") or {}).get("sha256") != checkpoint_sha256 or (m.get("policy") or {}).get("mode") != mode:
        return None, "it is another checkpoint's or another mode's set"
    want, missing = {int(s) for s in seeds}, {int(s) for s in notes.get("missing_seeds") or []}
    if have | missing != want or have & missing:
        return None, f"its games are not this run's seeds ({len(have & want)} of {len(want)}, {len(have - want)} others)"
    return notes, None


def write_trace(out: str, meta: dict, arrays: dict[str, np.ndarray], schema, cfg: dict, seed_index: dict[int, int],
                search: tuple | None = None, checkpoint_args: dict | None = None) -> dict:
    """The rows as a trace set at ``out`` (`sts_trace`; the default format): one row per decision with the npz's columns
    (the classes and returns the writer recomputes equal `derive`'s; the producer's ``G``, ``R`` and ``Gc`` are kept bit
    for bit), one record per episode (``game`` = its seed; ``seed_index`` its index in the seed set), and the whole npz
    ``meta`` under the manifest's ``notes.critic`` (`sts_trace.compat.critic_arrays` gives the npz's arrays and meta
    back). ``search`` ``(SearchTrace, rows)`` (``rows`` the play's, in the arrays' order: their ``step``, ``env``,
    ``searched`` and ``v_root``) adds the search's numbers (module docs "The search's numbers"). ``checkpoint_args`` (the
    checkpoint's ``args``) go to the manifest's ``checkpoint.args``, where `distill_train.trace_meta` reads them (the key
    only when given; the npz's ``meta`` and ``notes.critic`` never hold them). Returns the manifest."""
    import sts_trace
    from sts_trace import schema as ts

    manifest = ts.new_manifest(
        producer={"name": "critic_rows", "argv": meta.get("argv"), "host": meta.get("host"), "device": meta.get("device"),
                  "source": meta.get("source"), "mode": meta.get("mode")},
        engine={"commit": (meta.get("source") or {}).get("commit"), "schema_hash": schema.schema_hash, "static_digest": schema.static_digest,
                "schema_version": None},
        env_config=cfg,
        checkpoint={"path": meta.get("checkpoint"), "sha256": meta.get("checkpoint_sha256"), "global_step": meta.get("global_step"),
                    "commit": meta.get("checkpoint_commit"), "run": meta.get("run"), "ckpt": meta.get("ckpt"), "stacks": meta.get("stacks"),
                    **({"args": dict(checkpoint_args)} if checkpoint_args is not None else {})},
        policy={"mode": meta.get("mode"), "search": meta.get("search"), "torch_seed": meta.get("torch_seed"), "compiled": meta.get("compile"),
                "search_skip_finished": meta.get("search_skip_finished"),
                **({"advantage": meta["advantage"]} if meta.get("advantage") is not None else {}),
                **{k: meta[k] for k in ("preview", "s_off") if meta.get(k) is not None}},
        reward={**(meta.get("reward") or {}), **{k: meta.get(k) for k in ("chains", "c_w", "combat_exit", "combat_exit_const", "combat_exit_reset")}},
        seeds={"set": meta.get("seeds"), "master": evaluation.SEED_MASTERS.get(meta.get("seeds")), "first": 0, "n": meta.get("n")},
        enums={"decision_kind": list(schema.enums["decision_kind"]), "outcome": list(schema.enums["outcome"]),
               "room_symbol": list(schema.enums["room_symbol"])},
        production_id="critic:" + hashlib.sha256(json.dumps(
            {**{k: meta.get(k) for k in ("run", "ckpt", "checkpoint_sha256", "mode", "seeds", "torch_seed", "env_config", "search", "compile")},
             # (the advantage modes' settings only where set: every other mode's id is the one of before; the S tokens' likewise,
             # the picker by its checkpoint identity, not its path: `preview_identity`)
             **({"advantage": meta["advantage"]} if meta.get("advantage") is not None else {}),
             **({"preview": preview_identity(meta["preview"])} if meta.get("preview") is not None else {}),
             **({"s_off": meta["s_off"]} if meta.get("s_off") is not None else {}),
             **({"root_values": meta["root_values"]} if meta.get("root_values") is not None else {})},
            sort_keys=True, default=str).encode()).hexdigest()[:16],
        notes={"critic": {**meta, "missing_seeds": [int(x) for x in arrays["ep_missing"]]}},
    )
    w = sts_trace.TraceWriter(out, manifest, schema)
    ep = arrays["ep"]
    gid = arrays["ep_seed"].astype(np.uint64)[ep]
    # The format's rule (as `sts_trace.convert.from_critic_rows`): the returns are NaN at an episode the env cut (the npz
    # keeps their partial sums; `critic_calibration --include-truncated` reads them from the npz alone).
    cut = (arrays["ep_truncated"].astype(bool) | arrays["ep_engine_error"].astype(bool) | ~arrays["ep_terminated"].astype(bool))[ep]
    columns = {k: arrays[k] for k in ("act", "floor", "room", "hp", "max_hp", "gold", "kind", "turn") if k in arrays}
    for k in ("ruby", "emerald", "sapphire"):
        if k in arrays:
            columns[k] = arrays[k] != 0
    if "legal" in arrays:
        columns["legal"] = arrays["legal"]
    values = {k: arrays[k] for k in ("value", "V", "W", "r", "rm", "G", "R", "Gc", "Wc") if k in arrays}
    for k in ("G", "R", "Gc"):
        if k in values:
            values[k] = np.where(cut, np.nan, values[k]).astype(np.float32)
    if search is None:
        w.add_rows(gid, arrays["t"], action=arrays["action"], columns=columns, values=values)
    else:  # the search's numbers: the rows' keys, the policy (in chunks: dense arrays) and the search frames
        st, rows = search
        step, env = rows["step"].astype(np.int64), rows["env"].astype(np.int64)
        values = {**values, "searched": rows["searched"] != 0, "v_root": rows["v_root"].astype(np.float32)}
        for a in range(0, len(gid), POLICY_CHUNK):
            sl = slice(a, a + POLICY_CHUNK)
            mask, prior, pi, q = st.policy(step[sl], env[sl])
            w.add_rows(gid[sl], arrays["t"][sl], action=arrays["action"][sl], columns={k: v[sl] for k, v in columns.items()},
                       values={k: v[sl] for k, v in values.items()}, step=step[sl], env=env[sl], mask=mask, pi=pi, prior=prior, q=q)
        for frame in st.frames(step, env, gid, arrays["t"]):
            w.add_search(frame)
    for i in range(len(arrays["ep_seed"])):
        seed = int(arrays["ep_seed"][i])
        w.add_game({"game": seed, "seed": seed, "seed_index": seed_index.get(seed), "outcome": int(arrays["ep_outcome"][i]),
                    "terminated": bool(arrays["ep_terminated"][i]), "truncated": bool(arrays["ep_truncated"][i]),
                    "engine_error": bool(arrays["ep_engine_error"][i]), "win": bool(arrays["ep_win"][i]),
                    "heart_killed": bool(arrays["ep_heart_killed"][i]), "act": int(arrays["ep_act"][i]), "floor": int(arrays["ep_floor"][i]),
                    "n": int(arrays["ep_n"][i]), "capped": bool(arrays["ep_capped"][i]), "stalled": bool(arrays["ep_stalled"][i])})
    return w.close()


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--ckpt", required=True, help="a ppo.py checkpoint")
    p.add_argument("--mode", choices=MODES, default="greedy")
    p.add_argument("--adv-temp", type=float, default=None,
                   help="the advantage modes: eval.py's --adv-temp (T in l / T + beta * A; default the checkpoint's "
                        f"--search-macro-act-temp, else {evaluation.DEFAULT_ADV_TEMP})")
    p.add_argument("--adv-beta", type=float, default=None,
                   help="the advantage modes: eval.py's --adv-beta (default: the checkpoint's --search-macro-beta, else its "
                   "--search-beta, else 10)")
    p.add_argument("--adv-kinds", default=None, help="the advantage modes: eval.py's --adv-kinds (default: all)")
    p.add_argument("--seeds", default="val", choices=sorted(evaluation.SEED_MASTERS))
    p.add_argument("--n", type=int, default=10_000, help="episodes (seeds)")
    p.add_argument("--seed-shard", default=None,
                   help="I/N or I,J,.../N: play the seeds i, i + N, ... (and j, j + N, ...) of the first --n: the slots I (J, ...) of N "
                        "(a fleet's boxes take slots in proportion to their speed; the rows pair by seed across the shards, so the "
                        "files add up to the whole set)")
    p.add_argument("--queue", default=None, metavar="DIR",
                   help="play from the shared queue DIR (sts_train.play_queue, its module docs): the --n seeds (or the --seed-shard's) are "
                        "dealt one by one to every play started on DIR, each to one play, as its envs come free, in place of a fixed "
                        "lot a card; each play writes the games it was dealt to its own --out (the outputs add up to the whole set, as "
                        "the shards' do) and resumes by its own command. Needs --journal 1; best with --search-skip-finished 1")
    p.add_argument("--num-envs", type=int, default=1024)
    p.add_argument("--num-threads", type=int, default=None)
    p.add_argument("--env-config", default=None, help="JSON (default: the checkpoint's evaluation config, as eval.py's)")
    characters.add_argument(p, "the rows' games")
    p.add_argument("--seed", type=int, default=0, help="torch's generator (sampled mode)")
    p.add_argument("--run", default=None, help="the run's name (default: the checkpoint's directory)")
    p.add_argument("--out", default=None, help="default: runs/critic/<run>/<ckpt>_<mode>_<N> (a trace set; .npz under --format npz)")
    p.add_argument("--format", choices=["trace", "npz"], default=None,
                   help="trace (the default): a trace set directory (sts_trace; critic_calibration reads it as the npz); npz: the "
                   "rows file of before (the default when --out ends in .npz)")
    p.add_argument("--push", type=int, default=0, choices=[0, 1], help="1: copy the output to r2:xxxxxx/runs/<run>/critic/")
    p.add_argument("--device", default="cuda")
    p.add_argument("--compile", type=int, default=0, choices=[0, 1],
                   help="1: eval.py's compiled inference path (the compiled trunk, the jagged layout with CUDA graphs under "
                   "--graph-*; CUDA and a transformer checkpoint); 0 (the default): the eager padded agent of before")
    p.add_argument("--tuned", default="auto", choices=list(evaluation.TUNED_CHOICES),
                   help="--compile 1: the leaf passes' tuned kernel set, the labeller's (eval.TUNED: eval.py's "
                   "--attn-kernel flex_tuned --amp-encoder 2 --fused-gelu 1 --combo-kernels 1 --fused-featurizer 1 --block-kernel "
                   "attn; `TransformerAgent.use_kernels`): numerics flags (an argmax moves at near ties alone). The encoder's, the "
                   "GELU's and the block's kernels act in the bfloat16 passes (a lookahead mode's leaf passes under amp_leaf, every "
                   "pass of a checkpoint trained under --amp 1); the tuned attention kernel, the combo kernels and the fused "
                   "featurizer in every compiled pass without gradients, the float32 root passes included (the recorded values, "
                   "the roots' prior and the policy's own picks move by float noise). auto (the default; eval.py's rule, "
                   "`eval.resolve_kernels`): each kernel on wherever it acts and off elsewhere, never a refusal: none without the "
                   "compiled jagged CUDA path (--compile 0, the CPU, another model: the passes and the set's record of before), "
                   "on it the three float32 ones, and the three bfloat16 ones where such a pass exists; a line on stderr says "
                   "which and the set's compile block records the six. 0: none (the passes, the record and the production id of "
                   "before this default: for a set that must stay comparable with earlier ones). 1: the whole set, refused where "
                   "it cannot all act (without --compile 1 on CUDA, without a bfloat16 pass)")
    p.add_argument("--leaf-kernels", default="tuned", choices=["tuned", "packed"],
                   help="tuned (the default): --tuned's set. packed: over it the packed inference path of the 8-block 256-wide trunk "
                   "(`TransformerAgent.use_kernels`' attn_flex, indexed_bags and packed_attn, the runner's fused_tables and large_graphs): "
                   "A NUMERICS FLAG (other rounding: near ties fall otherwise), so pair sets within one setting. Needs --compile 1 on "
                   "CUDA with the whole tuned set on. The Silent's search on an RTX 5090, 128 games: 1.16x (2026-12-30)")
    p.add_argument("--graph-batch", type=int, default=4096, help="--compile 1: eval.py's --graph-batch")
    p.add_argument("--graph-cache", type=int, default=2048, help="--compile 1: eval.py's --graph-cache")
    p.add_argument("--graph-key", default="tight", choices=["fine", "coarse", "tight"], help="--compile 1: eval.py's --graph-key")
    p.add_argument("--graph-coarse-rows", type=int, default=4096, help="--compile 1: eval.py's --graph-coarse-rows (--graph-key coarse or tight)")
    p.add_argument("--search-sizes", default="device", choices=["device", "env"], help="--compile 1: eval.py's --search-sizes")
    p.add_argument("--search-kinds", default=None,
                   help="the lookahead modes: eval.py's --search-kinds (the decision kinds searched: a comma list of names, 'all', 'combat'; default the checkpoint's), e.g. the out-of-combat kinds alone for a macro-only search with the fights greedy")
    p.add_argument("--search-skip-finished", type=int, default=0, choices=[0, 1],
                   help="the lookahead modes: 1, the search skips the envs whose seeds are all read (eval.py's flag: the tail's "
                   "unread games cost no search; the games move only by batch composition); 0 (the default): every env searched")
    p.add_argument("--progress-every", type=float, default=60.0,
                   help="seconds between the play's progress lines on stderr (episodes done, envs playing, the longest running "
                   "game; eval.play_decisions); 0: none")
    p.add_argument("--search-kw", default=None,
                   help="the lookahead modes: a JSON object of search settings over the checkpoint's, keyed as eval.search_kw_of's "
                   "dict (eval.py's --search-* flags by their keyword names: macro_k, combat_k, expand_rule, ...; the speed settings "
                   "pool_ahead, macro_one_pass, chunk, macro_w_net_pass, macro_one_world; macro_staged, an object of the staged "
                   "macro search's settings, {} its defaults: module docs \"The staged macro search\"; combat_v_net, combat_w_net "
                   "and combat_rerolls, the win-probability mode of the combat search: sts_train.search's module docs of that "
                   "name; combat_exit_w_net and combat_exit_w_scale, the separate W in the combat exit term: its module docs of "
                   "that name; combat_sure, {\"above\": P, \"k\": k}, the sure roots of the combat search: its module docs of "
                   "that name; combat_race, {\"at\": [k, ...]}, the race of the combat search, WHICH CHANGES SCORES: its module docs "
                   "of that name; combat_prefight, {\"above\": X}, the pre-fight bound of the combat search, WHICH LEAVES FIGHTS TO THE "
                   "POLICY: its module docs of that name; combat_beta, {\"boss\": B}, the combat search's beta by room, WHICH CHANGES WHAT IS PLAYED: "
                   "its module docs of that name); module docs for the x260 eval's")
    p.add_argument("--search-worlds", default="call", choices=["call", "game"],
                   help="the lookahead modes: where a call's determinization seeds come from. call (the default): the search's "
                   "streams, by env and by play step; game: the game's seed and the decision's index in it, so a game is searched on "
                   "the same worlds wherever and beside whatever it is played (--queue, another --num-envs, two networks' arms on "
                   "the same seeds up to where they part). OTHER WORLDS THAN call's: the games are another sample of the same search")
    p.add_argument("--root-values", default="stacks", choices=["stacks", "routed"],
                   help="the lookahead modes: where the recorded values come from. stacks (the default): V and W at every row, a "
                   "pass of each stack beside the search's own routed pass (three root passes a play step); routed: the search's "
                   "own routed pass alone: value at every row, V at the combat rows, W at the others, NaN elsewhere (V at every row "
                   "under --stacks one). For the self-play labelling, whose fits read neither column off its own rows (a play step "
                   "4.6%% shorter at 1,024 envs; the two stack passes were 13-17%% of a profile at 4,096). The actions, the search "
                   "and its numbers are the same either way on the CPU and under --compile 0 alone: on the compiled CUDA path "
                   "routed is a batch-shape numerics flag (the search's root pass rounds differently when the two stack passes "
                   "have not run before it, ties between identical cards flip and the games part: at 4,096 envs the search's "
                   "digests differ at 296 of 300 play steps; each setting reproduces itself), so pair sets within one setting "
                   "(a const_diff run's Wc reads W(y') from that pass too). Such a set has "
                   "no W at its combat rows: distill_train reads it as a w_rows macro set (refused under --value-target search|net "
                   "where the teacher's W has x0 nodes) and critic_calibration has no Wx0 to score")
    p.add_argument("--search-trace", type=int, default=1, choices=[0, 1],
                   help="the lookahead modes' trace sets: 1 (the default), the search's numbers too (the policy, the improved "
                   "root values, the per-world values of every searched root: module docs); 0, the decisions alone")
    p.add_argument("--s-off", type=int, default=0, choices=[0, 1],
                   help="1: read a checkpoint trained with the S tokens (--enc s=1) in its S-less mode (no preview key; eval.py's "
                   "--s-off 1); refused on a checkpoint without S and beside --preview 1")
    p.add_argument("--preview", type=int, default=0, choices=[0, 1],
                   help="1: read a checkpoint trained with the S tokens (--enc s=1) with S at the root (module docs \"The S tokens\"; "
                   "eval.py's --preview 1, the same provider): greedy or sampled, the padded eager layout (--compile 0); refused "
                   "for a checkpoint without S and beside --s-off 1")
    p.add_argument("--preview-k", type=int, default=4, help="--preview 1: the determinized worlds per legal action (K_S; eval.py's)")
    p.add_argument("--preview-plies", type=int, default=12, help="--preview 1: the most picks a world takes through selection screens")
    p.add_argument("--preview-picker", default=None,
                   help="--preview 1: the checkpoint whose network makes the picks at the children's selection screens (S-less), "
                   "e.g. k12, whose picks the clean roots' side tables hold (default: the agent itself)")
    p.add_argument("--journal", type=int, default=1, choices=[0, 1],
                   help="the play journal (module docs \"The journal and the resume\"). 1 (the default): every play step's actions "
                   "and recorded numbers are appended to OUT.journal as they are made (one write a step: a killed process loses "
                   "the step in flight alone) and each finished game gets a line in OUT.episodes.ndjson (python -m "
                   "sts_train.play_journal OUT reads them mid-run); both are removed once the output is written, which is the "
                   "output of before, byte for byte. 0: no journal (the run of before: nothing on disk until the end)")
    p.add_argument("--journal-sync", type=float, default=play_journal.DEFAULT_SYNC,
                   help="the seconds between the journal's fsyncs (a machine that dies loses at most that many seconds of play "
                   "beyond the step in flight; a killed process never more than that step, whatever this is); 0: at every step")
    p.add_argument("--resume", default="auto", choices=["auto", "0", "1"],
                   help="what a journal found beside --out means. auto (the default: a stopped run's work is never wasted for "
                   "want of a flag): one that recorded a step under this run's settings is continued (its recorded steps are "
                   "replayed through the engine, no pass, no search, every row checked against the record; then the play goes "
                   "on with the same envs), one recorded under other settings is refused (the differing settings named), and "
                   "with none, or one that recorded no step, the run starts afresh; the final line and the output say whether "
                   "the run resumed. 1: the same, and a fresh start is said on stderr. 0: a journal that recorded a step is "
                   "refused (a run that must not be a continuation). A finished output is refused under every value, except "
                   "one left with its journal's files by a stop after it was written: auto and 1 then remove them and exit 0")
    a = p.parse_args(argv)
    if not a.journal_sync >= 0:
        p.error(f"--journal-sync is the seconds between the journal's fsyncs: need it >= 0 (0: at every step), not {a.journal_sync}")
    if a.resume == "1" and not a.journal:
        p.error("--resume 1 continues a run from its journal: --journal 0 keeps none")
    if a.search_worlds != "call" and not a.mode.startswith("lookahead"):
        p.error("--search-worlds game sets the lookahead modes' worlds: --mode lookahead or lookahead_sampled")
    if a.queue and not a.journal:
        p.error("--queue deals the games to a play's journal: --journal 0 keeps none")
    if a.mode not in evaluation.ADV_MODES and (a.adv_temp is not None or a.adv_beta is not None or a.adv_kinds is not None):
        p.error("--adv-temp, --adv-beta and --adv-kinds set the advantage modes: --mode advantage or advantage_sampled")
    if a.search_kw is not None:
        if not a.mode.startswith("lookahead"):
            p.error("--search-kw sets the lookahead modes' search: --mode lookahead or lookahead_sampled")
        try:
            a.search_kw = json.loads(a.search_kw)
        except json.JSONDecodeError as e:
            p.error(f"--search-kw: not JSON ({e})")
        if not isinstance(a.search_kw, dict):
            p.error("--search-kw: a JSON object of search settings")
    # The preview provider's refusals (eval.py's, module docs "The S tokens").
    if a.preview and a.s_off:
        p.error("--preview 1 feeds the S tokens at the root and --s-off 1 reads without them: one or the other")
    if not a.preview and (a.preview_k != 4 or a.preview_plies != 12 or a.preview_picker):
        p.error("--preview-k, --preview-plies and --preview-picker set the preview provider: give --preview 1")
    if a.preview_picker and not os.path.isfile(a.preview_picker):
        p.error(f"--preview-picker {a.preview_picker}: no such file")
    if a.preview and not (1 <= a.preview_k <= 255):
        p.error(f"--preview-k is the determinized worlds per legal action: need it in 1..255, not {a.preview_k}")
    if a.preview and a.preview_plies < 1:
        p.error(f"--preview-plies is the most picks a world takes through selection screens: need it >= 1, not {a.preview_plies}")
    if a.preview and a.compile:
        p.error("--preview 1 reads the padded eager layout (the S tokens are the entity/action network's): --compile 0")
    if a.preview and a.mode not in ("greedy", "sampled"):
        p.error(f"--preview 1 plays greedy or sampled: --mode {a.mode} is another mode")
    return a


def main(argv: list[str] | None = None) -> dict:
    args = parse_args(argv)
    if args.format is None:  # (an explicit .npz output keeps the format of before)
        args.format = "npz" if args.out and args.out.endswith(".npz") else "trace"
    out = args.out or default_out(args.ckpt, args.mode, args.n, args.run, args.format)
    stale = False
    if args.format == "trace" and os.path.isdir(out) and os.listdir(out):  # (before the play: hours of it would be lost at the end)
        # A finished output is never overwritten. One case is not a refusal: journal files left beside it (a stop between
        # the output's rename and their removal), which a resume clears once this run's identity is known (below).
        stale = bool(args.journal and args.resume != "0" and os.path.exists(play_journal.journal_paths(out)[0]))
        if not stale:
            raise SystemExit(f"critic_rows: {out} exists and is not empty (a trace set is never overwritten: remove it or pass --out)")
    import torch

    src = evaluation.engine_source()
    load0 = os.getloadavg()
    if args.preview:  # the preview provider's picks need deterministic kernels, set before the first CUDA pass (eval.py's)
        from .preview import deterministic_torch

        deterministic_torch()
    device = torch.device(args.device if torch.cuda.is_available() else "cpu")
    # (--s-off 1 / --preview 1 passed as a keyword only when set: the tests' stand-ins for `load_checkpoint` take (path, device),
    # and the default refuses an `s` checkpoint inside `load_checkpoint` just the same; eval.py's rule)
    s_kw = {"s_off": True} if args.s_off else ({"preview": True} if args.preview else {})
    agent, tables, ck_cfg, ckpt = evaluation.load_checkpoint(args.ckpt, device, **s_kw)
    run_args = ckpt.get("args", {})
    from .models import parse_encoding

    s_ckpt = parse_encoding(run_args.get("enc")).s
    if (args.s_off or args.preview) and not s_ckpt:
        raise SystemExit(f"critic_rows: error: --{'preview' if args.preview else 's-off'} 1 names the S tokens of a checkpoint trained "
                         f"with them (--enc s=1); {args.ckpt} reads none")
    if s_ckpt and args.compile:
        raise SystemExit(f"critic_rows: error: {args.ckpt} reads the S tokens (--enc s=1): the entity/action network plays in the padded "
                         "eager layout alone: --compile 0")
    preview, preview_rec = None, None
    if args.preview:  # the preview provider (module docs "The S tokens"; eval.py's --preview 1)
        from .preview import PreviewProvider

        if args.preview_picker:  # another network's picks at the children's selection screens (S-less)
            picker, p_tables, _, p_ck = evaluation.load_checkpoint(args.preview_picker, device, s_off=True)
            name = args.preview_picker
        else:
            picker, p_tables, name = agent, tables, "agent"
        preview = PreviewProvider(picker, p_tables, device, k=args.preview_k, max_plies=args.preview_plies, picker_name=name)
        preview_rec = {"k": int(args.preview_k), "max_plies": int(args.preview_plies), "picker": name}
        if args.preview_picker:  # (the picker's file: its path as given and absolute, and eval.py's checkpoint identity)
            ident = evaluation.checkpoint_identity(name, p_ck)
            preview_rec.update(picker_path=os.path.abspath(name), picker_sha256=ident["sha256"], picker_identity=ident)
    if args.compile and args.mode in evaluation.ADV_MODES and getattr(agent, "a_arch", "mlp") == "option":
        raise SystemExit("critic_rows: error: the option advantage head (a_arch option) runs in the padded eager pass alone, "
                         "never in the compiled pass or the graphs: --compile 0")
    compiled = None
    if args.compile:  # eval.py's compiled inference path (its --compile 1)
        if device.type == "cuda" and run_args.get("model") == "transformer":
            agent.compile_trunk()
            agent.use_layout("jagged", graph_batch=args.graph_batch, max_graphs=args.graph_cache, key_mode=args.graph_key,
                             coarse_rows=args.graph_coarse_rows, sizes=args.search_sizes,
                             **({"fused_tables": True, "large_graphs": 1} if args.leaf_kernels == "packed" else {}))
            compiled = {"graph_batch": args.graph_batch, "graph_cache": args.graph_cache, "graph_key": args.graph_key,
                        "graph_coarse_rows": args.graph_coarse_rows, "search_sizes": args.search_sizes}
        elif args.tuned == "1":  # (the whole set asked for by name: refused where it cannot act; auto, the default, turns nothing on here)
            raise SystemExit("critic_rows: error: --tuned 1: the leaf passes' kernels act on the compiled jagged inference passes, "
                             "which need CUDA and a transformer checkpoint")
        else:
            print("critic_rows: --compile 1 needs CUDA and a transformer checkpoint: the eager padded agent plays", file=sys.stderr,
                  flush=True)
    elif args.tuned == "1":
        raise SystemExit("critic_rows: error: --tuned 1: the leaf passes' kernels act on the compiled jagged inference passes: --compile 1")
    env_config = json.loads(args.env_config) if args.env_config else None
    cfg = evaluation.with_stall(env_config or ck_cfg, ck_cfg, None, None, None, None, None)
    cfg = evaluation.with_final_act(cfg, ck_cfg, None)
    cfg = evaluation.with_play_rules(cfg)  # (the set's manifest names the rules played: `eval.DEFAULT_ON_RULES`)
    where = "--env-config" if env_config else "the checkpoint's env config"
    cfg, _ = characters.played(cfg, env_config, args.character, ckpt)  # (sts_train.character's rule; the Ironclad never written)
    evaluation.check_heart_starts(cfg, where)
    evaluation.check_final_act(cfg, run_args, where)
    evaluation.check_no_key_forfeit(cfg, where)  # the key forfeit is a training rule (eval's refusal)
    search, search_kw, trace = None, None, None
    if args.mode.startswith("lookahead"):
        from .search import search_policy

        try:
            search_kw = search_kw_with(run_args, args.search_kinds, args.search_kw, own=args.mode == "lookahead_sampled")
        except ValueError as e:
            raise SystemExit(f"critic_rows: error: {e}") from None
        why = evaluation.search_kw_refusal(search_kw)
        if (why is None and search_kw.get("macro_leaf") == "fight_end" and (search_kw.get("chains") or "step") == "semi"
                and (run_args.get("stacks") or "one") == "two"):  # (eval.py's refusal)
            why = ("macro_leaf fight_end under chains semi plays the fight in the macro pass, whose logits are the macro stack's "
                   "on a --stacks two checkpoint: it needs --stacks shared")
        if why is None and search_kw.get("macro_staged") is not None and args.mode != "lookahead":  # (`search_policy`'s refusal)
            why = ("--search-kw: macro_staged acts by a rule (greedy unless a switch is confirmed): --mode lookahead, not "
                   f"{args.mode}")
        if why is not None:
            raise SystemExit(f"critic_rows: error: {why}")
        if search_kw.get("combat_charges"):  # (eval.py's check: the gold item reads the env's gold events)
            from . import combat_charges as cc

            try:
                cc.check_env(cc.parse_items(search_kw["combat_charges"]), cfg, where)
            except ValueError as e:
                raise SystemExit(f"critic_rows: error: {e}") from None
        search = search_policy(agent, tables, device, args.mode, **({"worlds": args.search_worlds} if args.search_worlds != "call" else {}), **search_kw)
    # The leaf passes' kernels (--tuned: eval.py's rule, `eval.resolve_kernels`, here where the search's amp_leaf is known; the
    # search above builds its `Lookahead` at the play's bind, after this): auto, the default, turns each kernel of `eval.TUNED`
    # on where it acts; recorded flat in the set's compile block, as eval.py's and fastgen's records, only when a kernel is on.
    bf16 = bool(getattr(agent, "amp", False) or (search_kw or {}).get("amp_leaf"))
    kern, auto_on, auto_off = evaluation.resolve_kernels(
        args.tuned, {}, compiling=bool(args.compile), cuda=device.type == "cuda", transformer=run_args.get("model") == "transformer",
        bf16=bf16, agents=[agent])
    if args.tuned == "1" and not bf16:  # (eval.py's refusal)
        raise SystemExit("critic_rows: error: --tuned 1: the encoder's, the GELU's and the blocks' kernels act in the bfloat16 passes: a "
                         "lookahead mode whose search runs amp_leaf (the checkpoint's), or a checkpoint trained under --amp 1")
    packed = args.leaf_kernels == "packed"
    if packed and (compiled is None or any(kern[k] == evaluation.UNTUNED[k] for k in kern)):
        raise SystemExit("critic_rows: error: --leaf-kernels packed stands on the whole tuned set: --compile 1 on CUDA, a transformer "
                         "checkpoint, bfloat16 leaf passes, --tuned auto or 1")
    if kern != evaluation.UNTUNED:  # (a kernel on: on the compiled jagged CUDA path alone, by the rule and the refusals above)
        agent.use_kernels(attn=kern["attn_kernel"], amp_encoder=int(kern["amp_encoder"]), fused_gelu=bool(kern["fused_gelu"]),
                          combo_kernels=bool(kern["combo_kernels"]), fused_featurizer=bool(kern["fused_featurizer"]),
                          **({"block": "attn_flex", "indexed_bags": True, "packed_attn": True} if packed else {"block": kern["block_kernel"]}))
        compiled.update(kern, **({"leaf_kernels": "packed"} if packed else {}))
    if auto_on:
        print(f"critic_rows: {evaluation.tuned_note(kern, auto_on, auto_off)}", file=sys.stderr, flush=True)
    adv_kw = None
    if args.mode in evaluation.ADV_MODES:  # (eval.py's advantage modes: the head and its settings)
        try:
            evaluation.check_adv_head(agent)
            adv_kw = evaluation.adv_kw_of(run_args, args.adv_temp, args.adv_beta, args.adv_kinds)
        except ValueError as e:
            raise SystemExit(f"critic_rows: error: {e}") from None
    seeds = all_seeds = evaluation.seed_set(args.seeds, args.n)
    if args.seed_shard:
        slots, n = args.seed_shard.split("/")
        n, slots = int(n), sorted({int(x) for x in slots.split(",")})
        if n < 1 or not slots or not all(0 <= i < n for i in slots):
            raise SystemExit(f"--seed-shard {args.seed_shard}: need I[,J,...]/N with 0 <= I < N")
        seeds = seeds[np.sort(np.concatenate([np.arange(i, len(seeds), n) for i in slots]))]
    schema = sts_env.VecEnv(1, num_threads=1).schema()  # the engine's (`eval.load_checkpoint`'s "now"): the rewards' columns
    if search is not None and args.search_trace and args.format == "trace":  # the search's numbers (module docs)
        trace = SearchTrace(int(schema["mask"].shape[0]))
    rewarder, macro_rewarder = rewarders_of(run_args, schema, cfg)
    names = {c.name for c in schema["scalars"].columns}
    scalars = {k: v for k, v in SCALARS.items() if v[0] in names}
    # The combat exit term (--combat-exit const_diff): Gc's exit is C + W(y') - W(y°) (`derive`; `combat_exit`).
    from . import combat_exit

    combat_exit_ = run_args.get("combat_exit") or "w"
    exit_const = float(combat_exit.DEFAULT_CONST if run_args.get("combat_exit_const") is None else run_args["combat_exit_const"])
    exit_reset = combat_exit.parse_reset(run_args.get("combat_exit_reset") or combat_exit.DEFAULT_RESET)
    # (with the env's reward-potion rule: y° takes the exit step's claims, `combat_exit`'s potions item)
    exit_cfg = ((exit_const, exit_reset, rewards.auto_claims_potions(cfg), rewards.discard_only_for_waiting_potion(cfg))
                if combat_exit_ == "const_diff" else None)
    step_kw = {"preview": preview} if preview is not None else {}  # (a keyword only when set: callers' stand-ins of before)
    if args.root_values != "stacks":
        if search is None:
            raise SystemExit("critic_rows: error: --root-values routed records the search's own root pass's values: a lookahead mode")
        step_kw["root_values"] = args.root_values
    skip_finished = int(bool(args.search_skip_finished and (search is not None or preview is not None)))
    journal, ckpt_sha, queue = None, None, None
    if args.queue:
        from . import play_queue  # (here: the public bridge imports this module and ships no play tool)
    if args.journal:  # the play journal (module docs "The journal and the resume"): what decides the play, then the files
        ckpt_sha = evaluation.file_sha256(args.ckpt)
        identity = journal_identity(args, cfg, {"sha256": ckpt_sha, "global_step": ckpt.get("global_step"), "commit": ckpt.get("git_hash")},
                                    seeds, schema, search_kw, skip_finished, compiled, kern, adv_kw, preview_rec, trace is not None,
                                    device=device.type)
        if stale:  # the output is there with a journal's files beside it: this run's, finished, stopped before they were removed?
            why = play_journal.stale(out, identity)
            notes = None
            if why is None:
                notes, why = finished_set(out, seeds if not args.queue else play_queue.seeds_of(args.queue, play_journal.run_of(out)), ckpt_sha, args.mode)
            if why is not None:
                raise SystemExit(f"critic_rows: {out} exists and is not empty (a trace set is never overwritten: remove it or pass "
                                 f"--out), and the journal's files beside it are not a finished run's leftovers to clear: {why}")
            if args.queue:  # (stopped between its output and its line there)
                play_queue.done(args.queue, play_journal.run_of(out))
            play_journal.remove(out)
            print(f"critic_rows: {out} is this run's finished output ({notes.get('episodes')} games): the journal's files a stop "
                  "left beside it are removed; nothing to play", file=sys.stderr, flush=True)
            print(json.dumps({"out": out, "already_complete": True, "episodes": notes.get("episodes"), "complete": notes.get("complete"),
                              "decisions": notes.get("decisions"), "resumed": bool(notes.get("resumed"))}), flush=True)
            if args.push:
                _push(out, notes.get("run"), args.format)
            return {"out": out, "meta": notes}
        journal = play_journal.PlayJournal(
            out, identity,
            {"paths": {"checkpoint": os.path.abspath(args.ckpt), "out": out}, "n": args.n, "num_envs": args.num_envs,
             "num_threads": args.num_threads, "source": src, "argv": list(sys.argv[1:] if argv is None else argv)},
            sync_seconds=args.journal_sync, resume={"0": False, "1": True, "auto": "auto"}[args.resume], mode=args.mode, queue=args.queue)
        if args.queue:  # (what the queue's plays share: all but the env count, which is each play's own)
            queue = play_queue.PlayQueue(args.queue, {k: v for k, v in identity.items() if k != "num_envs"}, seeds, journal.run, os.path.abspath(out))
    torch.manual_seed(args.seed)  # the sampled policy's draws, from here (building the model draws too)
    t0 = time.time()
    try:
        play = evaluation.play_decisions(cfg, seeds, critics_step(agent, tables, device, args.mode, search, exit_cfg, schema, adv_kw, trace, **step_kw), rewarder,
                                         macro_rewarder, args.num_envs, args.num_threads, scalars=tuple(c for c, _ in scalars.values()),
                                         skip_finished=bool(args.search_skip_finished), progress_every=args.progress_every,
                                         **({"journal": journal} if journal is not None else {}), **({"queue": queue} if queue is not None else {}))
    except BaseException as e:  # the journal's files stay as they are (a resume reads them)
        if journal is not None:
            journal.close()
        if isinstance(e, play_journal.JournalError):
            raise SystemExit(f"critic_rows: error: --resume: {e}") from None
        raise
    # (a resumed play's seconds: this part's, the replay included, and the recorded parts')
    seconds = time.time() - t0 + (journal.prior_seconds if journal is not None else 0.0)
    resumed = journal.summary() if journal is not None else None
    if queue is not None:
        queue.check()
        seeds = play["seeds"]  # the games this play was dealt
        if not len(seeds):
            journal.finish()
            print(json.dumps({"out": None, "episodes": 0, "queue": args.queue, "note": "every game was dealt to other plays: no output"}), flush=True)
            return {"out": None, "meta": None}
    s, rows, eps = play["schema"], play["rows"], play["episodes"]
    outcomes = s.enums["outcome"]
    chains, c_w = run_args.get("chains") or "step", float(1.0 if run_args.get("c_w") is None else run_args["c_w"])
    derived = derive(rows, eps, evaluation.macro_kind_codes(s), chains, c_w, exit_const if exit_cfg is not None else None,
                     **({"const_alone": exit_const} if combat_exit_ == "const" else {}))  # (--combat-exit const: Gc's exit is C)
    arrays = rows_arrays(play, derived, scalars, exit_cfg, seeds)
    out_eps = {k[3:]: v for k, v in arrays.items() if k.startswith("ep_") and k != "ep_missing"}
    missing = arrays["ep_missing"]
    decisions = len(rows["turn"])
    # The value report's numbers on these rows: the routed value at the combat rows against G, at
    # the macro rows against R (`eval.value_summary`'s blocks), over the complete episodes.
    vr = evaluation.value_summary(play, macro=True)
    staged = getattr(search, "staged_totals", lambda: None)() if search is not None else None
    meta = {
        "format": FORMAT, "checkpoint": os.path.abspath(args.ckpt), "run": args.run or evaluation.run_of(os.path.dirname(os.path.abspath(args.ckpt))),
        "ckpt": os.path.splitext(os.path.basename(args.ckpt))[0], "global_step": ckpt.get("global_step"), "mode": args.mode,
        "seeds": args.seeds, "n": args.n, **({"queue": {"dir": os.path.abspath(args.queue), "run": journal.run, "games": len(seeds)}} if queue is not None else {}),
        "num_envs": args.num_envs, "num_threads": args.num_threads, "torch_seed": args.seed,
        "compile": compiled, "search_skip_finished": skip_finished,
        **({"search_worlds": args.search_worlds} if args.search_worlds != "call" else {}),
        "env_config": cfg, "search": search_kw, "advantage": adv_kw, "stacks": getattr(agent, "stacks", "one"), "chains": chains, "c_w": c_w,
        **({"combat_exit": combat_exit_, "combat_exit_const": exit_const, "combat_exit_reset": ",".join(exit_reset)}
           if exit_cfg is not None else {}),
        "reward": {k: run_args.get(k) for k in ("reward", "win_bonus", "progress", "act_bonus", "rewards", "macro_hp_scale", "gamma",
                                                 "floor_refund")},
        "enums": {"kind": s.enums["decision_kind"], "outcome": outcomes, "room": s.enums["room_symbol"]},
        "source": src, "checkpoint_commit": ckpt.get("git_hash"),
        **({"root_values": args.root_values} if args.root_values != "stacks" else {}),  # (only when set: the meta of before)
        "seconds": seconds, "decisions": decisions, "decisions_per_s": decisions / max(seconds, 1e-9), "steps": play["steps"],
        "episodes": len(eps["seed"]), "complete": int(eps["terminated"].sum()), "engine_errors": play["errors"],
        "missing": len(missing), "host": socket.gethostname(), "load": [load0, os.getloadavg()],
        "device": torch.cuda.get_device_name(device) if device.type == "cuda" else "cpu",
        "value_report": {k: vr[k] for k in ("all", "combat", "macro")},
        "search_stats": search.search_stats() if search is not None else None,  # the search's diagnostics per call
        # The staged macro search's counts over the play (module docs "The staged macro search"); the key only under it.
        **({"staged": staged} if staged is not None else {}),
        # The S tokens (module docs "The S tokens"): the provider's settings and statistics, or the S-less mode; keys only when set.
        **({"preview": preview_rec, "preview_stats": preview.stats()} if preview is not None else {}),
        **({"s_off": True} if args.s_off else {}),
        # Whether the play resumed from a journal (module docs "The journal and the resume"), and if it did the parts, each
        # resume point with the games in flight at it and their decisions so far, and each part's host and engine source.
        "resumed": resumed is not None,
        **({"resume": resumed} if resumed is not None else {}),
    }
    os.makedirs(os.path.dirname(os.path.abspath(out)), exist_ok=True)
    # With a journal the output is forced to the disk before the journal goes (`play_journal.sync_tree`: the writers below
    # do not sync, and a machine that died in the writeback window would keep the output's names without its bytes, with
    # nothing left to rebuild it from): its files and its directory before the rename, the directory that holds it after.
    if args.format == "npz":
        tmp = out + ".tmp.npz"
        np.savez_compressed(tmp, meta=np.asarray(json.dumps(meta)), **arrays)
        if journal is not None:
            play_journal.sync_tree(tmp)
        os.replace(tmp, out)
    else:  # (written beside the output, then renamed: a set is whole or absent)
        seed_index = {int(x): i for i, x in enumerate(all_seeds)}  # (the seed set's index: a shard's games keep theirs)
        tmp = out.rstrip("/") + ".tmp"
        if os.path.isdir(tmp):
            import shutil

            shutil.rmtree(tmp)
        write_trace(tmp, {**meta, "checkpoint_sha256": ckpt_sha or evaluation.file_sha256(args.ckpt), "argv": list(sys.argv[1:] if argv is None else argv)},
                    arrays, s, cfg, seed_index, None if trace is None else (trace, rows), checkpoint_args=dict(run_args))
        if journal is not None:
            play_journal.sync_tree(tmp)
        os.rename(tmp, out)
    if journal is not None:  # the output is in place and on the disk: the journal's files go
        play_journal.sync_dir(out)
        if queue is not None:
            play_queue.done(args.queue, journal.run)
        journal.finish()
    line = {"out": out, "episodes": meta["episodes"], "complete": meta["complete"], "decisions": decisions,
            "seconds": round(seconds, 1), "decisions_per_s": round(meta["decisions_per_s"]), "steps": play["steps"],
            "heart_rate": float(out_eps["heart_killed"].mean()) if len(eps["seed"]) else float("nan"),
            "combat": vr["combat"], "macro": vr["macro"], "load": meta["load"],
            **({"preview": meta["preview_stats"]} if preview is not None else {}),
            **({"staged": staged} if staged is not None else {}),  # the staged macro search's counts (the key only under it)
            # whether the run resumed from a journal: False, or its parts and the play steps it went live at
            "resumed": {"parts": resumed["parts"], "steps": [p["step"] for p in resumed["points"]]} if resumed is not None else False}
    if compiled:  # the graph cache's counters (`graphs.cache_summary`: evictions above zero say --graph-cache is too small)
        from sts_train.encoding import graphs

        line["graphs"] = graphs.cache_summary(agent)
    print(json.dumps(line), flush=True)
    if args.push:
        _push(out, meta["run"], args.format)
    return {"out": out, "meta": meta}


def _push(out: str, run: str, fmt: str) -> None:
    """``--push 1``: the output copied to the run's ``critic/`` folder in the bucket."""
    dest = f"r2:xxxxxx/runs/{run}/critic/{os.path.basename(out)}"
    subprocess.run(["rclone", "copyto" if fmt == "npz" else "copy", out, dest], check=True)
    print(json.dumps({"pushed": dest}), flush=True)


if __name__ == "__main__":
    main(sys.argv[1:])
