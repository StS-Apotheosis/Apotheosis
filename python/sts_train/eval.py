"""Evaluation on fixed seed sets (M1 plan TE-8): a separate ``VecEnv`` with the training config,
evaluation seeds queued per env, results keyed by the seed each episode reports in ``ep_stats``,
statistics per encounter, and optional episode export for lockstep replay.

**sts** (torch policies)::

    uv run python -m sts_train.eval --ckpt runs/m1_weak/agent.pt --seeds val --n 1024
    uv run python -m sts_train.eval --ckpt runs/m1_weak/agent.pt --seeds val --n 200 \\
        --replay-dir runs/m1_weak/replay        # then, on the Mac: scripts/replay-check runs/m1_weak

The random baseline needs numpy only::

    uv run python -m sts_train.eval --policy random --seeds val --n 1024 \\
        --env-config '{"sts": {"sampler": "act1_starter_weak"}}'

- **Seeds.** ``--seeds val``, ``--seeds val2`` and ``--seeds test`` are ``sts_env.eval_seeds(master, n)`` for
  three fixed masters (`SEED_MASTERS`; the seeds have bit 63 set, so they are disjoint from every training seed).
  ``val`` is the development set: every candidate network is read on it (the paired greedy readouts, its first 80,000
  games again and again), so the best of many candidates is flattered there. ``val2`` (2026-12-15) is a second
  validation set held back for **one confirming read of a final pick**: no game of it was played before, and it is
  spent by being read (once a pick is made or changed by its ``val2`` number, the set flatters that pick as ``val``
  does, and a later confirmation wants a fresh set). ``test`` stays the report's set. All three are guarded alike, as
  names of `SEED_MASTERS`: only a readout plays them in fastgen (its first ``fastgen.EVAL_SPAN`` games), and every
  saved seed set is checked disjoint from their first ``EVAL_SPAN`` seeds. Env ``i`` gets the seeds
  ``i, i + N, i + 2N, …`` in its seed queue. Once its queue is empty it plays training seeds;
  those episodes are ignored (they are not in the set). A seed whose episode ended before its
  first agent decision, or that spells a trial name, has no result and is reported as missing.
  So does an episode the engine cut with ENGINE_ERROR (a panic, which the env turns into a
  truncation with a repro under ``crash_dir``): it is skipped and counted (``errors``), so one
  engine bug never stops an evaluation or the training run around it; an illegal action, a bug
  of the policy's, still raises.
  Which encounter a seed draws depends on the sampler's implemented pool (``sts/sampler.rs``
  pins the seed mapping over a fixed pool), so when more of the pool is implemented a set's
  encounters change: compare per encounter across such versions.
- **Policies.** ``greedy`` (argmax of the masked logits), ``sampled`` (a sample from them), and
  ``random`` (uniform over the legal actions, numpy); ``lookahead`` and ``lookahead_sampled``
  act by the search's improved policy (`search.search_policy`, the run's search settings unless
  ``--search-*`` overrides them; its acting scores, `search.Lookahead.last_act_score`: at the
  out-of-combat roots ``l / T_ACT + beta * q`` under the run's ``--search-macro-act-temp``, so
  ``lookahead_sampled`` is the training's behaviour policy) at every decision kind in ``--search-kinds`` (the out-of-combat
  ones with the combat-start horizon). **Every legal option of every searched out-of-combat root is expanded**, for every
  checkpoint whatever it trained with (the user's decision of 2026-11-06, notes/design.md "Every macro option searched"):
  the DECK_SELECT top-m of before (``search_macro_top_m``, 8) and its three patches (``search_macro_complete``,
  ``search_macro_act_expanded``, ``search_macro_top_fixed``) are retired, so a checkpoint's recorded values of them are
  ignored (`search_kw_of` reads none), eval.py has no flags for them, and the identity of an evaluation from before
  names them when a resume is refused (`search_identity`). The env's
  ``deck_select_no_potions`` is not a search setting, nor are ``afterstate_nodes`` (2026-10-28) and ``match_game_auto``
  (2026-10-31): the episodes play the
  checkpoint's config (its evaluation config, else its training config) as for every rule of play, ``--env-config``
  replacing it with a WARNING where its rules of play differ from the training's (`warn_auto_claim_potions`,
  `PLAY_RULES`). Match and Keep by rule is the env's default since 2026-10-31, and the reward potions' auto-claim, the
  DECK_SELECT potion mask and the afterstate nodes since 2026-11-01 (`DEFAULT_ON_RULES`), so a checkpoint from before a
  default, whose configs leave the key out, plays the rule (its MATCH_GAME picks or its reward potions taken for it, the
  potion verbs masked at its card grids, the forced out-of-combat steps its rows) with that WARNING (`as_trained`). The lookahead modes' summaries add ``search``: the search's
  diagnostics per call, per decision kind with an out-of-combat kind searched (`search_summary`); ``advantage`` and
  ``advantage_sampled`` act by the advantage head's score at the macro rows (below, "The advantage modes").
- **Results.** One record per seed: encounter, win, HP at the end and at the start, turns,
  agent decisions, outcome. ``summarize`` groups them per encounter with Wilson 95% intervals (in
  act episodes per start: the start row's first fight, or ``Neow``). A
  combat that is not won is a death, a stall ended by the env's no-forward-progress rule
  (``stall_turns``, schema 1.7; HP at the end 0, as a death) or was cut by a cap
  (``death_rate``, ``stall_rate``, ``cap_rate``). Every record also carries the floor reached
  (``ep_stats.floor``), the room kind of the episode's last observation, and per decision kind
  the agent's decisions and the policy's entropy at them (a policy that sets ``last_entropy``
  after each call, as the ones here do); with ``episode="act"`` (``--episode``; the default for
  an env config that plays act episodes, as a run trained with ``--reward act`` does) the
  summary adds an ``act`` block: the win
  (``ep_stats.win``, ACT_END), floors reached, HP at the end, deaths by room kind, and the
  decisions and entropy per decision kind. With the Act-2 exam on (``"sts": {"exam": ...}``,
  schema 1.12; the win is then the exam's) it also adds an ``exam`` block (`exam_summary`): the
  act's win (the boss beaten, ``events.boss_won``), how many reached the exam, its pass rate
  overall and per elite with Wilson intervals, elites won per act before the exam, the campfire
  choices (rests against upgrades: the CAMPFIRE option the agent chose), and HP and max HP into
  the exam (after the heal). With ``episode="run"`` (the env's run episodes, schema 1.13; the
  default for a config that plays them, as a run trained with ``--reward run`` does) the summary
  adds a ``run`` block (`run_summary`): the win (VICTORY), the act and floor reached, each act's
  clear rate, deaths by act, room kind and encounter (``ep_stats.last_encounter_id``), elites,
  campfire choices and HP into each act, the game-sense measures (gold held at a death, shop rooms
  entered per act, HP entering each elite fight and the elite fights started below 30% of max
  HP: eval only, read from the env's existing columns), A20's double boss, and the decisions per
  kind. Every
  record carries the run's per-act tallies (`EpisodeResult`); a run episode may take its decision
  cap's steps (`run_step_budget`).
- **The missed free kill** (eval only; ``--free-kill 1`` or ``"sts": {"free_kill": true}``, schema
  1.17; notes/design.md "The free-kill rule"): with the env's free-kill export on, every COMBAT_TURN
  decision whose set is non-empty (the rule on) has a free kill available, and the agent's action
  there is a miss when it is a card play outside the set or END TURN without the exemption
  (potion actions never are). The summaries add ``free_kill`` (`free_kill_summary`): those
  decisions, the misses and their rate, the combats with a miss among the combats with a free kill,
  the HP lost and the turns ended from a combat's first miss to its end, the END TURN share of the
  misses, by act and by room kind, and a few examples. Off (the default), no key changes.
- **The compiled agent** (``--compile 1``; CUDA and a transformer checkpoint, else ignored with a
  note): the trainer's inference path, the trunk torch.compiled and the jagged layout with CUDA
  graphs of up to ``--graph-batch`` rows (``ppo.py --compile 1 --layout jagged``), which runs the
  search 2-3x faster per step than the eager padded agent (the 2026-10-12 cost smoke against the
  own-search evaluations). Off by default: the numbers of before. On, the outputs equal the padded
  layout's up to float reassociation (tests/test_jagged.py; the trunk stays float32 unless the
  checkpoint's ``amp``), so a near-tie can resolve the other way, and over a game the trajectories
  drift apart: on 64 greedy VALN seeds of ts_lra's final (2026-10-12, an RTX 5090) 59 outcomes
  matched, the 5 that differed all against the compiled path (51 against 46 Heart kills), and
  only 13 games took the same number of decisions. So pair evaluations within one path, never
  across the two; the summary's ``extra.compile`` records the setting.
- **The leaf passes' kernels** (``--tuned {auto,0,1}``; `TUNED`, `resolve_kernels`; the user's decision of
  2026-11-12: the tuned set is the default wherever games are played). The tuned set is six kernel flags of the
  compiled jagged inference passes (``--attn-kernel flex_tuned --amp-encoder 2 --fused-gelu 1 --combo-kernels 1
  --fused-featurizer 1 --block-kernel attn``, the labeller's): numerics flags (an argmax moves at near ties alone:
  ~0.08% of the macro roots' picks, level at play in two paired tests of 16,384 seeds, -0.42 (0.18) and -0.01 (0.18)
  Heart points, at 1.38-1.44x the speed; notes/research.ideas.md "The flags at play"). ``auto`` (the default) turns
  each kernel on exactly where it acts and never refuses: nothing without the compiled jagged CUDA path (``--compile
  0``, the CPU, another model: the eager passes of before, bit for bit); on it the tuned attention kernel, the combo
  kernels and the fused featurizer, which act in float32 passes too (so the greedy modes' compiled passes move by float
  noise), and the encoder's, the GELU's and the blocks' kernels when the run has a bfloat16 pass (a lookahead mode
  under the search's amp_leaf, this run's or the checkpoint's; a checkpoint trained under ``--amp 1``); a kernel the
  network does not take stays off (`tuned_refusals`). ``0``: none of the set, the passes of before the default: **the
  escape for a readout that must stay comparable with earlier ones**. **One evaluation, one kernel set:** a
  ``--resume`` that would play other kernels than a recorded part is refused, naming the flags that continue the
  evaluation as recorded (``--tuned 0`` for one begun without the set; the recorded kernels are the header's
  ``kernels``, none without the key, and for a header from before the key the kernel flags of its ``argv``:
  `header_kernels`), so a report's ``kernels`` holds for every episode in it.
  ``1``: the whole set, refused by name where it cannot all act. One of the six flags given keeps its value under every
  ``--tuned``. A line on stderr says what ``auto`` turned on; the kernels played are the report's and the header's
  ``kernels`` (present when one is on) and the replay manifest's ``compile`` block. So pair evaluations within one
  setting here too.
- **The finished envs' search** (``--search-skip-finished 1``; lookahead modes; notes/design.md
  "The eval's skip of finished envs"): an env whose seeds are done keeps playing (the VecEnv
  resets it onto training seeds, whose games count for nothing), and by default the search still
  runs for it, so the tail of an own-search evaluation costs per step what its body does. Under 1
  `run_episodes` hands the policy those envs as the search's skip mask (`search.Lookahead.improve`'s
  ``skip``): they are never determinized or expanded and act by the policy's masked logits (its
  argmax, or a sample under ``lookahead_sampled``), and the search block's ``skipped_finished``
  counts the roots skipped per call. The wanted games are searched as before with the same
  determinization seeds, but at the tail their leaf passes hold fewer rows: a near-tie drift from
  float reassociation (and the streams drawn per searched root), the drift the project accepts
  across env counts, so pair evaluations within one setting. 0 (the default): the batches of
  before, bit for bit; the summary's ``search_skip_finished`` (present under 1 alone) records it.
- **The driver split** (``--driver-ckpt PATH``, ``--train-kinds CARD_REWARD``; the CCR design,
  docs/research/2026-10-14-ccr-design.md D1, D3 and D6; notes/design.md "The evaluator's driver split"):
  two networks play one policy (`composite_policy`). The **driver** (``--driver-ckpt``, loaded as
  ``--ckpt`` is) decides every row except those whose decision kind (``scalars.decision_kind``) is a
  trained kind (``--train-kinds``: a comma list of the schema's ``decision_kind`` names, default
  CARD_REWARD; only with ``--driver-ckpt``), where the **drafter** (``--ckpt``) acts by its masked
  logits: their argmax under ``greedy`` and ``lookahead``, a sample under ``sampled`` and
  ``lookahead_sampled``. Elsewhere the driver acts as the mode says: by its search's improved policy
  under the lookahead modes, by its masked logits under ``greedy``/``sampled``. The search settings
  default to the driver's checkpoint (the ``--search-*`` flags override them as before), and the
  search never roots a trained row: the trained rows join `Lookahead.improve`'s skip mask (OR-ed with
  the finished envs of ``--search-skip-finished 1``), and search kinds that name a trained kind are
  refused (``--search-kinds combat``; a driver that trained searching every kind needs it). The env
  config defaults to the driver's checkpoint's too (the driver plays the run, so the composite pairs
  seed for seed with ``--ckpt DRIVER`` under the same flags), and both models must read it
  (`check_final_act`). The drafter's forward runs on the whole batch at a step with a trained row (a
  pass over the trained rows alone could differ from the whole batch's by float reassociation), so
  with one checkpoint as both networks the composite plays the plain mode's games bit for bit under
  the argmax modes (``greedy``, ``lookahead``). Under the sampled modes it does not: the drafter's
  own sample draws from torch's generator after the driver's, which shifts the stream, so the games
  diverge and ``drafter_differs`` compares two independent draws. The entropy recorded at a trained
  row (the per-kind ``entropy`` of the summaries) is the drafter's, computed as the mode computes
  it. Each mode's summary adds ``extra`` (`driver_summary`): ``driver`` (the checkpoint's path and
  ``global_step``), ``train_kinds`` (the names), ``trained_rows`` (the rows the drafter decided, the
  unwanted games of finished envs included) and ``drafter_differs`` (those where the driver's own
  choice, its argmax or its sample, was another action); the per-kind decision counts show the
  trained kinds were played. The search block (lookahead modes) then carries ``skipped_finished``
  even under ``--search-skip-finished 0`` (0 then: a trained row is never in the search's kinds).
  `evaluate` takes the split as ``driver`` (the module) and ``train_kinds`` (the codes), for the
  trainer's in-run evaluation (its ``extra`` without ``driver``). Off (no ``--driver-ckpt``): the
  policies of before, bit for bit. The bridge and `export_numpy` know one network
  (notes/communication-mod-notes.md).
- **The advantage modes** (``--modes advantage``, ``advantage_sampled``; the advantage head's play test,
  docs/research/2026-10-22-advantage-head-handoff.md stage 3, plan §4): a checkpoint with the advantage head
  (``--a-head 1``: `encoding.model.TransformerAgent`'s ``forward(obs, adv=True)`` gives A(y, a) at the legal actions
  beside the logits and the value, in the same pass) acts at each row whose decision kind is among ``--adv-kinds`` by
  the score ``l / T + beta * A_c`` (`advantage_score`: ``l`` the masked logits, ``A_c`` = `models.center_adv`, A centred
  by the current policy over the legal actions, so ``sum_a pi(a) A_c(a) = 0``) and at every other row by the masked
  logits: ``advantage`` takes the argmax, ``advantage_sampled`` a sample. ``--adv-temp`` T (default 1.0),
  ``--adv-beta`` (default: the checkpoint's ``--search-macro-beta``, else its ``--search-beta``, else 10: the scale its
  search acts by at the macro roots, in the critic's units like A's targets) and ``--adv-kinds`` (`parse_adv_kinds`:
  ``--search-kinds``' grammar, ``all`` the out-of-combat kinds a search roots: MATCH_GAME is never searched, so A is
  untrained there; an in-combat kind is refused while the head is fitted at the macro roots alone). The rows are chosen
  by kind alone, as the search chooses its macro roots (`search.Lookahead`; not critic_rows' ``turn == 0`` rule). With
  beta 0 and T 1 the scores are the masked logits bit for bit, so ``advantage`` plays ``greedy``'s games and
  ``advantage_sampled`` ``sampled``'s (the same draws); the entropy recorded is the score's. A checkpoint without the
  head is refused, and so is the driver split. Each such mode's summary adds ``extra.advantage`` (`advantage_summary`:
  the settings, the rows scored and those whose argmax moved off the logits'), and the checkpoint files' identity
  ``advantage`` (the settings: a resume refuses others). Under ``--compile 1`` the head runs in the compiled pass
  (graphs.py's StaticRunner), up to float reassociation as ever; the option architecture (``--a-arch option``) runs in
  the padded eager pass alone, so its modes need ``--compile 0`` (refused otherwise).
- **The preview provider** (``--preview 1``; the S tokens' play test, stage 3 of docs/research/2026-10-31-s-build-brief.md
  in its smallest form; `preview.preview_policy`): a checkpoint trained with the S tokens (``--enc s=1``, the entity/action
  network's per-action previews, `encoding.featurizer`'s module docs "Draft 14") plays **with S at the root**: at every
  decision of the greedy or sampled loop the policy computes the batch's ``preview`` array with `preview.Preview` on the
  evaluation's own ``VecEnv`` (its search pool: ``--preview-k`` determinized worlds per legal action (K_S, the user's 4),
  at most ``--preview-plies`` picks through selection screens, the agent itself the picker in its S-less mode, as the
  trainer's side tables were made) and passes it in the obs dict beside the tables, so the network reads the tokens it
  trained on. The padded eager layout alone (v2's); refused for a checkpoint without S, beside ``--s-off 1`` (the S-less
  mode of the same network), a driver, ``--compile 1``, or a lookahead or advantage mode. The picks at the children's
  selection screens are the agent's own (S-less) unless ``--preview-picker CKPT`` names another network: the clean roots'
  side tables were made with k12's picks (`tools/s/s_gen.py`), so a student that previews with its own picks sees other S at
  the SELECT-bearing actions (a few percent of the legal actions; ~6% in the production); a readout that should pair with the
  table's S passes k12 there. The picks' passes run at a fixed shape and under deterministic kernels (`preview.deterministic_torch`:
  ``CUBLAS_WORKSPACE_CONFIG`` and `torch.use_deterministic_algorithms`, set for the whole process when the flag is on; the
  module docs of `sts_train.preview`, "Row-deterministic picks"). Under ``--search-skip-finished 1`` the finished envs' rows
  are not previewed (the policy takes the skip mask as the search does). Each mode's summary adds ``preview``
  (`preview.preview_summary`: the decisions acted and skipped, the COMBAT_TURN roots previewed, the tokens, the pool's
  children and selection plies, the seconds and the ms per root, the kernels' settings) and ``extra.preview`` (k, max_plies,
  the picker), which the checkpoint files' identity carries too (a resume refuses other settings). Off (the default): nothing
  changes, and an ``s`` checkpoint is refused as before unless ``--s-off 1``.
- **The stall rule.** A checkpoint's own env config carries the ``stall_turns`` it trained with
  (``ppo.py`` sets it); an ``--env-config`` that leaves it out inherits the checkpoint's, and
  ``--stall-turns`` overrides both (0: off), so paired evaluations can play one rule. The env's
  other loss rules follow the same way (`with_stall`): the within-turn guard
  ``turn_stall_plays`` (``--turn-stall-plays``), caps that cost a death ``caps_lose``
  (``--caps-lose``), the new-best count ``stall_best`` (``--stall-best``) and the revive fights'
  turn cap ``revive_turn_cap`` (``--revive-turn-cap``), so a checkpoint from before them plays
  without them unless asked. The play cap after a spent Invincible, ``invincible_turn_plays``
  (``--invincible-turn-plays``; a legality mask, not a loss: the user, 2026-12-17), travels the same way, and so does
  the hard cap on a turn's cards, ``turn_card_plays`` (``--turn-card-plays``). A cap that
  costs a death still counts in ``cap_rate`` (its outcome is TURN_CAP or DECISION_CAP).
- **The final act** (heart runs, schema 1.16; notes/design.md "Heart runs by default") follows the
  same way (`with_final_act`): ``--final-act`` when given, else the env config's
  ``"sts": {"final_act": ...}``, else the checkpoint's, which a heart run's checkpoint sets
  (``ppo.py`` writes it by default) and an older one does not, so an older checkpoint plays as it
  trained: off is written into the config (``"final_act": false``), since the env's own default
  plays the final act in act and run episodes (track HEART-ROWS); the random policy, which has no
  checkpoint, plays the env's default where the config's starts can hold the keys. The checkpoint's flag reaches a
  config whose starts can hold the keys (Neow starts, or row starts from a heart file, whose rows
  carry the keys held at their start: `can_play_final_act`), and a run config that plays the final
  act with row starts from plain rows is refused (`check_heart_starts`, as ``ppo.py`` refuses it: a
  plain row start cannot hold the keys). The run block then adds the Heart's win rate, Act 3's, the door's and the keys'
  (`run_summary`), and the search's lines and the value report score the episodes played: in
  heart runs ``B`` is paid for the Heart alone (`rewards.RunReward`).
- **Export.** ``--export-episodes F`` writes the first ``--export-n`` finished episodes as export
  lines v1 (``sts_env.export_episode``: every engine input, auto ENDs included), which
  ``sts-diff --inputs-file F`` replays against the jar.
- **Replay directory.** ``--replay-dir D`` (and ``ppo.py`` at the end of every run, into
  ``<run>/replay/``) writes ``D/<mode>.ndjson`` per policy mode, ``--export-n`` validation
  episodes each, and ``D/manifest.json``: the files, the env config and the engine's source
  (``sts_train.source``: commit and dirty state). ``scripts/replay-check`` replays such a
  directory against the jar on the engine's commit.
- **Checkpoints** (``--out F``; a host that stops an evaluation hours in costs only the games in
  play; `EvalCheckpoint`). ``F.episodes.ndjson`` gets a line per finished episode, appended and
  flushed as it finishes: ``{"kind": "episode", "mode", "time" (unix seconds), "seconds" (the
  mode's elapsed seconds, earlier parts' included)}`` plus the fields of its ``modes[mode].episodes``
  record. A seed the engine cut is ``{"kind": "error", "mode", "time", "seconds", "seed"}``, a mode's
  end ``{"kind": "mode_end", "mode", "time", "seconds", "episodes", "errors"}`` plus its ``search``
  and ``extra`` (its policy's statistics, as the summary has them), and the first line
  ``{"kind": "header", "v": 1, "identity": ..., ...}``: what decides the games (`eval_identity`:
  the policy, the checkpoint and driver by sha256, step and commit, the trained kinds, the modes,
  the seed set, the episode kind, each mode's env config, the search settings but the speed-only
  ``pool_ahead`` and ``chunk``, ``--search-skip-finished``, ``--compile``, the random policy's seed), plus the
  paths, the engine's source, ``num_envs`` and the argv. Every ``--checkpoint-every S`` seconds
  (default 600; 0: off) ``F.partial.json`` is replaced atomically by the report as it stands
  (``partial: true``): the finished modes' summaries and the running mode's over its finished
  episodes (``all``, ``run``, the search's and the driver's statistics so far, ``seconds``, and
  ``finished``, ``playing`` (envs), ``remaining`` (seeds)), no episode records; the end writes ``F``
  as before and removes it. ``F`` is the report of before, bit for bit (no new key).
  ``python/sts_train/eval_push.sh OUT DEST -- CMD`` copies the two files to the bucket every 600
  seconds while ``CMD`` (the eval) runs, and ``F`` at its end.
- **Resume** (``--resume F.episodes.ndjson``; ``auto``: the one next to ``--out``, or a fresh
  start when there is none) plays only the seeds of each mode without a record (an episode or an
  error), with ``min(--num-envs, remaining)`` envs, appends to ``--out``'s ndjson (a header line
  with ``resume``), and writes ``F`` over all of them: each mode's ``episodes`` in seed order (an
  uninterrupted run's are in the order they finished), the rates over all, ``seconds`` summed, the
  search's statistics merged by their calls (`merge_search_stats`) with the earlier parts' (the
  mode's ``mode_end`` line, else the old ``F.partial.json``'s, as of its last write), else the
  resumed part's alone and ``search_partial_resume: true`` in the mode (the driver split's counts
  likewise), and a top-level ``resume`` block (the file, the parts, the episodes carried over per
  mode, each part's engine source). It refuses a header whose identity differs (another
  checkpoint, env config, mode list, seed set, search setting...; the refusal names each differing
  key, down to the sub-keys of the search, env config and checkpoint records) and records of seeds outside the
  set (``--n`` may grow); a different engine source or checkpoint path with the same sha256 is
  noted on stderr. It refuses, too, a part recorded under other leaf-pass kernels than this run's (outside the
  identity; "The leaf passes' kernels" above: one evaluation, one kernel set; the refusal names the flags that
  continue it as recorded). **An evaluation started before 2026-11-06** (the DECK_SELECT top-m and its patches, retired since:
  "Policies" above) recorded ``macro_top_m``, ``macro_complete``, ``macro_act_expanded`` and ``macro_top_fixed`` in its
  search identity; `search_identity` drops them where they were inert (no out-of-combat kind searched, or a top-m of 0,
  which expanded every option already: such a header matches a resume today), and keeps them otherwise, so a lookahead
  evaluation that searched the DECK_SELECT roots with a top-m is refused a resume (its games are another search's; the
  refusal says so: start afresh). ``--export-episodes`` holds this part's episodes. **The caveat:** the resumed
  seeds play in a smaller batch, so batched inference's near-tie rounding may flip decisions an
  uninterrupted run would have made (the drift the project accepts across env counts:
  notes/operations.md "Greedy episodes depend on the batch"); the seed-paired comparison is
  unaffected, and a seed recorded before the stop is the uninterrupted run's.
- **The play journal** (`sts_train.play_journal`; `critic_rows`' default ``--resume auto``, 2026-11-13): `play_decisions`' play
  (`critic_rows`' and the value report's loop, not `run_episodes`') recorded step by step and resumed by replaying the
  recorded actions through the engine, so the games in flight go on where they stopped, in the same envs (no smaller
  batch: the caveat above does not apply). It shares this module's identity and refusal (`eval_identity`,
  `identity_differs`) and its episode file (`EvalCheckpoint`: a line per finished game). This command's own play keeps
  the checkpoints above: finished episodes, the games in flight played again.
"""

from __future__ import annotations

import argparse
import contextlib
import hashlib
import json
import math
import os
import sys
import time
from collections import Counter
from dataclasses import asdict, dataclass, field, fields
from typing import Callable, TextIO

import numpy as np

import sts_env
from sts_env import VecEnv, layout, rollout

from . import character as characters
from . import rewards, source, stats

# Masters of the three evaluation seed sets ("val_seed", "test_see", "val2seed": module docs "Seeds"). Never change
# them: results on a set are only comparable while its seeds stay the same.
SEED_MASTERS = {"val": 0x76616C5F73656564, "test": 0x746573745F736565,
                "val2": 0x76616C3273656564}  # (2026-12-15: the confirming read of a final pick, spent by being read)

# Masters of the training seed sets: the games a training stage plays and saves, never an evaluation's (no name of
# `SEED_MASTERS`; an evaluation tool's --seeds lists those alone). A stage plays a range of its set's games, first ..
# first + n - 1 (`training_seeds`), and checks it disjoint from the other sets (sts_train.pi.selfplay). fastgen's saved sets
# (`fastgen.SETS`, the combat round's ``wobj1`` among them) and the dumps' (`distill_dump.SETS`) have registries of their own.
TRAINING_SEED_MASTERS = {
    "wmac1": 0x776D616373656564,  # ("wmacseed": the fresh lineage's macro rounds, stage 1's self-play: each round its own range)
    # the old lineage's macro rounds (policy iteration rounds 1-3: the seed sets pi<R>r<k>, k 0..63, which the archived kit's
    # pi<R>_selfplay_rows.py wrote into SEED_MASTERS at run time; docs/research/2026-11-20-macro-chapter-kit)
    **{f"pi{r}r{k}": base + k for r, base in ((1, 0x7069315F72000000), (2, 0x7069325F72000000), (3, 0x7069335F72000000))
       for k in range(64)},
}
assert not set(TRAINING_SEED_MASTERS) & set(SEED_MASTERS)
# The ranges `training_seed_scope` opens: name -> its first game (`seed_set` reads it)
_SCOPED_FIRST: dict[str, int] = {}

DEFAULT_ENV_CONFIG = {"sts": {"sampler": "act1_starter_weak"}}

# A CAMPFIRE option's ``options.content_id`` (the encoding's E_camp codes, schema 1.8): its name in
# the exam block's campfire counts.
CAMPFIRE_OPTIONS = {1: "rest", 2: "smith", 3: "lift", 4: "toke", 5: "dig", 6: "recall"}

Policy = Callable[[dict, int], np.ndarray]


def seed_set(name: str, n: int) -> np.ndarray:
    """The first ``n`` seeds of evaluation set ``name`` (``val``, ``val2`` or ``test``), as uint64; inside `training_seed_scope`, its
    training set's ``n`` games from the scope's first."""
    if name not in SEED_MASTERS:
        raise ValueError(f"unknown seed set {name!r} (have: {sorted(SEED_MASTERS)})")
    if name in _SCOPED_FIRST:
        return training_seeds(name, n, _SCOPED_FIRST[name])
    return np.asarray(sts_env.eval_seeds(SEED_MASTERS[name], n), dtype=np.uint64)


def training_seeds(name: str, games: int, first: int = 0) -> np.ndarray:
    """Games ``first .. first + games - 1`` of training set ``name`` (`TRAINING_SEED_MASTERS`), as uint64."""
    if name not in TRAINING_SEED_MASTERS:
        raise ValueError(f"unknown training seed set {name!r} (have: {sorted(TRAINING_SEED_MASTERS)[:4]} ...)")
    if first < 0 or games < 0:
        raise ValueError(f"games {first} .. {first + games - 1} of {name}: need first >= 0 and games >= 0")
    return np.asarray(sts_env.eval_seeds(TRAINING_SEED_MASTERS[name], games, first), dtype=np.uint64)


@contextlib.contextmanager
def training_seed_scope(name: str, first: int = 0):
    """Within it, training set ``name`` is a name of `SEED_MASTERS` too and ``seed_set(name, n)`` is its games ``first ..
    first + n - 1``: so a tool that takes its --seeds from `SEED_MASTERS` and plays ``seed_set(name, n)`` (critic_rows:
    sts_train.pi.selfplay's stage 1) plays a training set's range, with the set's name and master in its records. Both are
    restored on the way out. The one stand-in for a training-set flag of such a tool (critic_rows takes no first game): a
    trace set made in the scope records ``seeds.first`` 0 and its games' ``seed_index`` from ``first`` (their index in the
    range), so its caller sets ``seeds.first`` afterwards (sts_train.pi.selfplay's module docs "Output")."""
    if name not in TRAINING_SEED_MASTERS:
        raise ValueError(f"unknown training seed set {name!r}")
    if name in SEED_MASTERS:
        raise ValueError(f"training set {name} is open already (training_seed_scope does not nest)")
    SEED_MASTERS[name] = TRAINING_SEED_MASTERS[name]
    _SCOPED_FIRST[name] = int(first)
    try:
        yield training_seeds
    finally:
        SEED_MASTERS.pop(name, None)
        _SCOPED_FIRST.pop(name, None)


@dataclass
class EpisodeResult:
    seed: int
    encounter_id: int
    win: bool
    hp_end: int
    start_hp: int
    turns: int
    decisions: int
    outcome: int
    ascension: int = 0
    scenario: int = 0  # the scenario file's row + 1 (the file sampler; 0 otherwise)
    death: bool = False
    capped: bool = False  # cut by the turn or decision cap (a combat the policy did not finish)
    stalled: bool = False  # ended by the env's no-forward-progress rule (a loss: hp_end 0)
    floor: int = 0  # ep_stats.floor: the floor reached (act episodes)
    room_kind: int = 0  # scalars.room_kind of the episode's last observation (where it ended)
    kind_n: dict[int, int] = field(default_factory=dict)  # agent decisions per decision kind
    kind_entropy: dict[int, float] = field(default_factory=dict)  # the policy's summed entropy per kind
    # The Act-2 exam (schema 1.12): its encounter (ep_stats.exam_encounter_id: the vocab id + 1,
    # 0 = not reached), the HP and max HP carried into it, the boss wins of the episode
    # (events.boss_won), the elite wins before the exam, the agent's campfire choices by name.
    exam_encounter_id: int = 0
    exam_hp: int = 0
    exam_max_hp: int = 0
    boss_won: int = 0
    elites_act: int = 0
    campfire: dict[str, int] = field(default_factory=dict)
    # Run episodes (schema 1.13; zeros and empty on an older schema): the act at the end
    # (ep_stats.act), where the episode started (ep_stats.start_act, start_floor), its last
    # fight's encounter (ep_stats.last_encounter_id: the vocab id + 1, 0 before any; at a death,
    # the fight that killed), and per act (the act of the decision the step left; keys are acts):
    # elites and bosses won, the campfire choices by name, and the HP and max HP at the first
    # decision of each act the episode crossed into (after the heal between acts).
    act: int = 0
    start_act: int = 0
    start_floor: int = 0
    last_encounter_id: int = 0
    elites_by_act: dict[int, int] = field(default_factory=dict)
    bosses_by_act: dict[int, int] = field(default_factory=dict)
    campfire_by_act: dict[int, dict[str, int]] = field(default_factory=dict)
    hp_into_act: dict[int, tuple[int, int]] = field(default_factory=dict)
    # The final act (schema 1.16; False and empty on an older schema or with it off): whether the
    # episode played it (scalars.final_act), killed the Heart (ep_stats.heart_killed: VICTORY in
    # Act 4's TrueVictoryRoom), and the keys it held by its end (scalars ruby_key, emerald_key,
    # sapphire_key at its decisions; a key is never lost), by name, 0 or 1.
    final_act: bool = False
    heart_killed: bool = False
    keys: dict[str, int] = field(default_factory=dict)
    # Game-sense tallies (run episodes; eval only, from what the env already exports): the gold
    # held at the episode's end (the last decision's ``scalars.gold`` plus the final step's
    # ``events.gold_delta``; the report reads it at a DEATH), per act the shop rooms entered
    # (``scalars.room_kind`` SHOP, once per floor) and, for each elite fight started
    # (``room_kind`` ELITE, once per floor, at the room's first decision), its HP and max HP.
    gold_end: int = 0
    shops_by_act: dict[int, int] = field(default_factory=dict)
    elite_entries: dict[int, list[tuple[int, int]]] = field(default_factory=dict)
    # The missed free kill (`free_kill_summary`; None unless the env config has ``free_kill`` on):
    # ``n_combats`` (every combat the episode entered), ``combats`` (one record per combat with a
    # free kill available: ``act``, ``room``, ``avail`` decisions, ``misses``, ``end_turn_misses``,
    # ``hp_after`` and ``turns_after``, the HP lost and the turns ended from its first miss to its
    # end, both 0 without a miss) and ``examples`` (the first miss of each combat, described).
    free_kill: dict | None = None


# The episode kinds an env config can play (`episode_of_config`) and the summaries know.
EPISODES = ("combat", "act", "run")

# The final act's keys (schema 1.16's `scalars` columns ``<name>_key``), in the top panel's order.
KEYS = ("ruby", "emerald", "sapphire")


def run_decision_cap_of(config: dict) -> int:
    """The env's run decision cap for the character ``config`` plays: `sts_env.run_decision_cap` of its ``"sts":
    {"character"}`` (`sts_train.character.of_config`; the Ironclad's, `sts_env.RUN_DECISION_CAP`, where it names none).
    What a run episode that names no ``decision_cap`` plays under by the env's own parser, per character since 2026-12-15
    (the Silent's her own, higher; the numbers live in ``crates/sts-env/src/sts/mod.rs``'s ``run_decision_cap`` alone): the one rule `ppo.with_run_cap`,
    `with_eval_cap` and `run_step_budget` read."""
    return int(sts_env.run_decision_cap(characters.of_config(config) or characters.IRONCLAD))


def run_turn_cap_of(config: dict) -> int:
    """The env's run turn cap for the character ``config`` plays: `sts_env.run_turn_cap` of its ``"sts": {"character"}``
    (the Ironclad's, `sts_env.RUN_TURN_CAP`, 30, where it names none). What a run episode that names no ``turn_cap`` plays
    its combats under by the env's own parser, per character since 2026-12-15 (the Silent's her own, higher: the number
    lives in ``crates/sts-env/src/sts/mod.rs``'s ``run_turn_cap`` alone): what `ppo.with_run_cap` writes into the configs a
    checkpoint records."""
    return int(sts_env.run_turn_cap(characters.of_config(config) or characters.IRONCLAD))


def run_step_budget(config: dict, per_env: int) -> int:
    """The agent steps an env may need for ``per_env`` episodes of ``config`` when they are run
    episodes (each at most its decision cap, ``decision_cap`` or its character's, `run_decision_cap_of`),
    else 0: `run_episodes` and `value_report` take the larger of this and their ``max_steps``."""
    if episode_of_config(config) != "run":
        return 0
    cap = int(config.get("decision_cap") or run_decision_cap_of(config))
    return per_env * (cap + 1) + 16


def random_policy(seed: int = 0) -> Policy:
    """Uniform over the legal actions of each env (numpy); its entropy is the log of the legal count."""
    rng = np.random.default_rng(seed)

    def act(ring: dict, slot: int) -> np.ndarray:
        mask = ring["mask"][slot]
        act.last_entropy = np.log(np.maximum((mask != 0).sum(-1), 1))  # type: ignore[attr-defined]
        return rollout.random_legal_actions(mask, rng)

    return act


def torch_policy(agent, tables: list[str], device, mode: str = "greedy", adv_kw: dict | None = None) -> Policy:
    """The agent's masked policy on ``device``: ``greedy`` (argmax) or ``sampled``; ``advantage`` and
    ``advantage_sampled`` (module docs "The advantage modes": ``adv_kw`` `adv_kw_of`'s settings, ignored by the other
    modes) act by `advantage_score`'s ``l / T + beta * A_c`` at the rows of its kinds, by the masked logits elsewhere
    (the argmax, or a sample), and add ``bind`` (the counts reset) and ``adv_stats()`` (`advantage_summary`)."""
    import torch

    from .models import entropy, masked_logits, sample

    if mode not in ("greedy", "sampled") + ADV_MODES:
        raise ValueError(f"mode must be greedy, sampled, advantage or advantage_sampled, not {mode!r}")
    names = list(dict.fromkeys(tables + ["mask"]))
    if mode in ADV_MODES:
        return _advantage_policy(agent, names, device, mode, adv_kw)

    @torch.no_grad()
    def act(ring: dict, slot: int) -> np.ndarray:
        obs = {k: torch.from_numpy(ring[k][slot]).to(device, non_blocking=True) for k in names}
        logits, _ = agent(obs)
        ml = masked_logits(logits, obs["mask"])
        a = ml.argmax(-1) if mode == "greedy" else sample(ml)
        act.last_entropy = entropy(ml, obs["mask"]).cpu().numpy()  # type: ignore[attr-defined]
        return a.to(torch.int32).cpu().numpy()

    return act


# The advantage modes (module docs "The advantage modes"): the acting score l / T + beta * A_c at the rows of the kinds.
ADV_MODES = ("advantage", "advantage_sampled")
DEFAULT_ADV_TEMP = 1.0


def check_adv_head(agent, what: str = "the advantage modes") -> None:
    """ValueError unless ``agent`` has the advantage head (``agent.a_head``; `encoding.model.TransformerAgent`'s
    ``forward(obs, adv=True)``)."""
    if getattr(agent, "a_head", None) is None:
        raise ValueError(f"{what} score options by the advantage head A(y, a), which this network does not have (a checkpoint "
                         "without --a-head 1: grow and fit one first, distill_train --refit 1 --a-head 1 --trainable a_head)")


def parse_adv_kinds(spec: str | None, schema=None, combat_ok: bool = False) -> frozenset[int]:
    """The decision-kind codes of an ``--adv-kinds`` value: ``search.parse_kinds``' grammar (a comma list of the
    schema's ``decision_kind`` names, ``-KIND`` removing one) with ``all`` (or None, or empty) the out-of-combat kinds a
    search roots (`search.MACRO_KINDS` but `search.NEVER_SEARCHED`'s MATCH_GAME): the head is fitted at the search's macro
    roots alone; ``combat`` (or the combat kinds by name) is allowed only with ``combat_ok`` (a checkpoint whose head was
    fitted with the combat roots' targets: its ``a_combat`` 1). ValueError on an unknown name, MATCH_GAME, an in-combat kind
    without ``combat_ok``, or an empty set."""
    from .search import MACRO_KINDS, NEVER_SEARCHED, parse_kinds

    schema = schema or _schema()
    names = schema.enums["decision_kind"]
    macro = [k for k in MACRO_KINDS if k in names and k not in NEVER_SEARCHED]
    text = "all" if spec is None or not str(spec).strip() else str(spec)
    codes = parse_kinds(",".join(",".join(macro) if part.strip() == "all" else part for part in text.split(",")), schema)
    off = [names[c] for c in sorted(codes) if names[c] not in macro]
    never = [k for k in off if k in NEVER_SEARCHED]
    if never:
        raise ValueError(f"--adv-kinds names {','.join(never)}, which the search never roots (search.NEVER_SEARCHED): the head "
                         "has no targets there")
    if off and not combat_ok:
        raise ValueError(f"--adv-kinds names the in-combat kinds {','.join(off)}: this checkpoint's advantage head was fitted at the "
                         "out-of-combat search roots alone (distill_train's --a-combat 0), so the modes score those")
    if not codes:
        raise ValueError(f"--adv-kinds {spec!r} names no decision kind")
    return codes


def adv_kw_of(args: dict, temp: float | None = None, beta: float | None = None, kinds: str | None = None, schema=None) -> dict:
    """The advantage modes' settings (module docs "The advantage modes") from a run's arguments: ``temp`` T (default: the
    run's ``--search-macro-act-temp`` when recorded, the temperature its search acts by at the out-of-combat roots, else
    `DEFAULT_ADV_TEMP`), ``beta`` (default: the run's ``--search-macro-beta``, else its ``--search-beta``, else 10: the
    scale its search acts by at the out-of-combat roots, `search_kw_of`'s rule) and ``kinds`` (`parse_adv_kinds`; the
    names in code order). ValueError on T not finite and > 0, beta not finite and >= 0, or a bad kind list."""
    if temp is None:
        temp = args.get("search_macro_act_temp")
    t = DEFAULT_ADV_TEMP if temp is None else float(temp)
    if not (math.isfinite(t) and t > 0):
        raise ValueError(f"--adv-temp is T in l / T + beta * A: need it finite and > 0, not {temp}")
    if beta is None:
        beta = args.get("search_macro_beta")
        if beta is None:
            beta = args.get("search_beta")
        beta = 10.0 if beta is None else beta
    b = float(beta)
    if not (math.isfinite(b) and b >= 0):
        raise ValueError(f"--adv-beta is beta in l / T + beta * A: need it finite and >= 0, not {beta}")
    schema = schema or _schema()
    return {"temp": t, "beta": b, "kinds": train_kind_names(parse_adv_kinds(kinds, schema, combat_ok=bool(args.get("a_combat"))), schema)}


def advantage_score(logits, adv, mask, kind, codes, temp: float, beta: float):
    """The advantage modes' acting scores ``[B, A]`` and the rows they score (bool ``[B]``): at a row whose decision kind
    ``kind [B]`` is among ``codes`` (a long tensor on the device), ``l / temp + beta * A_c`` at the legal actions (``l``
    the masked logits, ``A_c`` = `models.center_adv` of the head's ``adv``: centred by the current policy over the legal
    actions) and `models.NEG` elsewhere; at every other row the masked logits. With ``beta`` 0 and ``temp`` 1 the scores
    are the masked logits bit for bit."""
    import torch

    from .models import NEG, center_adv, masked_logits

    ml = masked_logits(logits, mask)
    rows = torch.isin(kind.long(), codes)
    sc = (ml / temp + beta * center_adv(adv.float(), logits, mask)).masked_fill(mask == 0, NEG)
    return torch.where(rows[:, None], sc, ml), rows


def _advantage_policy(agent, names: list[str], device, mode: str, adv_kw: dict | None) -> Policy:
    """`torch_policy`'s advantage modes (its docs; module docs "The advantage modes")."""
    import torch

    from .models import entropy, masked_logits, sample

    check_adv_head(agent)
    if adv_kw is None:
        raise ValueError(f"mode {mode!r} needs its settings (adv_kw: eval.adv_kw_of)")
    schema = _schema()
    # (the kinds were checked against the checkpoint by `adv_kw_of`, the combat kinds under its a_combat: here names to codes alone)
    codes = np.asarray(sorted(parse_adv_kinds(",".join(adv_kw["kinds"]), schema, combat_ok=True)), dtype=np.int64)
    temp, beta = float(adv_kw["temp"]), float(adv_kw["beta"])
    state = {"col": schema.col("scalars", "decision_kind"), "rows": 0, "differs": 0}
    codes_t = torch.as_tensor(codes, device=device)

    def bind(env, ring) -> None:
        state.update(col=env.schema().col("scalars", "decision_kind"), rows=0, differs=0)

    @torch.no_grad()
    def act(ring: dict, slot: int) -> np.ndarray:
        obs = {k: torch.from_numpy(ring[k][slot]).to(device, non_blocking=True) for k in names}
        kind = obs["scalars"][:, state["col"]]
        # (A read at the scored rows alone: the option head computes it there alone, `TransformerAgent.forward`'s adv_rows)
        logits, _, adv = agent(obs, adv=True, adv_rows=torch.isin(kind.long(), codes_t))
        score, rows = advantage_score(logits, adv, obs["mask"], kind, codes_t, temp, beta)
        top = score.argmax(-1)
        a = top if mode == "advantage" else sample(score)
        act.last_entropy = entropy(score, obs["mask"]).cpu().numpy()  # type: ignore[attr-defined]
        moved = (top != masked_logits(logits, obs["mask"]).argmax(-1)) & rows
        n_rows, n_moved = torch.stack([rows.sum(), moved.sum()]).tolist()
        state["rows"] += int(n_rows)
        state["differs"] += int(n_moved)
        return a.to(torch.int32).cpu().numpy()

    def adv_stats() -> dict:
        return {**adv_kw, "rows": state["rows"], "argmax_differs": state["differs"]}

    act.bind = bind  # type: ignore[attr-defined]
    act.adv_stats = adv_stats  # type: ignore[attr-defined]
    return act


def advantage_summary(policy: Policy) -> dict:
    """``{"extra": {"advantage": ...}}`` for a policy of the advantage modes (`torch_policy`; module docs "The advantage
    modes"): its settings (``temp``, ``beta``, ``kinds``), ``rows`` (the rows it scored: a decision of the kinds) and
    ``argmax_differs`` (those where the score's argmax is not the masked logits'), over the episodes played since its
    last bind; ``{}`` for any other policy."""
    stats = getattr(policy, "adv_stats", None)
    return {} if stats is None else {"extra": {"advantage": stats()}}


# The driver split's trained kinds by default (module docs "The driver split"; the CCR design's D3).
DEFAULT_TRAIN_KINDS = "CARD_REWARD"
POLICY_MODES = ("greedy", "sampled", "lookahead", "lookahead_sampled") + ADV_MODES


def parse_train_kinds(spec: str | None, schema=None) -> frozenset[int]:
    """The decision-kind codes of a ``--train-kinds`` value (None: `DEFAULT_TRAIN_KINDS`): a comma list of the
    schema's ``decision_kind`` names, no aliases. Raises ValueError on an unknown name or an empty list."""
    names = (schema or _schema()).enums["decision_kind"]
    out = set()
    for part in (DEFAULT_TRAIN_KINDS if spec is None else spec).split(","):
        part = part.strip()
        if not part:
            continue
        if part not in names:
            raise ValueError(f"unknown decision kind {part!r} in --train-kinds (have {list(names)})")
        out.add(names.index(part))
    if not out:
        raise ValueError("--train-kinds names no decision kind")
    return frozenset(out)


def train_kind_names(codes, schema=None) -> list[str]:
    """The names of decision-kind codes, in code order."""
    names = (schema or _schema()).enums["decision_kind"]
    return [names[c] for c in sorted(int(c) for c in codes)]


def train_kinds_refusal(search_kinds, train_kinds, schema=None) -> str | None:
    """Why the driver's search may not run beside the drafter (module docs "The driver split"): its kinds (a
    ``--search-kinds`` value; None, every kind but MATCH_GAME, as `search.Lookahead` reads it; or a set of codes, without
    MATCH_GAME's as `Lookahead` reads them: `search.searchable`) name a trained kind, whose rows the search would root.
    None when they name none."""
    from .search import parse_kinds, searchable

    schema = schema or _schema()
    if search_kinds is None or isinstance(search_kinds, str):
        try:
            searched = parse_kinds(search_kinds, schema)
        except ValueError as e:  # an unknown kind name: the search would refuse it too
            return str(e)
        said = "every kind but MATCH_GAME" if search_kinds is None else search_kinds
    else:
        searched = searchable(search_kinds, schema.enums["decision_kind"])
        said = ",".join(train_kind_names(searched, schema))
    both = searched & frozenset(int(c) for c in train_kinds)
    if not both:
        return None
    return (f"the search's kinds ({said}) name the trained kinds {','.join(train_kind_names(both, schema))}, which the "
            "drafter plays: pass --search-kinds combat (or a list without them)")


def observation_tables(agent) -> list[str]:
    """The observation tables ``agent`` reads (the transformer's ``tables``, the MLP's featurizer's), as `build_agent`
    returns them; ValueError for an agent that names neither (pass its tables explicitly: `policy_for`'s
    ``driver_tables``)."""
    for t in (getattr(agent, "tables", None), getattr(getattr(agent, "feat", None), "tables", None)):
        if isinstance(t, (list, tuple)):
            return list(t)
    raise ValueError(f"{type(agent).__name__} names no observation tables (no tables, no feat.tables): pass them explicitly")


def composite_policy(driver, driver_tables: list[str], drafter, drafter_tables: list[str], device, mode: str, train_kinds,
                     search_kw: dict | None = None) -> Policy:
    """The driver split (module docs "The driver split"): ``driver`` plays every row as ``mode`` says (its search
    under the lookahead modes, `search.search_policy` with ``search_kw``; its masked logits under ``greedy``/
    ``sampled``), except the rows whose ``scalars.decision_kind`` is in ``train_kinds`` (codes), where ``drafter``
    acts by its masked logits (the argmax under ``greedy``/``lookahead``, a sample under the sampled modes). Under the
    lookahead modes the trained rows join the search's skip mask (OR-ed with the caller's ``skip``: the policy takes
    one, as the search's does), and search kinds that name a trained kind raise ValueError. The drafter's forward runs
    on the whole batch at a step with a trained row. ``last_entropy`` is the driver's policy's, the drafter's at the
    trained rows (each as its mode computes it); ``driver_stats()`` counts the trained rows and those where the
    driver's own choice was another action (`driver_summary`); ``bind`` and ``search_stats`` are the driver's
    policy's."""
    import torch

    from .models import entropy, masked_logits, sample

    if mode not in POLICY_MODES:
        raise ValueError(f"mode must be one of {POLICY_MODES}, not {mode!r}")
    if mode in ADV_MODES:
        raise ValueError(f"mode {mode!r} (the advantage head's score) does not play beside a driver (--driver-ckpt) for now")
    codes = np.asarray(sorted(int(c) for c in train_kinds), dtype=np.int64)
    if not len(codes):
        raise ValueError("the driver split needs a trained kind")
    searching = mode.startswith("lookahead")
    if searching:
        from .search import search_policy

        kw = search_kw or {}
        why = train_kinds_refusal(kw.get("kinds"), codes)
        if why is not None:
            raise ValueError(why)
        base = search_policy(driver, driver_tables, device, mode, **kw)
    else:
        base = torch_policy(driver, driver_tables, device, mode)
    names = list(dict.fromkeys(list(drafter_tables) + ["mask"]))
    argmax = mode in ("greedy", "lookahead")
    state = {"col": _schema().col("scalars", "decision_kind"), "trained": 0, "differs": 0}

    def bind(env, ring) -> None:
        state.update(col=env.schema().col("scalars", "decision_kind"), trained=0, differs=0)
        if hasattr(base, "bind"):
            base.bind(env, ring)  # type: ignore[attr-defined]

    @torch.no_grad()
    def act(ring: dict, slot: int, skip: np.ndarray | None = None) -> np.ndarray:
        trained = np.isin(ring["scalars"][slot][:, state["col"]], codes)
        if not searching:
            a = base(ring, slot)
        elif skip is None and not trained.any():
            a = base(ring, slot)  # no row to keep from the search: the plain mode's call
        else:
            # The trained rows go in the search's skip mask: belt and braces, since with the refusal above a trained
            # kind is never in the search's kinds, so `_improve_gen` would not root its rows anyway (and
            # `skipped_finished` counts only rows the search would have rooted: the finished envs').
            a = base(ring, slot, skip=trained if skip is None else trained | np.asarray(skip, dtype=bool))  # type: ignore[call-arg]
        ent = base.last_entropy  # type: ignore[attr-defined]
        if trained.any():
            obs = {k: torch.from_numpy(ring[k][slot]).to(device, non_blocking=True) for k in names}
            logits, _ = drafter(obs)
            ml = masked_logits(logits, obs["mask"])
            d = (ml.argmax(-1) if argmax else sample(ml)).to(torch.int32).cpu().numpy()
            if searching:  # the entropy as the search's policy computes it at an unsearched row (its score is ml)
                p = torch.softmax(ml, -1)
                e = -(p * torch.log(p.clamp_min(1e-12))).masked_fill(obs["mask"] == 0, 0.0).sum(-1)
            else:
                e = entropy(ml, obs["mask"])
            a, ent = np.array(a, copy=True), np.array(ent, copy=True)
            state["trained"] += int(trained.sum())
            state["differs"] += int((a[trained] != d[trained]).sum())
            a[trained] = d[trained]
            ent[trained] = e.cpu().numpy()[trained]
        act.last_entropy = ent  # type: ignore[attr-defined]
        return a

    def driver_stats() -> dict:
        return {"train_kinds": train_kind_names(codes), "trained_rows": state["trained"], "drafter_differs": state["differs"]}

    act.bind = bind  # type: ignore[attr-defined]
    act.driver_stats = driver_stats  # type: ignore[attr-defined]
    if searching:
        act.search_stats = base.search_stats  # type: ignore[attr-defined]
        act.takes_skip = True  # type: ignore[attr-defined]
    return act


def driver_summary(policy: Policy, driver: dict | None = None) -> dict:
    """``{"extra": ...}`` for a policy of the driver split (`composite_policy`; module docs): ``driver`` (the caller's
    record of the driver checkpoint, when given), ``train_kinds`` (the names), ``trained_rows`` and
    ``drafter_differs`` over the episodes played since the policy's last bind; ``{}`` for any other policy."""
    stats = getattr(policy, "driver_stats", None)
    if stats is None:
        return {}
    return {"extra": {**({"driver": driver} if driver is not None else {}), **stats()}}


# The free-kill export's words (`scalars` 53-59, schemas 1.17-1.18): three packed PLAY-slot words,
# the flags, the three packed exempt words (`sts_env.layout.free_kill_mask`); the definitions are
# the trainer's penalty's (`rewards.free_kill_misses`, `rewards.free_kill_exempted`).
FREE_KILL_COLUMNS = rewards.FREE_KILL_COLUMNS
free_kill_on = rewards.free_kill_on


def _fk_vector(words, flags: int, exempt=None) -> np.ndarray:
    ex = [0, 0, 0] if exempt is None else list(np.asarray(exempt, dtype=np.int64)[:3])
    return np.asarray([*np.asarray(words, dtype=np.int64)[:3], int(flags), *ex], dtype=np.int64)


def free_kill_miss(words: np.ndarray, flags: int, action: int, exempt: np.ndarray | None = None) -> bool | None:
    """At a decision whose free-kill set (``words``, the three packed words) is non-empty: whether
    ``action`` misses it (a card play outside the set that ``exempt``, the three packed exempt words
    of the counter relics, does not exempt, or END TURN without the exemption bit), or None for a
    potion action or anything else, which never counts. `rewards.free_kill_misses`, the definition
    the trainer's penalty shares."""
    if action != layout.END_TURN and not layout.PLAY_BASE <= action < layout.USE_POTION_BASE:
        return None
    return bool(rewards.free_kill_misses(_fk_vector(words, flags, exempt), np.int64(action)))


def free_kill_exempt(words: np.ndarray, flags: int, action: int, exempt: np.ndarray | None = None) -> bool:
    """Whether ``action`` would miss the free kill but for the counter relics' exemption
    (`rewards.free_kill_exempted`)."""
    return bool(rewards.free_kill_exempted(_fk_vector(words, flags, exempt), np.int64(action)))


def _card_label(cards: np.ndarray, ccol: tuple[int, int], h: int) -> str:
    cid, up = int(cards[h, ccol[0]]), int(cards[h, ccol[1]])
    name = sts_env.vocab_names()["card"][cid - 1] if cid > 0 else "?"
    return name + ("" if up == 0 else "+" if up == 1 else f"+{up}")


def free_kill_example(obs: dict, i: int, cols: dict, words: np.ndarray, flags: int, action: int) -> str:
    """A missed free kill described from env ``i``'s observation ``obs`` (one ring slot): the act,
    floor, room and monsters (HP), the set's plays and the action taken instead."""
    sc, cards, mons = obs["scalars"][i], obs["cards"][i], obs["monsters"][i]
    names = sts_env.vocab_names()["monster"]
    ccol = (cols["card_id"], cols["upgrades"])

    def target(t: int | None) -> str:
        if t is None:
            return ""
        mid = int(mons[t, cols["monster_id"]])
        return f" -> {names[mid - 1] if mid > 0 else '?'}"

    def play(a: int) -> str:
        if a == layout.END_TURN:
            return "END TURN"
        if not layout.PLAY_BASE <= a < layout.USE_POTION_BASE:
            return f"action {a}"
        k = a - layout.PLAY_BASE
        t = k % layout.TARGETS_PER_SOURCE
        return _card_label(cards, ccol, k // layout.TARGETS_PER_SOURCE) + target(None if t == 0 else t - 1)

    m = layout.free_kill_mask(words)
    in_set = [play(int(a)) for a in np.flatnonzero(m)]
    alive = [f"{names[int(r[cols['monster_id']]) - 1]} {int(r[cols['mhp']])} hp"
             + (f" {int(r[cols['mblock']])} block" if int(r[cols["mblock"]]) else "")
             for r in mons if int(r[cols["monster_id"]]) > 0]
    exempt = " (END TURN exempt)" if flags & layout.FREE_KILL_END_TURN_EXEMPT else ""
    return (f"act {int(sc[cols['act']])} floor {int(sc[cols['floor']])} {room_name(int(sc[cols['room']]))} turn "
            f"{int(sc[cols['turn']])}, {', '.join(alive)}, HP {int(sc[cols['hp']])}: set {{{', '.join(in_set)}}}{exempt}; "
            f"played {play(action)}")


def run_episodes(
    env_config: dict,
    seeds: np.ndarray,
    policy: Policy,
    num_envs: int = 256,
    num_threads: int | None = None,
    export: TextIO | None = None,
    export_n: int = 0,
    max_steps: int = 200_000,
    errors: list[int] | None = None,
    progress_every: float = 60.0,
    skip_finished: bool = False,
    on_result: Callable[[int, EpisodeResult | None], None] | None = None,
    on_tick: Callable[[dict, set, list], None] | None = None,
    stop: Callable[[], bool] | None = None,
) -> tuple[dict[int, EpisodeResult], list[int]]:
    """Plays one episode per seed; returns ``(results by seed, missing seeds)`` (module docs). A
    seed whose episode ended in ENGINE_ERROR is among the missing ones and is appended to
    ``errors`` when a list is given. ``on_result(seed, result)`` is called as each wanted seed
    finishes (``None`` for one the engine cut), and ``on_tick(results, cut, finished_env)`` after
    every step (the checkpoints, `EvalCheckpoint`); neither changes a game. ``skip_finished`` (``--search-skip-finished``; module docs
    "The finished envs' search") hands a policy that takes a skip mask (``takes_skip``:
    `search.search_policy`) the envs whose seeds are done at every call; any other policy plays as
    without it. Every ``progress_every`` seconds (0: never) a line on stderr
    says how many episodes are done, how many envs still play, the step and the elapsed time, and
    the longest running game (its seed, act, floor, room kind and agent decisions so far, from the
    live scalars and the env's seed queue: ``ep_stats`` is written at an episode's end alone), so a
    game looping toward the decision cap is visible within minutes. ``stop()`` (a caller that wants decisions, not
    whole games: `export_numpy.sample_kinds`) is asked before every step; once it returns True the games still playing
    are abandoned, their seeds among the missing ones (not cut, not in ``errors``)."""
    seeds = np.asarray(seeds, dtype=np.uint64)
    n = max(1, min(num_envs, len(seeds)))
    config = dict(env_config)
    config.setdefault("illegal", "flag")
    # A run episode may take its decision cap's steps (its character's by default, `run_decision_cap_of`):
    # enough steps for each env's queue of them.
    max_steps = max(max_steps, run_step_budget(config, -(-len(seeds) // n)))
    env = VecEnv(n, num_threads, seed=0, config=config)
    s = env.schema()
    col = s.col
    wanted = {int(x) for x in seeds}
    names = {c.name for c in s["ep_stats"].columns}
    # Schema 1.13's columns (the run episodes), absent from older schemas.
    col_start_act = col("ep_stats", "start_act") if "start_act" in names else None
    col_start_floor = col("ep_stats", "start_floor") if "start_floor" in names else None
    col_last_enc = col("ep_stats", "last_encounter_id") if "last_encounter_id" in names else None
    col_end_act = col("ep_stats", "act")
    col_hp_s, col_max_hp_s = col("scalars", "hp"), col("scalars", "max_hp")
    col_asc = col("ep_stats", "ascension") if "ascension" in names else None
    col_scen = col("ep_stats", "scenario") if "scenario" in names else None
    col_floor, col_kind, col_room = col("ep_stats", "floor"), col("scalars", "decision_kind"), col("scalars", "room_kind")
    n_kinds = s.enum_sizes["decision_kind"]
    kind_n = np.zeros((n, n_kinds), dtype=np.int64)  # agent decisions per kind in the running episode
    kind_ent = np.zeros((n, n_kinds), dtype=np.float64)
    # The exam's statistics (schema 1.12; zeros on an older schema): per running episode, the
    # boss and pre-exam elite wins and the campfire choices.
    col_exam = col("ep_stats", "exam_encounter_id") if "exam_encounter_id" in names else None
    col_exam_hp = col("ep_stats", "exam_hp") if col_exam is not None else None
    col_exam_max = col("ep_stats", "exam_max_hp") if col_exam is not None else None
    col_act, col_boss, col_elite = col("scalars", "act"), col("events", "boss_won"), col("events", "elite_won")
    # The final act (schema 1.16): the flag and the three keys at each decision, kept per episode.
    scalar_names = {c.name for c in s["scalars"].columns}
    col_keys = [col("scalars", f"{k}_key") for k in KEYS] if "ruby_key" in scalar_names else None
    col_final = col("scalars", "final_act") if "final_act" in scalar_names else None
    col_heart = col("ep_stats", "heart_killed") if "heart_killed" in names else None
    keys_held = np.zeros((n, len(KEYS)), dtype=bool)
    final_seen = np.zeros(n, dtype=bool)
    # Game-sense tallies (run episodes): the gold held now (a decision's, then the steps' gold
    # deltas, so the last value at a done step is the gold at the episode's end), and per running
    # episode the last floor a shop and an elite room was counted on (floors rise through an
    # episode; a room's later decisions, its MAP decision included, show its room kind again),
    # the shops entered and the elite fights started per act.
    col_gold, col_floor_s, col_gold_delta = col("scalars", "gold"), col("scalars", "floor"), col("events", "gold_delta")
    code_room_shop, code_room_elite = s.code("room_symbol", "SHOP"), s.code("room_symbol", "ELITE")
    gold_now = np.zeros(n, dtype=np.int64)
    shop_floor = np.full(n, -1, dtype=np.int64)
    elite_floor = np.full(n, -1, dtype=np.int64)
    shops_act: list[dict[int, int]] = [{} for _ in range(n)]
    elite_in: list[dict[int, list[tuple[int, int]]]] = [{} for _ in range(n)]
    boss_n = np.zeros(n, dtype=np.int64)
    elite_n = np.zeros(n, dtype=np.int64)
    camp: list[dict[str, int]] = [{} for _ in range(n)]
    # Per act (run episodes): elites and bosses won, campfire choices, HP into each act crossed.
    elites_act: list[dict[int, int]] = [{} for _ in range(n)]
    bosses_act: list[dict[int, int]] = [{} for _ in range(n)]
    camp_act: list[dict[int, dict[str, int]]] = [{} for _ in range(n)]
    hp_into: list[dict[int, tuple[int, int]]] = [{} for _ in range(n)]
    # The missed free kill (`free_kill_summary`; eval only): per env the combat open now (a dict
    # from its first COMBAT_TURN decision to the step that wins, escapes or ends the episode) and
    # the episode's records.
    fk_on = free_kill_on(config) and all(c in scalar_names for c in FREE_KILL_COLUMNS)
    if fk_on:
        col_fk = col("scalars", FREE_KILL_COLUMNS[0])
        assert [col("scalars", c) for c in FREE_KILL_COLUMNS] == list(range(col_fk, col_fk + len(FREE_KILL_COLUMNS)))
        code_turn = s.code("decision_kind", "COMBAT_TURN")
        col_hp_lost, col_turns_ended = col("events", "hp_lost"), col("events", "turns_ended")
        col_won, col_escaped = col("events", "combat_won"), col("events", "escaped")
        fk_cols = {"card_id": col("cards", "card_id"), "upgrades": col("cards", "upgrades"),
                   "monster_id": col("monsters", "monster_id"), "mhp": col("monsters", "hp"),
                   "mblock": col("monsters", "block"), "act": col_act,
                   "floor": col("scalars", "floor"), "room": col_room, "turn": col("scalars", "turn"), "hp": col_hp_s}
    fk_cur: list[dict | None] = [None] * n
    fk_ep: list[dict] = [{"n_combats": 0, "combats": [], "examples": []} for _ in range(n)]
    code_camp_kind = s.code("decision_kind", "CAMPFIRE")
    code_camp_option = s.code("option_kind", "CAMPFIRE")
    ocol_kind, ocol_content = col("options", "kind"), col("options", "content_id")
    n_option_rows = s["options"].shape[0]
    code_death = s.code("outcome", "DEATH")
    codes_cap = (s.code("outcome", "TURN_CAP"), s.code("outcome", "DECISION_CAP"))
    code_stall = s.code("outcome", "STALLED")
    code_engine = s.code("error_code", "ENGINE_ERROR")
    cut: set[int] = set()  # wanted seeds whose episode the engine cut (ENGINE_ERROR)
    per_env: list[set[int]] = []
    for i in range(n):
        mine = seeds[i::n]
        env.set_seed_queue(i, mine)
        per_env.append({int(x) for x in mine})
    T = 2
    ring = env.alloc_ring(T)
    env.reset(0)
    bind = getattr(policy, "bind", None)
    if bind is not None:  # a policy that searches on the env's pool (`search.search_policy`)
        bind(env, ring)
    results: dict[int, EpisodeResult] = {}
    actions: list[list[int]] = [[] for _ in range(n)]
    finished_env = [len(p) == 0 for p in per_env]
    skip_on = skip_finished and getattr(policy, "takes_skip", False)
    exported = 0
    t_start = last_progress = time.monotonic()
    for step in range(max_steps):
        if all(finished_env) or (stop is not None and stop()):
            break
        si, so = step % T, (step + 1) % T
        if skip_on:  # the finished envs play unwanted games: no search for them (module docs)
            a = np.ascontiguousarray(policy(ring, si, skip=np.array(finished_env, dtype=bool)), dtype=np.int32)
        else:
            a = np.ascontiguousarray(policy(ring, si), dtype=np.int32)
        kinds = ring["scalars"][si][:, col_kind].astype(np.int64).clip(0, n_kinds - 1)
        rooms = ring["scalars"][si][:, col_room].copy()
        ent = getattr(policy, "last_entropy", None)
        np.add.at(kind_n, (np.arange(n), kinds), 1)
        if ent is not None:
            np.add.at(kind_ent, (np.arange(n), kinds), np.asarray(ent, dtype=np.float64))
        pre_act = ring["scalars"][si][:, col_act].copy()  # the act each env decided in (2: the exam)
        sc = ring["scalars"][si]
        gold_now[:] = sc[:, col_gold]
        floor_now = sc[:, col_floor_s].astype(np.int64)
        # A shop or an elite room's first decision (a new floor): a shop entered, an elite fight
        # started with the HP and max HP it starts with.
        for i in np.nonzero((rooms == code_room_shop) & (floor_now != shop_floor))[0]:
            shop_floor[i] = floor_now[i]
            shops_act[i][int(pre_act[i])] = shops_act[i].get(int(pre_act[i]), 0) + 1
        for i in np.nonzero((rooms == code_room_elite) & (floor_now != elite_floor))[0]:
            elite_floor[i] = floor_now[i]
            elite_in[i].setdefault(int(pre_act[i]), []).append((int(sc[i, col_hp_s]), int(sc[i, col_max_hp_s])))
        if col_keys is not None:
            keys_held |= ring["scalars"][si][:, col_keys] != 0
            final_seen |= ring["scalars"][si][:, col_final] != 0
        # The campfire option each env at a CAMPFIRE decision chose (its CHOOSE_OPTION row's).
        for i in np.nonzero(kinds == code_camp_kind)[0]:
            row = int(a[i]) - layout.CHOOSE_OPTION_BASE
            if 0 <= row < n_option_rows:
                opt = ring["options"][si][i, row]
                if int(opt[ocol_kind]) == code_camp_option:
                    name = CAMPFIRE_OPTIONS.get(int(opt[ocol_content]), "other")
                    camp[i][name] = camp[i].get(name, 0) + 1
                    by = camp_act[i].setdefault(int(pre_act[i]), {})
                    by[name] = by.get(name, 0) + 1
        if fk_on:
            turn_now = kinds == code_turn
            for i in np.nonzero(turn_now)[0]:
                if fk_cur[i] is None:  # a combat's first COMBAT_TURN decision
                    fk_cur[i] = {"act": int(pre_act[i]), "room": room_name(int(rooms[i])), "avail": 0, "misses": 0,
                                 "end_turn_misses": 0, "hp_after": 0, "turns_after": 0, "exempted": 0}
                words = sc[i, col_fk:col_fk + 3].astype(np.int64)
                if not words.any():
                    continue
                c = fk_cur[i]
                c["avail"] += 1
                flags, ai = int(sc[i, col_fk + 3]), int(a[i])
                exempt = sc[i, col_fk + 4:col_fk + 7].astype(np.int64)
                c["exempted"] += free_kill_exempt(words, flags, ai, exempt)
                if free_kill_miss(words, flags, ai, exempt):
                    if c["misses"] == 0:
                        c["missed"] = True
                        if len(fk_ep[i]["examples"]) < 3:
                            fk_ep[i]["examples"].append(free_kill_example({k: ring[k][si] for k in ("scalars", "cards", "monsters")},
                                                                          i, fk_cols, words, flags, ai))
                    c["misses"] += 1
                    c["end_turn_misses"] += ai == layout.END_TURN
        env.step(a, so)
        if fk_on:
            ev, ended = ring["events"][so], rollout.done(ring)[so]
            for i in range(n):
                c = fk_cur[i]
                if c is None:
                    continue
                if c.get("missed"):  # from the first miss's step on
                    c["hp_after"] += int(ev[i, col_hp_lost])
                    c["turns_after"] += int(ev[i, col_turns_ended])
                if ev[i, col_won] or ev[i, col_escaped] or ended[i]:
                    fk_ep[i]["n_combats"] += 1
                    if c["avail"]:
                        c.pop("missed", None)
                        fk_ep[i]["combats"].append(c)
                    fk_cur[i] = None
        gold_now += ring["events"][so][:, col_gold_delta]
        boss_n += ring["events"][so][:, col_boss]
        elite_n += np.where(pre_act == 2, 0, ring["events"][so][:, col_elite])
        for i in np.nonzero(ring["events"][so][:, col_elite])[0]:
            k = int(pre_act[i])
            elites_act[i][k] = elites_act[i].get(k, 0) + int(ring["events"][so][i, col_elite])
        for i in np.nonzero(ring["events"][so][:, col_boss])[0]:
            k = int(pre_act[i])
            bosses_act[i][k] = bosses_act[i].get(k, 0) + int(ring["events"][so][i, col_boss])
        post_act = ring["scalars"][so][:, col_act]
        # A step that crossed into the next act (a run's act end; the exam's crossing too): the HP
        # and max HP at the new act's first decision, after the heal between acts.
        for i in np.nonzero((post_act > pre_act) & (pre_act > 0) & ~rollout.done(ring)[so])[0]:
            hp_into[i][int(post_act[i])] = (int(ring["scalars"][so][i, col_hp_s]), int(ring["scalars"][so][i, col_max_hp_s]))
        for i in range(n):
            actions[i].append(int(a[i]))
        done = rollout.done(ring)[so]
        err = ring["error_code"][so]
        bad = np.nonzero((err != 0) & (err != code_engine))[0]
        if len(bad):  # an illegal action: the policy's bug, not the engine's
            raise RuntimeError(f"illegal actions (env error codes {err[bad]}) at envs {bad}")
        for i in np.nonzero(done)[0]:
            st = ring["ep_stats"][so, i]
            seed = int(rollout.episode_seeds(st, s))
            if seed in wanted and seed not in results and seed not in cut and err[i] == code_engine:
                cut.add(seed)  # no result: missing, and counted (module docs)
                per_env[i].discard(seed)
                if on_result is not None:
                    on_result(seed, None)
            elif seed in wanted and seed not in results and seed not in cut:
                results[seed] = EpisodeResult(
                    seed=seed,
                    encounter_id=int(st[col("ep_stats", "encounter_id")]),
                    win=bool(st[col("ep_stats", "win")]),
                    hp_end=int(st[col("ep_stats", "hp")]),
                    start_hp=int(st[col("ep_stats", "start_hp")]),
                    turns=int(st[col("ep_stats", "turns")]),
                    decisions=int(st[col("ep_stats", "decisions")]),
                    outcome=int(st[col("ep_stats", "outcome")]),
                    ascension=0 if col_asc is None else int(st[col_asc]),
                    scenario=0 if col_scen is None else int(st[col_scen]),
                    death=int(st[col("ep_stats", "outcome")]) == code_death,
                    capped=int(st[col("ep_stats", "outcome")]) in codes_cap,
                    stalled=int(st[col("ep_stats", "outcome")]) == code_stall,
                    floor=int(st[col_floor]),
                    room_kind=int(rooms[i]),
                    kind_n={int(k): int(kind_n[i, k]) for k in np.flatnonzero(kind_n[i])},
                    kind_entropy={int(k): float(kind_ent[i, k]) for k in np.flatnonzero(kind_n[i])},
                    exam_encounter_id=0 if col_exam is None else int(st[col_exam]),
                    exam_hp=0 if col_exam_hp is None else int(st[col_exam_hp]),
                    exam_max_hp=0 if col_exam_max is None else int(st[col_exam_max]),
                    boss_won=int(boss_n[i]),
                    elites_act=int(elite_n[i]),
                    campfire=dict(camp[i]),
                    act=int(st[col_end_act]),
                    start_act=0 if col_start_act is None else int(st[col_start_act]),
                    start_floor=0 if col_start_floor is None else int(st[col_start_floor]),
                    last_encounter_id=0 if col_last_enc is None else int(st[col_last_enc]),
                    elites_by_act=dict(elites_act[i]),
                    bosses_by_act=dict(bosses_act[i]),
                    campfire_by_act={k: dict(v) for k, v in camp_act[i].items()},
                    hp_into_act=dict(hp_into[i]),
                    final_act=bool(final_seen[i]),
                    heart_killed=col_heart is not None and bool(st[col_heart]),
                    keys={k: int(keys_held[i, j]) for j, k in enumerate(KEYS)} if final_seen[i] else {},
                    gold_end=int(gold_now[i]),
                    shops_by_act=dict(shops_act[i]),
                    elite_entries={k: list(v) for k, v in elite_in[i].items()},
                    free_kill=fk_ep[i] if fk_on else None,
                )
                per_env[i].discard(seed)
                if on_result is not None:
                    on_result(seed, results[seed])
                if export is not None and exported < export_n:
                    export.write(sts_env.export_episode(config, seed, actions[i]) + "\n")
                    exported += 1
            elif seed not in wanted and env.seed_queue_len(i) == 0:
                # A training seed after the queue ran out: nothing of env i is left to finish.
                finished_env[i] = True
            if not per_env[i]:
                finished_env[i] = True
            actions[i] = []
            kind_n[i] = 0
            kind_ent[i] = 0.0
            boss_n[i] = 0
            elite_n[i] = 0
            camp[i] = {}
            elites_act[i], bosses_act[i], camp_act[i], hp_into[i] = {}, {}, {}, {}
            keys_held[i] = False
            final_seen[i] = False
            shop_floor[i] = elite_floor[i] = -1
            shops_act[i], elite_in[i] = {}, {}
            fk_cur[i] = None
            fk_ep[i] = {"n_combats": 0, "combats": [], "examples": []}
        if on_tick is not None:
            on_tick(results, cut, finished_env)
        if progress_every > 0 and time.monotonic() - last_progress >= progress_every:
            last_progress = time.monotonic()
            playing = [i for i in range(n) if not finished_env[i]]
            line = (f"eval: {len(results)}/{len(wanted)} episodes done, {len(playing)} envs playing, step {step + 1}, "
                    f"{last_progress - t_start:.0f} s")
            if playing:
                # The running episode's decisions are its actions so far (reset at its end); its
                # seed is the one the env's queue handed out last; act, floor and room are live scalars.
                i = max(playing, key=lambda j: len(actions[j]))
                mine = seeds[i::n]
                k = len(mine) - env.seed_queue_len(i) - 1
                seed = int(mine[k]) if 0 <= k < len(mine) else "?"
                sc_i = ring["scalars"][so][i]
                line += (f"; the longest running: seed {seed} act {int(sc_i[col_act])} floor {int(sc_i[col_floor_s])} "
                         f"{room_name(int(sc_i[col_room]))} {len(actions[i])} decisions")
            print(line, file=sys.stderr, flush=True)
    else:
        raise RuntimeError(f"evaluation did not finish in {max_steps} steps")
    missing = sorted(wanted - set(results))
    if errors is not None:
        errors.extend(sorted(cut))
    return results, missing


def engine_source() -> dict:
    """``source.source_info()`` for the engine this process loaded: the tree's commit and dirty
    state, with ``dirty`` unknown when the loaded ``sts_env._native`` is older than the tree's
    engine sources (the process was not launched through ``uv run``). Take it at start-up."""
    return source.source_info(native=sts_env._native.__file__)


def write_replay(
    replay_dir: str,
    env_config: dict,
    policies: dict[str, tuple[Policy, int]],
    src: dict,
    num_envs: int = 256,
    num_threads: int | None = None,
    seeds: str = "val",
    extra: dict | None = None,
    skip_finished: bool = False,
) -> dict:
    """Writes ``replay_dir/<mode>.ndjson`` with the first ``n`` episodes of seed set ``seeds``
    under each ``policies[mode] = (policy, n)`` (``n`` = 0 skips the mode), and
    ``replay_dir/manifest.json`` (module docs; ``src`` is ``engine_source()``, taken at start-up).
    ``skip_finished`` is `run_episodes`'s. Returns the manifest."""
    os.makedirs(replay_dir, exist_ok=True)
    t_all = time.time()
    files = []
    for mode, (policy, n) in policies.items():
        if n <= 0:
            continue
        t0 = time.time()
        name = f"{mode}.ndjson"
        errors: list[int] = []
        with open(os.path.join(replay_dir, name), "w") as f:
            res, missing = run_episodes(env_config, seed_set(seeds, n), policy, num_envs, num_threads, export=f, export_n=n, errors=errors,
                                        skip_finished=skip_finished)
        # An episode that entered the Act-2 exam exports two lines (the act's, the exam's).
        with open(os.path.join(replay_dir, name)) as f:
            lines = sum(1 for ln in f if ln.strip())
        files.append({
            "file": name, "policy": mode, "seeds": seeds, "episodes": len(res), "lines": lines, "missing": len(missing),
            "errors": len(errors), "decisions": sum(r.decisions for r in res.values()), "seconds": round(time.time() - t0, 2),
        })
    manifest = {
        "v": 1,
        "commit": src.get("commit", "unknown"),
        "dirty": src.get("dirty"),
        "dirty_count": src.get("dirty_count"),
        "dirty_paths": src.get("dirty_paths", []),
        "engine_dirty_paths": src.get("engine_dirty_paths", []),
        "stale_native": src.get("stale_native"),
        "source_from": src.get("from"),
        "env_config": env_config,
        "files": files,
        "seconds": round(time.time() - t_all, 2),
        "written_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        **(extra or {}),
    }
    with open(os.path.join(replay_dir, "manifest.json"), "w") as f:
        json.dump(manifest, f, indent=1)
        f.write("\n")
    return manifest


def encounter_name(code: int) -> str:
    """The encounter's name for an ``ep_stats.encounter_id`` code (the vocab id + 1; 0 = none)."""
    return sts_env.vocab_names()["encounter"][code - 1] if code > 0 else "?"


def start_name(code: int) -> str:
    """An act or run episode's start for its ``ep_stats.encounter_id``: the start row's encounter
    (the episode's first fight), or ``Neow`` for a Neow start (0)."""
    return encounter_name(code) if code > 0 else "Neow"


def scenario_tags(path: str, rows: set[int]) -> dict[int, dict[str, str]]:
    """Tags of scenario-file rows (``ep_stats.scenario``: the row + 1, rows being the file's
    non-blank lines): ``room`` (monster, elite, boss), ``prov`` (how the log tool obtained the
    loadout) and ``perturbed`` (the tool changed the logged loadout)."""
    out: dict[int, dict[str, str]] = {}
    row = 0
    with open(path, encoding="utf-8") as f:
        for line in f:
            if not line.strip():
                continue
            row += 1
            if row in rows:
                d = json.loads(line)
                meta = d.get("meta") or {}
                out[row] = {
                    "room": str(d["spec"].get("room", "monster")),
                    "prov": str(meta.get("prov", meta.get("tag", "none"))),
                    "perturbed": "yes" if meta.get("perturb") else "no",
                }
                if len(out) == len(rows):
                    break
    return out


def tags_of(env_config: dict, results: dict[int, EpisodeResult]) -> dict[int, dict[str, str]] | None:
    """The scenario tags of the rows `results` played, when `env_config` draws from a scenario file."""
    sts = env_config.get("sts") or {}
    rows = {r.scenario for r in results.values() if r.scenario > 0}
    if sts.get("sampler") != "file" or not rows:
        return None
    return scenario_tags(str(sts["scenarios"]), rows)


def kind_name(code: int) -> str:
    """The decision kind's name for a ``scalars.decision_kind`` code (the schema's enum)."""
    names = _schema().enums["decision_kind"]
    return names[code] if 0 <= code < len(names) else str(code)


def room_name(code: int) -> str:
    """The room kind's name for a ``scalars.room_kind`` code (the ``room_symbol`` enum)."""
    names = _schema().enums["room_symbol"]
    return names[code] if 0 <= code < len(names) else str(code)


_SCHEMA = None


def _schema():
    global _SCHEMA
    if _SCHEMA is None:
        _SCHEMA = VecEnv(1, num_threads=1).schema()
    return _SCHEMA


def act_summary(rs: list[EpisodeResult]) -> dict:
    """The act block of `summarize`: the win (``ep_stats.win`` at ACT_END), the floors reached,
    HP at the end, deaths by the room kind of the last observation, and per decision kind the
    agent's decisions per episode and the policy's mean entropy per decision. ``death_rate``
    counts the game's deaths and the env's stall ends (the stall rule, its new-best count, the
    within-turn guard: outcome STALLED); ``cap_rate`` the turn-cap and decision-cap ends (whether
    a truncation or, under ``caps_lose`` and the revive fights' cap, a loss scored as a death);
    ``loss_rate`` all three, so a cap that costs a death shows up as a loss."""
    n = len(rs)
    k = sum(r.win for r in rs)
    lo, hi = stats.wilson(k, n)
    floors = [r.floor for r in rs]
    by_room: dict[str, int] = {}
    for r in rs:
        if r.death or r.stalled:
            by_room[room_name(r.room_kind)] = by_room.get(room_name(r.room_kind), 0) + 1
    kinds: dict[str, dict] = {}
    for code in sorted({c for r in rs for c in r.kind_n}):
        total = sum(r.kind_n.get(code, 0) for r in rs)
        ent = sum(r.kind_entropy.get(code, 0.0) for r in rs)
        kinds[kind_name(code)] = {"n": total / n if n else float("nan"), "entropy": ent / total if total else float("nan")}
    return {
        "n": n,
        "win_rate": k / n if n else float("nan"),
        "win_ci95": [lo, hi],
        "death_rate": sum(r.death or r.stalled for r in rs) / n if n else float("nan"),
        "cap_rate": sum(r.capped for r in rs) / n if n else float("nan"),
        "loss_rate": sum(r.death or r.stalled or r.capped for r in rs) / n if n else float("nan"),
        "floor": float(np.mean(floors)) if n else float("nan"),
        "floor_hist": {str(f): floors.count(f) for f in sorted(set(floors))},
        "hp_end": float(np.mean([r.hp_end for r in rs])) if n else float("nan"),
        "decisions": float(np.mean([r.decisions for r in rs])) if n else float("nan"),
        "deaths_by_room": dict(sorted(by_room.items())),
        "kinds": kinds,
    }


def exam_summary(rs: list[EpisodeResult]) -> dict:
    """The exam block of `summarize` (the Act-2 exam, schema 1.12; module docs): the act's win
    (the boss beaten during the episode: ``boss_won``) with its Wilson 95% interval; the share
    that reached the exam; the exam's pass rate (``ep_stats.win``: the exam won) among those,
    overall and per elite, each with its Wilson interval; the elites won per act before the
    exam; the shares of the exams cut by a cap or ended by the stall rule (overall and per elite:
    a loop the stall rule cannot see, such as Gremlin Leader's Rally, ends at the turn cap); the
    campfire choices per episode (``rest``, ``smith``, ... and ``rest_share``, rests
    among rests and upgrades); HP, max HP and their ratio into the exam (after the heal)."""
    n = len(rs)
    acts = sum(r.boss_won > 0 for r in rs)
    lo, hi = stats.wilson(acts, n)
    entered = [r for r in rs if r.exam_encounter_id > 0]
    passed = sum(r.win for r in entered)
    plo, phi = stats.wilson(passed, len(entered))
    by_elite: dict[str, list[EpisodeResult]] = {}
    for r in entered:
        by_elite.setdefault(encounter_name(r.exam_encounter_id), []).append(r)

    def rate(rr: list[EpisodeResult]) -> dict:
        k, m = sum(r.win for r in rr), len(rr)
        lo_, hi_ = stats.wilson(k, m)
        share = lambda f: sum(f(r) for r in rr) / m if m else float("nan")  # noqa: E731
        # How the exams not passed ended: a cap (the turn or decision cap) or the stall rule.
        return {"n": m, "pass_rate": k / m if m else float("nan"), "pass_ci95": [lo_, hi_],
                "cap_rate": share(lambda r: r.capped), "stall_rate": share(lambda r: r.stalled)}

    camp: dict[str, int] = {}
    for r in rs:
        for k, v in r.campfire.items():
            camp[k] = camp.get(k, 0) + v
    rests, smiths = camp.get("rest", 0), camp.get("smith", 0)
    mean = lambda xs: float(np.mean(xs)) if xs else float("nan")  # noqa: E731
    return {
        "n": n,
        "act_win_rate": acts / n if n else float("nan"),
        "act_win_ci95": [lo, hi],
        "reached": len(entered),
        "reach_rate": len(entered) / n if n else float("nan"),
        "pass_rate": passed / len(entered) if entered else float("nan"),
        "pass_ci95": [plo, phi],
        "cap_rate": rate(entered)["cap_rate"],
        "stall_rate": rate(entered)["stall_rate"],
        "by_elite": {k: rate(v) for k, v in sorted(by_elite.items())},
        "elites_per_act": mean([r.elites_act for r in rs]),
        "campfire": {k: v / n for k, v in sorted(camp.items())} if n else {},
        "rest_share": rests / (rests + smiths) if rests + smiths else float("nan"),
        "hp_into_exam": mean([r.exam_hp for r in entered]),
        "max_hp_into_exam": mean([r.exam_max_hp for r in entered]),
        "hp_frac_into_exam": mean([r.exam_hp / r.exam_max_hp for r in entered if r.exam_max_hp > 0]),
    }


def _mean(xs: list) -> float:
    return float(np.mean(xs)) if len(xs) else float("nan")


def _median(xs: list) -> float:
    return float(np.median(xs)) if len(xs) else float("nan")


def free_kill_summary(rs: list[EpisodeResult], examples: int = 12) -> dict | None:
    """The missed free kill (eval only; module docs), None unless the episodes played with the
    env's free-kill export on. A decision *has a free kill* when its free-kill set is non-empty (the
    rule on); a *miss* is the agent's card play outside the set there, or END TURN without the
    exemption (potion actions never count). Over the combats with a free kill (``combats``) and,
    the same way, ``by_act`` and ``by_room`` (the room kind at the combat's first decision):
    ``decisions`` (with a free kill), ``misses``, ``miss_rate`` (per such decision),
    ``combats_missed`` and ``combats_missed_share`` (of the combats with a free kill), ``hp_lost_after``
    and ``turns_after`` (means over the combats missed: the HP lost, ``events.hp_lost``, and the turns
    ended from the step of the first miss to the combat's end), ``same_turn_share`` (the combats missed
    that ended in the first miss's turn: a reordering, the free kill played after another card),
    ``end_turn_share`` (of the misses), ``exempted`` (card plays outside the set the counter relics
    exempt, schema 1.18: what would have been misses; not in ``misses``) and ``exempt_share``
    (exempted over misses plus exempted).
    Also ``combats_total`` (every combat entered), ``episodes`` and ``examples`` (the first misses)."""
    eps = [r for r in rs if r.free_kill is not None]
    if not eps:
        return None
    combats = [c for r in eps for c in r.free_kill["combats"]]
    share = lambda k, m: k / m if m else float("nan")  # noqa: E731

    def block(cs: list[dict]) -> dict:
        avail, misses = sum(c["avail"] for c in cs), sum(c["misses"] for c in cs)
        missed = [c for c in cs if c["misses"]]
        return {
            "combats": len(cs), "decisions": avail, "misses": misses, "miss_rate": share(misses, avail),
            "combats_missed": len(missed), "combats_missed_share": share(len(missed), len(cs)),
            "hp_lost_after": _mean([c["hp_after"] for c in missed]), "turns_after": _mean([c["turns_after"] for c in missed]),
            "same_turn_share": share(sum(c["turns_after"] == 0 for c in missed), len(missed)),
            "end_turn_share": share(sum(c["end_turn_misses"] for c in cs), misses),
            "exempted": (ex := sum(c.get("exempted", 0) for c in cs)),
            "exempt_share": share(ex, misses + ex),
        }

    return {
        "episodes": len(eps),
        "combats_total": sum(r.free_kill["n_combats"] for r in eps),
        **block(combats),
        "by_act": {str(a): block([c for c in combats if c["act"] == a]) for a in sorted({c["act"] for c in combats})},
        "by_room": {k: block([c for c in combats if c["room"] == k]) for k in sorted({c["room"] for c in combats})},
        "examples": [f"seed {r.seed}: {e}" for r in eps for e in r.free_kill["examples"]][:examples],
    }


def run_summary(rs: list[EpisodeResult]) -> dict:
    """The run block of `summarize` (run episodes, ``"sts": {"episode": "run"}``, schema 1.13):

    - ``win_rate`` (VICTORY: ``ep_stats.win``) with its Wilson 95% interval, ``death_rate`` (a
      death or a stall end: the stall rule, its new-best count, the within-turn guard),
      ``cap_rate`` (a turn-cap or decision-cap end, whether a truncation or, under ``caps_lose``
      and the revive fights' cap, a loss scored as a death), ``loss_rate`` (the three together, so
      a cap that costs a death shows up as a loss); the act reached at the end (``act``,
      ``act_hist``) and the floor reached (``floor``, ``floor_hist``);
    - per act ``k`` (``acts``): the episodes that played in it (started at or before it and
      reached it), the share of them that cleared it (went on to act ``k + 1``, or won) with its
      interval, and the share that died in it;
    - deaths (and stalls) by act, by the room kind of the last observation, by act and room
      (``"2/ELITE"``), and by the encounter of the episode's last fight
      (``ep_stats.last_encounter_id``);
    - per act: ``elites_per_act`` (elites won in act ``k``, over the episodes that cleared it,
      the humans' measure), ``elites_per_act_played`` (over every episode that played in it),
      ``campfire`` (the choices per episode that played in it, and ``rest_share``: rests among
      rests and smiths), ``hp_into`` (HP, max HP and their ratio at the act's first decision, after
      the heal between acts, over the episodes that crossed into it);
    - the game-sense measures (eval only; notes/design.md, the user's decisions on v4's open
      questions, item 6; each from what the env already exports, none reaches training):

      * ``gold_at_death``: the gold held at a DEATH (not a stall or a cap): ``n``, ``mean`` and
        ``median`` over the deaths, ``ge100`` and ``ge300`` (the shares that held at least 100 and
        300, the hoarding tail the mean hides), and the same per act of death in ``by_act``. The gold is the
        last decision's ``scalars.gold`` plus the final step's ``events.gold_delta`` (a Looter's
        theft in the death turn included).
      * ``shops``, per act: ``n`` (episodes that played it, as ``acts``), ``per_episode`` (shop
        rooms entered over them), ``any`` (the share that entered at least one), and
        ``per_episode_cleared`` over the episodes that cleared the act (a whole act's visits, the
        humans' measure, as ``elites_per_act``). A shop room is counted at its first decision
        (``scalars.room_kind`` SHOP on a new floor); a row start that begins past the act's start
        misses the rooms before it, so read the block on Neow starts.
      * ``elite_entry``, per act that saw an elite fight: ``n`` fights started (an elite room's
        first decision, ``room_kind`` ELITE on a new floor, the burning elite included; an
        elite lost or escaped counts, unlike ``elites_per_act``, which counts wins), ``episodes``
        with one, ``hp`` and ``max_hp`` at the fight's start (means over the fights), ``frac``
        (the mean of each fight's HP over max HP) and the fights started below 30% of max HP
        (``hp < 0.3 max``): ``below30``, their count, ``below30_share``, their share of the fights,
        and ``below30_per_episode``, their count over the episodes that played the act;

    - ``double_boss`` (the A20 episodes alone; the game's own victory needs both Act-3 bosses):
      the Act-3 boss fights met (a first boss won, or a death in an Act-3 boss room before one),
      the first boss won, and the second boss won (VICTORY) with its rate among the first's wins;
    - per start act (``starts_by_act``: the row's act, or 1 for a Neow start): ``n`` and the win
      rate; ``decisions`` per episode and per decision kind (as the act block's ``kinds``).

    **Heart runs** (any episode played the final act, schema 1.16; notes/design.md "Heart runs by
    default"): ``win_rate`` stays the env's VICTORY (``ep_stats.win``: either end), and the block
    adds ``heart_win_rate`` (the headline: the Heart killed, ``ep_stats.heart_killed``) and
    ``act3_win_rate`` (Act 3 beaten: a VICTORY in Act 3's VictoryRoom or a run that went on into
    Act 4), each with its Wilson interval, ``door_rate`` (the share that entered Act 4), and
    ``keys``: the share of the episodes that held each key by their end (``ruby``, ``emerald``,
    ``sapphire``) and all three (``all``). ``acts`` then holds Act 4 too (its clear rate is the
    Heart's kill rate among the runs that entered it), and A20's second Act-3 boss counts as won
    for a run that entered Act 4. Without the final act the block is today's, key for key."""
    n = len(rs)
    k = sum(r.win for r in rs)
    lo, hi = stats.wilson(k, n)
    share = lambda m, d: m / d if d else float("nan")  # noqa: E731
    dead = [r for r in rs if r.death or r.stalled]
    acts_seen = sorted({a for r in rs for a in range(max(r.start_act, 1), max(r.act, r.start_act, 1) + 1)})
    acts: dict[str, dict] = {}
    elites, elites_played, camp_out, hp_into, shops, elite_entry = {}, {}, {}, {}, {}, {}
    for a in acts_seen:
        played = [r for r in rs if max(r.start_act, 1) <= a <= r.act]
        cleared = [r for r in played if r.act > a or r.win]
        died = [r for r in played if r.act == a and (r.death or r.stalled)]
        clo, chi = stats.wilson(len(cleared), len(played))
        acts[str(a)] = {"n": len(played), "clear_rate": share(len(cleared), len(played)), "clear_ci95": [clo, chi],
                        "death_rate": share(len(died), len(played))}
        elites[str(a)] = _mean([r.elites_by_act.get(a, 0) for r in cleared])
        elites_played[str(a)] = _mean([r.elites_by_act.get(a, 0) for r in played])
        camp: dict[str, int] = {}
        for r in played:
            for name, v in r.campfire_by_act.get(a, {}).items():
                camp[name] = camp.get(name, 0) + v
        rests, smiths = camp.get("rest", 0), camp.get("smith", 0)
        camp_out[str(a)] = {**{name: v / len(played) for name, v in sorted(camp.items())},
                            "rest_share": share(rests, rests + smiths)}
        visits = [r.shops_by_act.get(a, 0) for r in played]
        shops[str(a)] = {"n": len(played), "per_episode": _mean(visits), "any": share(sum(v > 0 for v in visits), len(played)),
                         "per_episode_cleared": _mean([r.shops_by_act.get(a, 0) for r in cleared])}
        fights = [e for r in rs for e in r.elite_entries.get(a, [])]
        if fights:
            low = sum(10 * hp < 3 * m for hp, m in fights)
            elite_entry[str(a)] = {
                "n": len(fights), "episodes": sum(bool(r.elite_entries.get(a)) for r in rs),
                "hp": _mean([hp for hp, _ in fights]), "max_hp": _mean([m for _, m in fights]),
                "frac": _mean([hp / m for hp, m in fights if m > 0]), "below30": low, "below30_share": share(low, len(fights)),
                "below30_per_episode": share(low, len(played))}
        into = [r.hp_into_act[a] for r in played if a in r.hp_into_act]
        if into:
            hp_into[str(a)] = {"n": len(into), "hp": _mean([h for h, _ in into]), "max_hp": _mean([m for _, m in into]),
                               "frac": _mean([h / m for h, m in into if m > 0])}
    count = lambda keys: dict(sorted(Counter(keys).items()))  # noqa: E731
    deaths = [r for r in rs if r.death]  # DEATH alone: the gold a stall or a cap leaves is not "at death"
    gold_of = lambda rr: {  # noqa: E731
        "n": len(rr), "mean": _mean([r.gold_end for r in rr]), "median": _median([r.gold_end for r in rr]),
        "ge100": share(sum(r.gold_end >= 100 for r in rr), len(rr)), "ge300": share(sum(r.gold_end >= 300 for r in rr), len(rr))}
    by_act = {str(a): gold_of([r for r in deaths if r.act == a]) for a in sorted({r.act for r in deaths})}
    gold_at_death = {**gold_of(deaths), "by_act": by_act}
    a20 = [r for r in rs if r.ascension == 20]
    first = [r for r in a20 if r.bosses_by_act.get(3, 0) >= 1]
    boss3_dead = [r for r in a20 if r.act == 3 and r.bosses_by_act.get(3, 0) == 0 and (r.death or r.stalled)
                  and room_name(r.room_kind) == "BOSS"]
    second = [r for r in first if r.win or r.act >= 4]  # a heart run past both Act-3 bosses went on into Act 4
    starts: dict[str, list[EpisodeResult]] = {}
    for r in rs:
        starts.setdefault(str(max(r.start_act, 1)), []).append(r)
    kinds: dict[str, dict] = {}
    for code in sorted({c for r in rs for c in r.kind_n}):
        total = sum(r.kind_n.get(code, 0) for r in rs)
        ent = sum(r.kind_entropy.get(code, 0.0) for r in rs)
        kinds[kind_name(code)] = {"n": share(total, n), "entropy": share(ent, total)}
    floors = [r.floor for r in rs]
    heart: dict = {}
    if any(r.final_act for r in rs):  # heart runs: the Heart, Act 3 and the keys apart
        hearts = sum(r.heart_killed for r in rs)
        act3 = sum((r.win and r.act == 3) or r.act >= 4 for r in rs)
        door = sum(r.act >= 4 for r in rs)
        held = {key: sum(r.keys.get(key, 0) for r in rs) for key in KEYS}
        held["all"] = sum(all(r.keys.get(key, 0) for key in KEYS) for r in rs)
        heart = {
            "heart_win_rate": share(hearts, n),
            "heart_win_ci95": list(stats.wilson(hearts, n)),
            "act3_win_rate": share(act3, n),
            "act3_win_ci95": list(stats.wilson(act3, n)),
            "door_rate": share(door, n),
            "keys": {key: share(v, n) for key, v in held.items()},
        }
    return {
        "n": n,
        "win_rate": share(k, n),
        "win_ci95": [lo, hi],
        **heart,
        "death_rate": share(len(dead), n),
        "cap_rate": share(sum(r.capped for r in rs), n),
        "loss_rate": share(sum(r.death or r.stalled or r.capped for r in rs), n),
        "act": _mean([r.act for r in rs]),
        "act_hist": count(str(r.act) for r in rs),
        "floor": _mean(floors),
        "floor_hist": {str(f): floors.count(f) for f in sorted(set(floors))},
        "hp_end": _mean([r.hp_end for r in rs]),
        "acts": acts,
        "deaths_by_act": count(str(r.act) for r in dead),
        "deaths_by_room": count(room_name(r.room_kind) for r in dead),
        "deaths_by_act_room": count(f"{r.act}/{room_name(r.room_kind)}" for r in dead),
        "deaths_by_encounter": count(encounter_name(r.last_encounter_id) if r.last_encounter_id > 0 else "none" for r in dead),
        "elites_per_act": elites,
        "elites_per_act_played": elites_played,
        "campfire": camp_out,
        "hp_into": hp_into,
        "gold_at_death": gold_at_death,
        "shops": shops,
        "elite_entry": elite_entry,
        **({"free_kill": fk} if (fk := free_kill_summary(rs)) is not None else {}),
        "double_boss": {
            "n": len(a20),
            "boss3_fights": len(first) + len(boss3_dead),
            "first_won": len(first),
            "first_win_rate": share(len(first), len(first) + len(boss3_dead)),
            "second_won": len(second),
            "second_win_rate": share(len(second), len(first)),
        },
        "starts_by_act": {a: {"n": len(v), "win_rate": share(sum(r.win for r in v), len(v))} for a, v in sorted(starts.items())},
        "decisions": _mean([r.decisions for r in rs]),
        "kinds": kinds,
    }


def summarize(
    results: dict[int, EpisodeResult],
    missing: list[int] | None = None,
    tags: dict[int, dict[str, str]] | None = None,
    episode: str = "combat",
    errors: list[int] | None = None,
    exam: bool = False,
) -> dict:
    """Overall and per-encounter statistics (win rate with its Wilson 95% interval, HP), per
    ascension level when the episodes mix levels, per scenario tag when `tags` is given,
    (``episode="act"``) the act block of `act_summary`, and (``episode="run"``) the run block of
    `run_summary`; ``missing`` counts the seeds without a result, ``errors`` those of them the
    engine cut (`run_episodes`). In act and run episodes ``encounter_id`` is the start's
    (`start_name`), so the per-encounter groups are ``starts`` there, not ``encounters``."""
    if episode not in EPISODES:
        raise ValueError(f"episode must be one of {', '.join(EPISODES)}, not {episode!r}")
    groups: dict[str, list[EpisodeResult]] = {}
    plays_on = episode != "combat"
    name_of = start_name if plays_on else encounter_name
    for r in results.values():
        groups.setdefault(name_of(r.encounter_id), []).append(r)

    def one(rs: list[EpisodeResult]) -> dict:
        k, n = sum(r.win for r in rs), len(rs)
        lo, hi = stats.wilson(k, n)
        return {
            "n": n,
            "win_rate": k / n if n else float("nan"),
            "win_ci95": [lo, hi],
            "death_rate": sum(r.death for r in rs) / n if n else float("nan"),
            "cap_rate": sum(r.capped for r in rs) / n if n else float("nan"),
            "stall_rate": sum(r.stalled for r in rs) / n if n else float("nan"),
            "hp_end": float(np.mean([r.hp_end for r in rs])) if n else float("nan"),
            "hp_lost": float(np.mean([r.start_hp - r.hp_end for r in rs])) if n else float("nan"),
            "turns": float(np.mean([r.turns for r in rs])) if n else float("nan"),
        }

    out = {"all": one(list(results.values())), ("starts" if plays_on else "encounters"): {k: one(v) for k, v in sorted(groups.items())}}
    levels = sorted({r.ascension for r in results.values()})
    if len(levels) > 1:  # a mix of levels (the scenario files: A0 and A20)
        out["ascension"] = {str(a): one([r for r in results.values() if r.ascension == a]) for a in levels}
    if tags:  # per scenario tag (`scenario_tags`): room kind, provenance, perturbed or not
        out["tags"] = {}
        for name in sorted({k for t in tags.values() for k in t}):
            by: dict[str, list[EpisodeResult]] = {}
            for r in results.values():
                if r.scenario in tags:
                    by.setdefault(tags[r.scenario][name], []).append(r)
            out["tags"][name] = {value: one(rs) for value, rs in sorted(by.items())}
    if episode == "act":
        out["act"] = act_summary(list(results.values()))
        if exam:  # the Act-2 exam (`exam_of_config`)
            out["exam"] = exam_summary(list(results.values()))
    if episode == "run":
        out["run"] = run_summary(list(results.values()))
    fk = free_kill_summary(list(results.values()))
    if fk is not None:  # the missed free kill (eval only; module docs)
        out["free_kill"] = fk
    out["missing"] = len(missing or [])
    out["errors"] = len(errors or [])
    return out


def with_stall(
    config: dict, ckpt_config: dict | None, stall_turns: int | None, turn_stall_plays: int | None = None,
    caps_lose: bool | None = None, stall_best: bool | None = None, revive_turn_cap: int | None = None,
    invincible_turn_plays: int | None = None, turn_card_plays: int | None = None,
) -> dict:
    """`config` with the env's loss rules (module docs): the stall rule's ``stall_turns``, the
    within-turn guard's ``turn_stall_plays``, ``caps_lose``, ``stall_best`` and ``revive_turn_cap``,
    and with them the env's two play caps, ``invincible_turn_plays`` (after a spent Invincible) and
    ``turn_card_plays`` (the hard cap on a turn's cards): legality masks, no loss, which travel with a
    checkpoint as the loss rules do, each the value given when not None, else the
    config's own, else the checkpoint's config's (off when none sets it)."""
    out = dict(config)
    rules = (("stall_turns", stall_turns), ("turn_stall_plays", turn_stall_plays),
             ("caps_lose", None if caps_lose is None else bool(caps_lose)),
             ("stall_best", None if stall_best is None else bool(stall_best)), ("revive_turn_cap", revive_turn_cap),
             ("invincible_turn_plays", invincible_turn_plays), ("turn_card_plays", turn_card_plays))
    for key, given in rules:
        if given is not None:
            out[key] = given
        elif key not in out and ckpt_config and key in ckpt_config:
            out[key] = ckpt_config[key]
    return out


# The heart files of the current scenario build (track HL-SC; v5 the same names): the refusals name
# them.
HEART_FILES = "2020-10-11-v4's train_a20_act23_heart.jsonl and train_a20_act4.jsonl (val_*: their validation rows)"


def with_free_kill(config: dict, free_kill: int | None) -> dict:
    """``config`` with ``"sts": {"free_kill": ...}`` set by ``--free-kill`` (None: as it is). Only
    the observation's free-kill columns change with it (schema 1.17), which no encoding reads."""
    if free_kill is None or config.get("game", "sts") != "sts":
        return config
    return {**config, "sts": {**(config.get("sts") or {}), "free_kill": bool(free_kill)}}


def heart_file(config: dict) -> bool | None:
    """Whether an env config's row starts come from a heart file (track HL-ENG: the file sampler
    over rows that carry ``spec.final_act``, the keys held at the row's start; ``scenarios.py
    act-starts --final-act`` writes them): read from the file's first row, since the env refuses a
    file under the final act unless every row carries it. None when the config has no scenario
    file or it cannot be read here (the env judges it then)."""
    sts = config.get("sts") or {}
    if sts.get("sampler") != "file" or not sts.get("scenarios"):
        return None
    try:
        with open(sts["scenarios"]) as f:
            for line in f:
                if line.strip():
                    return "final_act" in (json.loads(line).get("spec") or {})
    except (OSError, ValueError):
        return None
    return None


def can_play_final_act(config: dict) -> bool:
    """Whether a heart run's checkpoint passes its final act on to this config (`with_final_act`):
    act or run episodes without the Act-2 exam (the env refuses the pair) whose every start can
    hold the keys: from Neow alone (``neow_fraction`` 1), or with row starts from a heart file
    (`heart_file`, track HEART-ROWS)."""
    if config.get("game", "sts") != "sts" or episode_of_config(config) == "combat":
        return False
    sts = config.get("sts") or {}
    if sts.get("exam") is not None:
        return False
    return float(sts.get("neow_fraction", 0.0) or 0.0) >= 1.0 or heart_file(config) is True


def with_final_act(config: dict, ckpt_config: dict | None, final_act: bool | None) -> dict:
    """`config` with the final act (``"sts": {"final_act": ...}``, schema 1.16; heart runs) as the
    loss rules of `with_stall` go: ``final_act`` when given (``--final-act``), else the config's own,
    else, with a checkpoint, the checkpoint's config's when it set the flag and `config` can play it
    (`can_play_final_act`: Neow starts, or row starts from a heart file), else off; without a
    checkpoint (``ckpt_config`` None: the random policy) the env's default where `config` can play
    it, else off. So a heart run's checkpoint plays heart runs on an ``--env-config`` that leaves
    the flag out and can hold the keys, a checkpoint from before heart runs plays as it trained, the
    random policy plays a heart file's rows with their keys, and a config with plain row starts
    plays without it unless asked (`check_heart_starts` then refuses a run config). The flag is
    written into an act or run config either way: the env's own default plays the final act there
    (track HEART-ROWS), and a checkpoint's config from before that default leaves the flag out for
    off. A combat or toy config is returned as it is."""
    if config.get("game", "sts") != "sts":
        return config
    sts = dict(config.get("sts") or {})
    if final_act is not None:
        sts["final_act"] = bool(final_act)
    elif "final_act" in sts:
        return config
    elif ckpt_config is None and episode_of_config(config) != "combat":
        sts["final_act"] = can_play_final_act(config)  # the env's default, where its starts can hold the keys
    elif ckpt_config and (ckpt_config.get("sts") or {}).get("final_act") and can_play_final_act(config):
        sts["final_act"] = True
    elif episode_of_config(config) != "combat":
        sts["final_act"] = False
    else:
        return config
    return {**config, "sts": sts}


# Parameters a checkpoint from before them lacks, whose initial values are the model that was
# trained: `beta_sib` (the sibling relation, 2026-10-02) starts at zero, and GLOBAL's no-progress
# count (schema 1.7) encodes 0 as the zero vector, so the model is unchanged wherever the count is 0
# (always, with the rule off).
LATE_KEYS = (".beta_sib", ".global__no_progress")
# `grow_state`: a macro-stack parameter (prefix) a checkpoint lacks starts as its combat-stack
# source (prefix): the critic `w` from `v` (`--stacks shared` and `two`), the trunk and the policy
# matrix (`two`); encoding draft 11's ROOM token's mixer from MAPNODE's (the token the grown model
# drops; `TransformerAgent.grow_rows` does its type row likewise). Checked in order; the first
# source the checkpoint has wins.
GROW_SOURCES = (("w.", "v."), ("trunk_m.", "trunk."), ("w_pi_m.", "w_pi."), ("encoder.mixer.ROOM.", "encoder.mixer.MAPNODE."))


def grow_state(agent, state: dict) -> tuple[dict, list[str]]:
    """`state` fitted to a larger `agent` of the same trunk (``--init-grow``): a table whose rows
    grew (the token types, a categorical table) keeps the checkpoint's rows in front and its
    initial values behind; a one-row value head is copied into every kind's head (an HL-Gauss head's M rows, ``--value-dist
    hlgauss``, into every kind's M); a shared policy
    matrix ``w_pi.weight [d, d]`` into every group's (``policy_heads="kind3"``: ``[3, d, d]``); the
    macro stack's parameters a checkpoint lacks start as the checkpoint's combat stack's
    (`GROW_SOURCES`: the critic ``w.*`` from ``v.*`` for ``stacks="shared"`` and ``"two"``, the
    trunk ``trunk_m.*`` from ``trunk.*`` and the policy matrix ``w_pi_m.*`` from ``w_pi.*`` for
    ``"two"``; each grown as its source is, if the heads grew too), so the grown model's routed
    logits and values are the checkpoint's at every row; a parameter the checkpoint lacks (a table
    of the out-of-combat tokens) keeps its initial value, except the ones the agent names in
    ``zero_on_grow()`` (draft 8's history keys: summands on a token the checkpoint has), which
    start at zero so the grown model computes the checkpoint's function; a grown table's new row
    the agent names in ``grow_rows()`` starts as a copy of the checkpoint's row it names (draft 11's
    ROOM type row from MAPNODE's).
    A state dict of before the switch (schema 2.0, encoder draft 16; `migrate_switch.pre_switch`: its
    ``featurizer.eff_src`` of draft 15's 15 columns) is refused first (RuntimeError, naming the migration): the
    rows grow by position here, and draft 16 put ORB at ``E_type``'s row 9, so only a migrated state dict
    (``E_type`` by type name) grows right (docs/research/2026-11-22-multichar/switch/README.md 3.4).
    Returns the grown state and the names it grew or added."""
    from .migrate_switch import pre_switch_refusal

    refusal = pre_switch_refusal(state, "the checkpoint")
    if refusal:
        raise RuntimeError(refusal)
    own = agent.state_dict()
    zero = set(agent.zero_on_grow()) if hasattr(agent, "zero_on_grow") else set()
    copies = agent.grow_rows() if hasattr(agent, "grow_rows") else {}
    out, grown = {}, []
    for name, mine in own.items():
        src = name
        theirs = state.get(name)
        if theirs is None:
            for prefix, base in GROW_SOURCES:  # the macro stack from the checkpoint's combat stack
                if name.startswith(prefix) and base + name[len(prefix):] in state:
                    src = base + name[len(prefix):]
                    theirs = state[src]
                    break
        tag = "" if src == name else f" (from {src})"
        if theirs is None:
            if name in zero:
                out[name] = mine.detach().clone().zero_()
                grown.append(name + " (new, zero)")
            else:
                grown.append(name + " (new)")
            continue
        if tuple(theirs.shape) == tuple(mine.shape):
            out[name] = theirs
            if tag:
                grown.append(name + tag)
            continue
        if name in ("w_pi.weight", "w_pi_m.weight") and theirs.dim() == 2 and mine.dim() == 3 and tuple(mine.shape[1:]) == tuple(theirs.shape):
            out[name] = theirs.to(mine.dtype)[None].expand_as(mine).clone()  # the shared matrix into every group's
            grown.append(f"{name}{tag} {tuple(theirs.shape)}->{tuple(mine.shape)}")
            continue
        if theirs.dim() != mine.dim() or tuple(theirs.shape[1:]) != tuple(mine.shape[1:]) or theirs.shape[0] > mine.shape[0]:
            raise RuntimeError(f"{name}: the checkpoint's {tuple(theirs.shape)} cannot grow into {tuple(mine.shape)}")
        new = mine.detach().clone()
        bins = getattr(getattr(agent, "value_dist", None), "bins", 1)  # --value-dist hlgauss: M logits per head
        if theirs.shape[0] == 1 and name.startswith(("v.", "w.")):
            new[:] = theirs.to(new.dtype)  # the shared value head into every kind's head
        elif bins > 1 and theirs.shape[0] == bins and name.startswith(("v.", "w.")) and mine.shape[0] % bins == 0:
            new.view(-1, bins, *new.shape[1:])[:] = theirs.to(new.dtype)  # the shared head's M logits into every kind's
        else:
            new[: theirs.shape[0]] = theirs.to(new.dtype)
        rows = {dst: src for dst, src in copies.get(name, {}).items() if dst >= theirs.shape[0] > src}
        for dst, src in rows.items():  # a new row from one of the checkpoint's (`grow_rows`)
            new[dst] = theirs[src].to(new.dtype)
        out[name] = new
        tag += "".join(f" (row {dst} from {src})" for dst, src in sorted(rows.items()))
        grown.append(f"{name}{tag} {tuple(theirs.shape)}->{tuple(mine.shape)}")
    extra = [k for k in state if k not in own]
    if extra:
        raise RuntimeError(f"the checkpoint has parameters the model lacks: {extra[:8]}")
    return out, grown


def encounter_table_note(agent, state: dict, path: str) -> str | None:
    """A line saying how a checkpoint's encounter table (encoding draft 11's ``featurizer.enc_monster``
    and ``enc_count``, persistent buffers: the model keeps the checkpoint's) differs from the one
    ``agent`` was built with (the env's static ``encounter_meta``), each side named all zero or
    filled; None when they are equal or either side has none (a lower draft, a draft-10 checkpoint
    grown into draft 11: the env's table then stands)."""
    import torch

    from .encoding.featurizer import ENCOUNTER_BUFFERS

    own = agent.state_dict()
    if not all(k in own and k in state for k in ENCOUNTER_BUFFERS):
        return None
    if all(torch.equal(state[k].cpu(), own[k].cpu()) for k in ENCOUNTER_BUFFERS):
        return None
    kind = lambda sd: "filled" if bool(sd[ENCOUNTER_BUFFERS[1]].any()) else "all zero"  # noqa: E731
    return (f"{path}: its encounter table (featurizer.enc_monster/enc_count, encoding draft 11) differs from the env's "
            f"encounter_meta: the checkpoint's is {kind(state)}, the env's {kind(own)}; the model keeps the checkpoint's")


def load_weights(agent, state: dict, path: str, grow: bool = False) -> list[str]:
    """Loads a checkpoint's `state` into `agent`; only `LATE_KEYS` may be missing, unless `grow`
    (`grow_state`). Says so (stderr) when the checkpoint's encounter table differs from the env's
    (`encounter_table_note`). Returns the names grown or added (empty without `grow`)."""
    note = encounter_table_note(agent, state, path)
    if note:
        print(note, file=sys.stderr, flush=True)
    grown: list[str] = []
    if grow:
        state, grown = grow_state(agent, state)
    keys = agent.load_state_dict(state, strict=False)
    odd = [k for k in keys.missing_keys if not k.endswith(LATE_KEYS) and not (grow and k + " (new)" in grown)]
    odd += list(keys.unexpected_keys)
    if odd:
        zero = set(agent.zero_on_grow()) if hasattr(agent, "zero_on_grow") else set()
        hint = ("; they are parameters a later schema adds to the same encoding (e.g. draft 11's Wing Boots columns, schema "
                "1.20, to a 1.19 checkpoint): --init-grow 1 starts them at zero") if not keys.unexpected_keys and set(odd) <= zero else ""
        raise RuntimeError(f"{path} does not fit the model its arguments name: {odd[:8]}{hint}")
    return grown


def load_checkpoint(path: str, device, s_off: bool = False, preview: bool = False):
    """``(agent, tables, env_config, ckpt)`` from a ``ppo.py`` checkpoint. A checkpoint trained with the S tokens (``--enc
    s=1``, the entity/action network's per-action previews: `encoding.featurizer`'s module docs "Draft 14") plays with a
    preview provider (module docs "The preview provider": eval.py's ``--preview 1``, `preview.preview_policy`; ``preview``
    says the caller is one), else in its S-less mode (``s_off``: no ``preview`` key, the per-action sets hold the action
    alone, the mode its S dropout trained; eval.py's ``--s-off 1``); a caller that asks for neither is refused (SystemExit),
    so no tool plays the S-less mode in silence. A checkpoint of before the switch (schema 1.x, encoder draft 15 and below:
    `migrate_switch.pre_switch`) is refused (SystemExit), naming the migration (the switch's README 3.4)."""
    import torch

    from .migrate_switch import pre_switch_refusal
    from .models import parse_encoding

    ckpt = torch.load(path, map_location=device, weights_only=False)
    refusal = pre_switch_refusal(ckpt, path)
    if refusal:
        raise SystemExit(refusal)
    if parse_encoding((ckpt.get("args") or {}).get("enc")).s and not (s_off or preview):
        raise SystemExit(f"{path} reads the S tokens (--enc s=1): play with S needs a preview provider (eval.py --preview 1, "
                         "the one of docs/research/2026-10-31-s-build-brief.md's stage 3); eval.py --s-off 1 plays its S-less mode "
                         "(no preview: the per-action sets hold the action alone, the mode its S dropout trained); the other tools "
                         "have neither")
    schema = sts_env.Schema(ckpt["schema_raw"])
    now = sts_env.VecEnv(1, num_threads=1).schema()
    if (ckpt.get("schema_hash"), ckpt.get("static_digest")) != (now.schema_hash, now.static_digest):
        # v1.x only appends (python/sts_env/tests/test_freeze.py), so a model reads what it knew;
        # still say so, since its inputs are built from the checkpoint's schema.
        print(
            f"eval: {path} was trained on schema {tuple(schema.version)} (hash {ckpt.get('schema_hash')}, "
            f"static {ckpt.get('static_digest')}); the env is {tuple(now.version)} (hash "
            f"{now.schema_hash}, static {now.static_digest})",
            file=sys.stderr,
        )
    from .models import build_agent

    agent, tables = build_agent(ckpt["args"], schema)
    agent = agent.to(device)
    load_weights(agent, ckpt["model"], path)
    agent.eval()
    # Evaluation episodes come from the run's evaluation config when it had one (the scenario
    # files: training rows for training, validation rows for evaluation), with its final act.
    # (A training config's key forfeit dropped: `without_key_forfeit`, an evaluation never forfeits.)
    cfg = without_key_forfeit(ckpt.get("eval_env_config") or ckpt.get("env_config", DEFAULT_ENV_CONFIG))
    return agent, tables, with_eval_cap(played_final_act(cfg)), ckpt


# `ppo.py --ema-decay D`: the averaged weights' checkpoints, `<run>/ema/<name>` beside every `<run>/<name>` (the same
# format; `args["ema_of"]` = D), so no glob of a run's own `ckpt_*.pt` matches them.
EMA_DIR = "ema"


def run_of(ckpt_dir: str) -> str:
    """The run a checkpoint directory holds: the directory's name, or ``<run>/ema`` for a run's averaged weights
    (``ppo.py --ema-decay``'s ``<run>/ema/``), so outputs named by the run (``critic_rows``, ``export_numpy``) and their
    bucket paths keep the run's own and stay apart from its raw weights'."""
    d = os.path.abspath(ckpt_dir)
    name = os.path.basename(d)
    return f"{os.path.basename(os.path.dirname(d))}/{EMA_DIR}" if name == EMA_DIR else name


def played_final_act(config: dict) -> dict:
    """A checkpoint's env config with the final act it played written in: an act or run config
    that leaves ``final_act`` out is from before the env's default turned on (track HEART-ROWS;
    ``ppo.py`` writes the flag into every act and run config since), so it played without the final
    act, which is written in as ``false``. Any other config is returned as it is."""
    if config.get("game", "sts") != "sts" or episode_of_config(config) == "combat" or "final_act" in (config.get("sts") or {}):
        return config
    return {**config, "sts": {**config["sts"], "final_act": False}}


def with_eval_cap(config: dict) -> dict:
    """A checkpoint's run config with a recorded ``decision_cap`` above the env's current run
    default for the character it plays (`run_decision_cap_of`: the config's ``"sts": {"character"}``, per character
    since 2026-12-15, so the Silent's recorded cap stays up to her own and the Ironclad's default is `sts_env.RUN_DECISION_CAP` as
    before) lowered to it. The cap is a backstop against loops, not a
    tuning of play (a capped run is a loss under ``caps_lose``, the trainer's default, which this
    evaluator follows from the config or the checkpoint), and ``ppo.py`` writes the default of its
    day into the configs a checkpoint records (`ppo.with_run_cap`), so a checkpoint from before the
    default fell (18,000 until 2026-10-12, 3,000 since: the user's decision after a Heart-fight
    loop cost an own-search evaluation hours) would otherwise replay with the old one. A recorded
    cap chosen deliberately above the default is indistinguishable from the old default and is
    lowered too; one below it is kept. A recorded ``turn_cap`` is left alone: no checkpoint ever
    recorded the old default (200 was the env's own until 2026-10-12 and never written in), so a
    recorded value is a deliberate choice, and one that records none plays under its character's
    (`run_turn_cap_of`: `RUN_TURN_CAP`, 30, for the Ironclad) by the parser's default. Says so once on stderr. Any other
    config is returned as it is.
    **The Silent's checkpoints of before her caps rose keep the caps they recorded** (the two rules above, unchanged:
    her online stage's cycles 1 and 2 trained and recorded ``decision_cap`` 6,400 and ``turn_cap`` 30, the Ironclad's,
    before the env's rules gave her more of each on 2026-12-15, `sts_env.run_decision_cap` and `sts_env.run_turn_cap`; a
    recorded decision cap below the character's reads as deliberate, a recorded turn cap is never touched): an
    evaluation of one of them by its own recorded config replays the games it trained on, cut at turn 30 and at 6,400
    steps, which is the faithful record and reads lower than the same network under her caps (5.19% of her cycle-1 games
    ended at turn 30, 2 of 80,000 at 6,400 steps); to read one under her caps, give the config (an ``--env-config`` that
    names them, or one that names none: the parser's rule). The kit's configs name the caps or none at every launch (the
    trainer's `rrc_flags` writes hers from the env's rule, its evaluation config, the dump's and the readout's name
    none), so a run relaunched from such a checkpoint records the new caps and no cycle inherits the old ones. Her
    stage-1 checkpoints record combat episodes' own ``turn_cap`` 30 a fight (every character's there): untouched.
    **A play across characters keeps the checkpoint's recorded cap** (``--character silent`` over an Ironclad
    checkpoint with no ``--env-config`` plays her under his recorded 3,000): this runs at the checkpoint's load, before
    a tool resolves the played character, and a recorded cap below the played character's reads as deliberate (the
    review of 2026-12-15; a character's own lineage never does this, and the kit's warm start across characters
    writes its config itself)."""
    if episode_of_config(config) != "run":
        return config
    cap = run_decision_cap_of(config)
    if int(config.get("decision_cap") or 0) <= cap:
        return config
    print(f"eval: the checkpoint's decision cap {config['decision_cap']} lowered to the env's {cap} (a loop's backstop; "
          "a capped run is a loss)", file=sys.stderr, flush=True)
    return {**config, "decision_cap": cap}


def policy_for(agent, tables, device, mode: str, search_kw: dict | None = None, driver=None, train_kinds=None,
               driver_tables: list[str] | None = None, adv_kw: dict | None = None, preview_kw: dict | None = None) -> Policy:
    """``greedy``/``sampled`` are the agent's own policy; ``lookahead``/``lookahead_sampled``
    search on the env's pool (`search.search_policy`, with `Lookahead`'s keyword arguments);
    ``advantage``/``advantage_sampled`` score by its advantage head (`torch_policy` with ``adv_kw``,
    `adv_kw_of`'s settings; module docs "The advantage modes"; ignored by the other modes). With a
    ``driver`` (a second agent; module docs "The driver split") the policy is `composite_policy`'s:
    the driver plays as ``mode`` says (``search_kw`` are its search's) except at the ``train_kinds``
    (codes; None: `DEFAULT_TRAIN_KINDS`), where ``agent``, the drafter, acts. The driver reads
    ``driver_tables`` (its `build_agent` tables; None: the ones it names, `observation_tables`).
    ``train_kinds`` or ``driver_tables`` without a driver raise ValueError. With ``preview_kw`` (module docs "The preview
    provider": `preview.preview_policy`'s keywords ``k``, ``max_plies`` and the optional ``picker``) a greedy or sampled mode
    is `preview.preview_policy`'s, the S tokens computed at every decision; a driver or another mode beside it raises
    ValueError."""
    if preview_kw is not None:
        if driver is not None or mode not in ("greedy", "sampled"):
            raise ValueError("the preview provider plays one network greedy or sampled: no driver, search or advantage mode")
        from .preview import preview_policy

        return preview_policy(agent, tables, device, mode, **preview_kw)
    if driver is not None:
        kinds = parse_train_kinds(None) if train_kinds is None else train_kinds
        d_tables = observation_tables(driver) if driver_tables is None else list(driver_tables)
        return composite_policy(driver, d_tables, agent, tables, device, mode, kinds, search_kw)
    if train_kinds is not None or driver_tables is not None:
        raise ValueError("train_kinds and driver_tables belong to the driver split: they need a driver")
    if mode.startswith("lookahead"):
        from .search import search_policy

        return search_policy(agent, tables, device, mode, **(search_kw or {}))
    return torch_policy(agent, tables, device, mode, adv_kw if mode in ADV_MODES else None)


def evaluate(
    agent, tables, env_config, seeds, device, modes=("greedy",), num_envs=256, num_threads=None, search_kw=None,
    episode: str = "combat", driver=None, train_kinds=None, adv_kw: dict | None = None,
):
    """Summaries per policy mode for a torch agent (called by ``ppo.py`` every K updates); a
    lookahead mode's summary also holds ``search``, the search's diagnostics per call
    (`search_summary`). With a ``driver`` (module docs "The driver split"; ``train_kinds`` the
    trained kinds' codes, None for `DEFAULT_TRAIN_KINDS`) ``agent`` is the drafter, the policies are
    `policy_for`'s composite ones, and each summary adds ``extra`` (`driver_summary`, without the
    ``driver`` record: the caller knows its driver). ``adv_kw`` (`adv_kw_of`) are the advantage modes'
    settings, whose summaries add ``extra.advantage`` (`advantage_summary`)."""
    out = {}
    for mode in modes:
        errors: list[int] = []
        policy = policy_for(agent, tables, device, mode, search_kw, driver=driver, train_kinds=train_kinds, adv_kw=adv_kw)
        res, missing = run_episodes(env_config, seeds, policy, num_envs, num_threads, errors=errors)
        out[mode] = summarize(res, missing, tags_of(env_config, res), episode, errors, exam_of_config(env_config))
        out[mode].update(search_summary(policy))
        out[mode].update(driver_summary(policy))
        out[mode].update(advantage_summary(policy))
    return out


def preview_summary(policy: Policy) -> dict:
    """`preview.preview_summary`: ``{"preview": stats, "extra": {"preview": settings}}`` for a `preview.preview_policy`
    (module docs "The preview provider"), ``{}`` for any other policy (imported here so numpy-only callers stay so)."""
    if getattr(policy, "preview_stats", None) is None:
        return {}
    from .preview import preview_summary as _summary

    return _summary(policy)


def search_summary(policy: Policy) -> dict:
    """``{"search": ...}`` for a policy that searches (`search.search_policy`): its diagnostics
    over the episodes just played, per call as ``ppo.py`` logs them under ``search/`` (with
    ``--search-kinds`` naming an out-of-combat kind, per decision kind under ``kind/<name>/``:
    roots, ``q_gain``, options, lines, line lengths; ``macro/``: closes, world sensitivity, time
    share); ``{}`` for any other policy."""
    stats = getattr(policy, "search_stats", None)
    return {} if stats is None else {"search": stats()}


def exam_of_config(config: dict) -> bool:
    """Whether an env config's act episodes end in the Act-2 exam (``"sts": {"exam": ...}``,
    schema 1.12)."""
    return config.get("game", "sts") == "sts" and (config.get("sts") or {}).get("exam") is not None


def check_heart_starts(config: dict, flag: str, off: str = "--final-act 0") -> None:
    """Heart runs' row starts come from heart files (``ppo.with_final_act``'s rule, here for
    evaluation; track HEART-ROWS): a run config that plays the final act with row starts
    (``neow_fraction`` below 1) from rows without the keys is refused, since a plain row start can
    never hold the keys, so the run reward and the search would pay its Act-3 VICTORY no B, and the
    Heart's, the door's and the keys' rates would mix in runs that cannot reach them. A heart file's
    rows carry the keys held at their start (`heart_file`; a file that cannot be read here is left
    to the env, which refuses one whose rows do not all carry them). Raises SystemExit naming
    ``flag`` and ``off``, the caller's switch for no final act."""
    if config.get("game", "sts") != "sts" or episode_of_config(config) != "run":
        return
    sts = config.get("sts") or {}
    neow = float(sts.get("neow_fraction", 0.0) or 0.0)
    if not rewards.plays_final_act(config) or neow >= 1.0:
        return
    if sts.get("sampler") == "file" and heart_file(config) is not False:
        return  # a heart file, or one the env judges
    where = f"rows of {sts['scenarios']}" if sts.get("sampler") == "file" else f"{sts.get('sampler', 'uniform')} sampler's starts"
    raise SystemExit(
        f"{flag} plays heart runs (the final act) with row starts (neow_fraction {neow:g}) from the {where}, which "
        f"hold no keys, so they could never earn B: use a heart file ({HEART_FILES}), or play without the final act "
        f'({off}, or "final_act": false in it), or heart runs from Neow alone ("neow_fraction": 1)'
    )


def check_final_act(config: dict, model_args: dict, flag: str) -> None:
    """The final act (``"sts": {"final_act": true}``, schema 1.16) shows the burning elite as the
    room symbol EMERALD, which only encoding draft 10 (``--enc ...,final=1``) reads as an elite
    plus its flag: a transformer without the ``final`` switch would embed it in an ``E_room`` row it
    never trained, and ignore the keys and the facing. So a transformer must have ``final`` to play
    or train on such a config (the MLP reads every typed column of its tables as it is). Raises
    SystemExit naming ``flag`` (the config's argument)."""
    if not rewards.plays_final_act(config):
        return
    if model_args.get("model", "mlp") != "transformer":
        return
    from .models import parse_encoding

    if not parse_encoding(model_args.get("enc")).final:
        said = ('sets "sts": {"final_act": true}' if "final_act" in (config.get("sts") or {}) else
                'plays the final act (the env\'s default for act and run episodes unless "final_act": false)')
        raise SystemExit(
            f"{flag} {said}, but the transformer's encoding "
            f"({model_args.get('enc') or 'the baseline'}) lacks final=1 (draft 10): the burning elite's EMERALD "
            "would land on an untrained E_room row"
        )


def check_gold_escrow(config: dict, model_args: dict, flag: str) -> None:
    """Encoding draft 13 (``--enc ...,gold=1``) reads the thieves' escrow, ``monsters.stolen_gold``
    and ``gold_at_risk`` (schema 1.24), which the env writes only with ``"sts": {"gold_escrow":
    true}``: without it the columns are 0 and the network would read every thief as holding nothing.
    So a transformer with ``gold`` must play and train on such a config (the reverse is fine: the
    flag's events serve the trainer whatever the encoding). Raises SystemExit naming ``flag`` (the
    config's argument)."""
    if config.get("game", "sts") != "sts" or model_args.get("model", "mlp") != "transformer":
        return
    from .models import parse_encoding

    if parse_encoding(model_args.get("enc")).gold and not (config.get("sts") or {}).get("gold_escrow"):
        raise SystemExit(
            f"{flag} lacks \"sts\": {{\"gold_escrow\": true}}, but the transformer's encoding ({model_args.get('enc')}) "
            "has gold=1 (draft 13): the thieves' escrow columns would read 0"
        )


auto_claims_potions = rewards.auto_claims_potions  # the env's reward-potion rule of a config (`rewards.auto_claims_potions`)
deck_select_no_potions = rewards.deck_select_no_potions  # the DECK_SELECT potion mask of a config (`rewards.deck_select_no_potions`)
afterstate_nodes = rewards.afterstate_nodes  # the afterstate nodes of a config (`rewards.afterstate_nodes`)
discard_only_for_waiting_potion = rewards.discard_only_for_waiting_potion  # the discard rule of a config (on by default since 2026-11-02)
run_ends_at_kill = rewards.run_ends_at_kill  # a run-ending kill terminal at the killing step (on by default since 2026-11-03)
secret_portal_decline = rewards.secret_portal_decline  # the Secret Portal declined by the env (on by default since 2026-11-11)


# The rules of play whose env default is on (the user's "one set of defaults", 2026-10-28: a decided rule flips everywhere, the
# env's own default included), with the day it turned on: Match and Keep by rule (2026-10-31), then the reward potions'
# auto-claim, the DECK_SELECT potion mask and the afterstate nodes (2026-11-01), then the discard rule (2026-11-02: discards
# only for a waiting potion, `rewards.discard_only_for_waiting_potion`), then the run-ending kill terminal at the killing
# step (2026-11-03, `rewards.run_ends_at_kill`), then the Secret Portal declined by the env (2026-11-11,
# `rewards.secret_portal_decline`). An act or run config that leaves such a key
# out plays the rule (the env's default; `match_game_auto`, `rewards.plays_rule`); a training config recorded before that day
# that leaves it out trained without it. So the trainer and the producers of training data write the key into every act and
# run config they record since (`with_play_rules`: ppo.py's training and evaluation configs, distill_dump's, heart_perturb's,
# critic_rows' and decision_branches' played configs, from bases too), and `warn_auto_claim_potions` reads a recorded training
# config without it as off (`as_trained`).
DEFAULT_ON_RULES = {"match_game_auto": "2026-10-31", "auto_claim_potions": "2026-11-01", "deck_select_no_potions": "2026-11-01",
                    "afterstate_nodes": "2026-11-01", "discard_only_for_waiting_potion": "2026-11-02", "run_ends_at_kill": "2026-11-03",
                    "secret_portal_decline": "2026-11-11"}


def match_game_auto(config: dict | None) -> bool:
    """Whether env config ``config`` plays Match and Keep's card picks by the env's rule (``"sts": {"match_game_auto": ...}``,
    the user's decision of 2026-10-31 and the env's default since the same day: an act or run config that leaves the key out
    plays it, ``false`` gives the picks to the agent; `sts::mod`'s docs "Match and Keep by rule": at each MATCH_GAME decision
    the env flips the face-down card of the lowest board position, so the agent never sees one). Combat episodes meet no event
    (False). A rule of play like `auto_claims_potions`: a checkpoint trained without it plays with it on (its MATCH_GAME picks
    taken for it); one trained with it, played with ``false``, meets MATCH_GAME decisions it never saw. A training config
    recorded before the default reads through `as_trained`."""
    if not config or config.get("game", "sts") != "sts" or episode_of_config(config) == "combat":
        return False
    return bool((config.get("sts") or {}).get("match_game_auto", True))


def _default_on_rules_written(config: dict | None, value: bool) -> dict | None:
    """``config`` with every `DEFAULT_ON_RULES` key it leaves out written as ``value``, for an act or run sts config (any other
    config, and one that sets every key, returned as it is)."""
    if not config or config.get("game", "sts") != "sts" or episode_of_config(config) == "combat":
        return config
    sts = config.get("sts") or {}
    missing = [k for k in DEFAULT_ON_RULES if k not in sts]
    if not missing:
        return config
    return {**config, "sts": {**sts, **{k: value for k in missing}}}


def with_play_rules(config: dict) -> dict:
    """``config`` with the rules of play whose env default is on (`DEFAULT_ON_RULES`) written in where an act or run config
    leaves them out, as the env's default plays them (``true``): the config a trainer or a producer of training data records
    then names the rule it played, so a recorded config without the key is from before the default (`as_trained`). The env
    plays the same episodes either way. A combat or toy config, or one that sets every key, is returned as it is.

    **Every trainer's and every producer's config passes here** (``ppo.py``'s training and in-run evaluation configs,
    ``distill_dump``, ``fastgen``, ``critic_rows``, ``decision_branches``, ``heart_perturb``), so this is where the
    research-only ``"sts": {"dome_intents_shown": true}`` is refused when given explicitly (`check_no_dome_intents_shown`: it
    shows the intents Runic Dome hides; a network trained on it, or on data made under it, has read hidden information).
    ``eval.py``'s own readouts do not pass here: an analysis harness may set the switch on its own config."""
    check_no_dome_intents_shown(config, "the env config of a trainer or of a producer of training data")
    return _default_on_rules_written(config, True)


def as_trained(config: dict | None) -> dict | None:
    """A recorded training config (a checkpoint's ``env_config``) as the rules of play it trained under: an act or run config
    that leaves a `DEFAULT_ON_RULES` key out was recorded before that rule's default turned on (the trainer and the producers
    of training data write the key since: `with_play_rules`), so it trained without the rule, written in as ``false``; any
    other config is returned as it is. For `warn_auto_claim_potions`'s training side alone: a config that is played follows
    the env's default (a checkpoint from before the default plays the rule)."""
    return _default_on_rules_written(config, False)


# The env's rules of play a policy trains under and plays under (`warn_auto_claim_potions`): the config key, its reader, where
# the policy meets the other rule, and the rule's name in the warning: the two potion rules (`POTION_RULES`, 2026-10-20 and
# 2026-10-27), the afterstate nodes (2026-10-28), then Match and Keep by rule (2026-10-31); all four on by default
# (`DEFAULT_ON_RULES`: Match and Keep since 2026-10-31, the other three since 2026-11-01); then the discard rule
# (``discard_only_for_waiting_potion``, the user's rule of 2026-10-29, built and the env's default on 2026-11-02: a bug fix,
# so a config that leaves the key out plays it and a training config recorded before that day without it trained with a
# held potion's discard legal everywhere, `as_trained`); then the run-ending kill terminal at the killing step
# (``run_ends_at_kill``, the user's rule of 2026-11-03, built and the env's default the same day: a bug fix likewise; a
# training config recorded before that day without it trained with the trailing Proceed row after the Heart's kill, if it
# trained under the afterstate nodes: without them the kill was terminal anyway, and the reader says so, `as_trained`'s
# ``false`` for both keys reading as the kill terminal); then the Secret Portal by rule (``secret_portal_decline``, the
# user's rule of 2026-11-11, built and the env's default the same day: a training config recorded before that day without
# it trained with the portal's choice its own).
PLAY_RULES = (("auto_claim_potions", auto_claims_potions, "reward screens", "potion rule"),
              ("deck_select_no_potions", deck_select_no_potions, "deck grids", "potion rule"),
              ("afterstate_nodes", afterstate_nodes, "the forced out-of-combat steps", "node rule"),
              ("match_game_auto", match_game_auto, "Match and Keep", "match rule"),
              ("discard_only_for_waiting_potion", discard_only_for_waiting_potion, "potion discards", "discard rule"),
              ("run_ends_at_kill", run_ends_at_kill, "a run-ending kill", "end rule"),
              ("secret_portal_decline", secret_portal_decline, "the Secret Portal", "portal rule"))
POTION_RULES = tuple(r[:3] for r in PLAY_RULES[:2])


def warn_auto_claim_potions(config: dict, trained: dict | None, flag: str, trained_name: str) -> bool:
    """A WARNING on stderr per rule of play (`PLAY_RULES`: the reward-potion convention `auto_claims_potions`, the potion
    verbs masked at DECK_SELECT `deck_select_no_potions`, the forced out-of-combat steps as decisions `afterstate_nodes`,
    Match and Keep by rule `match_game_auto`, the discard rule, the run-ending kill terminal at the step `run_ends_at_kill`,
    the Secret Portal declined by the env `secret_portal_decline`)
    on which ``config`` (``flag``) and the config the policy trained under
    (``trained``, ``trained_name``) disagree: the policy then meets reward screens, deck grids, the forced steps or Match and
    Keep under another rule than it learned (a potion item it never saw offered, or one it learned to click claimed for it; a
    discard it learned to make masked, or one offered it never saw; a one-action row W never priced, or a map node it priced
    folded into the step before; MATCH_GAME picks it never made, or its own picks taken for it; the win's reward at the
    Heart's kill where W priced a trailing row, or a trailing row it never saw). ``trained`` is read as the
    rules it trained under (`as_trained`: a recorded config that leaves out a rule whose env default turned on since,
    `DEFAULT_ON_RULES`, trained without it), ``config`` as the env plays it (such a key left out: on), so a checkpoint from
    before a rule's default warns where it plays the rule. Not refused: playing a checkpoint under the other rule is a
    measurement. No warning without ``trained``. Returns whether it warned."""
    if trained is None:
        return False
    trained = as_trained(trained)
    warned = False
    for key, reads, where, noun in PLAY_RULES:
        if reads(config) == reads(trained):
            continue
        on, off = (flag, trained_name) if reads(config) else (trained_name, flag)
        if key in DEFAULT_ON_RULES:  # (on by default: "on" may leave the key out, "off" sets false or predates the default)
            since = DEFAULT_ON_RULES[key]
            print(f"WARNING: {on} plays \"sts\": {{\"{key}\": true}} (the env's default since {since}, where a config leaves the "
                  f"key out) and {off} does not (it sets false, or is a training config recorded before {since} without the key): "
                  f"the policy plays {where} under another {noun} than it trained under", file=sys.stderr)
        else:
            print(f"WARNING: {on} sets \"sts\": {{\"{key}\": true}} and {off} does not: the policy plays {where} under another "
                  f"{noun} than it trained under", file=sys.stderr)
        warned = True
    return warned


def force_runic_dome_on(config: dict | None) -> bool:
    """Whether an env config forces Runic Dome in some of its games (``"sts": {"force_runic_dome": f}`` with ``f`` nonzero;
    `StsConfig::force_runic_dome`, the Runic Dome chapter's stage 4)."""
    return bool(config) and config.get("game", "sts") == "sts" and bool((config.get("sts") or {}).get("force_runic_dome"))


def note_force_runic_dome(config: dict | None, where: str) -> bool:
    """One stderr NOTE when an evaluation, readout or generation command's config forces Runic Dome (`force_runic_dome_on`):
    the rule is a training or gauge setting, which an evaluation-side config derived from a stored one never carries
    (`without_key_forfeit` drops it) but an explicit one may (the chapter's gauge, or a round's training config reused for a
    readout by mistake), so the run says so beside its recorded config. Returns whether it noted."""
    if not force_runic_dome_on(config):
        return False
    f = config["sts"]["force_runic_dome"]
    print(f"NOTE: {where} sets \"sts\": {{\"force_runic_dome\": {f}}}: this run forces Runic Dome in a fraction {f} of its games "
          "(at every boss chest that offers it): a training or gauge setting", file=sys.stderr)
    return True


def without_key_forfeit(config: dict | None) -> dict | None:
    """``config`` without the env's training rules (``"sts": {"key_forfeit": ...}`` and ``"force_runic_dome": ...}`` dropped;
    a copy, ``config`` itself where it has neither on): the one way every evaluation-side config is derived from a training one
    (``ppo.py``'s in-run evaluation without ``--eval-env-config``, `load_checkpoint` for eval.py, critic_rows and distill_dump,
    export_numpy's parity and the bridge's shadow env). The key forfeit (schema 1.25; ``ppo.py``'s module docs "The key
    forfeit") is a training rule: an evaluation never forfeits. Runic Dome forced (``force_runic_dome``, the fraction of the
    games whose boss chests take Dome for the agent; the Runic Dome chapter's stage 4) is a training rule too: an evaluation,
    a readout of a checkpoint or an export never forces Dome because its training data did (an explicit evaluation config may
    set it: the chapter's gauge, "Dome forced" against the own pick). A stored config that shows Runic Dome's intents is
    refused here (`check_no_dome_intents_shown`); one without the keys, or with them false or 0, is returned as before."""
    from .rewards import key_forfeit_on

    check_no_dome_intents_shown(config, "the stored env config")
    drop = {k for k, on in (("key_forfeit", key_forfeit_on(config)), ("force_runic_dome", force_runic_dome_on(config))) if on}
    if not drop:
        return config
    return {**config, "sts": {k: v for k, v in config["sts"].items() if k not in drop}}


def check_no_key_forfeit(config: dict, flag: str, note: bool = True) -> None:
    """The env's key forfeit (``"sts": {"key_forfeit": true}``, schema 1.25; ``ppo.py``'s module docs "The key forfeit") is a
    training rule: it ends a run at the step after which the three keys can no longer all be held, which the Heart rate counts as
    a loss anyway but every other statistic (Act-3 wins, floors, deaths) would not. An evaluation config with it is refused
    (a config derived from a checkpoint drops it: `without_key_forfeit`; one given explicitly is refused). Raises SystemExit
    naming ``flag``. Runic Dome forced (``force_runic_dome``, the other training rule) is not refused (the chapter's gauge plays
    it on purpose) but noted on stderr (`note_force_runic_dome`) unless ``note`` is false (a caller that checks one config
    more than once notes it once): every evaluation, readout and generation command checks its config here."""
    from .rewards import key_forfeit_on

    if key_forfeit_on(config):
        raise SystemExit(f"{flag} sets \"key_forfeit\": the key forfeit is a training rule (it ends runs that can no longer hold "
                         "the three keys): evaluate without it")
    if note:
        note_force_runic_dome(config, flag)


def check_no_dome_intents_shown(config: dict | None, where: str) -> None:
    """The env's ``"sts": {"dome_intents_shown": true}`` (`StsConfig::dome_intents_shown`; stage 0 of the Runic Dome chapter,
    docs/research/2026-12-11-runic-dome-intent-tokens-handoff.md) is a research-only switch that shows what the game hides
    under Runic Dome (the monsters' intents): never on in training, and set only explicitly by an analysis harness on its own
    config (the stage 0 harness merges it with ``--env-extra`` after deriving its config). A stored config with it (a
    checkpoint's, a dump's, a fit's ``refit_env_config``) is refused by `without_key_forfeit`, the derivation of every
    evaluation-side config from a stored one, so the key never travels into an evaluation, an export's ``agent.json`` or the
    bridge's shadow (which would then read the real game's hidden intents). Absent or false: nothing to refuse. Raises
    SystemExit naming ``where``."""
    if config and config.get("game", "sts") == "sts" and (config.get("sts") or {}).get("dome_intents_shown"):
        raise SystemExit(f"{where} sets \"dome_intents_shown\": a research-only env switch that shows what the game hides under "
                         "Runic Dome (the monsters' intents), set only explicitly by an analysis harness on its own config, never "
                         "stored with a checkpoint or a data set (docs/research/2026-12-11-runic-dome-intent-tokens-handoff.md)")


def episode_of_config(config: dict) -> str:
    """What an env config's episodes are: ``act`` or ``run`` when it sets ``"sts": {"episode":
    ...}`` so (the env's act episodes, schema 1.8; its run episodes, schema 1.13), else
    ``combat`` (the env's default; the toy game's)."""
    if config.get("game", "sts") != "sts":
        return "combat"
    kind = (config.get("sts") or {}).get("episode", "combat")
    return kind if kind in EPISODES else "combat"


# The search settings retired on 2026-11-06 (the user's decision; notes/design.md "Every macro option searched"): the
# DECK_SELECT top-m (``search_macro_top_m``, 8: a DECK_SELECT root with more legal options expanded the Gumbel-top-m by
# the prior and filled the rest) and its three patches (``search_macro_complete``, ``search_macro_act_expanded``,
# ``search_macro_top_fixed``). Every legal option of every searched out-of-combat root is expanded now, so a checkpoint's,
# an export's or a trace manifest's recorded values of them are history: `search_kw_of` reads none, nothing writes them
# anew, and `search_identity` names them in a refusal. torch-free (the bridge reads this module).
RETIRED_SEARCH_KEYS = ("macro_top_m", "macro_complete", "macro_act_expanded", "macro_top_fixed")


def search_kw_of(
    args: dict,
    beta: float | None = None,
    depth: int | None = None,
    top_m: int | None = None,
    top_m2: int | None = None,
    amp_leaf: bool | None = None,
    kinds: str | None = None,
    macro_k: int | None = None,
    macro_max_plies: int | None = None,
    macro_beta: float | None = None,
    cap_terminal: bool | None = None,
    take_free_kills: bool | None = None,
    close_on_win: bool | None = None,
    combat_k: int | None = None,
    combat_k_max: int | None = None,
    combat_k_c: float | None = None,
    horizon_turns: int | None = None,
    max_plies: int | None = None,
    combat_exit: str | None = None,
    combat_exit_const: float | None = None,
    combat_exit_reset: str | None = None,
    macro_leaf: str | None = None,
    macro_rollout_rooms: str | None = None,
    macro_ceiling: int | None = None,
    macro_prior_temp: float | None = None,
    macro_k_kinds: str | None = None,
    macro_k_max: int | None = None,
    macro_k_c: float | None = None,
    macro_fights: int | None = None,
    expand_rule: str | None = None,
    expand_se: str | None = None,
    combat_charges: str | None = None,
    macro_act_temp: float | None = None,
    macro_waypoint: bool | None = None,
    macro_waypoint_map: bool | None = None,
    macro_fork: bool | None = None,
    combat_hard=None,
    macro_delta: float | None = None,
    macro_one_room: bool | None = None,
    macro_w_net: str | None = None,
    macro_ahead: int | None = None,
) -> dict:
    """`Lookahead`'s keyword arguments from a run's arguments (the reward they trained with, the
    run reward's ``act_bonus`` included;
    ``beta``, ``depth``, ``top_m``, ``top_m2``, ``amp_leaf``, ``kinds`` and the ``macro_*`` values
    override the run's ``search_*`` values). A run from before an argument existed takes its
    default (the out-of-combat search's: K 4, 24 plies, beta ``--search-beta``'s; the plies stay 24 here though
    ``ppo.py``'s default is 56 since 2026-11-02: a checkpoint recording no cap plays the one it trained under);
    ``macro_beta`` None follows the beta in use. ``cap_terminal`` is the run's
    ``--search-cap-terminal`` (0 for a run from before it), never its ``--cap-terminal``; ``dedup``
    the run's ``--search-dedup`` (equivalent up to batch composition; 0 before it existed);
    ``take_free_kills`` the run's ``--search-take-free-kills`` (the lines' free kills, a part of the
    search; 0 before it existed) unless given (eval's own ``--search-take-free-kills``);
    ``close_on_win`` likewise the run's ``--search-close-on-win`` (0 before it existed) unless given. The free-kill penalty is never passed: evaluation applies none.
    ``chains``, ``c_w`` and ``macro_hp_scale`` are the run's ``--chains``, ``--c-w`` and
    ``--macro-hp-scale`` (the two chains' leaf pricing, `search.Lookahead`'s module docs; ``step``,
    1.0 and 0 for a run from before them), so the evaluation's lookahead modes price the leaves as
    the run trained them. ``combat_k``, ``combat_k_max`` and ``combat_k_c`` are the run's
    ``--search-combat-k``, ``--search-combat-k-max`` and ``--search-combat-k-c`` (K worlds at combat
    roots and the adaptive expansion; 1, 0 and 2.0 for a run from before them) unless given
    (eval's own ``--search-combat-k*``); a run that gave the threshold as a probability
    (``--search-combat-k-flip``) recorded the ``c`` derived from it, which is what is read here.
    ``horizon_turns`` and ``max_plies`` are the run's ``--search-horizon-turns`` and
    ``--search-max-plies`` (the combat horizon of N turns and its ply bound; 1 and 8 for a run from
    before them) unless given (eval's own flags). ``combat_exit``, ``combat_exit_const`` and
    ``combat_exit_reset`` are the run's ``--combat-exit``, ``--combat-exit-const`` and
    ``--combat-exit-reset`` (the combat lines' exit term, `combat_exit`'s module docs; ``w``, 3.0 and
    ``potions,max_hp`` for a run from before them) unless given. ``macro_leaf``,
    ``macro_rollout_rooms``, ``macro_ceiling`` and ``macro_prior_temp`` are the run's
    ``--search-macro-leaf``, ``--search-macro-rollout-rooms``, ``--search-macro-ceiling`` and
    ``--search-macro-prior-temp`` (the macro lines' rollout leaf, ply ceiling and prior temperature,
    `search`'s module docs; ``combat_start``, ``all``, 400 and 1.0 for a run from before them; the rooms ``to_elite_boss``
    are the dynamic leaf, module docs "The dynamic leaf") unless given (eval's own flags). ``w_at_x0`` is the run's ``--macro-x0-node`` (whether its macro critic was
    trained at fights' first decisions, `search`'s module docs "The x0-free macro critic"; True for a run
    from before it); eval has no flag for it (the checkpoint's critic is what it is). ``macro_k_kinds``,
    ``macro_k_max`` and ``macro_k_c`` are the run's ``--search-macro-k-kinds`` (the spec string, None when empty),
    ``--search-macro-k-max`` and ``--search-macro-k-c`` (the macro roots' K by kind and adaptive expansion, `search`'s
    module docs "K by kind and the adaptive expansion at macro roots"; None, 0 and 2.0 for a run from before them) unless
    given (eval's own flags; ``--search-macro-k-kinds none`` turns a run's kinds off). ``macro_fights`` is the run's
    ``--search-macro-fights`` (the fights a ``fight_end`` line plays, `search`'s module docs "The N-fight rollout leaf"; 1 for
    a run from before it) unless given (eval's own flag); ``macro_waypoint`` the run's ``--search-macro-waypoint`` (the
    waypoint close, `search`'s module docs "The waypoint close"; False for a run from before it) unless given (eval's own
    flag), ``macro_waypoint_map`` the run's ``--search-macro-waypoint-map`` (its ceiling fallback at the last MAP node alone,
    on under ``--w-rows waypoint`` with the waypoint close; False for a run from before it and for one under the one room
    close) unless given. ``expand_rule`` and ``expand_se`` are the run's
    ``--search-expand-rule`` and ``--search-expand-se`` (the adaptive expansion's contenders and standard error at combat and
    macro roots, `search`'s module docs "The expansion's contenders and standard error"; ``q`` and ``unpaired`` for a run from
    before them) unless given (eval's own flags). ``floor_refund`` is the run's ``--floor-refund`` (the reward's floor
    refund at a lost end, `rewards`' module docs; 0 for a run from before it); eval has no flag for it (the lines score
    the reward the critics learnt). ``combat_charges`` is the run's ``--combat-charges`` (the combat lines' in-line charges,
    `search`'s module docs "The combat charges"; ``""`` for a run from before it) unless given (eval's ``--combat-charges``;
    ``none`` is off). ``macro_act_temp`` is the run's ``--search-macro-act-temp`` (the macro roots' acting temperature,
    `search`'s module docs "The rollout leaf, the ply accounting and the prior temperature": the score the lookahead modes act
    by; None for a run from before it or without it: the target score) unless given (eval's ``--search-macro-act-temp``; the
    run's prior temperature's value acts on the target score). ``macro_delta`` is the run's ``--search-macro-delta`` (the macro
    cutoff, `search`'s module docs "The macro cutoff (delta)": the macro roots' target and acting score read ``q_max`` at
    every option within delta of the best; 0.0 for a run from before it or without it: the raw q, the search of before) unless
    given (eval's ``--search-macro-delta``: a recorded value plays by default, as the macro cap does; ``0`` overrides it off).
    The run's ``search_macro_top_m``, ``search_macro_complete``, ``search_macro_act_expanded`` and ``search_macro_top_fixed``
    (`RETIRED_SEARCH_KEYS`, retired 2026-11-06) are **not read**: every legal option of every searched out-of-combat root is
    expanded, whatever the run trained with. ``macro_fork`` (the fork close, `search`'s module docs "The
    fork close") and ``combat_hard`` (the combat search by room, its spec string ``k=K,turns=N,plies=P`` or dict, module docs
    of that name) are **play-time settings with no training flag**: False and None unless given (eval's ``--search-macro-fork``,
    ``--search-combat-hard``; ``none`` is off), never read from the run. ``macro_one_room`` (the one room close, `search`'s
    module docs "The one room close": a macro line closes with W at the first map selection screen after its root's step) is
    the run's ``--search-macro-one-room`` (the trainer's flag since 2026-11-21; False for a run from before it, when it was a
    play-time setting alone) unless given (eval's ``--search-macro-one-room``; ``0`` turns a run's off); it needs
    ``macro_leaf`` ``fight_end``, ``macro_rollout_rooms`` ``all`` and neither ``macro_waypoint`` nor ``macro_fork``
    (`search_kw_refusal` names the flags to pass over a checkpoint's own), and does not read ``macro_fights``.
    ``macro_w_net`` (the second W at the one room close, `search`'s module docs of that name: the path of a W fit's
    checkpoint whose output is a win logit; the macro q is then a win probability) is a play-time setting too: None unless
    given (eval's ``--search-macro-w-net``; ``none`` is off), never read from the run; it needs ``macro_one_room`` (or
    ``macro_ahead``) and a fixed K (``macro_k_max`` 0). ``macro_ahead`` (the floors ahead close, `search`'s module docs
    "The floors ahead close": M >= 1, a macro line closes at the first map selection screen whose floor is at least its
    root's + M) is a play-time setting too:
    None unless given (eval's ``--search-macro-ahead``; 0 is off), never read from the run; it needs ``macro_leaf``
    ``fight_end``, ``macro_rollout_rooms`` ``all`` and none of ``macro_one_room``, ``macro_waypoint``, ``macro_fork``; **under it
    the ceiling is at least `search.AHEAD_CEILING` unless ``macro_ceiling`` is given** (the larger of the run's own and 1,000,
    so a run's higher ceiling is never lowered: a +1 line plays a whole floor, an act's boss included, and the usual 400
    would cut such lines; a line the ceiling does cut is counted ``macro/closed/ceiling`` and valued at its rewards alone,
    or left out of its option's mean under ``macro_w_net``, ``macro/p_out/ceiling``). The waypoint
    log (``macro_wp_log`` and its sink, `search`'s module docs "The waypoint log") is `Lookahead`'s diagnostic alone: never
    in this dict. ``v_rows`` (``"turn_start"``) is the run's ``--v-rows turn_start`` (`search`'s module docs "V at the turn
    starts only": a combat line open at its ply bound plays on to the turn boundary, so V is read at turn starts alone);
    **the key exists only for such a run** (no flag overrides it: the checkpoint's critic is what it is). ``w_rows``
    (``"map"``) is the run's ``--w-rows map`` likewise (`search`'s module docs "W at the map selection screens only": the
    macro lines must close at a map selection screen, `search_kw_refusal`); the key exists only for such a run."""
    from . import combat_exit as cx
    from . import rewards

    run_macro_beta = args.get("search_macro_beta")
    return dict(
        chains=args.get("chains") or "step",
        c_w=float(1.0 if args.get("c_w") is None else args["c_w"]),
        macro_hp_scale=float(args.get("macro_hp_scale") or 0.0),
        beta=float(args.get("search_beta", 10.0) if beta is None else beta),
        gamma=float(args.get("gamma", 1.0)),
        reward=args.get("reward", "combat"),
        win_bonus=float(rewards.default_win_bonus(args.get("reward", "combat")) if args.get("win_bonus") is None else args["win_bonus"]),
        progress=float(args.get("progress", 0.3)),
        act_bonus=float(args.get("act_bonus") or 0.0),
        weights=rewards.parse_weights(args.get("rewards")),
        depth=int(args.get("search_depth", 1) if depth is None else depth),
        top_m=int(args.get("search_top_m", 3) if top_m is None else top_m),
        horizon=args.get("search_horizon", "ply"),
        max_plies=int(args.get("search_max_plies", 8) if max_plies is None else max_plies),
        top_m2=int((args.get("search_top_m2", 0) or 0) if top_m2 is None else top_m2),
        amp_leaf=bool(args.get("search_amp_leaf", 0) if amp_leaf is None else amp_leaf),
        kinds=args.get("search_kinds", "combat") if kinds is None else kinds,
        macro_k=int(args.get("search_macro_k", 4) if macro_k is None else macro_k),
        macro_max_plies=int(args.get("search_macro_max_plies", 24) if macro_max_plies is None else macro_max_plies),
        macro_beta=(None if run_macro_beta is None else float(run_macro_beta)) if macro_beta is None else float(macro_beta),
        cap_terminal=bool(args.get("search_cap_terminal") or 0) if cap_terminal is None else bool(cap_terminal),
        dedup=int(args.get("search_dedup") or 0),
        take_free_kills=bool(args.get("search_take_free_kills") or 0) if take_free_kills is None else bool(take_free_kills),
        close_on_win=bool(args.get("search_close_on_win") or 0) if close_on_win is None else bool(close_on_win),
        combat_k=int(args.get("search_combat_k") or 1) if combat_k is None else int(combat_k),
        combat_k_max=int(args.get("search_combat_k_max") or 0) if combat_k_max is None else int(combat_k_max),
        combat_k_c=float(2.0 if args.get("search_combat_k_c") is None else args["search_combat_k_c"]) if combat_k_c is None else float(combat_k_c),
        horizon_turns=int(1 if args.get("search_horizon_turns") is None else args["search_horizon_turns"]) if horizon_turns is None else int(horizon_turns),
        combat_exit=(args.get("combat_exit") or "w") if combat_exit is None else combat_exit,
        combat_exit_const=float(cx.DEFAULT_CONST if args.get("combat_exit_const") is None else args["combat_exit_const"])
        if combat_exit_const is None else float(combat_exit_const),
        combat_exit_reset=(args.get("combat_exit_reset") or cx.DEFAULT_RESET) if combat_exit_reset is None else combat_exit_reset,
        macro_leaf=(args.get("search_macro_leaf") or "combat_start") if macro_leaf is None else macro_leaf,
        macro_rollout_rooms=(args.get("search_macro_rollout_rooms") or "all") if macro_rollout_rooms is None else macro_rollout_rooms,
        # (under the floors ahead close at least `AHEAD_CEILING`: the run's own where it is higher, never lowered)
        macro_ceiling=max(int(400 if args.get("search_macro_ceiling") is None else args["search_macro_ceiling"]),
                          AHEAD_CEILING if _ahead_spec(macro_ahead) is not None else 0)
        if macro_ceiling is None else int(macro_ceiling),
        macro_prior_temp=float(1.0 if args.get("search_macro_prior_temp") is None else args["search_macro_prior_temp"])
        if macro_prior_temp is None else float(macro_prior_temp),
        macro_act_temp=(None if args.get("search_macro_act_temp") is None else float(args["search_macro_act_temp"]))
        if macro_act_temp is None else float(macro_act_temp),
        # The macro cutoff (`search`'s module docs "The macro cutoff (delta)"): the run's, 0 for a run from before it (the raw q).
        macro_delta=float(args.get("search_macro_delta") or 0.0) if macro_delta is None else float(macro_delta),
        w_at_x0=bool(int(1 if args.get("macro_x0_node") is None else args["macro_x0_node"])),
        macro_k_kinds=_k_kinds(args.get("search_macro_k_kinds") if macro_k_kinds is None else macro_k_kinds),
        macro_k_max=int(args.get("search_macro_k_max") or 0) if macro_k_max is None else int(macro_k_max),
        macro_k_c=float(2.0 if args.get("search_macro_k_c") is None else args["search_macro_k_c"]) if macro_k_c is None else float(macro_k_c),
        macro_fights=int(args.get("search_macro_fights") or 1) if macro_fights is None else int(macro_fights),
        macro_waypoint=bool(args.get("search_macro_waypoint") or 0) if macro_waypoint is None else bool(macro_waypoint),
        macro_waypoint_map=bool(args.get("search_macro_waypoint_map") or 0) if macro_waypoint_map is None else bool(macro_waypoint_map),
        expand_rule=(args.get("search_expand_rule") or "q") if expand_rule is None else str(expand_rule),
        expand_se=(args.get("search_expand_se") or "unpaired") if expand_se is None else str(expand_se),
        floor_refund=bool(int(args.get("floor_refund") or 0)),
        combat_charges=_charges_spec(args.get("combat_charges") if combat_charges is None else combat_charges),
        # The fork close and the combat search by room (`search`'s module docs): play-time settings, never the run's.
        macro_fork=bool(macro_fork or 0),
        combat_hard=_hard_spec(combat_hard),
        # The one room close (`search`'s module docs "The one room close"): the run's ``--search-macro-one-room`` (False for a
        # run from before the trainer's flag, 2026-11-21: until then a play-time setting alone) unless given.
        macro_one_room=bool(args.get("search_macro_one_room") or 0) if macro_one_room is None else bool(macro_one_room),
        # The second W at the one room close (`search`'s module docs of that name): a play-time setting too, never the run's.
        macro_w_net=_w_net_spec(macro_w_net),
        # The floors ahead close (`search`'s module docs "The floors ahead close"): a play-time setting too, never the run's.
        macro_ahead=_ahead_spec(macro_ahead),
        # V at the turn starts only (the run's ``--v-rows turn_start``; `search`'s module docs "V at the turn starts only"): a
        # key only under the option, so every other run's settings (and whatever records them) are those of before.
        **({"v_rows": "turn_start"} if (args.get("v_rows") or "all") == "turn_start" else {}),
        # W at the map selection screens only (the run's ``--w-rows map``; `search`'s module docs of that name: the search's
        # guard that its macro lines close there): likewise a key only under the option.
        **({"w_rows": "map"} if (args.get("w_rows") or "all") == "map" else {}),
    )


# `search.AHEAD_CEILING` (no import here: the bridge calls `search_kw_of` without torch; tests/test_ahead.py holds the two equal).
AHEAD_CEILING = 1000
# `search.COMBAT_REROLLS` (no import here either; tests/test_combat_v_net.py holds the two equal): the rerolls of the combat
# search's win-probability mode when none is given, which `search_kw_of_flags` and `critic_rows.search_kw_with` write into
# the search's settings whenever the mode is on, so a run's identity and manifest name the N it played.
COMBAT_REROLLS = 4


def _ahead_spec(m):
    """A ``--search-macro-ahead`` value as `search_kw_of` passes it on: None when absent or 0 (off), else the integer M; any
    other value (a boolean, a fraction, a string: ``critic_rows --search-kw`` hands the JSON value over) as it is, for
    `search_kw_refusal` and `search.Lookahead` to refuse by name."""
    if m is None or (not isinstance(m, bool) and m == 0):
        return None
    return int(m) if type(m) in (int, float) and float(m).is_integer() else m


def _w_net_spec(spec) -> str | None:
    """A ``--search-macro-w-net`` value as `search_kw_of` passes it on: None when empty or ``none``, else the path as given
    (`search.Lookahead` loads it, once per process: `wnet.cached`; no load here: the bridge calls `search_kw_of` without torch)."""
    if spec is None or str(spec).strip().lower() in ("", "none"):
        return None
    return str(spec)


def map_close_env_refusal(search_kw: dict, cfg: dict, where: str) -> str | None:
    """Why a search whose macro lines close at a MAP decision (the waypoint, fork, one room and floors ahead closes: `search`'s
    module docs) cannot play the env config ``cfg`` (``where`` names it), or None: the MAP node is a row under the env's afterstate nodes
    alone. eval.py's refusal, and `distill_dump`'s."""
    flag = "--search-macro-waypoint 1" if search_kw.get("macro_waypoint") else \
        "--search-macro-fork 1" if search_kw.get("macro_fork") else "--search-macro-one-room 1" if search_kw.get("macro_one_room") else \
        f"--search-macro-ahead {search_kw['macro_ahead']}" if search_kw.get("macro_ahead") else None
    if flag is None or afterstate_nodes(cfg):
        return None
    return (f"{flag} closes a macro line at a MAP decision, a row only under the env's afterstate nodes, which {where} turns off "
            f"(\"sts\": {{\"afterstate_nodes\": false}})")


def _hard_spec(spec):
    """A ``--search-combat-hard`` value as `search_kw_of` passes it on: None when empty or ``none``, else the spec as given (a
    string or a dict; `search.parse_combat_hard` reads it: no parse here, the bridge calls `search_kw_of` without torch)."""
    if spec is None or (isinstance(spec, str) and spec.strip().lower() in ("", "none")):
        return None
    return spec


def search_kw_of_flags(run_args: dict, args) -> dict:
    """The search of eval.py's lookahead modes: `search_kw_of` of a run's arguments under eval.py's ``--search-*`` flags
    (``args``, `parse_args`'s namespace), with its speed settings beside (``pool_ahead``, ``macro_one_pass``, ``chunk``,
    ``macro_w_net_pass`` when it is not "wave", and ``macro_one_world`` when it is on) and, **only when their flags are
    given**, the win-probability mode of the combat search (``combat_v_net``, ``combat_w_net``, ``combat_rerolls``:
    ``--search-combat-v-net``, ``--search-combat-w-net``, ``--search-combat-rerolls``; `search`'s module docs of that name;
    never keys of `search_kw_of`'s dict, so every search without them keeps its recorded settings and ids) and the separate W
    in the combat exit term (``combat_exit_w_net``, ``combat_exit_w_scale``: ``--search-combat-exit-w-net``,
    ``--search-combat-exit-w-scale``; likewise). With the mode on
    (``--search-combat-w-net`` given) ``combat_rerolls`` is always written, the default `COMBAT_REROLLS` when its flag is
    absent: the evaluation's identity and the manifest name the N played, so a later default never resumes an old run.
    `critic_rows --search-kw` gives the same dict from the same values (its test)."""
    kw = search_kw_of(
        run_args, args.search_beta, args.search_depth, args.search_top_m, args.search_top_m2,
        None if args.search_amp_leaf is None else bool(args.search_amp_leaf), args.search_kinds, args.search_macro_k,
        args.search_macro_max_plies, args.search_macro_beta,
        None if args.search_cap_terminal is None else bool(args.search_cap_terminal),
        None if args.search_take_free_kills is None else bool(args.search_take_free_kills),
        None if args.search_close_on_win is None else bool(args.search_close_on_win),
        combat_k=args.search_combat_k, combat_k_max=args.search_combat_k_max, combat_k_c=args.search_combat_k_c,
        horizon_turns=args.search_horizon_turns, max_plies=args.search_max_plies,
        macro_leaf=args.search_macro_leaf, macro_rollout_rooms=args.search_macro_rollout_rooms,
        macro_ceiling=args.search_macro_ceiling, macro_prior_temp=args.search_macro_prior_temp,
        macro_k_kinds=args.search_macro_k_kinds, macro_k_max=args.search_macro_k_max, macro_k_c=args.search_macro_k_c,
        macro_fights=args.search_macro_fights, expand_rule=args.search_expand_rule, expand_se=args.search_expand_se,
        combat_charges=args.combat_charges, macro_act_temp=args.search_macro_act_temp,
        macro_waypoint=None if args.search_macro_waypoint is None else bool(args.search_macro_waypoint),
        macro_waypoint_map=None if args.search_macro_waypoint_map is None else bool(args.search_macro_waypoint_map),
        macro_fork=None if args.search_macro_fork is None else bool(args.search_macro_fork),
        combat_hard=args.search_combat_hard,
        macro_delta=args.search_macro_delta,
        macro_one_room=None if args.search_macro_one_room is None else bool(args.search_macro_one_room),
        macro_w_net=args.search_macro_w_net,
        macro_ahead=args.search_macro_ahead,
        combat_exit=getattr(args, "combat_exit", None),
    )
    # The win-probability mode of the combat search (`search`'s module docs of that name): play-time settings, in the dict
    # only when given (absent: the search of before, bit for bit, under its recorded settings).
    for key, spec in (("combat_v_net", getattr(args, "search_combat_v_net", None)), ("combat_w_net", getattr(args, "search_combat_w_net", None))):
        if _w_net_spec(spec) is not None:
            kw[key] = _w_net_spec(spec)
    if getattr(args, "search_combat_rerolls", None) is not None:
        kw["combat_rerolls"] = int(args.search_combat_rerolls)
    elif "combat_v_net" in kw or "combat_w_net" in kw:  # (the mode on without the flag: the default N, named in the record)
        kw["combat_rerolls"] = COMBAT_REROLLS
    # The separate W in the combat exit term (`search`'s module docs of that name): play-time settings, in the dict only when
    # given (absent: the search of before, bit for bit, under its recorded settings).
    if _w_net_spec(getattr(args, "search_combat_exit_w_net", None)) is not None:
        kw["combat_exit_w_net"] = _w_net_spec(args.search_combat_exit_w_net)
    if getattr(args, "search_combat_exit_w_scale", None) is not None:
        kw["combat_exit_w_scale"] = float(args.search_combat_exit_w_scale)
    kw["pool_ahead"] = int(args.search_pool_ahead)  # a speed setting (search.py "The pool one chunk ahead")
    kw["macro_one_pass"] = bool(args.search_macro_one_pass)  # a speed setting too (the macro waves' one replay)
    if args.search_macro_w_net_pass != "wave":  # a speed setting too (the second W's passes; absent: one per wave, as before)
        kw["macro_w_net_pass"] = str(args.search_macro_w_net_pass)
    if args.search_macro_one_world:  # a speed setting too (one world for world-independent lines; absent: K worlds, as before)
        kw["macro_one_world"] = True
    if args.search_chunk is not None:
        kw["chunk"] = int(args.search_chunk)  # a speed setting too (the chunks' batch composition)
    return kw


def _charges_spec(spec) -> str:
    """A ``--combat-charges`` value as `search_kw_of` passes it on: the comma list, ``""`` when empty or ``none`` (no parse
    here: `search.Lookahead` validates it)."""
    if spec is None or str(spec).strip().lower() in ("", "none"):
        return ""
    return str(spec)


def _k_kinds(spec) -> str | None:
    """A ``--search-macro-k-kinds`` value as `search_kw_of` passes it on: the spec (a string, as the run gave it), None when
    empty or ``none`` (`search.parse_macro_k_kinds` reads it; no parse here: the bridge calls `search_kw_of` without torch)."""
    if spec is None or (isinstance(spec, str) and spec.strip().lower() in ("", "none")):
        return None
    return spec


def search_kw_refusal(kw: dict) -> str | None:
    """Why `search.Lookahead` would refuse the combination of settings ``kw`` (`search_kw_of`'s: a
    checkpoint's search with ``eval.py``'s overrides), as an ``eval.py`` message naming its flags, or
    None. ``main`` checks it before any episode runs, so a refused override is an error message, not
    a traceback from the first lookahead pass. Only the combinations; the range checks stay
    `Lookahead`'s."""
    from .search import COMBAT_KINDS, MACRO_KINDS, kind_names

    if isinstance(kw.get("kinds"), str):  # a value naming MATCH_GAME (never searched) or an unknown kind: refused up front
        try:
            kind_names(kw["kinds"], ("TERMINAL", *COMBAT_KINDS, *MACRO_KINDS))
        except ValueError as e:
            return f"--search-kinds: {e}"
    horizon, depth = kw.get("horizon", "ply"), int(kw.get("depth", 1))
    turns, k = int(kw.get("horizon_turns", 1)), int(kw.get("combat_k", 1))
    if turns > 1 and horizon != "turn":
        return (f"--search-horizon-turns {turns} closes the turn horizon's lines N turns ahead, but the checkpoint's search "
                f"horizon is {horizon} (the ply horizon has no turns)")
    if turns > 1 and depth == 2:
        return f"--search-horizon-turns {turns} has no second ply (it runs under the ply horizon): it needs --search-depth 1"
    if k > 1 and depth == 2:
        return f"--search-combat-k {k} (K worlds at combat roots) has no second ply: it needs --search-depth 1"
    if kw.get("take_free_kills") and horizon != "turn":
        return f"--search-take-free-kills 1 takes kills in the turn horizon's lines, but the checkpoint's search horizon is {horizon}"
    if (kw.get("v_rows") or "all") == "turn_start" and (horizon != "turn" or depth != 1):
        # (ppo.py --v-rows turn_start: the checkpoint's V has targets at the turn starts alone; `search.Lookahead` refuses too)
        return (f"the checkpoint's V is trained at the turn starts alone (--v-rows turn_start), but the search's horizon is {horizon} "
                f"at depth {depth}, which reads V at every child: it needs the turn horizon (the checkpoint's --search-horizon turn) "
                "and --search-depth 1")
    if (kw.get("combat_exit") or "w") != "w" and (kw.get("chains") or "step") != "semi":
        return (f"--combat-exit {kw.get('combat_exit')} prices the combat lines' exits "
                + ("with the constant C" if kw.get("combat_exit") == "const" else "with the macro critic W") + ": it needs the run's chains semi")
    if kw.get("combat_charges"):  # the combat charges (`combat_charges`): under the run's const_diff, the items among its resets
        from . import combat_charges as cc
        from . import combat_exit as cx

        try:
            cc.check_settings(kw["combat_charges"], kw.get("chains") or "step", kw.get("combat_exit") or "w",
                              cx.parse_reset(kw.get("combat_exit_reset") or cx.DEFAULT_RESET))
        except ValueError as e:
            return f"{e} (the checkpoint's)"
    leaf, rooms = kw.get("macro_leaf") or "combat_start", kw.get("macro_rollout_rooms") or "all"
    if rooms == "to_elite_boss" and leaf != "fight_end":  # the dynamic leaf (`search`'s module docs "The dynamic leaf")
        return (f"--search-macro-rollout-rooms to_elite_boss closes a line after its first ELITE or BOSS fight or its N-th fight "
                f"(--search-macro-fights): it needs --search-macro-leaf fight_end, not {leaf}")
    if rooms != "all" and leaf != "fight_end":
        return f"--search-macro-rollout-rooms {rooms} names the fights a line plays out: it needs --search-macro-leaf fight_end, not {leaf}"
    if not kw.get("w_at_x0", True):
        # The x0-free macro critic (the run's --macro-x0-node 0; `search`'s module docs): W untrained at a fight's first
        # decision, where the old leaf and elite_boss's other fights close their lines (to_elite_boss plays every fight).
        # (`search` imports torch, which every caller of this function has loaded already; `search_kw_of`, the bridge's,
        # needs none.)
        from .search import names_macro_kind

        macro = names_macro_kind(kw.get("kinds", "combat"))
        if macro and leaf == "combat_start":
            return ("the checkpoint's macro critic was trained without the fights' first decisions (--macro-x0-node 0), but "
                    "--search-macro-leaf combat_start prices W there: use --search-macro-leaf fight_end")
        if macro and rooms not in ("all", "to_elite_boss"):
            return (f"the checkpoint's macro critic was trained without the fights' first decisions (--macro-x0-node 0), but "
                    f"--search-macro-rollout-rooms {rooms} closes the other fights' lines there: use --search-macro-rollout-rooms all "
                    "(or to_elite_boss) with --search-macro-leaf fight_end")
    ceiling, cap = int(kw.get("macro_ceiling", 400)), int(kw.get("macro_max_plies", 24))
    if ceiling < cap + 1:
        return (f"--search-macro-ceiling {ceiling} bounds a macro line's total plies, the root option and --search-macro-max-plies "
                f"{cap} out of combat included: it needs at least {cap + 1}")
    temp = float(kw.get("macro_prior_temp", 1.0))
    if not (math.isfinite(temp) and temp > 0):
        return f"--search-macro-prior-temp {temp} is T in l / T + beta * q: it must be positive"
    act_temp = kw.get("macro_act_temp")
    if act_temp is not None and not (math.isfinite(float(act_temp)) and float(act_temp) > 0):
        return f"--search-macro-act-temp {act_temp} is T_ACT in the acting score l / T_ACT + beta * q: it must be finite and positive"
    delta = float(kw.get("macro_delta") or 0.0)  # the macro cutoff (`search`'s module docs "The macro cutoff (delta)")
    if not (math.isfinite(delta) and delta >= 0):
        return f"--search-macro-delta {kw.get('macro_delta')} is the macro cutoff in q units: it must be finite and >= 0 (0: the raw q)"
    # The N-fight rollout leaf (`search`'s module docs).
    fights = int(kw.get("macro_fights") or 1)
    if fights > 1 and leaf != "fight_end":
        return f"--search-macro-fights {fights} plays the fights out: it needs --search-macro-leaf fight_end, not {leaf}"
    if fights > 1 and rooms not in ("all", "to_elite_boss"):
        return (f"--search-macro-fights {fights} counts every fight a line plays: it needs --search-macro-rollout-rooms all (or "
                f"to_elite_boss), not {rooms} (elite_boss needs --search-macro-fights 1)")
    if kw.get("macro_waypoint") and leaf != "fight_end":  # the waypoint close (`search`'s module docs "The waypoint close")
        return f"--search-macro-waypoint 1 runs a macro line past its fight's end to the next MAP node: it needs --search-macro-leaf fight_end, not {leaf}"
    if kw.get("macro_waypoint") and rooms == "elite_boss":
        return ("--search-macro-waypoint 1 closes a macro line at a MAP node, but --search-macro-rollout-rooms elite_boss closes a line "
                "entering a hallway fight at its first decision (no waypoint): use all or to_elite_boss")
    if kw.get("macro_waypoint_map") and not (kw.get("macro_waypoint") or kw.get("macro_fork") or kw.get("macro_one_room")
                                             or kw.get("macro_ahead")):
        return ("--search-macro-waypoint-map 1 values a line the ceiling cuts at the last MAP node it passed, a record of the waypoint "
                "close (or the fork close): it needs --search-macro-waypoint 1 (or --search-macro-fork 1; --search-macro-one-room 1 "
                "and --search-macro-ahead M take it and read nothing of it)")
    if (kw.get("w_rows") or "all") == "map" and not (kw.get("macro_one_room") or kw.get("macro_ahead") is not None):
        from .search import names_macro_kind

        if names_macro_kind(kw.get("kinds") if kw.get("kinds") is not None else "all"):
            # (ppo.py --w-rows map: the checkpoint's W has targets at the map selection screens alone; `search.Lookahead` refuses too)
            return ("the checkpoint's W is trained at the map selection screens alone (--w-rows map), but the search's macro lines "
                    "do not close there: it needs --search-macro-one-room 1 (the checkpoint's own setting) or --search-macro-ahead M, "
                    "or a search of the combat kinds alone (--search-kinds combat)")
    if kw.get("macro_one_room"):  # the one room close (`search`'s module docs "The one room close")
        if leaf != "fight_end":
            return (f"--search-macro-one-room 1 plays a macro line's room out (its fight too) to the next MAP decision: it needs "
                    f"--search-macro-leaf fight_end, not {leaf}")
        if rooms != "all":
            return (f"--search-macro-one-room 1 closes a macro line at the first map selection screen after its root's step, never at a fight's "
                    f"start or end: it replaces --search-macro-rollout-rooms {rooms}; give --search-macro-rollout-rooms all")
        if kw.get("macro_waypoint"):
            return ("--search-macro-one-room 1 and --search-macro-waypoint 1 are two close rules for a macro line: give one "
                    "(--search-macro-waypoint 0)")
        if kw.get("macro_fork"):
            return "--search-macro-one-room 1 and --search-macro-fork 1 are two close rules for a macro line: give one"
    if kw.get("macro_ahead") is not None:  # the floors ahead close (`search`'s module docs "The floors ahead close")
        m = kw["macro_ahead"]
        if isinstance(m, bool) or not isinstance(m, int) or m < 1:
            return f"--search-macro-ahead {m}: the floors ahead a macro line closes at, an integer >= 1 (0: off)"
        if leaf != "fight_end":
            return (f"--search-macro-ahead {m} plays a macro line's floors out (their fights too) to a map selection screen: it needs "
                    f"--search-macro-leaf fight_end, not {leaf}")
        if rooms != "all":
            return (f"--search-macro-ahead {m} closes a macro line at a map selection screen {m} floor(s) ahead, never at a fight's start "
                    f"or end: it replaces --search-macro-rollout-rooms {rooms}; give --search-macro-rollout-rooms all")
        for key, flag in (("macro_one_room", "--search-macro-one-room 1"), ("macro_waypoint", "--search-macro-waypoint 1"),
                          ("macro_fork", "--search-macro-fork 1")):
            if kw.get(key):
                return f"--search-macro-ahead {m} and {flag} are two close rules for a macro line: give one"
        if kw.get("macro_one_world"):
            return (f"--search-macro-ahead {m} and --search-macro-one-world 1: one world for world-independent lines is built on the one "
                    "room close alone (a +M line always enters a new room before its close, which reads its world: the rule "
                    "would free no option): drop --search-macro-one-world")
    if kw.get("macro_w_net"):  # the second W at the one room close (`search`'s module docs of that name)
        if not (kw.get("macro_one_room") or kw.get("macro_ahead")):
            return ("--search-macro-w-net (a second network as W, its output a win logit) values a macro line at its one room close "
                    "alone: it needs --search-macro-one-room 1 (or --search-macro-ahead M)")
        if int(kw.get("macro_k_max") or 0):
            return (f"--search-macro-w-net makes the macro q a win probability, and the adaptive expansion's rule (macro_k_max "
                    f"{kw.get('macro_k_max')}) is not built for it: give --search-macro-k-max 0 (a fixed K)")
        if not os.path.isfile(kw["macro_w_net"]):
            return f"--search-macro-w-net {kw['macro_w_net']}: no such file (a W fit's checkpoint: wfit2's final.pt)"
    if kw.get("combat_exit_w_net") or kw.get("combat_exit_w_scale") is not None:
        # The separate W in the combat exit term (`search`'s module docs of that name; `Lookahead._exit_w_setup` has the rest:
        # the network's tables).
        net, scale = kw.get("combat_exit_w_net"), kw.get("combat_exit_w_scale")
        what = "--search-combat-exit-w-net (the separate W in the combat exit term)"
        if not net:
            return (f"--search-combat-exit-w-scale {scale} is the multiplier of the separate W in the combat exit term: it needs "
                    "--search-combat-exit-w-net")
        if scale is None:
            return f"{what} needs --search-combat-exit-w-scale, the multiplier of its win probabilities (the user's 4): no default"
        if isinstance(scale, bool) or not isinstance(scale, (int, float)) or not math.isfinite(float(scale)) or float(scale) <= 0:
            return f"--search-combat-exit-w-scale {scale!r}: the multiplier of the separate W's win probabilities, a finite number > 0"
        if kw.get("combat_v_net") or kw.get("combat_w_net"):
            return (f"{what} is refused beside --search-combat-v-net and --search-combat-w-net: the win-probability mode values a "
                    "line that leaves its fight "
                    "by --search-combat-w-net over its rerolls and has no exit term to price")
        if (kw.get("combat_exit") or "w") != "const_diff":
            return (f"{what} prices the W differences of the combat exit term C + W(y') - W(y°) and of the combat charges: the "
                    f"exit term is {kw.get('combat_exit') or 'w'!r} (the checkpoint's or --combat-exit): it needs --combat-exit "
                    "const_diff")
        from .search import names_macro_kind

        if names_macro_kind(kw.get("kinds", "combat")) and not kw.get("macro_w_net"):
            return (f"{what}: the out-of-combat kinds searched (--search-kinds {kw.get('kinds')!r}) value their macro lines with the "
                    "checkpoint's own W, which the separate W replaces wherever W is read (the user, 2026-11-18): search the "
                    "combat kinds alone (--search-kinds combat), or give --search-macro-w-net")
        if not os.path.isfile(net):
            return f"{what} {net}: no such file (a W fit's checkpoint: wfit2's final.pt)"
    if kw.get("combat_v_net") or kw.get("combat_w_net") or kw.get("combat_rerolls") is not None:
        # The win-probability mode of the combat search (`search`'s module docs of that name; `Lookahead` has the rest:
        # the env's episodes and afterstate nodes, the schema, the networks' tables).
        v, w, n = kw.get("combat_v_net"), kw.get("combat_w_net"), kw.get("combat_rerolls")
        mode = f"{'--search-combat-v-net' if v else '--search-combat-w-net'} (the win-probability mode of the combat search)"
        if not v and not w:
            return "--search-combat-rerolls is the win-probability mode's of the combat search: it needs --search-combat-w-net"
        if not w:
            return (f"{mode} values a line that wins its fight by the W network at the next map selection screen: it needs "
                    "--search-combat-w-net")
        for flag, path in (("--search-combat-v-net", v), ("--search-combat-w-net", w)):
            if path and not os.path.isfile(path):
                return f"{flag} {path}: no such file (a fit's checkpoint in wfit2's format: final.pt)"
        if n is not None and (isinstance(n, bool) or not isinstance(n, int) or n < 0):
            return f"--search-combat-rerolls {n!r}: the rerolls of a line that wins its fight, an integer >= 0 (0: no redraw)"
        if horizon != "turn":
            return f"{mode} reads V at a turn boundary, but the checkpoint's search horizon is {horizon}"
        if not v:  # (W alone: `search.COMBAT_NO_V_TURNS`, `search.COMBAT_NO_V_PLIES`)
            from .search import COMBAT_NO_V_PLIES, COMBAT_NO_V_TURNS, parse_combat_hard

            try:
                hard = parse_combat_hard(kw.get("combat_hard"))
            except ValueError as e:
                return f"--search-combat-hard: {e}"
            turns = min([int(kw.get("horizon_turns") or 1)] + ([hard["turns"]] if hard else []))
            plies = min([int(kw.get("max_plies") or 1)] + ([hard["plies"]] if hard else []))
            if turns < COMBAT_NO_V_TURNS or plies < COMBAT_NO_V_PLIES:
                return (f"{mode} without --search-combat-v-net has no value for a line that stops at a turn boundary: its lines must "
                        f"run to their fight's end, --search-horizon-turns (and --search-combat-hard's turns) at least "
                        f"{COMBAT_NO_V_TURNS}, not {turns}, and --search-max-plies (and --search-combat-hard's plies) at least "
                        f"{COMBAT_NO_V_PLIES}, not {plies}")
        if depth == 2:
            return f"{mode} has no second ply: it needs --search-depth 1"
        if (kw.get("combat_exit") or "w") != "w":
            return (f"{mode}: the combat exit term (the checkpoint's --combat-exit {kw.get('combat_exit')}, in the reward's units) "
                    "is refused beside it: pass --combat-exit w (critic_rows --search-kw: \"combat_exit\": \"w\")")
        if kw.get("combat_charges"):
            return (f"{mode}: the combat charges (the checkpoint's --combat-charges {kw.get('combat_charges')}, prices in the "
                    "reward's units) are refused beside it: pass --combat-charges none")
        if int(kw.get("combat_k_max") or 0):
            return (f"{mode}: the adaptive expansion (--search-combat-k-max {kw.get('combat_k_max')}: margins in the reward's "
                    "units) is not built for it: give --search-combat-k-max 0 (a fixed K)")
        if kw.get("combat_hard"):  # (the hard class's own expansion: a spec that does not parse has its message below)
            from .search import parse_combat_hard

            try:
                k_max = parse_combat_hard(kw["combat_hard"])["k_max"]
            except ValueError:
                k_max = 0
            if k_max:
                return (f"{mode}: the hard class's adaptive expansion (--search-combat-hard's k_max {k_max}: margins in the "
                        "reward's units) is not built for it: give k_max=0 or leave it out (a fixed K)")
        if not kw.get("close_on_win"):
            return (f"{mode}: a fight won straight into another fight is valued by V at the won row: it needs "
                    "--search-close-on-win 1")
        from .search import names_macro_kind

        if names_macro_kind(kw.get("kinds", "combat")) and kw.get("macro_beta") is None:
            return (f"{mode}: --search-beta now multiplies a probability at the combat roots, and the macro roots' scale would "
                    "follow it: give --search-macro-beta (the macro roots' own)")
    if (kw.get("macro_w_net_pass") or "wave") != "wave":
        from .search import W_NET_PASSES

        if kw["macro_w_net_pass"] not in W_NET_PASSES:
            return f"--search-macro-w-net-pass {kw['macro_w_net_pass']!r}: one of {W_NET_PASSES}"
        if not kw.get("macro_w_net"):
            return (f"--search-macro-w-net-pass {kw['macro_w_net_pass']} sets the passes of the second W at the one room close: "
                    "it needs --search-macro-w-net")
    if kw.get("macro_one_world"):  # one world for world-independent lines (`search`'s module docs of that name)
        if not kw.get("macro_one_room"):
            return ("--search-macro-one-world 1 plays a one room line that reads nothing of its determinized world in one world "
                    "instead of K: it needs --search-macro-one-room 1")
        if int(kw.get("macro_k_max") or 0):
            return (f"--search-macro-one-world 1 gives an option's K worlds one line's value, on which the adaptive expansion's "
                    f"rule (macro_k_max {kw.get('macro_k_max')}) is not built: give --search-macro-k-max 0 (a fixed K)")
        if kw.get("macro_k_kinds"):
            return ("--search-macro-one-world 1 is built for one K at every root: K by kind (--search-macro-k-kinds) is refused "
                    "beside it")
    if kw.get("macro_fork"):  # the fork close (`search`'s module docs "The fork close")
        if leaf != "fight_end":
            return f"--search-macro-fork 1 runs a macro line through its fights to a MAP fork: it needs --search-macro-leaf fight_end, not {leaf}"
        if rooms != "all":
            return (f"--search-macro-fork 1 closes a macro line at a MAP fork after its N-th fight or at a new act's first map choice, never "
                    f"at an ELITE or a BOSS fight's end: it replaces --search-macro-rollout-rooms {rooms}; give --search-macro-rollout-rooms all")
        if kw.get("macro_waypoint"):
            return "--search-macro-fork 1 and --search-macro-waypoint 1 are two close rules for a macro line: give one (--search-macro-waypoint 0)"
        if int(kw.get("macro_ceiling", 400)) < 1000:  # (the ceiling is its one bound: a checkpoint's 400 would silently cut Act 3's lines)
            return (f"--search-macro-fork 1: the ceiling is the fork close's one bound and {kw.get('macro_ceiling', 400)} is below the 1,000 plies it "
                    "plays under (the user, 2026-10-29): pass --search-macro-ceiling 1000")
    if kw.get("combat_hard"):  # the combat search by room (`search`'s module docs of that name)
        from .search import parse_combat_hard

        try:
            parse_combat_hard(kw["combat_hard"])
        except ValueError as e:
            return f"--search-combat-hard: {e}"
        if horizon != "turn":
            return f"--search-combat-hard gives the hard combat roots their own turns and ply bound, but the checkpoint's search horizon is {horizon}"
        if depth == 2:
            return "--search-combat-hard has no second ply (its lines run under the turn horizon): it needs --search-depth 1"
    if kw.get("combat_sure") is not None:  # the sure roots of the combat search (`search`'s module docs; `critic_rows --search-kw`'s key)
        from .search import parse_combat_hard, parse_combat_sure

        try:
            sure = parse_combat_sure(kw["combat_sure"])
            hard = parse_combat_hard(kw.get("combat_hard"))
        except ValueError as e:
            return f"--search-kw: {e}"
        if not kw.get("combat_w_net"):
            return ("--search-kw: combat_sure compares a combat root's win probability with its threshold: it needs the "
                    "win-probability mode (combat_w_net)")
        least = min([int(kw.get("combat_k") or 1)] + ([hard["k"]] if hard else []))
        if sure["k"] > least:
            return f"--search-kw: combat_sure's k {sure['k']} (the probe's worlds) must be at most each class's K, not above {least}"
    if kw.get("combat_prefight") is not None and not kw.get("combat_w_net"):
        return "--search-kw: combat_prefight reads the W network at the map screen before a fight: it needs combat_w_net"
    if kw.get("combat_race") is not None and not (kw.get("combat_w_net") and kw.get("combat_hard") and horizon == "turn"):
        return "--search-kw: combat_race needs the win-probability mode (combat_w_net), combat_hard and the turn horizon"
    if kw.get("macro_staged") is not None:  # the staged macro search (`search`'s module docs of that name; `critic_rows --search-kw`'s key)
        from .search import names_macro_kind, parse_staged

        try:
            parse_staged(kw["macro_staged"])
        except ValueError as e:
            return f"--search-kw: {e}"
        if not names_macro_kind(kw.get("kinds", "combat")):
            return ("--search-kw: macro_staged stages the out-of-combat roots' search, but no out-of-combat kind is searched "
                    f"(kinds {kw.get('kinds', 'combat')!r})")
        if leaf != "fight_end" or rooms != "all":
            return ("--search-kw: macro_staged's screen and confirmation close their lines at a map selection screen M floors "
                    f"ahead: it needs macro_leaf fight_end and macro_rollout_rooms all, not {leaf} and {rooms}")
        if delta:
            return f"--search-kw: macro_staged's rules read the raw q: the macro cutoff (macro_delta {delta}) is refused beside it"
        if act_temp is not None and float(act_temp) != temp:
            return (f"--search-kw: macro_staged acts by its own rule (greedy unless a switch is confirmed): an acting temperature "
                    f"other than the prior's (macro_act_temp {act_temp}, macro_prior_temp {temp}) is refused beside it")
    # K by kind and the adaptive expansion at macro roots (`search`'s module docs).
    from .search import format_macro_k_kinds, parse_macro_k_kinds

    try:
        kinds = parse_macro_k_kinds(kw.get("macro_k_kinds"))
    except ValueError as e:
        return str(e)
    k, m = int(kw.get("macro_k", 4)), int(kw.get("macro_k_max") or 0)
    if m and m <= k:
        return f"--search-macro-k-max {m} is the macro roots' adaptive expansion's worlds: it needs more than --search-macro-k {k}"
    if m and (k < 2 or any(x < 2 for x in (kinds or {}).values())):
        return (f"--search-macro-k-max {m} (the adaptive expansion) needs every macro root's K >= 2: --search-macro-k {k}, "
                f"--search-macro-k-kinds {format_macro_k_kinds(kinds)}")
    c = float(2.0 if kw.get("macro_k_c") is None else kw["macro_k_c"])
    if not (math.isfinite(c) and c >= 0):
        return f"--search-macro-k-c {c} is the macro expansion's threshold in standard errors: it must be >= 0"
    # The expansion's contenders and standard error (`search`'s module docs "The expansion's contenders and standard error").
    from .search import EXPAND_RULES, EXPAND_SES

    rule, se = kw.get("expand_rule") or "q", kw.get("expand_se") or "unpaired"
    if rule not in EXPAND_RULES:
        return f"--search-expand-rule {rule} is the expansion's contenders: it must be one of {', '.join(EXPAND_RULES)}"
    if se not in EXPAND_SES:
        return f"--search-expand-se {se} is the expansion's standard error: it must be one of {', '.join(EXPAND_SES)}"
    beta = float(kw.get("beta", 10.0))
    m_beta = beta if kw.get("macro_beta") is None else float(kw["macro_beta"])
    if rule != "q" and ((int(kw.get("combat_k_max") or 0) and not beta > 0) or (m and not m_beta > 0)):
        return (f"--search-expand-rule {rule} ranks the options by q_bar + l / beta: it needs --search-beta > 0 (and "
                f"--search-macro-beta > 0 with --search-macro-k-max) where an expansion is on, not beta {beta}, macro beta {m_beta}")
    return None


# The ``scalars`` columns every `play_decisions` row records (the value report's turn buckets and
# macro rows read them); a caller names more.
DECISION_SCALARS = ("turn", "decision_kind")


class _Trace:
    """The open episodes' per-step columns of ``n`` envs (`play_decisions`): a window of steps
    indexed ``step % rows``, grown (doubled) when an episode would outlast it, so an episode's
    decisions are one strided read of column ``i`` however long it ran."""

    def __init__(self, n: int, dtypes: dict[str, np.dtype], rows: int = 1024):
        self.n, self.rows = n, rows
        self.buf = {k: np.zeros((rows, n), dtype=dt) for k, dt in dtypes.items()}

    def put(self, step: int, name: str, x: np.ndarray) -> None:
        self.buf[name][step % self.rows] = x

    def fit(self, oldest: int, step: int) -> None:
        """Makes room for ``step`` while keeping every step from ``oldest`` (the earliest open
        episode's first decision) readable."""
        if step - oldest < self.rows:
            return
        rows = self.rows
        while step - oldest >= rows:
            rows *= 2
        keep = np.arange(oldest, step)
        for k, b in self.buf.items():
            new = np.zeros((rows, self.n), dtype=b.dtype)
            new[keep % rows] = b[keep % self.rows]
            self.buf[k] = new
        self.rows = rows

    def read(self, name: str, i: int, first: int, last: int) -> np.ndarray:
        """Env ``i``'s values of steps ``first..last`` (inclusive), in time order."""
        return self.buf[name][np.arange(first, last + 1) % self.rows, i]


def play_decisions(env_config, seeds, act, rewarder, macro_rewarder=None, num_envs=256, num_threads=None,
                   max_steps=200_000, scalars: tuple[str, ...] = (), skip_finished: bool = False,
                   progress_every: float = 60.0, journal=None, queue=None) -> dict:
    """Plays one episode per seed (env ``i`` the seeds ``i, i + n, ...``) and returns every agent
    decision of them: the machinery under `value_report` and `sts_train.critic_rows`.

    ``act(ring, slot) -> (actions [n], values)``: the actions for the decisions in ``slot`` and a
    dict of per-env numbers to record with them (each ``[n]``; a None entry is skipped). An
    ``act`` with ``bind(env, ring)`` (`search.search_policy`) is bound after the reset, as
    `run_episodes` binds a policy. ``rewarder`` is a fresh `rewards.Rewarder` (the run reward:
    the full return ``G``), ``macro_rewarder`` another (the macro reward: ``R``; None: the run
    reward again); under their floor refund (the run's ``--floor-refund``) the env's terminations
    are the refund's terminals, so ``G`` and ``R`` are the returns the critics trained on. ``scalars``: the observation's ``scalars`` columns to record per decision
    besides `DECISION_SCALARS`. ``skip_finished`` (`run_episodes`' ``--search-skip-finished``; module docs "The finished
    envs' search"): an ``act`` that takes a skip mask (``takes_skip``) gets ``skip`` = the envs whose seeds are all read (their
    games are never recorded), so a search spends nothing on them; the recorded games move only by the leaf passes' batch
    composition (float rounding at near-ties, the drift the project accepts across env counts). The ``values`` keep their names as columns (one that would
    overwrite another column is refused), as float64; the first call's keys fix the columns. Every ``progress_every`` seconds
    (0: never) a line on stderr says what `run_episodes`' does: the episodes done, the envs still playing, the step, the elapsed
    time and the longest running game (a long play, such as a search eval, shows its progress; nothing it plays changes), and
    after them ``act.progress()``'s text when the act has one and it is not empty (`search.search_policy`'s: the staged macro
    search's counts so far).

    ``journal`` (a `sts_train.play_journal.PlayJournal`; None, the default: the play of before, nothing written): the play
    is recorded as it goes and a resumed play continues a recorded one (its module docs). Each step's actions and values
    are written to it right after ``act`` returns them (with ``act.journal()``'s record of the call, when it has one), each
    finished game gets its line, and a journal opened on a recorded play (``journal.resume_steps`` > 0) replays its steps
    first: the same loop with each recorded step's actions and values in ``act``'s place (no pass, no search;
    ``act.replay(ring, slot, record, last)``, when it has one, lets the act's own trackers observe the row), the env
    stepped through the recorded actions (the engine is deterministic for its seeds and actions: every row's scalars, mask
    and observation tables' hashes are checked against the record's digest, `play_journal.JournalError` at the first that
    differs), so the rewarders,
    the open episodes' rows, the finished episodes and the seed queues are where the recorded play left them, and the play
    goes on from there. The journal reads the play and writes files: it changes nothing that is played.

    ``queue`` (a `sts_train.play_queue.PlayQueue` over ``seeds``, needs ``journal``; None, the default: env ``i``'s fixed seeds
    above): the games are dealt one by one as envs come free, from one list that other plays draw from too, and the result
    holds the games dealt to this play (``seeds`` in it: their list, in the order of the deals). An env whose game ended has
    begun an episode nobody reads by the time it is dealt the next one (the engine starts one inside the step that ends a
    game): it ends its turns there until it dies, some tens of steps, never searched, and the dealt game starts then. Each
    step's record holds the games dealt since the last one, so a resume deals them again to the same envs.

    Returns ``{"rows", "episodes", "errors", "steps", "schema"}``. ``episodes`` has one entry per
    episode of a wanted seed, in the order they ended (`value_report`'s bookkeeping: an env's
    queue counts its episodes down; past it, training seeds are ignored): ``seed``, ``start`` (its
    first row), ``n`` (its decisions), ``terminated``, ``truncated``, ``engine_error`` (an episode
    the engine cut: truncated, ENGINE_ERROR), ``outcome`` and the ``ep_stats`` columns ``win``,
    ``act``, ``floor``, ``heart_killed`` (0 on a schema without it). ``rows`` are the episodes'
    decisions, episode after episode, each in time order: each ``values`` entry, ``r`` and ``rm``
    (the step's run and macro rewards, float64), ``G`` and ``R`` (their sums from the decision to
    the episode's end, float64, summed from the end as `value_report` always did), ``turn``,
    ``decision_kind``, each of ``scalars`` (int32) and ``action`` (int32). A truncated episode's
    returns stop at the cut: incomplete, so its rows are for the caller to keep apart
    (``terminated``). ``errors`` counts the episodes cut by the engine; ``schema`` is the env's."""
    seeds = np.asarray(seeds, dtype=np.uint64)
    n = max(1, min(num_envs, len(seeds)))
    config = dict(env_config)
    config.setdefault("illegal", "flag")
    max_steps = max(max_steps, run_step_budget(config, len(seeds) if queue is not None else -(-len(seeds) // n)))
    env = VecEnv(n, num_threads, seed=0, config=config)
    s = env.schema()
    wanted = {int(x) for x in seeds}
    left = []
    dealer = None
    if queue is not None:
        if journal is None:
            raise ValueError("play_decisions: a queue's games are held by the play's journal: pass journal")
        dealer = _Dealer(env, queue, journal, n)
        left, wanted, seeds = dealer.left, dealer.seeds, np.zeros(0, dtype=np.uint64)
    else:
        for i in range(n):
            env.set_seed_queue(i, seeds[i::n])
            left.append(len(seeds[i::n]))
    ring = env.alloc_ring(2)
    env.reset(0)
    rewarder.reset(ring["monsters"][0])
    if macro_rewarder is not None:
        macro_rewarder.reset(ring["monsters"][0])
    bind = getattr(act, "bind", None)
    if bind is not None:
        bind(env, ring)
    names = list(dict.fromkeys(DECISION_SCALARS + tuple(scalars)))
    cols = {k: s.col("scalars", k) for k in names}
    ep_names = {c.name for c in s["ep_stats"].columns}
    ep_cols = {k: s.col("ep_stats", k) for k in ("outcome", "win", "act", "floor", "heart_killed") if k in ep_names}
    code_engine = s.code("error_code", "ENGINE_ERROR")
    trace: _Trace | None = None
    first = np.zeros(n, dtype=np.int64)  # each env's open episode's first step
    rows: dict[str, list[np.ndarray]] = {}
    episodes: dict[str, list] = {k: [] for k in ("seed", "start", "n", "terminated", "truncated", "engine_error", "outcome",
                                                 "win", "act", "floor", "heart_killed")}
    total = cut = 0
    col_act, col_floor, col_room = s.col("scalars", "act"), s.col("scalars", "floor"), s.col("scalars", "room_kind")
    t_start = last_progress = time.monotonic()
    # The play journal (the docs above): the recorded steps a resume replays, and whether the play is past them.
    recorded = 0 if journal is None else int(journal.resume_steps)
    went_live = journal is None

    def in_flight(step: int) -> dict[int, int]:
        """The wanted games in play before ``step``'s decisions: seed -> the decisions it has taken (the seed is the one
        the env's queue handed out last, as the progress line reads it)."""
        out = {}
        if dealer is not None:
            return {int(dealer.seed[i]): step - int(first[i]) for i in np.flatnonzero(dealer.on)}
        for i in range(n):
            mine = seeds[i::n]
            k = len(mine) - env.seed_queue_len(i) - 1
            if left[i] > 0 and 0 <= k < len(mine):
                out[int(mine[k])] = step - int(first[i])
        return out

    for step in range(max_steps):
        if not any(left):
            break
        si, so = step % 2, (step + 1) % 2
        if step < recorded:  # a resume: the recorded step in the act's place (its trackers observe the row; no pass, no search)
            a, values = journal.replay(step, ring, si, act)
        else:
            if not went_live:  # the recorded steps are replayed: the play goes on from here
                journal.live(step, in_flight(step), act)
                went_live = True
            if skip_finished and getattr(act, "takes_skip", False):  # the finished envs play unread games: no search for them
                a, values = act(ring, si, skip=np.array([x == 0 for x in left], dtype=bool) if dealer is None else ~dealer.on)
            else:
                a, values = act(ring, si)
            if dealer is not None:  # (an env waiting for its dealt game to start: its unread episode ends its turns)
                a = dealer.hurry(a, ring, si)
            if journal is not None:  # written before the env steps: a stop from here on costs nothing of this step
                journal.record(step, a, values, ring, si, act, **({} if dealer is None else {"deals": dealer.take()}))
        a = np.ascontiguousarray(a, dtype=np.int32)
        values = {k: np.asarray(v, dtype=np.float64) for k, v in values.items() if v is not None}
        if trace is None:
            fixed = {k: np.int32 for k in names} | {"action": np.int32, "r": np.float64, "rm": np.float64}
            clash = sorted(set(values) & (set(fixed) | {"G", "R"}))
            if clash:
                raise ValueError(f"play_decisions: the values {clash} would overwrite columns of the rows")
            trace = _Trace(n, {k: np.float64 for k in values} | fixed)
        # The window keeps the open episodes still to be read: an env whose queue is done (``left``
        # 0) plays training seeds that are never read, so its episode does not hold the window open.
        live = [int(first[i]) for i in range(n) if left[i] > 0 and (dealer is None or dealer.on[i])]
        if live:
            trace.fit(min(live), step)
        for k, v in values.items():
            trace.put(step, k, v)
        sc = ring["scalars"][si]
        for k, c in cols.items():
            trace.put(step, k, sc[:, c])
        trace.put(step, "action", a)
        env.step(a, so)
        done = rollout.done(ring)[so]
        err = ring["error_code"][so]
        bad = np.nonzero((err != 0) & (err != code_engine))[0]
        if len(bad):  # an illegal action: the policy's bug, not the engine's
            raise RuntimeError(f"illegal actions (env error codes {err[bad]}) at envs {bad}")
        # The floor refund's terminals (`rewards`' module docs): the env's terminations (a cap's truncation, under caps_lose 0
        # alone, leaves its episode incomplete: the value summary skips it, the critic rows mark it).
        ended = ring["terminated"][so].astype(bool)
        r = rewarder(ring["events"][so], done, ring["monsters"][so], ring["ep_stats"][so], ended)
        rm = macro_rewarder(ring["events"][so], done, ring["monsters"][so], ring["ep_stats"][so], ended) if macro_rewarder is not None else r
        trace.put(step, "r", r)
        trace.put(step, "rm", rm)
        for i in np.nonzero(done)[0]:
            st = ring["ep_stats"][so, i]
            seed = int(rollout.episode_seeds(st, s))
            if seed in wanted and left[i] > 0 and (dealer is None or dealer.on[i]):
                left[i] -= 1
                engine = bool(err[i] == code_engine)
                cut += int(engine)
                k = step - int(first[i]) + 1
                ep = {"seed": seed, "start": total, "n": k, "terminated": bool(ring["terminated"][so, i]),
                      "truncated": bool(ring["truncated"][so, i]), "engine_error": engine}
                ep |= {name: int(st[ep_cols[name]]) if name in ep_cols else 0 for name in ("outcome", "win", "act", "floor", "heart_killed")}
                for key, val in ep.items():
                    episodes[key].append(val)
                cols_i = {key: trace.read(key, int(i), int(first[i]), step) for key in trace.buf}
                # The returns from each decision to the end, summed from the end (float64, in the
                # order `value_report` always summed them: 0.0 + r[-1], then + r[-2], ...).
                cols_i["G"] = np.cumsum(cols_i["r"][::-1])[::-1]
                cols_i["R"] = np.cumsum(cols_i["rm"][::-1])[::-1]
                for key, val in cols_i.items():
                    rows.setdefault(key, []).append(val)
                total += k
                if journal is not None:  # the finished game's line (a replayed step's: only where the record lacks it)
                    journal.game(ep, step, int(i))
            elif dealer is None and env.seed_queue_len(i) == 0:
                left[i] = 0
            first[i] = step + 1
        if dealer is not None and done.any():
            dealer.after(done, step, recorded)
        if progress_every > 0 and time.monotonic() - last_progress >= progress_every:
            last_progress = time.monotonic()
            playing = [i for i in range(n) if left[i] > 0]
            line = (f"play_decisions: {len(episodes['seed'])}/{len(wanted)} episodes done{'' if dealer is None else ' (of those dealt)'}, {len(playing)} envs playing, "
                    f"step {step + 1}, {last_progress - t_start:.0f} s")
            if playing:
                # The running episode's decisions are its steps since it began (`first`); its seed is the one the env's
                # queue handed out last; act, floor and room are live scalars (as `run_episodes`' line).
                i = max(playing, key=lambda j: step + 1 - int(first[j]))
                mine = seeds[i::n]
                k = len(mine) - env.seed_queue_len(i) - 1
                seed = int(mine[k]) if 0 <= k < len(mine) else "?" if dealer is None else int(dealer.seed[i])
                sc_i = ring["scalars"][so][i]
                line += (f"; the longest running: seed {seed} act {int(sc_i[col_act])} floor {int(sc_i[col_floor])} "
                         f"{room_name(int(sc_i[col_room]))} {step + 1 - int(first[i])} decisions")
            more = getattr(act, "progress", None)  # (the act's own part: the staged macro search's counts, `search.search_policy`)
            more = more() if more is not None else ""
            if more:
                line += "; " + more
            print(line, file=sys.stderr, flush=True)
    else:
        raise RuntimeError(f"play_decisions did not finish in {max_steps} steps")
    if journal is not None:
        if not went_live:  # the recorded play had ended (a stop between its last step and its output): nothing left to play
            journal.live(step, {}, act)
        journal.sync()
    out_rows = {k: np.concatenate(v) for k, v in rows.items()}
    out_eps = {k: np.asarray(v, dtype=np.uint64 if k == "seed" else bool if k in ("terminated", "truncated", "engine_error") else np.int64)
               for k, v in episodes.items()}
    return {"rows": out_rows, "episodes": out_eps, "errors": cut, "steps": step, "schema": s,
            **({} if dealer is None else {"seeds": np.asarray(list(dealer.seeds), dtype=np.uint64)})}


class _Dealer:
    """`play_decisions`' games from a shared queue (its docs, ``queue``): per env the game it was dealt (``seed``), whether it
    has one not yet finished (``left``, 1 or 0) and whether it is in play (``on``: else the env still plays an unread
    episode); ``seeds`` the games dealt so far (a dict's keys: in the order of the deals)."""

    def __init__(self, env, queue, journal, n: int):
        self.env, self.queue, self.journal, self.n = env, queue, journal, n
        self.left = [0] * n
        self.seed, self.on = np.zeros(n, dtype=np.uint64), np.zeros(n, dtype=bool)
        self.seeds: dict[int, int] = {}
        self.idle: list[int] = list(range(n))  # the envs without a game
        self.new: list[list[int]] = []  # the deals the journal does not hold yet
        held = [d for step in range(journal.resume_steps) for d in journal.deals(step)]
        queue.recover(k for _, k, _ in held)
        self._next(0, int(journal.resume_steps))
        self.on[:] = np.asarray(self.left) > 0  # (the first games start with the env's reset)

    def _next(self, step: int, recorded: int) -> None:
        """The games dealt before step ``step``'s record: the recorded ones on a replayed step, else the queue's to the idle envs."""
        if step < recorded:
            deals = self.journal.deals(step)
        else:
            deals = [[i, k, seed] for i, (k, seed) in zip(self.idle, self.queue.deal(len(self.idle)))] if self.idle else []
            self.new += deals
        for i, k, seed in deals:
            self.env.set_seed_queue(i, [seed])
            self.idle.remove(i)
            self.left[i], self.seed[i], self.on[i] = 1, seed, False
            self.seeds[int(seed)] = int(k)

    def take(self) -> list[list[int]]:
        """The deals since the last record, for this step's."""
        new, self.new = self.new, []
        return new

    def hurry(self, a: np.ndarray, ring: dict, slot: int) -> np.ndarray:
        """The actions with END TURN, where legal, at the envs that wait for their dealt game to start."""
        from sts_env.layout import END_TURN

        wait = (np.asarray(self.left) > 0) & ~self.on & (ring["mask"][slot][:, END_TURN] != 0)
        return np.where(wait, np.int32(END_TURN), a) if wait.any() else a

    def after(self, done: np.ndarray, step: int, recorded: int) -> None:
        """After the env step of ``step``, whose finished games the caller has read: the envs whose dealt game has started,
        and the next games for the envs that are free."""
        now = self.env.episode_seeds()
        for i in np.flatnonzero(done):
            if self.left[i] and not self.on[i]:
                self.on[i] = now[i] == self.seed[i]
            elif not self.left[i]:
                self.on[i] = False
                if i not in self.idle:
                    self.idle.append(int(i))
        self._next(step + 1, recorded)


def value_summary(play: dict, macro: bool = False, waypoint: bool = False, turn_start: bool = False, map_select: bool = False) -> dict:
    """`value_report`'s numbers from a `play_decisions` result whose ``values`` held the routed
    value as ``value``: the terminated episodes' rows (a truncated episode's return is
    incomplete), each episode's rows from its last decision back (the order the report always
    summed in, so its numbers are the same to the bit). ``waypoint`` (with ``macro``): the ``waypoint`` block, W at the MAP
    rows and at the COMBAT_REWARD rows whose previous decision of the episode was in combat (y') against the macro return.
    ``turn_start`` (``ppo.py --v-rows turn_start``): the ``turn_start`` block, V at the turn starts against G (`turn_starts`,
    the trainer's rule; the rows then hold ``floor``: `value_report` asks `play_decisions` for it). ``map_select`` (``ppo.py
    --w-rows map``, with ``macro``): the ``map`` block, W at the map selection screens against the macro return (the rows'
    ``map_select`` column, 1 at such a row: `value_report` writes it from each row's own mask by `rewards.map_select`)."""
    s = play["schema"]
    eps, rows = play["episodes"], play["rows"]
    keep = [np.arange(st + k - 1, st - 1, -1) for st, k, t in zip(eps["start"], eps["n"], eps["terminated"]) if t]
    idx = np.concatenate(keep) if keep else np.zeros(0, dtype=np.int64)
    turn_all = rows.get("turn", np.zeros(0))
    turn, kind = turn_all[idx], rows.get("decision_kind", np.zeros(0))[idx]
    after = np.zeros(len(turn_all), dtype=bool)  # the row's previous decision of its episode was in combat (y''s rule)
    for st, k in zip(eps["start"], eps["n"]):
        after[st + 1 : st + k] = turn_all[st : st + k - 1] > 0
    after = after[idx]
    v, g, gm = (rows[k][idx] if k in rows else np.zeros(0) for k in ("value", "G", "R"))

    def one(sel, target=g) -> dict:
        if sel.sum() < 2:
            return {"n": int(sel.sum()), "ev": float("nan"), "bias": float("nan"), "return_sd": float("nan")}
        var = float(np.var(target[sel]))
        ev = float("nan") if var == 0 else 1.0 - float(np.var(target[sel] - v[sel])) / var
        return {"n": int(sel.sum()), "ev": ev, "bias": float(np.mean(v[sel] - target[sel])), "return_sd": var**0.5}

    out = {"all": one(np.ones(len(g), bool)), "turns": {}, "errors": play["errors"]}
    if (turn == 0).any():  # out-of-combat decisions (act episodes): a bucket of their own
        out["turns"]["0"] = one(turn == 0)
    for k in range(1, 10):
        out["turns"][f"{k}+" if k == 9 else str(k)] = one(turn >= 9 if k == 9 else turn == k)
    if macro:  # the two chains: V at the combat rows, W at the macro rows against the macro return
        out["combat"] = one(turn > 0)
        macro_rows = (turn == 0) & np.isin(kind, macro_kind_codes(s))
        out["macro"] = one(macro_rows, gm)
        if waypoint:  # --w-rows waypoint: W at the waypoints (MAP; y', a COMBAT_REWARD row right after a combat row)
            wp = macro_rows & ((kind == s.code("decision_kind", "MAP")) | ((kind == s.code("decision_kind", "COMBAT_REWARD")) & after))
            out["waypoint"] = one(wp, gm)
    if map_select and macro:  # --w-rows map: W at the map selection screens (the rows it is trained at) against the macro return
        out["map"] = one(rows["map_select"][idx] != 0, gm)
    if turn_start:  # --v-rows turn_start: V at the turn starts (the rows it is trained at) against the full return
        out["turn_start"] = one(turn_starts(turn_all, rows["floor"], eps["start"], eps["n"])[idx])
    return out


def turn_starts(turn: np.ndarray, floor: np.ndarray, start, n) -> np.ndarray:
    """The turn starts among `play_decisions`' rows (``turn`` and ``floor`` their ``scalars.turn`` and ``scalars.floor``; the
    episodes' first rows ``start`` and lengths ``n``): the trainer's rule (`rewards.turn_start`, the one function
    `sts_train.chains.turn_start_rows` applies to a window), each row against the previous decision of its episode (none for
    an episode's first row: a fight's first row then)."""
    prev_turn, prev_floor = np.zeros(len(turn), dtype=turn.dtype), np.zeros(len(floor), dtype=floor.dtype)
    for st, k in zip(start, n):
        prev_turn[st + 1 : st + k] = turn[st : st + k - 1]
        prev_floor[st + 1 : st + k] = floor[st : st + k - 1]
    return rewards.turn_start(turn, floor, prev_turn, prev_floor)


def macro_kind_codes(schema) -> np.ndarray:
    """The decision-kind codes of `search.MACRO_KINDS` in ``schema`` (the macro rows: ``turn ==
    0`` and one of these kinds)."""
    from .search import MACRO_KINDS

    enum = schema.enums["decision_kind"]
    return np.asarray([enum.index(k) for k in MACRO_KINDS if k in enum])


def value_report(agent, tables, env_config, seeds, device, rewarder, num_envs=256, num_threads=None, max_steps=200_000,
                 macro_rewarder=None, waypoint: bool = False, turn_start: bool = False, map_select: bool = False) -> dict:
    """How well the value head predicts what happens, on evaluation seeds: the sampled policy
    plays one episode per seed, and at every agent decision ``V(s)`` is compared with the return
    the episode went on to collect (undiscounted, so it fits a gamma = 1 critic; ``rewarder`` is a
    fresh `rewards.Rewarder`). Returns the explained variance ``1 - Var(G - V) / Var(G)`` and the
    mean error ``V - G``, over all decisions and per turn (turns 9 and later together; ``0``, out
    of combat, where ``scalars.turn`` is 0, when the episodes have such decisions: act episodes). Episodes
    cut by a cap or by the engine (ENGINE_ERROR, counted: ``errors``) are left out: their return
    is incomplete. The episodes are `play_decisions`' (the numbers `value_summary`'s).

    ``macro_rewarder`` (a fresh `rewards.Rewarder` of the macro reward, ``hp_term`` 0 or the run's
    ``--macro-hp-scale``, as ``ppo.py`` builds it from the run's arguments; the two chains,
    ``ppo.py --chains semi``) adds two blocks and leaves the others as they are:
    ``combat``, the agent's value at the rows in combat (``scalars.turn > 0``: the routed value is
    the combat critic's V) against the full return (the definition above, at those rows); and
    ``macro``, its value at the macro rows (``turn == 0`` and a kind of `search.MACRO_KINDS`: the
    routed value is the macro critic's W) against the realised **macro** return, the macro rewards
    from the row to the episode's end. Every decision's numbers, both critics at every row, and a
    calibration analysis: `sts_train.critic_rows` and `sts_train.critic_calibration`. Under the floor refund with
    ``--chains semi`` and the ``const_diff`` exit, G carries no refund (V's chain pays none: `rewards.combat_refund`) while
    W's targets do, so the ``all`` and ``turns/0`` blocks' W rows read a bias about ``-p_floor * floor`` apart between
    ``--floor-refund`` 0 and 1: read W in the ``macro`` block (against R). ``waypoint`` (``ppo.py --w-rows waypoint``, its
    module docs "W on the waypoints only") adds the ``waypoint`` block: W at the waypoints (the MAP rows and the first
    COMBAT_REWARD row after each fight, `value_summary`'s rule, `distill_train.waypoint_rows`' set) against R; the ``macro``
    block then reads W outside its domain at the other macro rows (kept: a control's comparison). ``turn_start`` (``ppo.py
    --v-rows turn_start``, its module docs "V at the turn starts only") adds the ``turn_start`` block: V at the turn starts
    against G (`value_summary`); the ``all``, ``turns`` and ``combat`` blocks then read V outside its domain at the other
    combat rows (kept likewise). ``map_select`` (``ppo.py --w-rows map``, its module docs "W at the map selection screens
    only") adds the ``map`` block: W at the map selection screens (`rewards.map_select` on each row's scalars and mask, the
    trainer's and the search's rule) against R; the ``macro`` block then reads W outside its domain at the other macro rows
    (kept likewise)."""
    import torch

    from .models import masked_logits, sample

    names = list(dict.fromkeys(tables + ["mask"]))

    def act(ring: dict, slot: int):
        with torch.no_grad():
            obs = {k: torch.from_numpy(ring[k][slot]).to(device) for k in names}
            logits, v = agent(obs)
            a = sample(masked_logits(logits, obs["mask"])).to(torch.int32).cpu().numpy()
            vals = {"value": v.float().cpu().numpy()}
            if map_select:  # --w-rows map: whether the row is a map selection screen (its own scalars and mask)
                sc = ring["scalars"][slot]
                vals["map_select"] = rewards.map_select(sc[:, c_turn], sc[:, c_kind], ring["mask"][slot], map_code).astype(np.float64)
            return a, vals

    if map_select:
        schema = _schema()
        c_turn, c_kind, map_code = schema.col("scalars", "turn"), schema.col("scalars", "decision_kind"), schema.code("decision_kind", "MAP")
    play = play_decisions(env_config, seeds, act, rewarder, macro_rewarder, num_envs, num_threads, max_steps,
                          **({"scalars": ("floor",)} if turn_start else {}))  # (the turn starts' rule reads the floor)
    return value_summary(play, macro=macro_rewarder is not None, waypoint=waypoint, turn_start=turn_start, map_select=map_select)


# -- Checkpoints and resume (module docs "Checkpoints", "Resume") ---------------------------------------------------

CHECKPOINT_V = 1
# An ndjson line's own fields beside an episode record's (`EpisodeResult`'s fields, which name none of them).
RECORD_EXTRAS = ("kind", "mode", "time", "seconds")
# `EpisodeResult` fields keyed by ints (acts, decision kinds), which JSON writes as strings.
INT_KEYED = ("kind_n", "kind_entropy", "elites_by_act", "bosses_by_act", "campfire_by_act", "hp_into_act", "shops_by_act",
             "elite_entries")
EPISODES_SUFFIX, PARTIAL_SUFFIX = ".episodes.ndjson", ".partial.json"


def checkpoint_paths(out: str) -> tuple[str, str]:
    """The checkpoint files of ``--out F``: ``F.episodes.ndjson`` and ``F.partial.json``."""
    return out + EPISODES_SUFFIX, out + PARTIAL_SUFFIX


def episode_of_record(rec: dict) -> EpisodeResult:
    """The `EpisodeResult` of an episode line (or of an entry of a report's ``episodes``): the int keys JSON wrote as
    strings back to ints and its lists back to tuples, so ``asdict`` of it dumps as the line did. ValueError on a field
    `EpisodeResult` does not have."""
    d = {k: v for k, v in rec.items() if k not in RECORD_EXTRAS}
    unknown = set(d) - {f.name for f in fields(EpisodeResult)}
    if unknown:
        raise ValueError(f"an episode record with fields EpisodeResult does not have: {sorted(unknown)}")
    for k in INT_KEYED:
        if k in d:
            d[k] = {int(a): v for a, v in d[k].items()}
    if "hp_into_act" in d:
        d["hp_into_act"] = {a: tuple(v) for a, v in d["hp_into_act"].items()}
    if "elite_entries" in d:
        d["elite_entries"] = {a: [tuple(x) for x in v] for a, v in d["elite_entries"].items()}
    return EpisodeResult(**d)


def file_sha256(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 22), b""):
            h.update(block)
    return h.hexdigest()


def checkpoint_identity(path: str, ckpt: dict) -> dict:
    """A checkpoint as the resume compares it: the file's sha256 (a path may differ across boxes, and an ``agent.pt``
    of a run still training is overwritten in place), its ``global_step`` and training commit."""
    return {"sha256": file_sha256(path), "global_step": ckpt.get("global_step"), "commit": ckpt.get("git_hash")}


def eval_identity(policy: str, modes: dict[str, dict], seeds: str, episode: str, checkpoint: dict | None = None,
                  driver: dict | None = None, train_kinds: list[str] | None = None, search_kw: dict | None = None,
                  skip_finished: int = 0, compiled: dict | None = None, random_seed: int | None = None,
                  advantage: dict | None = None, preview: dict | None = None) -> dict:
    """What decides an evaluation's games (module docs "Checkpoints"), as JSON reads it back: a resume refuses a header
    whose identity differs (`identity_diffs`). ``modes`` maps each mode to its env config; ``checkpoint`` and ``driver``
    are `checkpoint_identity`'s; ``search_kw`` the search's settings (`search_identity`: None without a lookahead mode;
    the speed settings and the flags at their values of before left out, so a header from before a flag matches);
    ``compiled`` the summary's ``extra.compile`` (its graph batch and shape rule; the
    cache size and the sizes' source (``search_sizes``), speed only, are left out, and a header from before the rule's
    flags reads as the fine rule's defaults);
    ``random_seed`` the random policy's; ``advantage`` the advantage modes' settings (`adv_kw_of`: T, beta, the kinds;
    left out when None, so a header from before the modes matches); ``preview`` the preview provider's settings (``k``,
    ``max_plies``, the picker and, with another network as the picker, its `checkpoint_identity`; left out when None, likewise)."""
    out = {
        "policy": policy, "modes": list(modes), "seeds": seeds, "episode": episode, "env_config": dict(modes),
        "checkpoint": checkpoint, "driver": driver, "train_kinds": train_kinds,
        "search": search_identity(search_kw),
        "search_skip_finished": int(skip_finished), "compile": compile_identity(compiled), "random_seed": random_seed,
        **({} if advantage is None else {"advantage": dict(advantage)}),
        **({} if preview is None else {"preview": dict(preview)}),
    }
    return json.loads(json.dumps(out, default=str))


# The leaf passes' tuned kernel set (eval.py's six kernel flags at the values the labeller runs: notes/design.md "The macro
# labeller's speed", "The fused leaf pass as built": the datacenter cards' set), keyed as `parse_args`'s names. **The default
# wherever games are played** (the user's decision, 2026-11-12, after a paired test and its replication on fresh seeds read
# -0.42 (0.18) and -0.01 (0.18) Heart points at 1.38-1.44x the speed): eval.py's, `critic_rows`' and `fastgen`'s ``--tuned``
# is ``auto`` by default, which turns each kernel of the set on wherever it acts (`resolve_kernels`); ``--tuned 0`` is the
# escape for a readout that must stay comparable with the rounds played before the default.
TUNED = {"attn_kernel": "flex_tuned", "amp_encoder": 2, "fused_gelu": 1, "combo_kernels": 1, "fused_featurizer": 1,
         "block_kernel": "attn"}
# The set off: the kernels of before (`TransformerAgent.use_kernels`' defaults), keyed alike.
UNTUNED = {"attn_kernel": "flex", "amp_encoder": 0, "fused_gelu": 0, "combo_kernels": 0, "fused_featurizer": 0,
           "block_kernel": "torch"}
# The kernels of the set that act in the bfloat16 passes alone (the leaf passes of a lookahead mode under amp_leaf, every
# pass of a checkpoint trained under --amp 1, fastgen's --amp-pass); the other three act in every compiled jagged pass
# without gradients, the float32 ones included.
TUNED_BF16 = ("amp_encoder", "fused_gelu", "block_kernel")
TUNED_CHOICES = ("auto", "0", "1")  # ``--tuned``'s values (`resolve_kernels`)


def tuned_refusals(agent) -> dict[str, str]:
    """The kernels of `TUNED` that `TransformerAgent.use_kernels` refuses on ``agent`` whatever the passes (name -> why;
    its own conditions: the blocks' kernels by `encoding.model.block_kernel_refusal`, the bfloat16 encoder beside the
    gauntlet's or the cross-attention's float32 features, the fused GELU on another MLP): what ``--tuned auto`` leaves off
    on such a network instead of failing (tests/test_tuned_default.py holds the two rules together)."""
    from .encoding.model import block_kernel_refusal

    out = {}
    why = block_kernel_refusal(TUNED["block_kernel"], agent)
    if why is not None:
        out["block_kernel"] = why
    if getattr(agent, "gauntlet", None) is not None or getattr(agent, "xattn", None) is not None:
        out["amp_encoder"] = "amp_encoder beside --gauntlet or --xattn: unported"
    mlp = (getattr(agent, "arch", None) or {}).get("mlp", "gelu")
    if mlp != "gelu":
        out["fused_gelu"] = f"fused_gelu fuses the GELU MLP's first layer: the trunk's MLP is {mlp!r}"
    return out


def resolve_kernels(tuned, given: dict, *, compiling: bool, cuda: bool, transformer: bool, bf16: bool,
                    agents=()) -> tuple[dict, list[str], dict[str, str]]:
    """``--tuned``'s rule, in the one place it lives: the leaf passes' kernels a run plays with. eval.py, `critic_rows` and
    `fastgen` call it once, after the checkpoint is loaded (the conditions are the checkpoint's and the device's, so
    nothing is settled in `parse_args`) and before the first pass. Returns ``(kernels, auto_on, auto_off)``: the six
    kernels keyed as `TUNED` (and ``amp_pass`` when ``given`` holds the key), the names ``auto`` turned on, and those of
    the set it left off with the reason (both empty under "0" and "1").

    ``tuned`` is "auto", "0" or "1" (the ints too). ``given`` holds the kernel flags given on the command line, keyed as
    `TUNED` (None, or no key: not given): **a flag given keeps its value under every ``tuned``** (as ``fastgen --tuned 1
    --block-kernel torch`` always did). The facts: ``compiling`` (``--compile 1``), ``cuda`` (the device), ``transformer``
    (every playing network is one): together the compiled jagged CUDA path, whose passes without gradients are the only
    ones the kernels touch; ``bf16``: the run has a bfloat16 pass (a lookahead mode under the search's amp_leaf, this
    run's or the checkpoint's; a checkpoint trained under --amp 1); ``agents``: the playing networks, for `tuned_refusals`.

    - **"0"**: none of the set: `UNTUNED`, the passes of before this default, bit for bit, on every path.
    - **"1"**: the whole set, `TUNED`, whatever the facts: the callers' refusals (and `use_kernels`' own) then name what
      cannot act, as they do for a flag given.
    - **"auto"** (the default): each kernel of the set on exactly where it acts and off elsewhere, so no refusal can
      follow and no kernel is set where it would do nothing: nothing off the compiled jagged CUDA path (the eager passes
      of before, bit for bit); on it the tuned attention kernel, the combo kernels and the fused featurizer (they act in
      float32 passes), and the three of `TUNED_BF16` when the run has a bfloat16 pass; less the kernels the network
      itself does not take (`tuned_refusals`).

    ``amp_pass`` (fastgen's own flag, its greedy passes in bfloat16; only when ``given`` holds the key): given, its
    value; else 1 under "1", 0 under "0", and under "auto" 1 on the compiled jagged CUDA path (fastgen's production
    configuration) and 0 off it. A pass so made bfloat16 counts as ``bf16`` for the three kernels above, so an explicit
    ``--amp-pass 0`` beside "auto" keeps the float32 pass with the float32 kernels alone."""
    tuned = str(tuned)
    if tuned not in TUNED_CHOICES:
        raise ValueError(f"tuned is one of {TUNED_CHOICES}, not {tuned!r}")
    path = bool(compiling and cuda and transformer)
    out: dict = {}
    auto_on: list[str] = []
    auto_off: dict[str, str] = {}
    off_path = "no compiled jagged CUDA pass (--compile 1, CUDA and a transformer checkpoint)"
    if "amp_pass" in given:
        amp_pass = given["amp_pass"]
        if amp_pass is None:
            amp_pass = int(tuned == "1" or (tuned == "auto" and path))
            if tuned == "auto":
                if amp_pass:
                    auto_on.append("amp_pass")
                else:
                    auto_off["amp_pass"] = off_path
        out["amp_pass"] = int(amp_pass)
        bf16 = bool(bf16 or amp_pass)
    refused: dict[str, str] = {}
    if tuned == "auto" and path:
        for agent in agents:
            refused.update(tuned_refusals(agent))
    for k, on in TUNED.items():
        v = given.get(k)
        if v is None:
            if tuned == "1":
                v = on
            elif tuned == "0":
                v = UNTUNED[k]
            else:
                why = (off_path if not path else "no bfloat16 pass" if k in TUNED_BF16 and not bf16 else refused.get(k))
                if why is None:
                    auto_on.append(k)
                else:
                    auto_off[k] = why
                v = on if why is None else UNTUNED[k]
        out[k] = v
    return out, auto_on, auto_off


def tuned_note(kernels: dict, auto_on: list[str], auto_off: dict[str, str]) -> str | None:
    """The line a tool logs when ``--tuned auto`` turned kernels on (None when it turned none on): which, and which of
    the set stayed off and why, so a run's log says what it ran (`resolve_kernels`' return)."""
    if not auto_on:
        return None
    on = ", ".join(f"{k} {kernels[k]}" for k in auto_on)
    whys: dict[str, list[str]] = {}
    for k, why in auto_off.items():
        whys.setdefault(why, []).append(k)
    off = "".join(f"; off: {', '.join(ks)} ({why})" for why, ks in whys.items())
    return f"--tuned auto: the tuned kernels on: {on}{off} (--tuned 0: the passes of before)"


def settle_kernels(args, *, cuda: bool, transformer: bool, bf16: bool, agents=()) -> tuple[dict, list[str], dict[str, str]]:
    """`resolve_kernels` on a `parse_args` namespace: ``args.tuned`` and the six kernel flags as given (None: not given)
    under ``args.compile`` and the facts, the resolved six written onto ``args`` (``args.attn_kernel`` ... hold what plays
    from here on); returns `resolve_kernels`' ``(kernels, auto_on, auto_off)``. What `main` calls once its checkpoint is
    loaded, and what a caller that reads the kernel flags off `parse_args`' namespace itself must call first."""
    kern, auto_on, auto_off = resolve_kernels(args.tuned, {k: getattr(args, k) for k in TUNED}, compiling=bool(args.compile),
                                              cuda=cuda, transformer=transformer, bf16=bf16, agents=agents)
    vars(args).update(kern)
    return kern, auto_on, auto_off


def kernel_flags(kernels: dict) -> str:
    """The command-line flags that play exactly ``kernels`` (the six, keyed as `TUNED`) whatever the default: ``--tuned 1``
    for the whole set, else ``--tuned 0`` and the flags of the kernels that are on."""
    if all(kernels[k] == TUNED[k] for k in TUNED):
        return "--tuned 1"
    return " ".join(["--tuned 0"] + [f"--{k.replace('_', '-')} {kernels[k]}" for k in TUNED if kernels[k] != UNTUNED[k]])


def header_kernels(header: dict) -> dict:
    """The leaf passes' kernels an evaluation's part played, from its header (the six, keyed as `TUNED`): its ``kernels``
    (written when one is on); without the key none was on (`UNTUNED`), **except** in a header from before the key (before
    ``--tuned``, 2026-11-12), whose kernels were its command line's: the six flags its ``argv`` gives, over `UNTUNED` (a
    header of today without the key gives none of them at a value that is on: it would hold the key). ValueError on an
    argv whose kernel flags do not parse."""
    if header.get("kernels") is not None:
        return {k: header["kernels"].get(k, UNTUNED[k]) for k in TUNED}
    p = argparse.ArgumentParser(add_help=False, exit_on_error=False)
    for k, off in UNTUNED.items():  # (no eval.py option is a prefix of these six: an abbreviation the run's parser took is theirs)
        p.add_argument("--" + k.replace("_", "-"), type=type(off), default=None)
    try:
        ns, _ = p.parse_known_args([str(x) for x in header.get("argv") or []])
    except (argparse.ArgumentError, SystemExit) as e:
        raise ValueError(f"the kernel flags of its argv do not parse ({e})") from None
    return {k: UNTUNED[k] if getattr(ns, k) is None else getattr(ns, k) for k in TUNED}

# The search settings an evaluation's identity leaves out at their values of before (`search_identity`): a header written
# before the setting existed matches a resume that plays it so.
SEARCH_IDENTITY_OFF = {
    "floor_refund": lambda v: not v,
    "macro_act_temp": lambda v: v is None,
    # The fork close and the combat search by room (play-time settings, 2026-11-02): off, the search of before
    "macro_fork": lambda v: not v,
    "combat_hard": lambda v: not v,
    # The one room close (a play-time setting, 2026-11-10): off, the search of before
    "macro_one_room": lambda v: not v,
    # The second W at the one room close (a play-time setting, 2026-11-11): none, the search of before
    "macro_w_net": lambda v: not v,
    # The second W's passes (a speed setting, 2026-11-11): one per wave, the search of before
    "macro_w_net_pass": lambda v: v in (None, "wave"),
    # One world for world-independent lines (a speed setting, 2026-11-11): off, every option's K worlds, the search of before
    "macro_one_world": lambda v: not v,
    # The floors ahead close (a play-time setting, 2026-11-11): none, the search of before
    "macro_ahead": lambda v: not v,
    # The macro cutoff (2026-11-04): 0, the raw q, the search of before
    "macro_delta": lambda v: not v,
    # The waypoint close's fallback at MAP nodes alone (2026-11-05): off, the fallback of before
    "macro_waypoint_map": lambda v: not v,
}


def search_identity(search: dict | None) -> dict | None:
    """The part of a search's settings that decides the games (`eval_identity`, and `read_resume` on a header's): the speed
    settings ``pool_ahead`` and ``chunk`` left out, and each `SEARCH_IDENTITY_OFF` setting at its value of before (the
    floor refund off, no acting temperature), so a header from before a flag matches a resume that plays without it. The
    retired DECK_SELECT settings (`RETIRED_SEARCH_KEYS`, in a header from before 2026-11-06 alone) are left out where they
    were inert, `retired_inert` (no out-of-combat kind searched, or a top-m of 0: every option was expanded already, the
    search of today), and kept otherwise, so such a header is refused a resume by name (module docs "Resume")."""
    if search is None:
        return None
    inert = retired_inert(search)
    return {k: v for k, v in search.items()
            if k not in ("pool_ahead", "chunk") and not (k in SEARCH_IDENTITY_OFF and SEARCH_IDENTITY_OFF[k](v))
            and not (inert and k in RETIRED_SEARCH_KEYS)}


def retired_inert(search: dict) -> bool:
    """Whether a recorded search's retired DECK_SELECT settings (`RETIRED_SEARCH_KEYS`) could not have changed its games:
    none recorded (a search of today), no out-of-combat kind searched (``kinds`` ``combat``: the top-m applied at
    DECK_SELECT roots alone), or a top-m of 0 (every legal option expanded; the patches then did nothing: the completion
    had no unexpanded option, the head joined nothing, and the acting restriction held only at an option whose every
    line errored, which no recorded evaluation met). The kinds are read as a ``--search-kinds`` string; an explicit kind
    list (a header from before 2026-11-06 alone) imports `search` for `COMBAT_KINDS`, so that one case needs torch."""
    if not any(k in search for k in RETIRED_SEARCH_KEYS):
        return True
    if int(search.get("macro_top_m", 8) or 0) == 0:
        return True
    kinds = search.get("kinds", "combat")
    if kinds is None or kinds == "all":
        return False
    if kinds == "combat":
        return True
    from .search import COMBAT_KINDS

    named = {k.strip().lstrip("-") for k in str(kinds).split(",") if k.strip() and not k.strip().startswith("-")}
    return named <= set(COMBAT_KINDS)


_ABSENT = object()


def identity_leaf_diffs(old, new, path: str) -> list[tuple[str, object, object]]:
    """The differing leaves of two identity values under ``path``: dicts compared key by key (``path.key``, recursively; a
    key one side lacks is `_ABSENT` there), anything else whole (as JSON)."""
    if isinstance(old, dict) and isinstance(new, dict):
        out = []
        for k in sorted(set(old) | set(new), key=str):
            out += identity_leaf_diffs(old.get(k, _ABSENT), new.get(k, _ABSENT), f"{path}.{k}")
        return out
    if old is _ABSENT or new is _ABSENT:
        return [(path, old, new)]
    same = json.dumps(old, sort_keys=True, default=str) == json.dumps(new, sort_keys=True, default=str)
    return [] if same else [(path, old, new)]


def compile_identity(compiled: dict | None) -> dict | None:
    """The part of ``extra.compile`` that decides the games (`eval_identity`, and `read_resume` on a header's): the graph
    batch and the graphs' shape rule; the cache size, speed only, left out; a record from before the rule's flags (main's
    ``{"graph_batch": N}``) reads as the fine rule, and the coarse rule's edge counts only under the coarse and the tight
    rules (the passes it bounds)."""
    if compiled is None:
        return None
    key = compiled.get("graph_key", "fine")
    out = {"graph_batch": compiled.get("graph_batch"), "graph_key": key}
    if key in ("coarse", "tight"):
        out["graph_coarse_rows"] = compiled.get("graph_coarse_rows")
    return out


def identity_diffs(old: dict, new: dict) -> list[str]:
    """The keys whose values differ between two `eval_identity` dicts."""
    def norm(x):
        return json.dumps(x, sort_keys=True, default=str)

    return [k for k in sorted(set(old) | set(new)) if norm(old.get(k)) != norm(new.get(k))]


def identity_differs(old_id: dict, identity: dict) -> str | None:
    """A resume's refusal of a recorded run whose identity (`eval_identity`: ``old_id``, the record's, read as this
    run's is: `read_resume`) differs from this run's ``identity``, or None when they are the same: each differing leaf
    named (`identity_leaf_diffs`: a dict-valued entry, the search, the env configs, the checkpoint records, by its
    differing sub-keys; the first 16) with its value there and here. `read_resume`'s and the play journal's
    (`sts_train.play_journal`: `critic_rows --resume`) refusal."""
    diffs = identity_diffs(old_id, identity)
    if not diffs:
        return None

    def short(x) -> str:
        if x is _ABSENT:
            return "absent"
        s = json.dumps(x, sort_keys=True, default=str)
        return s if len(s) <= 240 else s[:240] + "…"

    leaves = [d for k in diffs for d in identity_leaf_diffs(old_id.get(k, _ABSENT), identity.get(k, _ABSENT), k)]
    said = "; ".join(f"{k}: {short(a)} there, {short(b)} here" for k, a, b in leaves[:16])
    said += f"; and {len(leaves) - 16} more" if len(leaves) > 16 else ""
    hint = ""
    if any(k in {f"search.{r}" for r in RETIRED_SEARCH_KEYS} for k, _, _ in leaves):
        hint = (" (the evaluation searched DECK_SELECT roots with the top-m of before 2026-11-06, since retired: every legal "
                "option is expanded now, so its games are another search's and it cannot be resumed)")
    return f"the recorded run differs ({said}): resume it with its own settings{hint}, or start afresh without --resume"


def merge_search_stats(a: dict, b: dict) -> dict:
    """Two parts' search statistics (`search_summary`'s ``search``: per-call means, ``*_max`` maxima, the ratios of
    `search.RATIOS` and ``calls``) as one run's: the means weighted by the parts' calls, the maxima's maximum, the
    ratios recomputed from the merged numerators and denominators (`search.finish_stats`)."""
    ca, cb = float(a.get("calls") or 0.0), float(b.get("calls") or 0.0)
    if cb <= 0:
        return dict(a)
    if ca <= 0:
        return dict(b)
    from .search import finish_stats

    out: dict = {}
    for k in list(dict.fromkeys([*a, *b])):
        if k == "calls":
            continue
        x, y = a.get(k), b.get(k)
        if not all(isinstance(v, (int, float)) for v in (x, y) if v is not None):
            out[k] = y if y is not None else x  # not a statistic: the latest part's
        elif k.endswith("_max"):
            out[k] = max(v for v in (x, y) if v is not None)
        else:
            out[k] = ((x or 0.0) * ca + (y or 0.0) * cb) / (ca + cb)
    finish_stats(out)
    out["calls"] = ca + cb
    return out


def merge_driver_extra(a: dict, b: dict) -> dict:
    """Two parts' driver-split statistics (`driver_summary`'s ``extra``; an advantage mode's ``extra.advantage``,
    `advantage_summary`, likewise): the counts summed, the rest the latest part's."""
    out = dict(b)
    if "advantage" in b:
        prev = a.get("advantage") or {}
        out["advantage"] = {**b["advantage"], **{k: int(prev.get(k) or 0) + int(b["advantage"].get(k) or 0)
                                                  for k in ("rows", "argmax_differs")}}
        if not ({"trained_rows", "drafter_differs"} & set(b)):
            return out
    for k in ("trained_rows", "drafter_differs"):
        out[k] = int(a.get(k) or 0) + int(b.get(k) or 0)
    return out


@dataclass
class ModeResume:
    """One mode of a resumed evaluation (`read_resume`): its recorded episodes by seed and engine-cut seeds, its
    ``mode_end`` line (None: it was still playing), the seconds the earlier parts spent on it, and their policy
    statistics (``search``, ``extra``: the ``mode_end`` line's, else the old partial summary's); ``stats_known`` False
    when neither had them (the summary then says ``search_partial_resume``)."""
    episodes: dict[int, EpisodeResult] = field(default_factory=dict)
    errors: set[int] = field(default_factory=set)
    end: dict | None = None
    seconds: float = 0.0
    search: dict | None = None
    extra: dict | None = None
    stats_known: bool = True

    def done(self) -> set[int]:
        return set(self.episodes) | self.errors

    def empty(self) -> bool:
        return not self.episodes and not self.errors and self.end is None


@dataclass
class Resume:
    """An evaluation's earlier parts (`read_resume`): the file, its header lines (the first is the run's), its complete
    lines (carried over into the new file), the modes' records, and the partial summary it used (None: none)."""
    path: str
    headers: list[dict]
    lines: list[str]
    modes: dict[str, ModeResume]
    partial: str | None = None


def read_resume(path: str, identity: dict, seeds: np.ndarray, seed_name: str = "val") -> Resume:
    """Reads an evaluation's episode file for ``--resume`` (module docs "Resume"), refusing (SystemExit) a file whose
    header's identity differs from ``identity`` (`eval_identity`) or with records of seeds outside ``seeds``. A last
    line cut short by the stop is dropped. The partial summary beside it (``…partial.json`` for ``….episodes.ndjson``,
    of the same run) gives a mode without its ``mode_end`` line its earlier statistics."""
    def refuse(why: str) -> SystemExit:
        return SystemExit(f"eval.py: error: --resume {path}: {why}")

    try:
        with open(path, encoding="utf-8") as f:
            raw = f.read().split("\n")
    except OSError as e:
        raise refuse(f"cannot read it ({e})") from None
    lines, recs = [], []
    for j, ln in enumerate(raw):
        if not ln.strip():
            continue
        try:
            rec = json.loads(ln)
        except ValueError:
            if j == len(raw) - 1:  # the line being written when the eval stopped
                print(f"eval: --resume {path}: its last line is cut short: dropped", file=sys.stderr, flush=True)
                break
            raise refuse(f"line {j + 1} is not JSON") from None
        lines.append(ln)
        recs.append(rec)
    if not recs or recs[0].get("kind") != "header":
        raise refuse("its first line is not an evaluation's header (sts_train.eval --out writes one)")
    first = recs[0]
    if first.get("v") != CHECKPOINT_V:
        raise refuse(f"its header is version {first.get('v')}, this eval.py reads {CHECKPOINT_V}")
    old_id = dict(first.get("identity") or {})
    if "compile" in old_id:  # the header's compile record read as `eval_identity` reads this run's (`compile_identity`)
        old_id["compile"] = compile_identity(old_id["compile"])
    if isinstance(old_id.get("search"), dict):  # likewise its search (`search_identity`: a header of b380's era matches)
        old_id["search"] = search_identity(old_id["search"])
    said = identity_differs(old_id, identity)
    if said is not None:
        raise refuse(said)
    wanted = {int(s) for s in seeds}
    modes = {m: ModeResume() for m in identity["modes"]}
    headers, outside = [first], set()
    for rec in recs[1:]:
        kind = rec.get("kind")
        if kind == "header":
            headers.append(rec)
            continue
        mr = modes.get(rec.get("mode"))
        if mr is None:
            raise refuse(f"a {kind} line of mode {rec.get('mode')!r}, not one of {list(modes)}")
        if kind in ("episode", "error"):
            seed = int(rec["seed"])
            if seed not in wanted:
                outside.add(seed)
                continue
            mr.seconds = max(mr.seconds, float(rec.get("seconds") or 0.0))
            if kind == "error":
                mr.errors.add(seed)
            elif seed not in mr.episodes:
                try:
                    mr.episodes[seed] = episode_of_record(rec)
                except (TypeError, ValueError) as e:
                    raise refuse(f"an episode line of seed {seed}: {e}") from None
        elif kind == "mode_end":
            mr.end = rec
        else:
            raise refuse(f"a line of kind {kind!r}")
    if outside:
        raise refuse(f"{len(outside)} recorded seeds are outside --seeds {seed_name} --n {len(seeds)} (a smaller --n than "
                     "the recorded run's?)")
    partial, old = None, None
    if path.endswith(EPISODES_SUFFIX) and os.path.exists(path[: -len(EPISODES_SUFFIX)] + PARTIAL_SUFFIX):
        partial = path[: -len(EPISODES_SUFFIX)] + PARTIAL_SUFFIX
        try:
            with open(partial, encoding="utf-8") as f:
                old = json.load(f)
        except (OSError, ValueError) as e:
            print(f"eval: --resume: cannot read {partial} ({e}): its statistics are lost", file=sys.stderr, flush=True)
            partial, old = None, None
        if old is not None and old.get("run") != first.get("run"):
            print(f"eval: --resume: {partial} is another run's: ignored", file=sys.stderr, flush=True)
            partial, old = None, None
    for m, mr in modes.items():
        if mr.end is not None:
            mr.seconds = float(mr.end.get("seconds") or mr.seconds)
            mr.search, mr.extra = mr.end.get("search"), mr.end.get("extra")
            mr.stats_known = not mr.end.get("search_partial_resume")
        elif mr.episodes or mr.errors:
            ps = ((old or {}).get("modes") or {}).get(m)
            if ps is not None:
                mr.search, mr.extra = ps.get("search"), ps.get("extra")
                mr.stats_known = not ps.get("search_partial_resume")
            else:
                mr.stats_known = False
    return Resume(path=path, headers=headers, lines=lines, modes=modes, partial=partial)


def merged_results(res: dict[int, EpisodeResult], prior: ModeResume | None, seeds: np.ndarray) -> dict[int, EpisodeResult]:
    """``res`` alone without a ``prior``; else the prior's episodes and ``res`` in seed order (``seeds``' order)."""
    if prior is None:
        return res
    both = {**prior.episodes, **res}
    return {int(s): both[int(s)] for s in seeds if int(s) in both}


def mode_summary(res: dict[int, EpisodeResult], missing: list[int], errors: list[int], policy: Policy, cfg: dict, episode: str,
                 driver: dict | None = None, skip_finished: bool = False, seconds: float = 0.0,
                 prior: ModeResume | None = None) -> dict:
    """One mode's summary as ``main`` writes it: `summarize` over ``res`` (`merged_results` under a resume), the
    policy's search, driver and advantage statistics (with a resumed mode's ``prior`` ones merged in: `merge_search_stats`,
    `merge_driver_extra`; ``search_partial_resume`` when they are lost), the preview provider's ``preview`` and
    ``extra.preview`` (`preview.preview_summary`: this part's alone under a resume), ``search_skip_finished``, ``seconds``,
    the env config. Without a ``prior``, the summary of before, key for key."""
    summary = summarize(res, missing, tags_of(cfg, res), episode, errors, episode == "act" and exam_of_config(cfg))
    search, extra = search_summary(policy), driver_summary(policy, driver)
    adv = advantage_summary(policy)
    if adv:  # (never beside a driver: `composite_policy` refuses the advantage modes)
        extra = {"extra": {**extra.get("extra", {}), **adv["extra"]}}
    pv = preview_summary(policy)  # the preview provider (module docs; never beside a driver, a search or the advantage modes)
    if pv:
        extra = {"extra": {**extra.get("extra", {}), **pv["extra"]}}
    lost = False
    if prior is not None:
        if prior.stats_known:
            if "search" in search and prior.search:
                search = {"search": merge_search_stats(prior.search, search["search"])}
            if "extra" in extra and prior.extra:
                extra = {"extra": merge_driver_extra(prior.extra, extra["extra"])}
        else:
            lost = bool(search or extra)
    summary.update(search)
    summary.update(extra)
    if pv:
        summary["preview"] = pv["preview"]
    if skip_finished and getattr(policy, "takes_skip", False):
        summary["search_skip_finished"] = 1
    if lost:
        summary["search_partial_resume"] = True
    summary["seconds"] = seconds
    summary["env_config"] = cfg
    return summary


def _utc_now() -> str:
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())


class EvalCheckpoint:
    """The checkpoint files of ``--out F`` (module docs "Checkpoints"): ``F.episodes.ndjson`` (the header, then a line
    per finished episode, flushed as it is written) and ``F.partial.json`` (replaced atomically at each mode's start,
    every ``every`` seconds and at each mode's end; never with ``every`` 0; `remove_partial` at the end). With
    ``resume`` (`read_resume`) the new file starts with the old one's complete lines; else a stale partial summary is
    removed. ``begin`` takes a mode's earlier seconds and its ``snapshot(results, cut, finished_env)``, the partial
    report."""

    def __init__(self, out: str, header: dict, every: float, resume: Resume | None = None):
        self.path, self.partial_path = checkpoint_paths(out)
        self.every = float(every)
        self.mode, self.prior, self.t0, self.last = None, 0.0, time.time(), time.monotonic()
        self.snapshot: Callable | None = None
        os.makedirs(os.path.dirname(os.path.abspath(self.path)), exist_ok=True)
        tmp = self.path + ".tmp"
        with open(tmp, "w", encoding="utf-8") as f:
            for ln in resume.lines if resume is not None else []:
                f.write(ln + "\n")
            f.write(json.dumps(header) + "\n")
        os.replace(tmp, self.path)
        self.f = open(self.path, "a", encoding="utf-8")
        if resume is None or self.every <= 0:
            self.remove_partial()

    def seconds(self) -> float:
        """The running mode's seconds, its earlier parts' included."""
        return self.prior + (time.time() - self.t0)

    def write(self, rec: dict) -> None:
        self.f.write(json.dumps(rec) + "\n")
        self.f.flush()

    def sync(self) -> None:
        """The episode file's lines so far forced to the disk (the play journal's cadence: `sts_train.play_journal`)."""
        os.fsync(self.f.fileno())

    def begin(self, mode: str, prior_seconds: float, snapshot: Callable[[dict, set, list | None], dict]) -> None:
        self.mode, self.prior, self.t0, self.snapshot = mode, float(prior_seconds), time.time(), snapshot
        self.write_partial(snapshot({}, set(), None))

    def result(self, seed: int, r: EpisodeResult | None) -> None:
        """`run_episodes`' ``on_result``: an episode line, or an error line for a seed the engine cut."""
        base = {"kind": "episode" if r is not None else "error", "mode": self.mode, "time": round(time.time(), 3),
                "seconds": round(self.seconds(), 3)}
        self.write({**base, **asdict(r)} if r is not None else {**base, "seed": int(seed)})

    def tick(self, results: dict, cut: set, finished_env: list) -> None:
        """`run_episodes`' ``on_tick``: the partial summary every ``every`` seconds."""
        if self.every > 0 and self.snapshot is not None and time.monotonic() - self.last >= self.every:
            self.write_partial(self.snapshot(results, cut, finished_env))

    def end_mode(self, mode: str, summary: dict) -> None:
        """The mode's ``mode_end`` line: its counts, seconds and policy statistics (a resume's earlier part's)."""
        rec = {"kind": "mode_end", "mode": mode, "time": round(time.time(), 3), "seconds": round(float(summary["seconds"]), 3),
               "episodes": summary["all"]["n"], "errors": summary["errors"]}
        rec.update({k: summary[k] for k in ("search", "extra", "search_partial_resume") if k in summary})
        self.write(rec)
        self.snapshot = None

    def write_partial(self, report: dict) -> None:
        if self.every <= 0:
            return
        self.last = time.monotonic()
        tmp = self.partial_path + ".tmp"
        with open(tmp, "w", encoding="utf-8") as f:
            json.dump(report, f, indent=1)
            f.write("\n")
        os.replace(tmp, self.partial_path)

    def remove_partial(self) -> None:
        try:
            os.remove(self.partial_path)
        except FileNotFoundError:
            pass

    def close(self) -> None:
        self.f.close()


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    """eval.py's arguments. **The six kernel flags** (``attn_kernel``, ``amp_encoder``, ``fused_gelu``, ``combo_kernels``,
    ``fused_featurizer``, ``block_kernel``) **are None here when not given**: ``--tuned`` settles them once the checkpoint,
    the device and the search are known. A caller that reads them off this namespace (to call
    `TransformerAgent.use_kernels` itself) calls `settle_kernels` ``(args, cuda=..., transformer=..., bf16=...)`` first,
    which writes the resolved values onto it (`main` does; ``--tuned 0`` gives the values of before the default)."""
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--ckpt", default=None, help="a ppo.py checkpoint (agent.pt)")
    p.add_argument("--policy", choices=["agent", "random"], default=None, help="default: agent with --ckpt, else random")
    p.add_argument(
        "--driver-ckpt", default=None,
        help="the driver split (module docs): this checkpoint (the driver) plays every decision except those of the "
        "--train-kinds, where --ckpt (the drafter) acts by its masked logits (argmax, or a sample under the sampled "
        "modes); the search settings and the env config default to the driver's checkpoint. Default: none (one network)",
    )
    p.add_argument(
        "--train-kinds", default=None,
        help=f"with --driver-ckpt: the decision kinds the drafter (--ckpt) plays, a comma list of the schema's "
        f"decision_kind names (default {DEFAULT_TRAIN_KINDS}); the search's kinds may not name one",
    )
    p.add_argument(
        "--modes", default="greedy,sampled",
        help="agent policy modes: greedy, sampled, lookahead (the argmax of the search's improved policy on the env's "
        "pool, `sts_train.search`, at every decision kind in --search-kinds), lookahead_sampled, advantage (the argmax of "
        "l / T + beta * A at the --adv-kinds rows, the advantage head's A centred by the policy; module docs \"The advantage "
        "modes\"), advantage_sampled",
    )
    p.add_argument("--adv-temp", type=float, default=None,
                   help=f"the advantage modes: T in l / T + beta * A, T > 0 (default {DEFAULT_ADV_TEMP})")
    p.add_argument("--adv-beta", type=float, default=None,
                   help="the advantage modes: beta in l / T + beta * A, >= 0 (0 with T 1: the masked logits, greedy's games; "
                   "default: the checkpoint's --search-macro-beta, else its --search-beta, else 10)")
    p.add_argument("--adv-kinds", default=None,
                   help="the advantage modes: the decision kinds scored, --search-kinds' grammar with all the out-of-combat "
                   "kinds a search roots (MATCH_GAME never; the in-combat kinds refused: the head is fitted at the macro roots); "
                   "every other row acts by the masked logits (default: all)")
    p.add_argument("--search-beta", type=float, default=None, help="lookahead: sigma(q) = beta * q (default: the checkpoint's, else 10)")
    p.add_argument("--search-depth", type=int, default=None, choices=[1, 2], help="lookahead: plies (default: the checkpoint's, else 1)")
    p.add_argument("--search-top-m", type=int, default=None, help="lookahead depth 2: root actions given a second ply (default: the checkpoint's, else 3)")
    p.add_argument("--search-top-m2", type=int, default=None, help="lookahead depth 2: a child's expanded actions at most, 0 every legal one (default: the checkpoint's, else 0)")
    p.add_argument("--search-amp-leaf", type=int, default=None, choices=[0, 1], help="lookahead: the leaf passes in bfloat16 (default: the checkpoint's, else 0)")
    p.add_argument(
        "--search-kinds", default=None,
        help="lookahead: the decision kinds searched, as ppo.py's (combat, all, or kind names, -KIND removing one: "
        "all,-SHOP; an out-of-combat kind gets the combat-start horizon; MATCH_GAME is never searched (the user, "
        "2026-10-20): all, the checkpoint's own included, leaves it out, a value adding it is refused, -MATCH_GAME is a "
        "no-op; default: the checkpoint's, else combat)",
    )
    p.add_argument("--search-macro-k", type=int, default=None, help="lookahead, out-of-combat roots: determinizations per root (default: the checkpoint's, else 4)")
    p.add_argument("--search-combat-k", type=int, default=None, help="lookahead, combat roots: determinizations per root, q their mean (default: the checkpoint's, else 1)")
    p.add_argument(
        "--search-combat-k-max", type=int, default=None,
        help="lookahead, combat roots: the variance-adaptive expansion's worlds, 0 off (default: the checkpoint's, else 0)",
    )
    k_threshold = p.add_mutually_exclusive_group()
    k_threshold.add_argument(
        "--search-combat-k-c", type=float, default=None,
        help="lookahead, combat roots: the expansion's threshold in standard errors (default: the checkpoint's, else 2.0)",
    )
    k_threshold.add_argument(
        "--search-combat-k-flip", type=float, default=None,
        help="lookahead, combat roots: the expansion's threshold as a one-sided tail probability P, c = Phi^-1(1 - P) "
        "(ppo.py's --search-combat-k-flip; 0 < P < 0.5). Exclusive with --search-combat-k-c",
    )
    p.add_argument(
        "--search-horizon-turns", type=int, default=None,
        help="lookahead, combat roots under the turn horizon: a line closes at the first decision whose turn exceeds the "
        "root's by N (default: the checkpoint's, else 1)",
    )
    p.add_argument(
        "--search-max-plies", type=int, default=None,
        help="lookahead, turn horizon: the ply bound of a combat line (default: the checkpoint's, else 8; not scaled by "
        "--search-horizon-turns)",
    )
    p.add_argument(
        "--search-macro-max-plies", type=int, default=None,
        help="lookahead, out-of-combat roots: policy plies after the root option before the critic (default: the checkpoint's, else 24, what a "
        "checkpoint recording none trained under; new runs record 56)",
    )
    p.add_argument(
        "--search-macro-beta", type=float, default=None,
        help="lookahead, out-of-combat roots: sigma(q) = beta * q (default: the checkpoint's, else the search's beta)",
    )
    p.add_argument(
        "--search-macro-leaf", default=None, choices=["combat_start", "fight_end"],
        help="lookahead, out-of-combat roots: a line closes at the next fight's first decision (combat_start) or plays "
        "the fight out and closes at the first decision out of combat after it (fight_end; default: the checkpoint's, "
        "else combat_start)",
    )
    p.add_argument(
        "--search-macro-rollout-rooms", default=None, choices=["all", "elite_boss", "to_elite_boss"],
        help="lookahead, out-of-combat roots under fight_end: the fights a line plays out (all; elite_boss: those in ELITE and "
        "BOSS rooms) or to_elite_boss (every fight, a line closing after its first ELITE or BOSS fight or its "
        "--search-macro-fights-th, whichever comes first; default: the checkpoint's, else all)",
    )
    p.add_argument(
        "--search-macro-ceiling", type=int, default=None,
        help="lookahead, out-of-combat roots: a line's total plies at most, the root option included (default: the "
        "checkpoint's, else 400; under --search-macro-ahead at least 1,000)",
    )
    p.add_argument(
        "--search-macro-prior-temp", type=float, default=None,
        help="lookahead, out-of-combat roots: the score is l / T + beta * q, T > 0 (default: the checkpoint's, else 1.0)",
    )
    p.add_argument(
        "--search-macro-act-temp", type=float, default=None,
        help="lookahead, out-of-combat roots: the modes act by l / T_ACT + beta * q (lookahead its argmax, lookahead_sampled a "
        "sample) while the search's targets stay l / T + beta * q, T_ACT > 0 (default: the checkpoint's, else none: the "
        "target score; the prior temperature's value acts on the target score)",
    )
    p.add_argument(
        "--search-macro-delta", type=float, default=None,
        help="lookahead, out-of-combat roots: the macro cutoff (search.py \"The macro cutoff (delta)\"): the target and the "
        "acting score read q_max at every legal option within DELTA q units of the best (the options near the best keep their "
        "prior odds; the search overrides the network only where its pick is more than DELTA below the best); finite, >= 0 "
        "(default: the checkpoint's, else 0: the raw q, the search of before; 0 overrides a recorded value off)",
    )
    p.add_argument(
        "--search-macro-async", type=int, default=None, choices=[0, 1],
        help="refused: ppo.py's asynchronous macro search is a training-time device (the target comes late, the env acts by the "
        "policy); at play time the search is lockstep, the target the action, so a checkpoint trained with it evaluates in "
        "lockstep (search_kw_of leaves the flag out)",
    )
    p.add_argument(
        "--combat-charges", default=None,
        help="lookahead: the combat lines' in-line charges in hallway fights (ppo.py --combat-charges: a comma list of potions, "
        "gold, max_hp; 'none' off; needs the checkpoint's --combat-exit const_diff with each item among its resets, gold the "
        "env config's gold_escrow; default: the checkpoint's, else none)",
    )
    p.add_argument(
        "--search-macro-fights", type=int, default=None,
        help="lookahead, out-of-combat roots under fight_end: the fights a line plays out before it closes (N >= 1; default: "
        "the checkpoint's, else 1)",
    )
    p.add_argument(
        "--search-macro-waypoint", type=int, default=None, choices=[0, 1],
        help="lookahead, out-of-combat roots under fight_end: 1, the waypoint close (a line meeting its fight-end close condition "
        "runs on to the next MAP decision and closes there, W there; sts_train.search's module docs \"The waypoint close\"; needs "
        "the env's afterstate nodes); default: the checkpoint's, else 0",
    )
    p.add_argument(
        "--search-macro-waypoint-map", type=int, default=None, choices=[0, 1],
        help="lookahead under the waypoint (or fork) close: 1, a line the ceiling cuts is valued at the last MAP node it passed, "
        "never at a fight's y' (its rewards alone when it passed none; the trainer's --search-macro-waypoint-map, on under --w-rows "
        "waypoint with the waypoint close); default: the checkpoint's, else 0 (the last waypoint passed, a MAP node or a y')",
    )
    p.add_argument(
        "--search-macro-fork", type=int, default=None, choices=[0, 1],
        help="lookahead, out-of-combat roots under fight_end: 1, the fork close, df260 (every macro line plays its fights out and "
        "closes with W at a MAP decision that is a fork (>= 2 map choices) after at least --search-macro-fights fights, or at a new "
        "act's first map choice; the cap never closes a line, --search-macro-ceiling is the bound: give 1000; needs "
        "--search-macro-rollout-rooms all and the env's afterstate nodes; sts_train.search's module docs \"The fork close\"); "
        "a play-time setting, never the checkpoint's (default: 0)",
    )
    p.add_argument(
        "--search-macro-one-room", type=int, default=None, choices=[0, 1],
        help="lookahead, out-of-combat roots under fight_end: 1, the one room close (every macro line applies its option, plays on "
        "greedily and closes with W at the first map selection screen it stands at once it has left its root's own (the map with "
        "its nodes: never a done room's Proceed row; a potion verb at a map root plays on into the policy's room), whatever came "
        "between: a fight played out and its reward screens, an event, a shop, a campfire, a treasure room, the rest of a reward "
        "screen; the cap never closes a "
        "line, --search-macro-ceiling is the bound and a line it cuts carries its rewards alone; needs --search-macro-leaf fight_end, "
        "--search-macro-rollout-rooms all, --search-macro-waypoint 0, no --search-macro-fork and the env's afterstate nodes; "
        "--search-macro-fights is not read; sts_train.search's module docs \"The one room close\") (default: the checkpoint's "
        "--search-macro-one-room, 0 for a run from before the trainer's flag; 0 turns a checkpoint's off)",
    )
    p.add_argument(
        "--search-macro-ahead", type=int, default=None, metavar="M",
        help="lookahead, out-of-combat roots under fight_end: M >= 1, the floors ahead close (every macro line applies its option, "
        "plays on greedily and closes at the first map selection screen whose floor (the game's floorNum: +1 per room entered) is at "
        "least its root's floor + M, or at the run's end: at M 1 every root, in a room or at the map, is played to the next floor's "
        "map selection screen; a campfire before a boss plays the boss, its rewards and its relic to the next act's first map "
        "selection screen; --search-macro-one-room 1 is the same close at the root's own floor for in-room roots). The cap never "
        "closes a line and the ceiling is the bound: under the switch the larger of the checkpoint's and 1,000 plies unless "
        "--search-macro-ceiling is given (a line it cuts: its rewards alone, or left out under --search-macro-w-net). Values as "
        "the one room close's (W there, or --search-macro-w-net's win probability). Needs --search-macro-leaf fight_end, "
        "--search-macro-rollout-rooms all, no --search-macro-one-room, --search-macro-waypoint 0, no --search-macro-fork and the "
        "env's afterstate nodes; sts_train.search's module docs \"The floors ahead close\"; a play-time setting, never the "
        "checkpoint's (default: off; 0 off)",
    )
    p.add_argument(
        "--search-macro-w-net", default=None, metavar="PATH",
        help="lookahead, out-of-combat roots under --search-macro-one-room 1 (or --search-macro-ahead M): a second network as W, "
        "the path of a W fit's checkpoint whose output is a win logit (wfit2's final.pt: the agent's state dict, the W head, the init checkpoint's "
        "arguments). A macro line's value is then a win probability and nothing else: sigmoid of this network's logit at the "
        "line's close at its map selection screen (only those rows pass through it), 1 or 0 where the line ends the run (the "
        "Heart killed or not), "
        "a world left out of its option's mean where the line ends otherwise (the ceiling's cut, an engine error, an "
        "UNIMPLEMENTED cut); the macro rewards, the discount and the checkpoint's own W and V stay out of q, and "
        "--search-macro-beta multiplies a probability; needs --search-macro-k-max 0; float32; 'none' off; "
        "sts_train.search's module docs \"The second W at the one room close\"; a play-time setting, never the checkpoint's "
        "(default: none)",
    )
    p.add_argument(
        "--search-combat-v-net", default=None, metavar="PATH",
        help="lookahead, combat roots: the win-probability mode of the combat search. PATH is a V fit's checkpoint whose output is "
        "a win logit (wfit2's format, as --search-macro-w-net's). A combat line's value is then a win probability and nothing "
        "else (no step reward, no exit term, no charges): sigmoid of this network at the line's turn-boundary close; 1 or 0 "
        "where the line ends the run (the Heart killed or not); for a line that wins its fight inside the horizon, the mean "
        "of --search-combat-w-net at the next map selection screen over --search-combat-rerolls redraws of its fight's end; "
        "a line still open at the ply bound plays on until it can end its turn; --search-beta multiplies a probability. "
        "Left out beside --search-combat-w-net: every fight must then run to its end (--search-horizon-turns 50 or more, "
        "--search-max-plies 400 or more, --search-combat-hard's alike), and the rare line that stops at a turn boundary has no value. "
        "Needs --search-combat-w-net, the turn horizon, run episodes, --search-close-on-win 1, --combat-exit w, "
        "--combat-charges none, --search-combat-k-max 0 and, with an out-of-combat kind searched, --search-macro-beta; "
        "'none' off; sts_train.search's module docs \"The win-probability mode of the combat search\"; a play-time setting, "
        "never the checkpoint's (default: none)",
    )
    p.add_argument(
        "--search-combat-w-net", default=None, metavar="PATH",
        help="lookahead under --search-combat-v-net: the W network (a W fit's checkpoint, as --search-macro-w-net's; the same "
        "file is loaded once) read at the map selection screens the rerolls of a fight-winning line reach (default: none)",
    )
    p.add_argument(
        "--search-combat-rerolls", type=int, default=None, metavar="N",
        help="lookahead under --search-combat-v-net: the redraws of a fight-winning line's end (the hidden state redrawn before "
        "the winning action, N copies each played greedily to the next map selection screen, the mean of W there); 0: no "
        "redraw, the line's own world (default: 4)",
    )
    p.add_argument(
        "--search-combat-exit-w-net", default=None, metavar="PATH",
        help="lookahead, combat roots: the separate W in the combat exit term. PATH is a W fit's checkpoint whose output is a win "
        "logit (wfit2's format, as --search-macro-w-net's). Every W difference of the combat exit term C + W(y') - W(y°) and of "
        "the combat charges' prices is then X * (sigmoid(z(a)) - sigmoid(z(b))) through this network (X: "
        "--search-combat-exit-w-scale), float32, and the checkpoint's own W head is not run for them; C and everything else "
        "unchanged. Needs --combat-exit const_diff (the checkpoint's or the flag), --search-combat-exit-w-scale, no "
        "--search-combat-v-net and, with an out-of-combat kind searched, --search-macro-w-net; 'none' off; sts_train.search's "
        "module docs \"The separate W in the combat exit term\"; a play-time setting, never the checkpoint's (default: none)",
    )
    p.add_argument(
        "--search-combat-exit-w-scale", type=float, default=None, metavar="X",
        help="lookahead under --search-combat-exit-w-net: the multiplier of its win probabilities in the reward's units (the "
        "user's 4, 2026-11-18); required with the network, no default",
    )
    p.add_argument(
        "--combat-exit", default=None, choices=["w", "const_diff", "const"],
        help="lookahead: the combat lines' exit term (ppo.py --combat-exit; `combat_exit`'s module docs): w, a leaf that left "
        "its fight valued c_w * W, const_diff, C + W(y') - W(y°), or const, C alone (both need the checkpoint's chains semi); "
        "--search-combat-v-net needs w "
        "(default: the checkpoint's, else w)",
    )
    p.add_argument(
        "--search-combat-hard", default=None,
        help="lookahead, combat roots: the hard class's own search, 'k=K,turns=N,plies=P[,k_max=M][,c=C]' (the roots in an ELITE or "
        "a BOSS room or in Act 4: K worlds, a horizon of N turns, P plies over the line, and their own variance-adaptive expansion "
        "to M worlds at C standard errors (M 0 none; C absent: --search-combat-k-c's); the other combat roots keep --search-combat-k, "
        "--search-horizon-turns, --search-max-plies and --search-combat-k-max/-c; every legal root action expanded in both; "
        "sts_train.search's module docs \"The combat search by room\"); 'none' off; a play-time setting, never the checkpoint's "
        "(default: none)",
    )
    p.add_argument(
        "--search-macro-k-kinds", default=None,
        help="lookahead, out-of-combat roots: K by decision kind, KIND:K pairs (MATCH_GAME refused: never searched), the "
        "others at --search-macro-k ('none': every kind at --search-macro-k; default: the checkpoint's, else none)",
    )
    p.add_argument(
        "--search-macro-k-max", type=int, default=None,
        help="lookahead, out-of-combat roots: the adaptive expansion's worlds (M; 0: off; default: the checkpoint's, else 0)",
    )
    p.add_argument(
        "--search-macro-k-c", type=float, default=None,
        help="lookahead, out-of-combat roots: the adaptive expansion's threshold in standard errors (c >= 0; default: the "
        "checkpoint's, else 2.0)",
    )
    p.add_argument(
        "--search-expand-rule", default=None, choices=["q", "score", "union"],
        help="lookahead, the adaptive expansion at combat and macro roots: its contenders, the two best options by q ('q'), "
        "by the improved score in q units q + l / beta ('score'), or either pair firing ('union') (search.py 'The "
        "expansion's contenders and standard error'; default: the checkpoint's, else q)",
    )
    p.add_argument(
        "--search-expand-se", default=None, choices=["unpaired", "paired"],
        help="lookahead, the adaptive expansion at combat and macro roots: the standard error of the contenders' gap, from "
        "their own deviations as if independent ('unpaired') or from their per-world differences over the shared worlds "
        "('paired') (default: the checkpoint's, else unpaired)",
    )
    p.add_argument(
        "--search-pool-ahead", type=int, default=0, choices=[0, 1],
        help="lookahead: the next chunk's pool call on a worker thread during a chunk's leaf pass (search.py 'The pool one "
        "chunk ahead'; speed only, bit for bit; never the checkpoint's)",
    )
    p.add_argument(
        "--search-macro-w-net-pass", default="wave", choices=["wave", "call"],
        help="lookahead under --search-macro-w-net: the second W's passes. wave (the default): the closing rows of each macro "
        "wave in a pass of their own; call: every closing row of a search call in one pass when its last line has closed, the "
        "rows' identical copies (an in-room root's worlds close at one map selection screen) evaluated once. The same function "
        "on the same rows, the logits the same up to float32 rounding (another batch; on CUDA the network's trunk and tower are "
        "then torch.compiled too, float32 still, also under --compile 0); several times faster where the waves "
        "are small (sts_train.search's module docs \"The second W at the one room close\"). Speed; never the checkpoint's",
    )
    p.add_argument(
        "--search-macro-one-world", type=int, default=0, choices=[0, 1],
        help="lookahead under --search-macro-one-room 1 at a fixed K (refused beside --search-macro-ahead): one world for "
        "world-independent lines. An option whose "
        "world-0 line reads nothing a determinization resamples (the pool's world signature at the line's close equals its "
        "determinized root's: no draw, no stream re-created, no hidden structure read) takes that line's value for all K "
        "worlds; every other option runs its K worlds. The K-world search's values and picks up to batch composition (the "
        "worlds that run are evaluated in other batches; where the policy's argmax flips between identical rows the K-world "
        "search mixes two lines and one world plays one); about half the macro line rows not stepped (sts_train.search's "
        "module docs \"One world for world-independent lines\"). Speed; never the checkpoint's",
    )
    p.add_argument(
        "--search-macro-one-pass", type=int, default=0, choices=[0, 1],
        help="lookahead under a W tower with the x0-free critic: the macro waves' leaf passes as one stack='macro' replay (the "
        "tower on every row) instead of the routed pass's two, split by scalars.turn (ppo.py --search-macro-one-pass; search.py "
        "'The macro waves' one pass'): cheaper at every size, the lines' values the same up to batch composition, except at the "
        "rare rows a macro line reads inside a fight after an engine error, an UNIMPLEMENTED cut or a cap's truncation under "
        "caps_lose off, where the one pass gives W (untrained there under the x0-free critic, as every macro wave priced those "
        "rows before the tower) and the routed pass gave V. Under --search-macro-w-net the one pass skips the tower (the lines "
        "read the policy's logits alone; their values are the second network's). Speed otherwise; never the checkpoint's",
    )
    p.add_argument(
        "--search-chunk", type=int, default=None,
        help="lookahead: the rows a wave is expanded and evaluated in chunks of (ppo.py --search-chunk; default twice "
        "--graph-batch; speed only, the leaf passes' batch composition alone; never the checkpoint's)",
    )
    p.add_argument(
        "--search-cap-terminal", type=int, default=None, choices=[0, 1],
        help="lookahead: 1 values a line's child cut by the turn or decision cap as an end (default: the checkpoint's, "
        "else 0)",
    )
    p.add_argument(
        "--search-take-free-kills", type=int, default=None, choices=[0, 1],
        help="lookahead, turn horizon: 1: the lines take free kills (track FK-3b; default: the checkpoint's, else 0)",
    )
    p.add_argument(
        "--search-close-on-win", type=int, default=None, choices=[0, 1],
        help="lookahead, turn horizon: 1: a line closes where its combat is won (track FK-3d; default: the checkpoint's, "
        "else 0)",
    )
    p.add_argument(
        "--search-skip-finished", type=int, default=0, choices=[0, 1],
        help="lookahead: 1: an env whose seeds are done (playing unwanted training seeds) is left out of the search and "
        "acts by the policy alone, so the evaluation's tail costs what its wanted games do; the wanted games' leaf "
        "passes then hold fewer rows, a near-tie drift from float reassociation as across env counts (pair evaluations "
        "within one setting). 0 (the default): every env searched, the batches of before, bit for bit",
    )
    p.add_argument("--seeds", default="val", choices=sorted(SEED_MASTERS))
    p.add_argument("--n", type=int, default=1024, help="episodes (seeds) to evaluate")
    p.add_argument("--num-envs", type=int, default=256)
    p.add_argument("--num-threads", type=int, default=None)
    p.add_argument("--env-config", default=None, help="JSON (default: the checkpoint's, else act1_starter_weak)")
    characters.add_argument(p)
    p.add_argument(
        "--stall-turns", type=int, default=None,
        help="the no-forward-progress rule's turns (0: off; default: the env config's, else the checkpoint's)",
    )
    p.add_argument(
        "--turn-stall-plays", type=int, default=None,
        help="the within-turn guard's plays (0: off; default: the env config's, else the checkpoint's)",
    )
    p.add_argument(
        "--caps-lose", type=int, default=None, choices=[0, 1],
        help="1: a turn-cap or decision-cap end is a loss scored as a death (default: the env config's, else the "
        "checkpoint's)",
    )
    p.add_argument(
        "--stall-best", type=int, default=None, choices=[0, 1],
        help="1: the stall rule counts turns since the last new best (default: the env config's, else the checkpoint's)",
    )
    p.add_argument(
        "--revive-turn-cap", type=int, default=None,
        help="the revive fights' turn cap, Awakened One and the 3 Darklings (0: off; default: the env config's, else "
        "the checkpoint's)",
    )
    p.add_argument(
        "--invincible-turn-plays", type=int, default=None,
        help="the play cap after a spent Invincible (the Heart's: once it is spent and the block covers the most the "
        "intents can display, this many more card plays in the turn, then END_TURN alone is legal; 0: off; default: the "
        "env config's, else the checkpoint's)",
    )
    p.add_argument(
        "--turn-card-plays", type=int, default=None,
        help="the hard cap on a turn's cards (once the game's cards-played-this-turn count is at least this number, "
        "END_TURN alone is legal at the turn's COMBAT_TURN decisions; 0: off; default: the env config's, else the checkpoint's)",
    )
    p.add_argument(
        "--final-act", type=int, default=None, choices=[0, 1],
        help="1: the episodes play the final act (heart runs: the keys, Act 4, the Heart; Neow starts, and row starts "
        "from a heart file); 0: they do not (an act3-only evaluation of a heart run's checkpoint). Default: the env "
        "config's, else the checkpoint's when the config's starts can hold the keys (Neow alone, or a heart file), "
        "else off (the random policy: on where the starts can hold the keys, the env's default); a run config with "
        "plain row starts refuses the final act",
    )
    p.add_argument(
        "--free-kill", type=int, default=None, choices=[0, 1],
        help="1: play with the env's free-kill export on (schema 1.17) and report the missed free kills (the "
        "summaries' free_kill block; eval only, no training numerics); default: the env config's",
    )
    p.add_argument(
        "--episode", choices=list(EPISODES), default=None,
        help="the episodes' kind for the summaries (default: the env config's: act or run when it plays act or run "
        "episodes, as a run trained with --reward act or --reward run does)",
    )
    p.add_argument("--export-episodes", default=None, help="write export lines v1 here (NDJSON)")
    p.add_argument("--export-n", type=int, default=None, help="episodes to export (default: all)")
    p.add_argument(
        "--replay-dir", default=None,
        help="also write each mode's first --export-n episodes to DIR/<mode>.ndjson plus DIR/manifest.json "
        "(the engine's commit) for scripts/replay-check",
    )
    p.add_argument("--out", default=None, help="write the per-seed results and summaries as JSON (and the checkpoint files "
                   "OUT.episodes.ndjson and OUT.partial.json while it runs: module docs \"Checkpoints\")")
    p.add_argument(
        "--checkpoint-every", type=float, default=600.0,
        help="with --out: rewrite OUT.partial.json, the summary over the finished episodes, every S seconds (0: never; "
        "OUT.episodes.ndjson, a line per finished episode, is written regardless)",
    )
    p.add_argument(
        "--resume", default=None,
        help="with --out: OUT.episodes.ndjson of a stopped evaluation (auto: the one next to --out, a fresh start when "
        "there is none): play only the seeds without a record and write OUT over all of them (module docs \"Resume\"); "
        "refused when its checkpoint, env config, modes, seed set or search settings differ, and when this run would play other "
        "leaf-pass kernels than a recorded part (--tuned)",
    )
    p.add_argument("--device", default="cuda")
    p.add_argument("--compile", type=int, default=0, choices=[0, 1],
                   help="the trainer's compiled inference path (ppo.py --compile 1): the trunk torch.compiled, then the jagged "
                   "layout with CUDA graphs of up to --graph-batch rows; CUDA and a transformer only (else ignored with a note). "
                   "Off (the default): the eager padded agent, the numbers of before; on, the outputs equal the padded ones up "
                   "to float reassociation (tests/test_jagged.py) and the search runs 2-3x faster per step")
    p.add_argument("--s-off", type=int, default=0, choices=[0, 1],
                   help="1: play a checkpoint trained with the S tokens (--enc s=1, the entity/action network's per-action previews) in "
                   "its S-less mode (no preview key: the per-action sets hold the action alone, the mode its dropout trained); --preview 1 "
                   "plays it with S at the root instead. Without either such a checkpoint is refused. Refused for a checkpoint without S")
    p.add_argument("--preview", type=int, default=0, choices=[0, 1],
                   help="1: play a checkpoint trained with the S tokens (--enc s=1) with S at the root (module docs \"The preview "
                   "provider\"): at every decision the preview array of the batch's rows is computed on the evaluation's own VecEnv "
                   "(the search pool's one-ply expansion, the agent itself the picker without S) and fed to the network. Greedy and "
                   "sampled modes, the padded eager layout; refused for a checkpoint without S, beside --s-off 1, a driver, --compile 1 "
                   "or a lookahead or advantage mode. Off (the default): nothing changes")
    p.add_argument("--preview-k", type=int, default=4, help="--preview 1: the determinized worlds per legal action (K_S; the user's "
                   "ruling 4, the side tables' value; 1..255)")
    p.add_argument("--preview-plies", type=int, default=12, help="--preview 1: the most picks a world takes through selection screens")
    p.add_argument("--preview-picker", default=None,
                   help="--preview 1: the checkpoint whose network makes the picks at the children's selection screens (S-less), e.g. k12, "
                   "whose picks made the clean roots' side tables, so a readout pairs with the table's S; default: the agent itself")
    p.add_argument("--graph-batch", type=int, default=4096, help="--compile 1: the largest inference pass replayed as a CUDA graph (0: none)")
    p.add_argument("--graph-cache", type=int, default=2048, help="--compile 1: the most CUDA graphs kept (ppo.py --graph-cache)")
    # The leaf passes' kernels (ppo.py's flags of the same names; `TransformerAgent.use_kernels`): never the checkpoint's.
    # --tuned settles the six flags that are not given (`resolve_kernels`, in `main` once the checkpoint is loaded: their
    # defaults here are None, "not given", so a flag given keeps its value under every --tuned).
    p.add_argument("--tuned", default="auto", choices=list(TUNED_CHOICES),
                   help="the leaf passes' tuned kernel set (eval.TUNED: --attn-kernel flex_tuned --amp-encoder 2 --fused-gelu 1 "
                   "--combo-kernels 1 --fused-featurizer 1 --block-kernel attn; numerics flags: an argmax moves at near ties alone; "
                   "1.38-1.44x the labelling's speed, level at play in two paired tests of 16,384 seeds). auto (the default): each "
                   "kernel of the set on wherever it acts and off elsewhere, never a refusal: nothing without the compiled jagged "
                   "CUDA path (--compile 0, the CPU, another model: the eager passes of before, bit for bit); on it the tuned "
                   "attention kernel, the combo kernels and the fused featurizer (they act in float32 passes too: the greedy modes "
                   "move by float noise), and the encoder's, the GELU's and the blocks' kernels when the run has a bfloat16 pass (a "
                   "lookahead mode under --search-amp-leaf 1, this run's or the checkpoint's, or a checkpoint trained under --amp "
                   "1); a line on stderr says which, and the report's and the episode file's header's `kernels` (present when "
                   "one is on; the replay manifest's compile block too) record them. 0: none of the set, the passes of before "
                   "this default: for a readout that must stay comparable with earlier ones. 1: the whole set, refused by name "
                   "where it cannot all act. One of the six flags below, given, keeps its value under every --tuned. A --resume "
                   "is refused when it would play other kernels than a recorded part (the refusal names the flags that continue "
                   "the evaluation as recorded: --tuned 0 for one begun without the set)")
    p.add_argument("--attn-kernel", choices=["flex", "flex_tuned"], default=None,
                   help="--compile 1 (refused without it): the compiled jagged inference passes' attention kernel, the greedy passes "
                   "included (ppo.py --attn-kernel; speed only). Not given: --tuned's (flex under --tuned 0)")
    p.add_argument("--amp-encoder", type=int, default=None, choices=[0, 1, 2],
                   help="--compile 1 with a bfloat16 pass (a lookahead mode under --search-amp-leaf 1, this run's or the checkpoint's, "
                   "or a checkpoint trained under --amp 1; refused otherwise): the token encoder's mixers in bfloat16 (1), the "
                   "trunk's residual stream too (2) (ppo.py --amp-encoder). Not given: --tuned's (0 under --tuned 0)")
    p.add_argument("--fused-gelu", type=int, default=None, choices=[0, 1],
                   help="--compile 1 with a bfloat16 pass (as --amp-encoder): the first MLP GEMM with GELU in its cuBLASLt epilogue, "
                   "the tanh GELU on the float32 accumulator rounded once: about one bfloat16 ULP from the plain path (ppo.py "
                   "--fused-gelu). Not given: --tuned's (0 under --tuned 0)")
    p.add_argument("--combo-kernels", type=int, default=None, choices=[0, 1],
                   help="--compile 1 (refused without it): the compiled jagged inference passes compiled with Inductor's "
                   "horizontal fusion, about half the kernels a pass (ppo.py --combo-kernels). Not given: --tuned's (0 under "
                   "--tuned 0)")
    p.add_argument("--fused-featurizer", type=int, default=None, choices=[0, 1],
                   help="--compile 1 (refused without it): the compiled jagged inference passes' bags summed by a Triton kernel "
                   "(a launch per type) instead of an embedding_bag kernel per type: alone bit for bit; beside --combo-kernels 1 "
                   "the passes move by float noise (ppo.py --fused-featurizer). Not given: --tuned's (0 under --tuned 0)")
    p.add_argument("--block-kernel", choices=["torch", "attn", "fused"], default=None,
                   help="--compile 1 with a bfloat16 pass (as --amp-encoder): the blocks' kernels in the compiled jagged inference passes "
                   "(ppo.py --block-kernel; encoding.model.BLOCK_KERNELS). attn: the attention as the Triton kernel fused_attn.doc_attn "
                   "(every head in one program, the mask and the relations once per tile pair, over the 16-token block mask and the "
                   "packed attributes), the rest of the block as before; fused: the whole block as the Triton kernels of fused_mlp and "
                   "fused_attn (the erf GELU rounded once). Numerics flags: the argmax moves at near ties alone. attn pays on a "
                   "B200/xxxxxx (where the fused LayerNorm + GEMM kernels lose to cuBLAS), fused on an RTX 5090. torch: the blocks "
                   "of before, bit for bit. Not given: --tuned's (torch under --tuned 0)")
    p.add_argument("--graph-key", choices=["fine", "coarse", "tight"], default="tight",
                   help="--compile 1: the graphs' shape rule (ppo.py --graph-key; tight by default since 2026-11-13; a run recorded under "
                   "another rule resumes with that rule named: the identity carries it)")
    p.add_argument("--graph-coarse-rows", type=int, default=4096, help="--graph-key coarse or tight: the largest pass it pads (ppo.py --graph-coarse-rows)")
    p.add_argument("--search-sizes", choices=["env", "device"], default="device",
                   help="--compile 1: a leaf pass's sizes and groups from the env's derived tables or the device set-up (ppo.py "
                        "--search-sizes; with --xattn the env's bounds pad a few shapes more: not bit for bit against device then)")
    p.add_argument("--random-seed", type=int, default=0)
    p.add_argument(
        "--xattn", default=None,
        help="a checkpoint trained with ppo.py --xattn: its frozen evaluator's file at this path instead of the recorded one "
        "(STS_XATTN_PATH), still checked against the recorded sha256; the block's settings are the checkpoint's",
    )
    args = p.parse_args(argv)
    if args.xattn:  # the per-option cross-attention's evaluator elsewhere (`models.build_agent` reads it, digest-checked)
        if not os.path.isfile(args.xattn):
            p.error(f"--xattn {args.xattn}: no such file")
        os.environ["STS_XATTN_PATH"] = os.path.abspath(args.xattn)
    if args.search_combat_k_flip is not None:  # the expansion's threshold as a probability (ppo.py's): c derived here
        from .search import combat_k_c_of_flip

        try:
            args.search_combat_k_c = combat_k_c_of_flip(args.search_combat_k_flip)
        except ValueError as e:
            p.error(f"--search-combat-k-flip {args.search_combat_k_flip}: {e}")
    if args.search_macro_prior_temp is not None and not (math.isfinite(args.search_macro_prior_temp) and args.search_macro_prior_temp > 0):
        p.error(f"--search-macro-prior-temp is T in l / T + beta * q: need it > 0, not {args.search_macro_prior_temp}")
    if args.search_macro_act_temp is not None and not (math.isfinite(args.search_macro_act_temp) and args.search_macro_act_temp > 0):
        p.error(f"--search-macro-act-temp is T_ACT in the acting score l / T_ACT + beta * q: need it finite and > 0, not "
                f"{args.search_macro_act_temp}")
    if args.search_macro_delta is not None and not (math.isfinite(args.search_macro_delta) and args.search_macro_delta >= 0):
        p.error(f"--search-macro-delta is the macro cutoff in q units: need it finite and >= 0 (0: the raw q), not {args.search_macro_delta}")
    if args.search_macro_async is not None:  # the asynchronous macro search is the trainer's (`sts_train.search`'s module docs)
        p.error("--search-macro-async is a training-time flag (ppo.py): at play time the search is lockstep, the target the action; "
                "a checkpoint trained with it evaluates in lockstep without the flag")
    if args.search_macro_ceiling is not None and args.search_macro_ceiling < 1:
        p.error(f"--search-macro-ceiling is a macro line's total plies: need it >= 1, not {args.search_macro_ceiling}")
    if args.search_macro_fights is not None and args.search_macro_fights < 1:
        p.error(f"--search-macro-fights is the fights a macro line plays: need it >= 1, not {args.search_macro_fights}")
    if args.train_kinds is not None and not args.driver_ckpt:
        p.error("--train-kinds names the decision kinds the drafter plays beside a driver: it needs --driver-ckpt")
    if args.driver_ckpt and args.policy == "random":
        p.error("--driver-ckpt plays a driver beside the agent of --ckpt (the drafter): it needs --policy agent")
    if args.driver_ckpt and not args.ckpt:  # else the policy would default to random and the driver go unused
        p.error("--driver-ckpt plays a driver beside the agent of --ckpt (the drafter): it needs --ckpt")
    if not (math.isfinite(args.checkpoint_every) and args.checkpoint_every >= 0):
        p.error(f"--checkpoint-every is seconds between partial summaries (0: never): need it >= 0, not {args.checkpoint_every}")
    if args.resume and not args.out:
        p.error("--resume writes the resumed evaluation's report: it needs --out")
    adving = any(m in ADV_MODES for m in args.modes.split(","))
    if not adving and (args.adv_temp is not None or args.adv_beta is not None or args.adv_kinds is not None):
        p.error("--adv-temp, --adv-beta and --adv-kinds set the advantage modes: --modes names none")
    if adving and args.driver_ckpt:
        p.error("the advantage modes do not play beside a driver (--driver-ckpt) for now")
    if args.adv_temp is not None and not (math.isfinite(args.adv_temp) and args.adv_temp > 0):
        p.error(f"--adv-temp is T in l / T + beta * A: need it finite and > 0, not {args.adv_temp}")
    if args.preview and args.s_off:
        p.error("--preview 1 feeds the S tokens at the root and --s-off 1 plays without them: one or the other")
    if not args.preview and (args.preview_k != 4 or args.preview_plies != 12 or args.preview_picker):
        p.error("--preview-k, --preview-plies and --preview-picker set the preview provider: give --preview 1")
    if args.preview_picker and not os.path.isfile(args.preview_picker):
        p.error(f"--preview-picker {args.preview_picker}: no such file")
    if args.preview and not (1 <= args.preview_k <= 255):
        p.error(f"--preview-k is the determinized worlds per legal action: need it in 1..255, not {args.preview_k}")
    if args.preview and args.preview_plies < 1:
        p.error(f"--preview-plies is the most picks a world takes through selection screens: need it >= 1, not {args.preview_plies}")
    if args.preview and args.driver_ckpt:
        p.error("--preview 1 plays one network with S at the root: no driver split (--driver-ckpt)")
    if args.preview and args.compile:
        p.error("--preview 1 plays the padded eager layout (the S tokens are the entity/action network's): --compile 0")
    if args.preview and any(m not in ("greedy", "sampled") for m in args.modes.split(",") if m):
        p.error(f"--preview 1 plays greedy or sampled: --modes {args.modes} names another mode")
    if args.adv_beta is not None and not (math.isfinite(args.adv_beta) and args.adv_beta >= 0):
        p.error(f"--adv-beta is beta in l / T + beta * A: need it finite and >= 0, not {args.adv_beta}")
    return args


def main(argv: list[str] | None = None) -> dict:
    args = parse_args(argv)
    src = engine_source()  # at start-up: a later sync changes the tree, not the loaded engine
    policy_kind = args.policy or ("agent" if args.ckpt else "random")
    seeds = seed_set(args.seeds, args.n)
    env_config = json.loads(args.env_config) if args.env_config else None
    runs: dict[str, tuple[Policy, dict]] = {}
    extra: dict = {}
    loaded: dict[str, tuple[str, dict]] = {}  # the checkpoints by role, for the checkpoint files' identity
    search_kw: dict | None = None
    adv_kw: dict | None = None
    searching = False
    kernels_on: dict | None = None  # the leaf passes' kernels played, when any is on (`resolve_kernels`): the header's and the report's
    jagged_nets: list = []  # the networks on the compiled jagged CUDA path (set below; their graph caches are reported at the end)
    if policy_kind == "random":
        cfg = with_stall(env_config or DEFAULT_ENV_CONFIG, None, args.stall_turns, args.turn_stall_plays, args.caps_lose,
                         args.stall_best, args.revive_turn_cap, getattr(args, "invincible_turn_plays", None),
                             getattr(args, "turn_card_plays", None))
        cfg = with_final_act(cfg, None, None if args.final_act is None else bool(args.final_act))
        cfg, _ = characters.played(cfg, env_config, args.character, None)  # (no checkpoint: the config's own, or --character)
        check_heart_starts(cfg, "--env-config")
        note_force_runic_dome(cfg, "--env-config")
        runs["random"] = (random_policy(args.random_seed), with_free_kill(cfg, args.free_kill))
    else:
        if not args.ckpt:
            raise SystemExit("--policy agent needs --ckpt")
        import torch

        if args.preview:  # the preview provider's picks need deterministic kernels, set before the first CUDA pass (module docs)
            from .preview import deterministic_torch

            deterministic_torch()
        device = torch.device(args.device if torch.cuda.is_available() else "cpu")
        # (--s-off 1 / --preview 1 passed as a keyword only when set: the tests' stand-ins for `load_checkpoint` take (path,
        # device), and the default refuses an `s` checkpoint inside `load_checkpoint` just the same.)
        s_kw = {"s_off": True} if args.s_off else ({"preview": True} if args.preview else {})
        agent, tables, ck_cfg, ckpt = load_checkpoint(args.ckpt, device, **s_kw)
        loaded["checkpoint"] = (args.ckpt, ckpt)
        # The replay's engine is this process's (src); the checkpoint's training commit is noted.
        extra = {"checkpoint": args.ckpt, "checkpoint_commit": ckpt.get("git_hash")}
        driver, d_tables, d_ckpt, train_kinds = None, None, None, None
        if args.driver_ckpt:  # the driver split (module docs): the driver's search settings and env config
            try:
                train_kinds = parse_train_kinds(args.train_kinds)
            except ValueError as e:
                raise SystemExit(f"eval.py: error: {e}") from None
            driver, d_tables, ck_cfg, d_ckpt = load_checkpoint(args.driver_ckpt, device, **s_kw)
            loaded["driver"] = (args.driver_ckpt, d_ckpt)
            extra["driver"] = {"path": args.driver_ckpt, "global_step": d_ckpt.get("global_step"), "commit": d_ckpt.get("git_hash")}
            extra["train_kinds"] = train_kind_names(train_kinds)
        lead = ckpt if d_ckpt is None else d_ckpt  # the checkpoint whose search plays
        # The entity/action network (--model v2; encoding/v2.py) plays greedy in the padded eager layout alone in stage 1: the
        # compiled jagged pass, the graphs and the search's leaf passes are stage 2 of its design, so both are refused, never
        # silently replaced.
        v2_paths = [p for p, ck in ((args.ckpt, ckpt), (args.driver_ckpt, d_ckpt)) if ck is not None and (ck.get("args") or {}).get("model") == "v2"]
        if v2_paths and args.compile:
            raise SystemExit(f"eval.py: error: {v2_paths[0]} is an entity/action network (--model v2), which plays in the padded eager "
                             "layout alone: --compile 0 (the compiled jagged pass and the graphs are stage 2 of "
                             "docs/research/2026-10-30-entity-action-arch-design.md)")
        if v2_paths and any(m.startswith("lookahead") for m in args.modes.split(",")):
            raise SystemExit(f"eval.py: error: {v2_paths[0]} is an entity/action network (--model v2): the search's leaf passes (the "
                             "jagged layout, the graphs, from_host) are stage 2 of docs/research/2026-10-30-entity-action-arch-design.md; "
                             "play it greedy or sampled")
        # The S tokens (draft 14; encoding/featurizer.py's module docs): a checkpoint that reads them plays with the preview provider
        # (--preview 1, module docs) or in its S-less mode (--s-off 1); `load_checkpoint` refused it unless one of them asked.
        from .models import parse_encoding

        s_paths = [p for p, ck in ((args.ckpt, ckpt), (args.driver_ckpt, d_ckpt)) if ck is not None
                   and parse_encoding((ck.get("args") or {}).get("enc")).s]
        if args.s_off and not s_paths:
            raise SystemExit("eval.py: error: --s-off 1 names the S-less mode of a checkpoint trained with the S tokens (--enc s=1); "
                             f"{args.ckpt} reads none")
        if args.preview and not s_paths:
            raise SystemExit("eval.py: error: --preview 1 feeds the S tokens of a checkpoint trained with them (--enc s=1); "
                             f"{args.ckpt} reads none")
        preview_kw = None
        if args.preview:  # the preview provider (module docs): its settings, recorded per mode and in the identity
            extra["preview"] = {"k": int(args.preview_k), "max_plies": int(args.preview_plies), "picker": args.preview_picker or "agent"}
            preview_kw = {"k": int(args.preview_k), "max_plies": int(args.preview_plies)}
            if args.preview_picker:  # another network's picks at the children's selection screens (S-less)
                picker, p_tables, _, p_ck = load_checkpoint(args.preview_picker, device, s_off=True)
                loaded["preview_picker"] = (args.preview_picker, p_ck)
                preview_kw.update(picker=picker, picker_tables=p_tables, picker_name=args.preview_picker)
        elif s_paths:
            extra["s_off"] = True
        if args.compile and getattr(agent, "a_arch", "mlp") == "option" and any(m in ADV_MODES for m in args.modes.split(",")):
            raise SystemExit("eval.py: error: the option advantage head (a_arch option) runs in the padded eager pass alone, "
                             "never in the compiled pass or the graphs: --compile 0")
        jagged_nets, eager_nets = [], 0  # the networks on the compiled jagged CUDA path (the kernels' passes), and the others
        if args.compile:  # the trainer's compiled inference path (ppo.py): the trunk, then the jagged layout with CUDA graphs
            for net, ck in [(agent, ckpt)] + ([] if driver is None else [(driver, d_ckpt)]):
                if device.type == "cuda" and (ck.get("args") or {}).get("model") == "transformer":
                    net.compile_trunk()
                    net.use_layout("jagged", graph_batch=args.graph_batch, max_graphs=args.graph_cache, key_mode=args.graph_key,
                                   coarse_rows=args.graph_coarse_rows, sizes=args.search_sizes)
                    extra["compile"] = {"graph_batch": args.graph_batch, "graph_cache": args.graph_cache, "graph_key": args.graph_key,
                                       "graph_coarse_rows": args.graph_coarse_rows, "search_sizes": args.search_sizes}
                    jagged_nets.append(net)
                else:
                    eager_nets += 1
        search_kw = search_kw_of_flags(lead.get("args", {}), args)
        searching = any(m.startswith("lookahead") for m in args.modes.split(","))
        # The encoder's, the GELU's and the blocks' kernels act in the bfloat16 passes: the leaf passes of a lookahead mode under amp_leaf
        # (this run's --search-amp-leaf, else the checkpoint's), or every pass of a checkpoint trained under --amp 1.
        amp_nets = any(getattr(n, "amp", False) for n in (agent, driver) if n is not None)
        bf16 = bool(amp_nets or (searching and search_kw.get("amp_leaf")))
        # The leaf passes' kernels (ppo.py's flags; `TransformerAgent.use_kernels`) act on the compiled jagged inference passes
        # alone. --tuned settles the flags not given (`resolve_kernels`: here, where the checkpoint, the device and the search are
        # known; from here on ``args`` holds the kernels played): under auto, the default, each kernel of the tuned set is on
        # exactly where it acts, so nothing below can refuse it; a flag given, or --tuned 1, where it cannot apply is refused,
        # never dropped in silence (the note is for --compile 1 without a kernel alone).
        kern, auto_on, auto_off = settle_kernels(
            args, cuda=device.type == "cuda",
            transformer=all((ck.get("args") or {}).get("model") == "transformer" for ck in (ckpt, d_ckpt) if ck is not None),
            bf16=bf16, agents=[n for n in (agent, driver) if n is not None])
        kernels = [f for f, on in (("--attn-kernel flex_tuned", args.attn_kernel != "flex"), (f"--amp-encoder {args.amp_encoder}", args.amp_encoder),
                                   ("--fused-gelu 1", args.fused_gelu), ("--combo-kernels 1", args.combo_kernels),
                                   ("--fused-featurizer 1", args.fused_featurizer),
                                   (f"--block-kernel {args.block_kernel}", args.block_kernel != "torch")) if on]
        named = ("--tuned 1: " if args.tuned == "1" else "") + ", ".join(kernels)
        if kernels and not args.compile:
            raise SystemExit(f"eval.py: error: {named}: the leaf passes' kernels act on the compiled jagged inference "
                             "passes: --compile 1 (CUDA and a transformer checkpoint)")
        if kernels and eager_nets:
            raise SystemExit(f"eval.py: error: {named}: the leaf passes' kernels act on the compiled jagged "
                             "inference passes, which need CUDA and a transformer checkpoint")
        for _ in range(eager_nets):
            print("eval: --compile 1 needs CUDA and a transformer checkpoint: the eager padded agent plays", file=sys.stderr, flush=True)
        if (args.amp_encoder or args.fused_gelu or args.block_kernel != "torch") and not bf16:
            raise SystemExit(f"eval.py: error: {'--tuned 1: ' if args.tuned == '1' else ''}--amp-encoder, --fused-gelu and "
                             "--block-kernel act in the bfloat16 passes: a lookahead mode "
                             "with --search-amp-leaf 1 (this run's or the checkpoint's), or a checkpoint trained under --amp 1")
        for net in jagged_nets:
            net.use_kernels(attn=args.attn_kernel, amp_encoder=int(args.amp_encoder), fused_gelu=bool(args.fused_gelu),
                            combo_kernels=bool(args.combo_kernels), fused_featurizer=bool(args.fused_featurizer),
                            block=args.block_kernel)
        if jagged_nets:  # the kernels played, in the summary's ``extra.compile`` (the record of before under --tuned 0)
            extra["compile"].update(attn_kernel=args.attn_kernel, amp_encoder=int(args.amp_encoder), fused_gelu=int(args.fused_gelu))
            if args.combo_kernels:  # (recorded only when on: the record of before otherwise)
                extra["compile"]["combo_kernels"] = 1
            if args.fused_featurizer:
                extra["compile"]["fused_featurizer"] = 1
            if args.block_kernel != "torch":
                extra["compile"]["block_kernel"] = args.block_kernel
        if kernels:  # (a key of the header and of the report only when a kernel is on: the files of before otherwise)
            kernels_on = {k: getattr(args, k) for k in TUNED}
        if auto_on:
            print(f"eval: {tuned_note(kern, auto_on, auto_off)}", file=sys.stderr, flush=True)
        why = search_kw_refusal(search_kw) if searching else None
        if (why is None and search_kw.get("macro_leaf") == "fight_end" and (search_kw.get("chains") or "step") == "semi"
                and (lead.get("args", {}).get("stacks") or "one") == "two"):
            why = ("--search-macro-leaf fight_end under chains semi plays the fight in the macro pass, whose logits are the "
                   "macro stack's on a --stacks two checkpoint: it needs --stacks shared")
        if why is None and driver is not None and searching:
            why = train_kinds_refusal(search_kw.get("kinds"), train_kinds)
        if why is not None:
            raise SystemExit(f"eval.py: error: {why}")
        if any(m in ADV_MODES for m in args.modes.split(",")):  # the advantage modes (module docs): the head and its settings
            try:
                check_adv_head(agent)
                adv_kw = adv_kw_of(ckpt.get("args", {}), args.adv_temp, args.adv_beta, args.adv_kinds)
            except ValueError as e:
                raise SystemExit(f"eval.py: error: {e}") from None
        for mode in [m for m in args.modes.split(",") if m]:
            cfg = with_stall(env_config or ck_cfg, ck_cfg, args.stall_turns, args.turn_stall_plays, args.caps_lose,
                             args.stall_best, args.revive_turn_cap, getattr(args, "invincible_turn_plays", None),
                             getattr(args, "turn_card_plays", None))
            cfg = with_final_act(cfg, ck_cfg, None if args.final_act is None else bool(args.final_act))
            where = "--env-config" if env_config else f"the {'' if driver is None else 'driver '}checkpoint's env config"
            # the character (sts_train.character's rule): the checkpoint's, which a given config leaving the key out inherits;
            # --character to play another; the Ironclad never written (the config as before)
            cfg, char = characters.played(cfg, env_config, args.character, ckpt, "--env-config", f"--ckpt {args.ckpt}")
            if driver is not None and args.character is None and characters.of_checkpoint(d_ckpt) != char:
                raise SystemExit(f"eval.py: error: the driver checkpoint is {characters.TITLES[characters.of_checkpoint(d_ckpt)]}'s, "
                                 f"the policy plays {characters.TITLES[char]}: give --character to play one character with both")
            line = None if runs else characters.note(char, args.character, characters.of_checkpoint(ckpt), f"--ckpt {args.ckpt}")
            if line:
                print(line, file=sys.stderr)
            check_heart_starts(cfg, where)
            check_final_act(cfg, ckpt.get("args", {}), where)
            check_gold_escrow(cfg, ckpt.get("args", {}), where)
            check_no_key_forfeit(cfg, where, note=not runs)  # (a forced Dome noted once: every mode plays this config)
            if not runs:  # once (every mode plays this config): the reward-potion rule against the training's
                warn_auto_claim_potions(cfg, ckpt.get("env_config"), where, "the checkpoint's training env config")
            why = map_close_env_refusal(search_kw, cfg, where) if mode.startswith("lookahead") else None
            if why is not None:
                raise SystemExit(f"eval.py: error: {why}")
            if mode.startswith("lookahead") and search_kw.get("combat_charges"):  # the gold item reads the env's gold events
                from . import combat_charges as cc

                try:
                    cc.check_env(cc.parse_items(search_kw["combat_charges"]), cfg, where)
                except ValueError as e:
                    raise SystemExit(f"eval.py: error: {e}") from None
            if driver is not None:  # the driver plays the same config
                check_final_act(cfg, d_ckpt.get("args", {}), where)
                check_gold_escrow(cfg, d_ckpt.get("args", {}), where)
            runs[mode] = (policy_for(agent, tables, device, mode, search_kw, driver=driver, train_kinds=train_kinds,
                                     driver_tables=d_tables, adv_kw=adv_kw, preview_kw=preview_kw),
                          with_free_kill(cfg, args.free_kill))
    # The summaries describe the episodes played (every mode plays one config): act episodes get
    # the act block, run episodes the run block; an act summary of combat episodes would report
    # fights as acts (and of run episodes, runs as acts).
    played = episode_of_config(next(iter(runs.values()))[1])
    episode = args.episode or played
    if episode != "combat" and played != episode:
        raise SystemExit(f'eval: --episode {episode} needs {episode} episodes: the env config does not set "sts": '
                         f'{{"episode": "{episode}"}} (it plays {played} episodes)')
    report = {"seeds": args.seeds, "n": args.n, "policy": policy_kind, "episode": episode, "source": src, "modes": {}}
    if kernels_on is not None:  # the leaf passes' kernels played (--tuned's, resolved; no key without one: the report of before)
        report["kernels"] = kernels_on
    ck, resume, run_id = None, None, os.urandom(8).hex()
    if args.out:  # the checkpoint files (module docs "Checkpoints", "Resume")
        identity = eval_identity(
            policy_kind, {m: cfg for m, (_, cfg) in runs.items()}, args.seeds, episode,
            checkpoint=checkpoint_identity(*loaded["checkpoint"]) if "checkpoint" in loaded else None,
            driver=checkpoint_identity(*loaded["driver"]) if "driver" in loaded else None,
            train_kinds=extra.get("train_kinds"), search_kw=search_kw if searching else None,
            skip_finished=args.search_skip_finished, compiled=extra.get("compile"),
            random_seed=args.random_seed if policy_kind == "random" else None, advantage=adv_kw,
            preview=None if "preview" not in extra else {**extra["preview"], **({"picker_identity": checkpoint_identity(*loaded["preview_picker"])}
                                                                              if "preview_picker" in loaded else {})},
        )
        paths = {"checkpoint": args.ckpt, "driver": args.driver_ckpt, "out": args.out}
        from_path = args.resume
        if from_path == "auto":
            from_path = checkpoint_paths(args.out)[0]
            if not os.path.exists(from_path):
                print(f"eval: --resume auto: no {from_path}: a fresh start", file=sys.stderr, flush=True)
                from_path = None
        if from_path:
            resume = read_resume(from_path, identity, seeds, args.seeds)
            first = resume.headers[0]
            run_id = first.get("run") or run_id
            for role, path in paths.items():
                if role != "out" and (first.get("paths") or {}).get(role) != path:
                    print(f"eval: --resume: the {role} is {path} here, {(first.get('paths') or {}).get(role)} in the recorded run (the same "
                          "file by its sha256)", file=sys.stderr, flush=True)
            for h in resume.headers:
                if (h.get("source") or {}).get("commit") != src.get("commit") or (h.get("source") or {}).get("dirty") != src.get("dirty"):
                    print(f"eval: --resume: a recorded part ran engine {source.describe(h.get('source') or {})}, this one "
                          f"{source.describe(src)}", file=sys.stderr, flush=True)
                # One evaluation, one kernel set (they are numerics flags: an argmax moves at near ties): a part recorded under
                # other kernels than this run's is refused, never mixed into one report (whose ``kernels`` would misstate the
                # recorded episodes), and never adopted in silence: the flags that continue it as recorded are named. The
                # recorded kernels are the header's (`header_kernels`: its ``kernels``; none without the key; a header's from
                # before the key, the kernel flags of its argv).
                try:
                    recorded = header_kernels(h)
                except ValueError as e:
                    raise SystemExit(f"eval.py: error: --resume {from_path}: a recorded part's header names no kernels and {e}") from None
                if recorded != (kernels_on or UNTUNED):
                    def named(kern: dict) -> str:
                        return ", ".join(f"{k} {kern[k]}" for k in TUNED if kern[k] != UNTUNED[k]) or "none of the tuned set"

                    raise SystemExit(
                        f"eval.py: error: --resume {from_path}: a recorded part played the leaf passes' kernels {named(recorded)}; this "
                        f"run would play {named(kernels_on or UNTUNED)} (--tuned {args.tuned}): one evaluation, one kernel set (the "
                        f"seeds left would be played under other numerics). To continue it as recorded: {kernel_flags(recorded)}")
            kept = {m: len(mr.episodes) for m, mr in resume.modes.items()}
            print(f"eval: --resume {from_path}: {kept} episodes recorded, the rest to play", file=sys.stderr, flush=True)
        header = {
            "kind": "header", "v": CHECKPOINT_V, "run": run_id, "time": round(time.time(), 3), "started": _utc_now(),
            "identity": identity, "paths": paths, "n": args.n, "num_envs": args.num_envs, "num_threads": args.num_threads,
            "checkpoint_every": args.checkpoint_every, "source": src, "argv": list(sys.argv[1:] if argv is None else argv),
        }
        if kernels_on is not None:  # (as the report's: the kernels played, which under --tuned auto the argv does not say)
            header["kernels"] = kernels_on
        if resume is not None:
            header["resume"] = {"from": resume.path, "episodes": {m: len(mr.episodes) for m, mr in resume.modes.items()},
                                "errors": {m: len(mr.errors) for m, mr in resume.modes.items()}}
        ck = EvalCheckpoint(args.out, header, args.checkpoint_every, resume)

    def partial_report(cur_mode: str | None = None, cur: dict | None = None) -> dict:
        """``F.partial.json``: the report as it stands (module docs "Checkpoints")."""
        out = {k: v for k, v in report.items() if k != "modes"}
        out.update(partial=True, written_at=_utc_now(), run=run_id)
        out["modes"] = {m: {k: v for k, v in s.items() if k != "episodes"} for m, s in report["modes"].items()}
        if cur_mode is not None:
            out["modes"][cur_mode] = cur
        return out

    export = open(args.export_episodes, "w") if args.export_episodes else None
    try:
        for i, (mode, (policy, cfg)) in enumerate(runs.items()):
            t0 = time.time()
            errors: list[int] = []
            prior = None if resume is None else resume.modes[mode]
            if prior is not None and prior.empty():
                prior = None  # nothing recorded: the mode plays as a fresh one
            done = set() if prior is None else prior.done()
            todo = seeds if prior is None else np.asarray([s for s in seeds if int(s) not in done], dtype=np.uint64)
            prior_seconds = 0.0 if prior is None else prior.seconds
            if ck is not None:
                def snapshot(results, cut, finished_env, mode=mode, policy=policy, cfg=cfg, prior=prior, todo=todo):
                    allr = merged_results(results, prior, seeds)
                    errs = sorted(set(cut) | (prior.errors if prior is not None else set()))
                    cur = mode_summary(allr, [], errs, policy, cfg, episode, extra.get("driver"), bool(args.search_skip_finished),
                                       ck.seconds(), prior) if allr else {"seconds": ck.seconds(), "env_config": cfg}
                    playing = min(args.num_envs, len(todo)) if finished_env is None else sum(not f for f in finished_env)
                    cur.update(partial=True, finished=len(allr), errors=len(errs), playing=playing,
                               remaining=len(seeds) - len(allr) - len(errs))
                    return partial_report(mode, cur)

                ck.begin(mode, prior_seconds, snapshot)
            if len(todo):
                # Export the first policy's episodes only (one replay file per call).
                res, missing = run_episodes(
                    cfg,
                    todo,
                    policy,
                    args.num_envs,
                    args.num_threads,
                    export=export if i == 0 else None,
                    export_n=args.export_n if args.export_n is not None else args.n,
                    errors=errors,
                    skip_finished=bool(args.search_skip_finished),
                    on_result=None if ck is None else ck.result,
                    on_tick=None if ck is None else ck.tick,
                )
            else:  # every seed recorded: the summary is the records'
                res, missing = {}, []
            if prior is not None:  # a resumed mode: every seed's record, in seed order
                res = merged_results(res, prior, seeds)
                errors = sorted(set(errors) | prior.errors)
                missing = [int(s) for s in seeds if int(s) not in res]
            summary = mode_summary(res, missing, errors, policy, cfg, episode, extra.get("driver"), bool(args.search_skip_finished),
                                   prior_seconds + time.time() - t0, prior)
            report["modes"][mode] = summary
            if args.out:
                summary["episodes"] = [asdict(r) for r in res.values()]
            if ck is not None:
                ck.end_mode(mode, summary)
                ck.write_partial(partial_report())
            print(json.dumps({"mode": mode, **{k: v for k, v in summary.items() if k != "episodes"}}), flush=True)
    finally:
        if export is not None:
            export.close()
        if ck is not None:
            ck.close()
    if jagged_nets:  # the graph caches' counters, to stderr (`graphs.cache_summary`: evictions above zero say --graph-cache is too small)
        from .encoding import graphs as _graphs

        print(f"eval: graphs {json.dumps([_graphs.cache_summary(net) for net in jagged_nets])}", file=sys.stderr, flush=True)
    if resume is not None:
        report["resume"] = {
            "from": resume.path, "parts": len(resume.headers) + 1,
            "episodes": {m: len(mr.episodes) for m, mr in resume.modes.items()},
            "errors": {m: len(mr.errors) for m, mr in resume.modes.items()},
            "sources": [h.get("source") for h in resume.headers] + [src],
        }
    if args.replay_dir:  # every mode runs the same env config
        n = args.export_n if args.export_n is not None else args.n
        cfg = next(iter(runs.values()))[1]
        report["replay"] = write_replay(
            args.replay_dir, cfg, {m: (p, n) for m, (p, _) in runs.items()}, src,
            args.num_envs, args.num_threads, args.seeds, extra, skip_finished=bool(args.search_skip_finished),
        )
        print(json.dumps({"replay_dir": args.replay_dir, "files": report["replay"]["files"]}), flush=True)
    if args.out:
        os.makedirs(os.path.dirname(os.path.abspath(args.out)), exist_ok=True)
        with open(args.out, "w") as f:
            json.dump(report, f, indent=1)
        if ck is not None:
            ck.remove_partial()
    return report


if __name__ == "__main__":
    main(sys.argv[1:])
