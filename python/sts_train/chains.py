"""The two chains of targets (``ppo.py --chains semi``; docs/research/2026-10-09-two-stacks-design.md
§1-2; notes/design.md "The two chains as built"): the combat critic V trains on the decisions of
one combat, the macro critic W on the semi-MDP of the macro decisions, each combat folded into the
transition between the macro decisions around it. The rollout is today's; these are the window's
bookkeeping, on tensors, with no env in sight (the tests build rings by hand).

**Row classes** (`classify`; the design's §1). Of the window's ``T + 1`` observations (slot ``T`` is
the next window's slot 0):

- a **combat row** has ``scalars.turn > 0`` (the env writes the turn while the room is in COMBAT,
  0 elsewhere), whatever its decision kind;
- a **macro row** has ``turn == 0`` and a kind of `search.MACRO_KINDS` (a potion drunk out of
  combat is a macro action); a TERMINAL row, or a combat kind shown out of combat, is neither;
- a **combat-start row** ``x0`` is a combat row whose previous row of the same env was out of
  combat, or an episode's first decision in combat (the step before it ``done``). Slot 0's
  previous row is the previous window's slot ``T - 1``: ``carry`` is that flag per env, carried
  across windows (`Rows.carry` is the next window's; the trainer starts it true at ``env.reset``).
  A kill straight into another fight (A20's double boss: no macro row between) is **not** a combat
  start: the two fights are one segment of the combat chain and one transition of the macro chain.
- a **node** of the macro chain is a macro row or an ``x0`` (``x0_node``, ``ppo.py --macro-x0-node 1``, the
  default); under ``--macro-x0-node 0`` (the x0-free macro critic, notes/design.md "The x0-free macro
  critic (2026-10-12)") a node is a macro row alone: W is a function of the macro states, and ``x0``
  stays a row class (the diagnostics read it; the combat chain segments by ``rows.combat`` alone) without a W target.

**The combat chain** (`combat_chain`; §2.2): today's GAE (``gamma``, ``lam``) over the combat rows
alone. A step ``t`` whose row ``t + 1`` is out of combat while the episode goes on (``leave``: the
combat was left alive) gains ``c_w * W_old(obs_{t+1})`` in its reward (the routed ``values[t + 1]``,
which is W at a row out of combat) and ends the chain there (``nonterm`` 0). Terminal and truncated
steps are today's (their bootstraps are already in ``r``: ``ppo.final_bootstrap``). A kill into
another fight is not an end: V bootstraps V at the next fight's first decision, as today. A window
ending mid-combat bootstraps ``V_old(obs_T)`` as today; a window whose slot ``T`` is out of combat
means step ``T - 1`` left combat and gets ``c_w * W_old(obs_T)``. Rows out of combat carry no
combat advantage (0). Under ``ppo.py --combat-exit const_diff`` a leave step gains ``C + W_old(y') -
W_old(y°)`` instead (``exit_r``; `sts_train.combat_exit`'s module docs: y° is y' with the potions and
max HP of the fight's start), the window's end included; terminal steps still get none. Under ``--combat-exit
const`` (the user's decision of 2026-11-21: "the constant alone") the leave step gains ``C`` and nothing else (``exit_r`` the
constant: no W in V's target).

**The macro chain** (`macro_chain`; §2.1): the nodes of an env in time order; node ``k``'s
transition spans the env steps from node ``k`` to node ``k + 1`` and its reward ``R_k`` is the sum
of the macro reward ``r^M`` (`rewards`: the run reward without its HP term) over them. With gamma
1 and ``lam`` (``--macro-lambda``): ``delta_k = R_k + W_old(node k+1) - W_old(node k)``, ``A_k =
delta_k + lam * A_{k+1}``, the W target ``W_old(node k) + A_k``. ``W_old`` at a macro row is the
routed ``values[t]``; at an ``x0`` row the trainer's one ``stack="macro"`` pass over the window's
``x0`` rows supplies it (``w_node``). A fight is two transitions under the default rule (the macro
row before it to its ``x0``, paying the map step's floor credit; the ``x0`` to the first macro row
after it, paying what the fight pays: the Heart's ``B`` at its VICTORY, 0 to a death) and **one
under ``--macro-x0-node 0``** (the macro row before it to the first macro row after it: the floor
credit and the fight's own macro reward summed, a death ending it at 0), played by whatever policy
acted; the trainer then needs no ``x0`` pass. The ends and cuts of a transition:

- a **terminal** step inside it (``m_term``: death, VICTORY with or without the Heart, a cap under
  ``--cap-terminal 1``) ends it with no bootstrap (``W = 0``) and no ``A_{k+1}``; the chain
  restarts at the next episode's first node;
- a **truncation** inside it (``m_trunc``: an UNIMPLEMENTED cut, a cap under ``--cap-terminal 0``)
  drops node ``k`` from training (``dropped``); its ``W_old`` is the bootstrap of the nodes before
  it, with ``A_k`` 0 (the chain of advantages stops at a node that has none);
- **the window's end**: if slot ``T`` is a node it bootstraps the chain with its ``W_old`` (``A``
  0: it is the next window's row 0 and is trained there); else the last node before ``T`` has an
  incomplete transition and is **not trained** (``cut``, the cut rule), its ``W_old`` the
  bootstrap of the nodes before it, ``A`` 0. Under ``--macro-x0-node 0`` a fight still open at
  slot ``T`` cuts the macro row before it (its transition spans the fight), where the default rule
  cuts the fight's ``x0`` and trains that row: the cuts per env and window are about the same
  (the cut lands one node earlier), and the cut share of the nodes rises mostly because there are
  fewer nodes (``chains/macro_cut``; about +0.003 at a 160-step window). A cut macro row loses its
  W target and, when its kind is not searched, its policy target too; the targets that remain come
  from fights that finished inside the window, so bosses and the Heart are the most exposed. Under
  ``ppo.py --macro-carry 1`` that node's W target is carried into the next window instead (below).

**Carrying the open transition across windows** (``carry``, `MacroCarry`, `MacroCarryStore`; ``ppo.py --macro-carry 1``;
notes/design.md "Carrying the open fight across windows (2026-10-20)"). The cut rule above is a selection on the transition's
length: a transition of ``L`` steps closes inside a window with probability ``(T - L + 1) / T``, so where wins last longer
than losses (A20's Act-3 boss pair, the Heart) the ``x0`` targets that remain are biased toward losses and W at those ``x0`` low;
a transition longer than ``T`` never trains. The carry keeps, per env, the transition the window's end left open (the cut node:
at most one per env and window, an ``x0`` when a fight is open at slot ``T``): its reward so far (the macro reward ``rm``
summed over its steps, every term the trainer puts there), ``W_old`` at its node, its length, and (the trainer's
`MacroCarryStore`) its node's observation row; the trainer refreshes ``W_old`` at each window (`MacroCarryStore.refresh`: the
stored rows join the window's ``x0`` pass), so it is that rollout's, as a window's own ``x0`` rows' are. In the next window it is a **virtual node before slot 0**: its
transition continues from step 0 and closes at the first node (slot 1 to ``T``: ``R = r_carried + R_window`` and the
bootstrap ``W_old`` there), or at a terminal step (no bootstrap), or is dropped by a truncation, or, with no node and no end
in the window, stays open and is carried on (a transition longer than a window accumulates until it closes). A closed one takes
``A_c = R + W_boot - w_carried + lam * A_next`` (``A_next`` the advantage of the window's first node, the lambda sum truncated
at the window's end as everywhere; 0 after a terminal, or where that node acted off-policy under ``off_policy``) and **its W
target** ``w_carried + A_c``, which the trainer trains in that window's value loss (the stored row's W, in the minibatches'
``x0`` passes: ppo.py's module docs "The macro carry"), under ``--value-clip 1`` clipped against ``w_carried`` (this rollout's ``W_old``). Slot 0 is never a node when a transition is carried (slot ``T`` of the
window before was not, and classification gives slot 0 of a window the class of slot ``T`` of the one before); the code still
closes the carried transition there with no steps if it were. **Only W's value term is carried:** the node's policy target
is not completed later (an ``x0``'s is the combat chain's, untouched; a carried macro row, which needs every row after it
to the window's end out of combat and of no node's kind, keeps no policy target, as before), and the node before the cut one
keeps the lambda truncation of its own window (its advantage used ``W_old`` of the cut node with ``A`` 0, as a node before
slot ``T`` does). The window's own outputs (``adv``, ``ret``, ``trained``, ``cut``, ``dropped``, ``length``) are those of the
chain without the carry, bit for bit: the carry adds the carried-in node's ``carry_*`` outputs and the open transition out
(``carry_out``, ``carry_src``). Over a whole stream cut into windows, every node's W target at ``lam`` 0 equals the uncut
chain's over the stream (``tests/test_macro_carry.py``'s brute-force reference). ``carry`` None is the chain of before,
operation for operation.

**The search's root value as a target** (``v_search``, ``mix``; ``ppo.py --w-search-mix``, ``--v-search-mix``;
notes/design.md "The search's root value as a critic target (2026-10-13)"; `search`'s module docs "The improved root
value"): both chains take the search's improved root value per step ``[T, N]`` (NaN where none) and a weight ``M`` in [0, 1];
the **value targets** become ``(1 - M) * target_TD + M * v_search`` at the rows with a TD target whose ``v_search`` is finite
(`mix_targets`: the combat rows for the combat chain, the trained nodes for the macro chain) and stay ``target_TD`` elsewhere.
**The advantages are never mixed** (the policy's GAE and lambda advantages are computed before and returned as they are): only
what the critics regress toward moves. The caller decides which rows' search values a chain may read (the trainer,
`split_search_value`: W's at the macro rows alone, the macro search's value, never an ``x0`` row's, which is the combat
search's, a V; V's at the combat rows of a combat kind). ``v_search`` None or ``M`` 0 is the chain of before, operation for
operation.

**Trace cutting at explored rows** (``off_policy``; ``ppo.py --explore-cut-trace 1``, the user's decisions, 2026-10-19;
notes/design.md "Trace cutting at explored rows (2026-10-19)"): a row whose action the explorer's draw **changed** (the draw
took another action than the one the rollout sampled) acted off-policy, so its consequences are off-policy for the decisions
before it; an explored row whose draw re-picked the sampled action took the policy's own action and is on-policy in effect (the
trainer passes ``explored & (a != a_sampled)``, explore-spec's ``explore/changed`` rows; the surrogate's rule, out at every
explored row, is unchanged). Each chain cuts its lambda carry there (Retrace's ``c = 0`` at an off-policy action): ``A_t =
delta_t + gamma * lam * (1 - x_next) * A_next``, where ``x_next`` is whether **the next node of that chain** acted off-policy,
so the decision before it bootstraps from the critic at the state where the random action was taken (its own ``delta`` still
reaches that state) instead of absorbing the action's aftermath. Per chain: the **macro chain**'s next node (a macro row, or an
``x0`` under ``--macro-x0-node 1``; a changed MAP or CARD_REWARD row cuts the macro node before it); the **combat chain**'s
next row (only a changed combat row cuts, which ``--explore-spec`` never makes: it refuses the in-combat kinds; ``--explore-eps``
at a combat kind can); the **step chain**'s (``ppo.step_chain_gae``) next row. The value targets are the cut lambda-returns
(``A + V_old``, ``A + W_old``); the off-policy row's own advantage and target are computed as before (its own ``delta`` and its
next node's carry). **Not handled:** an off-policy row inside a macro transition that is not a node: its consequence is in
the transition's own reward, with no node to bootstrap from, so the transition's node trains on the realised return, the
random action's aftermath included. Under the default chain: an in-combat row under ``--explore-eps`` at a combat kind, and
under ``--macro-x0-node 0`` a fight's first decision too; unreachable there under ``--explore-spec``, which refuses the
combat kinds and whose kinds are all nodes. **Under the map chain** (``ppo.py --w-rows map``) it is reachable under
``--explore-spec`` and **stays so** (the user's decision of 2026-11-21, after the review of a drop: "following your recommendations", the option without one): the explored kinds CARD_REWARD, CAMPFIRE
and the SAPPHIRE choice are rows inside a room, no nodes, so a changed row there is **neither cut nor dropped**: the room's
map screen is trained on the realised return, and W at a map screen prices the exploration inside its room (the explorer's
draws at those kinds, at their epsilons). Dropping such a room's map screen (as a truncation drops it) was built and set
aside, because it **selects on the room's outcome**: in a fight room the explored row, the card reward, exists only after a
won fight, so a lost room would always train and a won one be dropped with the chance its card pick was changed (the
review's probe, 2M one-fight rooms through the drop, a pick changed in 7.5% of the wins at a cost of 0.02 of a win's 1: at a
5% death rate the deaths among the trained screens rise from 5.0% to 5.4% and the bias of W's target from -0.0013 to
-0.0037, at 20% from -0.0015 to -0.0130; the drop is the smaller bias only where fights are very safe: -0.0008 against
-0.0015 at 1%). A changed MAP row that is a map selection screen **is a node** and keeps the rule above: the screen before it cuts its lambda
carry, and its own value term leaves the loss (below). The waypoint chain (``--w-rows waypoint``: the nodes the MAP rows)
has the same rows between its nodes, not cut either. **The value losses** (the trainer's, not the chains'): under the flag
the off-policy rows also leave the value
losses (``ppo.minibatch_loss``'s ``vdrop``; a changed ``x0`` row's W term too), so the critic at a decision state is fit to
on-policy visits alone and the node before a random action bootstraps from a value that does not hold the random action's
expected cost (the V-trace-consistent form); the rows stay in the chains as transitions, and every state after the random
action still trains its critic. Slot ``T``'s action is the next window's, and the window's end
bootstraps with no carry anyway. ``off_policy`` None is the chain of before, operation for operation. The CCR mode's card chain
does not cut (the trainer refuses the flag there).

``trained`` marks the nodes with a target (slot ``T`` never). The algorithm is one backward sweep
over the steps carrying, per env, the transition's reward so far, its bootstrap, the next node's
advantage, its length and whether it is complete: ``T`` iterations of ``[N]`` tensor ops, the cost
of the GAE loop it runs beside.

**The card chain** (`card_chain`; ``ppo.py --driver-ckpt``, the CCR mode: docs/research/2026-10-14-ccr-design.md, notes/design.md
"The CCR mode (2026-10-14)"; `sts_train.ccr`'s module docs): a frozen driver plays every decision but the trained kinds', where
the drafter acts, and the drafter's chain is the sequence of its own decisions. The **nodes** of an env are its rows of a trained
kind (``--train-kinds``, CARD_REWARD by default), in time order; node ``k``'s transition spans the env steps from node ``k`` to
node ``k + 1`` (exclusive of ``k + 1``'s step), everything the driver did in between folded into it. Its reward is the steps'
rewards summed (the Heart term and, under ``--ccr-dense``, the events' weights) plus the **potential** ``c * (W_drv(k + 1) -
W_drv(k))``: ``W_drv`` the driver's routed value at the node (its macro critic W: a trained row is out of combat), 0 when the
transition ends at a terminal. With gamma 1 and ``lam``: ``delta_k = R_k + V(k + 1) - V(k)``, ``A_k = delta_k + lam *
A_{k + 1}``, the value target ``V(k) + A_k`` (``V`` the drafter's own routed value at the node: its W). Over a whole episode
the shaped rewards telescope to ``G - c * W_drv(first node)`` (unbiased for the Heart rate: the potential's terms cancel). The ends:

- a **terminal** step inside the transition (death, VICTORY with or without the Heart, a cap under ``--cap-terminal``) ends it:
  ``R_k`` the rewards through that step plus ``c * (0 - W_drv(k))``, no bootstrap, no ``A_{k + 1}``;
- a **truncation** inside it drops node ``k`` (``dropped``; the chain of advantages stops there: the node before takes ``A_k`` 0);
- **the window's end carries** (``carried``): a node whose transition is still open at slot ``T`` (its next node at slot ``T``
  or later, or none yet) is not cut but carried into the next window: the trainer keeps the node (its observation row, action,
  log-prob, value and ``W_drv``) and the reward summed so far (`CardCarry`), and in the next window it is the env's first node,
  its transition continuing from slot 0 (``carry``); it trains in the first update whose window closes it, with its stored
  log-prob (one update stale or more: PPO's ratio weighs it). A node carried in and closed takes ``A`` as any node does
  (``carry_adv``, ``carry_ret``); one still open is carried on (``carry_out``, ``carry_src`` -1). Slot ``T`` is never read: a
  transition that ends at slot ``T`` is carried and closes at the next window's slot 0, whose drafter value and ``W_drv`` the
  next rollout computes (so that bootstrap is the next update's value, as a carried node's log-prob is the last update's).
  The lambda sum is truncated at the window: a node whose successor is carried out takes ``A_{k + 1}`` 0 (PPO's GAE at a
  window's end).

`card_chain` is `macro_chain`'s backward sweep with the carried-in node as a virtual node before slot 0; a brute-force
reference (a per-env loop over windows) checks it in ``tests/test_ccr.py``. Under ``ppo.py --ccr-update-windows U`` the
trainer runs it over U env windows laid end to end (the drafter window, `sts_train.ccr.DrafterWindow`): "the window" above is
that, so the lambda sum and the carries cut at every U-th env window's end alone.

**The waypoint chain** (``ppo.py --w-rows waypoint``; ppo.py's module docs "W on the waypoints only"; notes/design.md "Waypoint
W (W_wp) and its edge", the user's rule of 2026-11-04: W's domain is the waypoints alone): the macro chain above with its
nodes the **waypoints** (`waypoint_rows`), the macro rows of kind MAP (the map screen before every room: a row at every
room under the env's afterstate nodes) and **y'**, the first COMBAT_REWARD row after each fight (a COMBAT_REWARD macro row
whose previous row of the same env was in combat and in the same episode: `Rows.after_combat`, the negation of the
combat-start rule's ``prev``; at slot 0 the window before's slot ``T - 1``, through ``carry``). This is exactly
`distill_train.waypoint_rows`' set, read off the rollout's own columns (``scalars.turn``, ``scalars.decision_kind``, ``done``):
the later COMBAT_REWARD rows of the same screen are part-way menus, no x0 row is one, and a fight that ends at a MAP row (every
act boss's fight, ~9.2% of fights, not only Act 3's; the run's final row) or at an EVENT row (Act 2's event fights) has no y' (the MAP row is a waypoint already; the
EVENT row is none: the chain runs on to the map). **The chain's nodes are the MAP rows alone** (the user's refinement of
2026-11-05: W(y') enters no other W target): `macro_chain` with ``node`` the MAP rows is the chain, each MAP row's transition
spanning the env steps to the next MAP row, its reward the macro rewards summed over them (through y' without reading W
there), its bootstrap W at the next MAP row, a terminal inside it ending it at 0, a truncation dropping it, the window's end
cutting the last open one (the cut rule) or carrying it (``carry``: the open transition's node is then a MAP row, its stored
row repriced by `MacroCarryStore.refresh` with no x0 rows beside it), ``lam`` the lambda **per MAP row** (a game has ~62 MAP
rows and ~25 y' against ~130 macro decisions: 0.95 per macro decision is about 0.90 per MAP row; ppo.py prints the per-game
decay at start-up). **y' is a side row** (``side``, `MacroChain.side_*`): trained, because the combat exit term reads W(y'),
with its own return as its target, the macro rewards from y' to the next MAP row plus that row's lambda return
(``side_ret = R + W(k) + A_k``; ``R`` alone when a terminal comes first; dropped at a truncation; cut when the window ends
before the next MAP row, never carried), feeding no other target; its advantage ``side_ret - W_old(y')`` (the policy's at
the reward screen's first decision). At ``lam`` 1 over a whole game every MAP row's and y''s target is the macro return
summed from it to the game's end, the offline R of `distill_train`'s return target.

**The map chain** (`map_rows`; ``ppo.py --w-rows map``; ppo.py's module docs "W at the map selection screens only"; the
user's decision of 2026-11-21, docs/research/fresh-lineage-proposal.md "Settled": "W(y) is trained only at MAP SELECT nodes"):
the macro chain above with its nodes the **map selection screens** (`rewards.map_select`: a macro row of the kind MAP whose
mask offers a map node, the row the search's one room close closes a line at; a done room's Proceed row, the kind MAP with
CONFIRM alone, which the waypoint chain's MAP rows include, is none) and **no side row**: `macro_chain` with ``node`` those
rows is the chain. A map screen's transition spans the env steps to the next one, the whole room between (its fight, its
reward screens, an event's or a shop's decisions, a campfire and its Proceed row), its reward the macro rewards summed over
them, its bootstrap W at the next map selection screen, a terminal inside it ending it at 0, a truncation dropping it, the
window's end cutting the last open one (the cut rule: a room is long, a fight some 40 steps, so about one node in four at a
160-step window by the transition's length; not measured in a run) or carrying it (``carry``), ``lam`` the lambda **per map
selection screen** (per room entered). Every other macro row (a reward screen, an event, a shop, a campfire, a Proceed row,
a fight's y') is no row of W's: no target, no advantage, never a bootstrap. At ``lam`` 1 over a whole game every map
screen's target is the macro return summed from it to the game's end. Under ``--explore-cut-trace 1`` a changed map screen
cuts as any node; a changed row inside a room does not, and its map screen trains ("Trace cutting at explored rows" above).

**The turn-start chain** (`turn_start_rows`, `turn_chain`; ``ppo.py --v-rows turn_start``; ppo.py's module docs "V at the turn
starts only"; the user's decision of 2026-11-21, docs/research/fresh-lineage-proposal.md "Settled": "V(x) is trained only at
turn starts"): the combat chain above with its nodes the **turn starts**, as the waypoint chain is the macro chain over the MAP
rows. A turn start is a fight's first combat row (a combat row whose previous row of the same env and episode was out of
combat, or none: an episode's first row; or whose ``scalars.floor`` differs from that previous row's, the second fight of A20's
double boss, which no row out of combat precedes) or a combat row whose ``scalars.turn`` exceeds its previous row's: the
offline V's rule (the V-target generator's ``keep``: docs/research/2026-11-20-pi3c-chapter-kit/b300/data/vpwin/gen/vtgt.py),
read off the rollout's own columns; slot 0's previous row is the window before's slot ``T - 1`` (``carry``: its turn, 0 where
it was out of combat or its step ended the episode, and its floor). Every other combat row (a later play of the turn, a select
screen a card opened) is **no row of V's**: no target, no advantage, never a bootstrap. `turn_chain` is `macro_chain` on V's
rewards: node ``k``'s transition spans the env steps from it to the next turn start, its reward the combat chain's step rewards
summed over them (the exit term at the leave step included: ``exit_r``, or ``c_w * W(y')``), its bootstrap V at the next turn
start (the next turn of the fight; the next fight's first row after a kill straight into it), nothing after a **leave** (the
fight was left alive: the exit term is in the reward) or a **terminal** step (a death, the Heart's kill: 0), ``lam`` the lambda
**per turn** (gamma 1). The ends follow the macro chain's rules, not the step chain's: a **truncation** inside a transition
drops its node (``dropped``: no target; the step chain bootstrapped the cut step with V of its final row, a row that is no
turn start in general, so that bootstrap, still in ``r``, is never read here), and at **the window's end** a slot ``T`` that
is a turn start bootstraps the chain, else the last turn start before it is **cut** (``cut``: not trained in this window, its
``V_old`` the bootstrap of the nodes before it with ``A`` 0, as the waypoint chain's last MAP row; never carried: about one
node per env in combat per window, some 3% of V's targets at a 160-step window by the review's estimate, not measured in a
run; it is a selection on the turn's length, a transition of ``L`` steps closing inside a window with probability ``(T - L +
1) / T``, so **long turns are under-sampled**: ``chains/v_cut`` reports the share). ``v_search`` and ``mix`` mix the search's root
value into the trained nodes' targets, ``off_policy`` cuts the trace before a node that acted off-policy, each as in
`macro_chain`. ``--v-rows all`` never calls either function: the chains of before, operation for operation.
"""

from __future__ import annotations

from dataclasses import dataclass

import torch

from .rewards import map_select, turn_start

CHAINS = ("step", "semi")
# `ppo.py --v-rows` (module docs "The turn-start chain"): the rows V trains on: every combat row, or the turn starts alone.
V_ROWS = ("all", "turn_start")


@dataclass
class Rows:
    """The window's row classes (module docs), ``[T + 1, N]`` bool each, and ``carry`` ``[N]``: the
    next window's slot 0 follows a row out of combat or an episode start. ``after_combat`` (``[T + 1, N]``; None
    when built by hand without it): the row's previous row of the same env was in combat and in the same episode (the
    negation of the combat-start rule's ``prev``; slot 0's through ``carry``), the waypoint chain's y' rule (`waypoint_rows`)."""

    combat: torch.Tensor
    macro: torch.Tensor
    x0: torch.Tensor
    node: torch.Tensor
    carry: torch.Tensor
    after_combat: torch.Tensor | None = None


def classify(
    turn: torch.Tensor, kind: torch.Tensor, done: torch.Tensor, carry: torch.Tensor, macro_kind: torch.Tensor, x0_node: bool = True
) -> Rows:
    """`Rows` of a window: ``turn`` and ``kind`` ``[T + 1, N]`` (``scalars.turn``,
    ``scalars.decision_kind``), ``done`` ``[T, N]`` bool (step ``t`` ended its episode), ``carry``
    ``[N]`` bool (slot 0's previous row was out of combat, or slot 0 starts an episode) and
    ``macro_kind`` ``[n_kinds]`` bool (the kinds of `search.MACRO_KINDS`). ``x0_node`` (``ppo.py
    --macro-x0-node``): the macro chain's nodes are the macro rows and the ``x0`` rows (True, the
    default) or the macro rows alone (False: the x0-free macro critic; ``x0`` is computed either way)."""
    combat = turn > 0
    ooc = ~combat
    macro = ooc & macro_kind[kind.long().clamp(0, macro_kind.shape[0] - 1)]
    prev = torch.empty_like(combat)
    prev[0] = carry
    prev[1:] = ooc[:-1] | done
    x0 = combat & prev
    return Rows(combat=combat, macro=macro, x0=x0, node=(macro | x0) if x0_node else macro, carry=prev[-1], after_combat=~prev)


def waypoint_rows(rows: Rows, kind: torch.Tensor, map_code: int, reward_code: int) -> tuple[torch.Tensor, torch.Tensor, torch.Tensor]:
    """The waypoint rows of a window (module docs "The waypoint chain"; `distill_train.waypoint_rows`' set on the rollout's
    own columns): ``(rows, map, yprime)``, ``[T + 1, N]`` bool each: ``map`` the macro rows of kind ``map_code``
    (``scalars.decision_kind``'s MAP), ``yprime`` the macro rows of kind ``reward_code`` (COMBAT_REWARD) whose previous row of
    the same env was in combat and in the same episode (`Rows.after_combat`), ``rows`` their union. ``kind`` ``[T + 1, N]``
    as `classify` took it. A row never a macro row (a combat row, a TERMINAL row) is never one."""
    if rows.after_combat is None:
        raise ValueError("waypoint_rows needs Rows.after_combat (classify's; a Rows built by hand lacks it)")
    k = kind.long()
    is_map = rows.macro & (k == map_code)
    yp = rows.macro & (k == reward_code) & rows.after_combat
    return is_map | yp, is_map, yp


def map_rows(rows: Rows, turn: torch.Tensor, kind: torch.Tensor, mask: torch.Tensor, map_code: int) -> tuple[torch.Tensor, torch.Tensor]:
    """The map selection screens of a window (module docs "The map chain"; ``ppo.py --w-rows map``): ``(select, map_kind)``,
    ``[T + 1, N]`` bool each: ``select`` the macro rows that are map selection screens (`rewards.map_select`, the search's own
    rule: out of combat, of the kind ``map_code``, a legal CHOOSE_OPTION action in the row's mask), the chain's nodes;
    ``map_kind`` every macro row of the kind MAP (the Proceed rows too: the waypoint chain's MAP rows, for the counts).
    ``turn`` and ``kind`` ``[T + 1, N]`` as `classify` took them, ``mask`` ``[T + 1, N, A]`` the rows' legal-action masks."""
    k = kind.long()
    return rows.macro & map_select(turn, k, mask, map_code), rows.macro & (k == map_code)


def next_off_policy(off_policy: torch.Tensor) -> torch.Tensor:
    """Per step ``t`` ``[T, N]``, whether row ``t + 1`` acted off-policy (``off_policy`` ``[T, N]``: row ``t``'s; the trainer's
    explored rows whose draw changed the action); False at ``T - 1`` (slot ``T``'s action is the next window's, and its advantage
    is a bootstrap's 0 here). The steps whose trace a chain cuts under ``ppo.py --explore-cut-trace 1`` (module docs "Trace
    cutting at explored rows")."""
    out = torch.zeros_like(off_policy)
    out[:-1] = off_policy[1:]
    return out


def leave_steps(combat: torch.Tensor, done: torch.Tensor) -> torch.Tensor:
    """The steps ``[T, N]`` that left their combat alive (module docs): row ``t`` in combat, row
    ``t + 1`` out of it, the episode going on (``done`` excludes a terminal or a cut step: the Heart's
    VICTORY, a death, a keyless Act 3 boss kill, a truncation)."""
    T = done.shape[0]
    return combat[:T] & ~combat[1:] & ~done


def split_search_value(
    v_search: torch.Tensor, rows: Rows, kind: torch.Tensor, macro_kind: torch.Tensor
) -> tuple[torch.Tensor, torch.Tensor]:
    """The search's root value ``[T, N]`` where each chain may read it (module docs), NaN elsewhere: W's at the macro
    rows (the macro search's value, in W's units), V's at the combat rows whose kind is not an out-of-combat one (the combat
    search's value, a V: so an ``x0`` row's never reaches W). ``kind`` ``[T, N]`` or ``[T + 1, N]`` (``scalars.decision_kind``)
    and ``macro_kind`` ``[n_kinds]`` bool (the kinds of `search.MACRO_KINDS`) as `classify` takes them, the codes clamped
    as there: the search roots a row by its kind, the chains by its turn."""
    T = v_search.shape[0]
    macro_kind_rows = macro_kind[kind[:T].long().clamp(0, macro_kind.shape[0] - 1)]
    nan = torch.full_like(v_search, float("nan"))
    return torch.where(rows.macro[:T], v_search, nan), torch.where(rows.combat[:T] & ~macro_kind_rows, v_search, nan)


def mix_targets(target: torch.Tensor, v_search: torch.Tensor, rows: torch.Tensor, mix: float) -> tuple[torch.Tensor, torch.Tensor]:
    """The value targets with the search's root value mixed in (module docs): ``(1 - mix) * target + mix * v_search`` at
    the ``rows`` whose ``v_search`` is finite, ``target`` elsewhere; all ``[T, N]`` (``rows`` bool). Returns the targets
    and the rows mixed."""
    at = rows & torch.isfinite(v_search)
    return torch.where(at, (1.0 - mix) * target + mix * v_search, target), at


def combat_chain(
    r: torch.Tensor, values: torch.Tensor, done: torch.Tensor, combat: torch.Tensor, gamma: float, lam: float, c_w: float,
    exit_r: torch.Tensor | None = None, v_search: torch.Tensor | None = None, mix: float = 0.0,
    off_policy: torch.Tensor | None = None,
) -> tuple[torch.Tensor, torch.Tensor, torch.Tensor]:
    """The combat chain (module docs): ``r`` ``[T, N]`` the steps' rewards (penalties, costs and
    the truncations' bootstraps included), ``values`` ``[T + 1, N]`` the routed old values, ``done``
    ``[T, N]`` bool, ``combat`` ``[T + 1, N]`` bool (`Rows.combat`). Returns ``(adv, ret, leave)``:
    the advantages ``[T, N]`` (0 at rows out of combat), the V targets ``adv + values[:T]`` and the
    steps that left their combat alive (bool ``[T, N]``; they paid ``c_w * W``). ``exit_r`` ``[T, N]``
    (``ppo.py --combat-exit const_diff``; `combat_exit`'s module docs): the reward those steps gain
    instead of ``c_w * W`` (``C + W(y') - W(y°)``; read at the leave steps alone); None: ``c_w * W``,
    the chain of before, operation for operation. ``v_search`` ``[T, N]`` and ``mix`` (``ppo.py --v-search-mix``;
    module docs): the V targets at the combat rows whose ``v_search`` is finite become ``(1 - mix) * (adv + values) +
    mix * v_search`` (`mix_targets`), the advantages unchanged; None or 0: the targets of before. ``off_policy`` ``[T, N]``
    bool (``ppo.py --explore-cut-trace 1``; module docs "Trace cutting at explored rows"): where row ``t + 1`` acted off-policy
    (the explorer's draw changed its action), step ``t``'s carry is cut (``A_t = delta_t``); None: the chain of before,
    operation for operation."""
    T = r.shape[0]
    leave = leave_steps(combat, done)
    if exit_r is None:
        rc = r + torch.where(leave, c_w * values[1:], torch.zeros_like(r))
    else:
        rc = r + torch.where(leave, exit_r, torch.zeros_like(r))
    nonterm = (~done & ~leave).to(r.dtype)
    carry = nonterm if off_policy is None else nonterm * ~next_off_policy(off_policy)  # the trace's carry (cut before an off-policy row)
    adv = torch.zeros_like(r)
    last = torch.zeros_like(r[0])
    for t in reversed(range(T)):
        delta = rc[t] + gamma * values[t + 1] * nonterm[t] - values[t]
        last = delta + gamma * lam * carry[t] * last
        adv[t] = last
    adv = torch.where(combat[:T], adv, torch.zeros_like(adv))
    ret = adv + values[:T]
    if v_search is not None and mix:
        ret = mix_targets(ret, v_search, combat[:T], mix)[0]
    return adv, ret, leave


def turn_start_rows(turn: torch.Tensor, floor: torch.Tensor, done: torch.Tensor, carry: torch.Tensor) -> tuple[torch.Tensor, torch.Tensor]:
    """The turn starts of a window (module docs "The turn-start chain"; the offline V's rule): ``(node, carry)``. ``turn`` and
    ``floor`` ``[T + 1, N]`` (``scalars.turn``, ``scalars.floor``), ``done`` ``[T, N]`` bool (step ``t`` ended its episode),
    ``carry`` ``[2, N]`` long: the turn and the floor of slot 0's previous row, the turn 0 where that row was out of combat
    or its step ended the episode (`turn_carry_start` at a run's start: every env's first row starts an episode). ``node``
    ``[T + 1, N]`` bool: a combat row (``turn > 0``) whose previous row was out of combat or of another episode (a fight's
    first row), or of another floor (the second fight of a kill straight into a fight), or of a lower turn (a later turn's
    first row). The returned ``carry`` is the next window's (slot ``T``'s previous row: this window's slot ``T - 1``), so a
    row's class is the same as slot ``T`` of one window and as slot 0 of the next. The rule itself is `rewards.turn_start`
    (shared with the evaluation's value report)."""
    turn, floor = turn.long(), floor.long()
    prev_turn, prev_floor = torch.empty_like(turn), torch.empty_like(floor)
    prev_turn[0], prev_floor[0] = carry[0], carry[1]
    prev_turn[1:] = torch.where(done, torch.zeros_like(turn[:-1]), turn[:-1])
    prev_floor[1:] = floor[:-1]
    return turn_start(turn, floor, prev_turn, prev_floor), torch.stack([prev_turn[-1], prev_floor[-1]])


def turn_carry_start(n: int, device=None) -> torch.Tensor:
    """`turn_start_rows`' ``carry`` at a run's start (``[2, N]`` long zeros): slot 0 starts an episode in every env."""
    return torch.zeros(2, n, dtype=torch.long, device=device)


@dataclass
class TurnChain:
    """`turn_chain`'s result, ``[T, N]`` each: ``adv`` the trained turn starts' advantages (0 elsewhere), ``ret`` V's targets
    ``values + adv`` (``V_old`` where untrained; the search's root value mixed in at the trained nodes under ``v_search``),
    ``trained`` the turn starts with a target, ``cut`` those the window's end left open, ``dropped`` those a truncation
    dropped, ``length`` the trained transitions' env steps (0 elsewhere), ``leave`` the steps that left their fight alive (they
    paid the exit term)."""

    adv: torch.Tensor
    ret: torch.Tensor
    trained: torch.Tensor
    cut: torch.Tensor
    dropped: torch.Tensor
    length: torch.Tensor
    leave: torch.Tensor


def turn_chain(
    r: torch.Tensor, values: torch.Tensor, done: torch.Tensor, combat: torch.Tensor, node: torch.Tensor, m_term: torch.Tensor,
    m_trunc: torch.Tensor, lam: float, c_w: float = 1.0, exit_r: torch.Tensor | None = None, v_search: torch.Tensor | None = None,
    mix: float = 0.0, off_policy: torch.Tensor | None = None,
) -> TurnChain:
    """The turn-start chain (module docs of that name; ``ppo.py --v-rows turn_start``): `combat_chain`'s inputs (``r``
    ``[T, N]`` the steps' rewards, ``values`` ``[T + 1, N]`` the routed old values, ``done`` ``[T, N]`` bool, ``combat``
    ``[T + 1, N]`` bool, ``c_w`` and ``exit_r`` the leave steps' reward as there, ``v_search``, ``mix`` and ``off_policy`` as
    `macro_chain` reads them) with ``node`` ``[T + 1, N]`` bool the turn starts (`turn_start_rows`) and the episode ends the
    macro chain takes: ``m_term`` ``[T, N]`` bool the steps after which nothing is bootstrapped (the env's terminations, a
    cap under ``--cap-terminal 1``: the trainer's ``ended``) and ``m_trunc`` the cuts (a truncation drops its node). ``lam``
    is the lambda per turn start; gamma is 1. One `macro_chain` sweep over V's rewards: a leave step ends its transition as a
    terminal does (no bootstrap: the exit term is its reward)."""
    T = r.shape[0]
    leave = leave_steps(combat, done)
    rc = r + torch.where(leave, c_w * values[1:] if exit_r is None else exit_r, torch.zeros_like(r))
    mc = macro_chain(rc, values, node, m_term | leave, m_trunc & ~m_term, lam, v_search=v_search, mix=mix, off_policy=off_policy)
    return TurnChain(adv=mc.adv[:T], ret=mc.ret[:T], trained=mc.trained[:T], cut=mc.cut[:T], dropped=mc.dropped[:T],
                     length=mc.length[:T], leave=leave)


@dataclass
class MacroChain:
    """`macro_chain`'s result, ``[T + 1, N]`` each (slot ``T`` is a bootstrap only: never trained,
    advantage 0): ``adv`` the nodes' advantages (0 elsewhere), ``trained`` the nodes with a target,
    ``cut`` the nodes the window's end dropped, ``dropped`` the nodes a truncation dropped,
    ``length`` the trained transitions' env steps (0 elsewhere), ``ret`` W's targets ``w_node + adv``
    (``W_old`` where untrained), the search's root value mixed in at the trained nodes under ``v_search``."""

    adv: torch.Tensor
    trained: torch.Tensor
    cut: torch.Tensor
    dropped: torch.Tensor
    length: torch.Tensor
    ret: torch.Tensor
    # Under ``carry`` (module docs "Carrying the open transition across windows"; None without): ``[N]`` for the node carried
    # in: ``carry_trained`` (its transition closed in the window: a node or a terminal), ``carry_dropped`` (a truncation),
    # ``carry_adv``, ``carry_ret`` (W's target ``w + adv``), ``carry_length`` (its whole transition's env steps, the windows
    # before included), each 0 where not trained; ``carry_out`` the open transition after the window and ``carry_src`` (long)
    # its node's slot in the window, -1 for the carried-in one still open (read where ``carry_out.open``).
    carry_trained: torch.Tensor | None = None
    carry_dropped: torch.Tensor | None = None
    carry_adv: torch.Tensor | None = None
    carry_ret: torch.Tensor | None = None
    carry_length: torch.Tensor | None = None
    carry_out: "MacroCarry | None" = None
    carry_src: torch.Tensor | None = None
    # Under ``side`` (module docs "The waypoint chain": the y' rows; None without): ``[T + 1, N]`` each, ``side_trained`` the
    # side rows with a target (the tail from them closes inside the window: a node, slot T's bootstrap, a terminal),
    # ``side_cut`` those the window's end left open, ``side_dropped`` those a truncation dropped, ``side_ret`` their targets
    # (``R + W(next node) + A(next node)``; 0 elsewhere) and ``side_adv`` ``side_ret - w_node`` (0 elsewhere).
    side_trained: torch.Tensor | None = None
    side_cut: torch.Tensor | None = None
    side_dropped: torch.Tensor | None = None
    side_ret: torch.Tensor | None = None
    side_adv: torch.Tensor | None = None


@dataclass
class MacroCarry:
    """The macro chain's open transition per env (`macro_chain`'s ``carry``; module docs "Carrying the open transition across
    windows"), ``[N]`` each: ``open`` (bool: the env holds one), ``r`` the macro rewards of its steps summed so far, ``w``
    ``W_old`` at its node (the trainer refreshes it at each window: `MacroCarryStore.refresh`), ``length`` its env steps so far
    (long). The trainer
    keeps the node's row data beside it (`MacroCarryStore`)."""

    open: torch.Tensor
    r: torch.Tensor
    w: torch.Tensor
    length: torch.Tensor

    @staticmethod
    def empty(n: int, dtype=torch.float32, device=None) -> "MacroCarry":
        """No env holds an open transition (a run's start)."""
        z = torch.zeros(n, dtype=dtype, device=device)
        return MacroCarry(open=torch.zeros(n, dtype=torch.bool, device=device), r=z, w=z.clone(),
                          length=torch.zeros(n, dtype=torch.long, device=device))


def macro_chain(
    rm: torch.Tensor, w_node: torch.Tensor, node: torch.Tensor, m_term: torch.Tensor, m_trunc: torch.Tensor, lam: float,
    v_search: torch.Tensor | None = None, mix: float = 0.0, off_policy: torch.Tensor | None = None,
    carry: MacroCarry | None = None, lam_node: torch.Tensor | None = None, side: torch.Tensor | None = None,
) -> MacroChain:
    """The macro chain (module docs): ``rm`` ``[T, N]`` the steps' macro rewards, ``w_node``
    ``[T + 1, N]`` ``W_old`` at the nodes (anything elsewhere), ``node`` ``[T + 1, N]`` bool
    (`Rows.node`), ``m_term`` and ``m_trunc`` ``[T, N]`` bool (the step ended its episode for good /
    cut it), ``lam`` the chain's lambda (gamma 1). ``v_search`` ``[T, N]`` and ``mix`` (``ppo.py
    --w-search-mix``; module docs): W's targets at the trained nodes whose ``v_search`` is finite become
    ``(1 - mix) * (w_node + adv) + mix * v_search`` (`mix_targets`; the caller passes NaN at the rows whose
    search value is not W's), the advantages unchanged; None or 0: ``w_node + adv``. ``off_policy`` ``[T, N]`` bool (``ppo.py
    --explore-cut-trace 1``; module docs "Trace cutting at explored rows"): a node whose next node acted off-policy (the
    explorer's draw changed its action) takes ``A_k = delta_k`` (its lambda term cut); None: the chain of before, operation for
    operation. ``carry`` (``ppo.py --macro-carry 1``; module docs "Carrying the open transition across windows"): the open
    transitions carried in (`MacroCarry`), each a virtual node before slot 0; the result then holds the ``carry_*`` outputs
    (`MacroChain`), the window's own outputs unchanged; None: the chain of before, operation for operation. ``lam_node``
    ``[T + 1, N]`` (``ppo.py --macro-forced-lambda``; `forced_lambda`): the lambda per node, the one a transition takes at the
    node it reaches (a state-dependent lambda: ``A_t = delta_t + lam(next node) * A_next``, and the carried-in node's
    the same at slot 0's node); None: ``lam`` at every node, the chain of before, operation for operation. ``side``
    ``[T + 1, N]`` bool (``ppo.py --w-rows waypoint``; module docs "The waypoint chain": the y' rows, never nodes): each side
    row's target is the tail from it, ``R + W(next node) + A(next node)`` (the rewards to the next node plus that node's
    lambda return; ``R`` alone after a terminal; the next node's ``A`` 0 where it is cut or dropped, as a node before it
    takes it), where the tail closes inside the window (``side_trained``; else ``side_cut`` or ``side_dropped``); the chain's
    own outputs are untouched; None: no side rows, the chain of before, operation for operation."""
    T, N = rm.shape
    if lam_node is not None:
        lam_node = lam_node.to(rm.dtype)
    zero = torch.zeros(N, dtype=rm.dtype, device=rm.device)
    false = torch.zeros(N, dtype=torch.bool, device=rm.device)
    adv = torch.zeros_like(w_node)
    trained, cut, dropped = (torch.zeros_like(node) for _ in range(3))
    length = torch.zeros(T + 1, N, dtype=torch.long, device=rm.device)
    if side is not None:  # (module docs "The waypoint chain": the y' rows' own targets from the tail)
        s_trained, s_cut, s_dropped = (torch.zeros_like(node) for _ in range(3))
        s_ret = torch.zeros_like(w_node)
    # The transition's tail beyond step t, per env: its reward so far, its bootstrap, the next
    # node's advantage, whether it is complete, whether the window's end cut it, its steps.
    R, W, A = zero, zero, zero
    ok, iscut = false, false
    X = false  # (--explore-cut-trace) the next node acted off-policy: its advantage is not carried back
    L = torch.zeros(N, dtype=torch.long, device=rm.device)
    Lam = None if lam_node is None else torch.full((N,), lam, dtype=rm.dtype, device=rm.device)  # (lam_node) the next node's lambda
    open_r, open_l = zero, L  # (carry) the node the window's end leaves open: its reward so far and steps
    for t in reversed(range(T)):
        nxt = node[t + 1]
        if t + 1 == T:  # the window's end: slot T bootstraps if it is a node, else the cut rule
            R, W, A, L = zero, w_node[T], zero, L.new_zeros(N)
            ok, iscut = nxt, ~nxt
            if Lam is not None:
                Lam = lam_node[T]
        else:  # a node at t + 1 starts a fresh tail (its own advantage is the lambda term)
            R = torch.where(nxt, zero, R)
            W = torch.where(nxt, w_node[t + 1], W)
            A = torch.where(nxt, adv[t + 1], A)
            L = torch.where(nxt, L.new_zeros(N), L)
            ok = ok | nxt
            iscut = iscut & ~nxt
            if off_policy is not None:
                X = torch.where(nxt, off_policy[t + 1], X)
            if Lam is not None:
                Lam = torch.where(nxt, lam_node[t + 1], Lam)
        # Step t: its reward joins the tail; an end of the episode inside the transition ends it
        # (a terminal with no bootstrap; a truncation drops the node).
        end = m_term[t] | m_trunc[t]
        R = torch.where(end, zero, R) + rm[t]
        W = torch.where(m_term[t], zero, W)
        A = torch.where(end, zero, A)
        L = torch.where(end, L.new_zeros(N), L) + 1
        ok = torch.where(m_term[t], ~false, torch.where(m_trunc[t], false, ok))
        iscut = iscut & ~end
        # Row t a node: its target, or why it has none.
        here = node[t]
        a_t = R + W - w_node[t] + (lam if Lam is None else Lam) * (A if off_policy is None else torch.where(X, zero, A))
        trained[t] = here & ok
        adv[t] = torch.where(trained[t], a_t, torch.zeros_like(a_t))
        cut[t] = here & ~ok & iscut
        dropped[t] = here & ~ok & ~iscut
        length[t] = torch.where(trained[t], L, torch.zeros_like(L))
        if carry is not None:  # (at most one cut node per env: the last node before slot T, with no end after it)
            open_r = torch.where(cut[t], R, open_r)
            open_l = torch.where(cut[t], L, open_l)
        if side is not None:  # a side row at t: the tail's value (its next node's W and advantage, the rewards to it)
            here_s = side[t]
            s_trained[t] = here_s & ok
            s_ret[t] = torch.where(s_trained[t], R + W + (A if off_policy is None else torch.where(X, zero, A)), torch.zeros_like(R))
            s_cut[t] = here_s & ~ok & iscut
            s_dropped[t] = here_s & ~ok & ~iscut
    ret = w_node + adv
    if v_search is not None and mix:
        ret[:T] = mix_targets(ret[:T], v_search, trained[:T], mix)[0]
    side_kw = {}
    if side is not None:
        side_kw = {"side_trained": s_trained, "side_cut": s_cut, "side_dropped": s_dropped, "side_ret": s_ret,
                   "side_adv": torch.where(s_trained, s_ret - w_node, torch.zeros_like(s_ret))}
    if carry is None:
        return MacroChain(adv=adv, trained=trained, cut=cut, dropped=dropped, length=length, ret=ret, **side_kw)
    # The node carried in: a virtual node before slot 0, its transition continuing from step 0 (the tail above, after step 0's
    # reward), closed by a node at slot 0 with no steps (module docs: never the case, kept for the identity's sake).
    nxt = node[0]
    R0 = torch.where(nxt, zero, R)
    W0 = torch.where(nxt, w_node[0], W)
    A0 = torch.where(nxt, adv[0], A)
    L0 = torch.where(nxt, L.new_zeros(N), L)
    ok0, open0 = ok | nxt, iscut & ~nxt
    if off_policy is not None:  # (--explore-cut-trace) the carried node's next node acted off-policy: no lambda term
        A0 = torch.where(torch.where(nxt, off_policy[0], X), zero, A0)
    cin = carry.open
    Rc, Lc = carry.r + R0, carry.length + L0
    c_trained, c_open = cin & ok0, cin & open0
    lam0 = lam if Lam is None else torch.where(nxt, lam_node[0], Lam)
    c_adv = torch.where(c_trained, Rc + W0 - carry.w + lam0 * A0, zero)
    # The transition carried out: the window's cut node (with its reward and steps so far), else the carried-in one still
    # open (no node and no end in the window: it cannot coexist with a cut node).
    has = cut[:T].any(0)
    src = torch.where(has, cut[:T].long().argmax(0), torch.full_like(L, -1))
    w_src = w_node[:T].gather(0, src.clamp_min(0)[None])[0]
    out = MacroCarry(
        open=has | c_open,
        r=torch.where(has, open_r, torch.where(c_open, Rc, zero)),
        w=torch.where(has, w_src, torch.where(c_open, carry.w, zero)),
        length=torch.where(has, open_l, torch.where(c_open, Lc, L.new_zeros(N))),
    )
    return MacroChain(
        adv=adv, trained=trained, cut=cut, dropped=dropped, length=length, ret=ret,
        carry_trained=c_trained, carry_dropped=cin & ~ok0 & ~open0, carry_adv=c_adv,
        carry_ret=torch.where(c_trained, carry.w + c_adv, zero), carry_length=torch.where(c_trained, Lc, L.new_zeros(N)),
        carry_out=out, carry_src=src, **side_kw,
    )


def forced_lambda(mask: torch.Tensor, node: torch.Tensor, lam: float, lam_forced: float) -> torch.Tensor:
    """``lam_node`` for `macro_chain` (``ppo.py --macro-forced-lambda``): ``[T + 1, N]``, ``lam_forced`` at the forced nodes, the
    rows of ``node`` with at most one legal action beyond the potion verbs (``mask`` ``[T + 1, N, A]``; `search.Lookahead.forced`'s
    rule: under the env's afterstate nodes a forced map step, a lone Proceed, a grid's Confirm), ``lam`` elsewhere. The trainer
    passes the macro rows among the chain's nodes: a fight's first row is never forced (as in the search, where only the
    out-of-combat kinds are; there a held potion is a real choice). At 1 the
    lambda-return passes a forced node undiscounted, so the chain's horizon counts decisions alone however many forced nodes
    the env adds (the afterstate nodes add ~97 a game to ~131: 2026-10-28)."""
    from sts_env import layout

    legal = mask != 0  # (two slices around the potion verbs, contiguous: no boolean index, no host sync)
    n = legal[..., : layout.USE_POTION_BASE].sum(-1) + legal[..., layout.DISCARD_POTION_BASE + layout.MAX_POTIONS :].sum(-1)
    forced = node & (n <= 1)
    return torch.where(forced, torch.full_like(forced, lam_forced, dtype=torch.float64), torch.full_like(forced, lam, dtype=torch.float64))


class MacroCarryStore:
    """``ppo.py --macro-carry 1`` (module docs "Carrying the open transition across windows"): the macro chain's open
    transition per env (``chain``, a `MacroCarry`; its ``w`` refreshed by `refresh` at each window) and its node's row data
    on the device: ``obs`` (``[N, ...]`` per table of ``obs_buf``, the node's observation row), ``x0`` (the node is a fight's first decision), ``off`` (the explorer's draw changed
    the node's action: under ``--explore-cut-trace 1`` its W term leaves the value loss, as a window's own changed rows do) and
    ``vs`` (the search's root value at the node where W's mix reads one, else NaN: ``--w-search-mix``)."""

    def __init__(self, obs_buf: dict[str, torch.Tensor], n: int, device: torch.device, dtype=torch.float32):
        self.n = n
        self.obs = {k: torch.zeros_like(v[0]) for k, v in obs_buf.items()}
        self.x0 = torch.zeros(n, dtype=torch.bool, device=device)
        self.off = torch.zeros(n, dtype=torch.bool, device=device)
        self.vs = torch.full((n,), float("nan"), dtype=dtype, device=device)
        self.chain = MacroCarry.empty(n, dtype, device)

    def refresh(self, policy, x0_obs: dict[str, torch.Tensor]) -> tuple[torch.Tensor, "MacroCarry"]:
        """The window's x0 pass with the carried transitions' stored rows appended (one ``stack="macro"`` pass, no grad: the
        trainer's advantage stage): returns the x0 rows' W (``x0_obs``: their observation rows per table, possibly none) and
        the carry with ``w`` the current W at every open transition's stored row, so its baseline and its value clip's centre (``--value-clip 1``)
        are this rollout's, as a window's own ``x0`` rows' are (not the window's that left it open: one update stale or more).
        The closed transitions' targets do not depend on it (``w`` cancels in ``w + A``). One host sync (the open rows)."""
        envs = self.chain.open.nonzero().flatten()
        n = next(iter(x0_obs.values())).shape[0]
        if not n and not envs.numel():
            return torch.zeros(0, device=envs.device), self.chain
        obs = {k: torch.cat([x0_obs[k], self.obs[k].index_select(0, envs)]) for k in x0_obs}
        w = policy(obs, stack="macro")[1].float()
        if not envs.numel():
            return w, self.chain
        c = self.chain
        fresh = c.w.index_put((envs,), w[n:].to(c.w.dtype))
        return w[:n], MacroCarry(open=c.open, r=c.r, w=fresh, length=c.length)

    def closed(self, mc: MacroChain, mix: float = 0.0) -> dict[str, torch.Tensor]:
        """The carried-in transitions the window closed (``mc``: `macro_chain`'s result with this store's ``chain`` as its
        ``carry``) as the value loss's W rows: ``envs`` (long ``[R]``), their stored observation rows (``obs``, a dict per
        table), ``w`` (``W_old`` at the stored row, this rollout's after `refresh`: the clip's centre under ``--value-clip 1``), ``ret`` (W's target; under ``mix`` the search's root value
        mixed in where the stored one is finite, as `mix_targets` does at a window's trained nodes), ``x0``, ``off``, ``length``
        (the whole transition's env steps). Copies: the store may move on. One host sync (the rows' count)."""
        envs = mc.carry_trained.nonzero().flatten()
        ret = mc.carry_ret.index_select(0, envs)
        if mix:
            ret = mix_targets(ret, self.vs.index_select(0, envs), torch.ones_like(envs, dtype=torch.bool), mix)[0]
        return {"envs": envs, "obs": {k: v.index_select(0, envs) for k, v in self.obs.items()},
                "w": self.chain.w.index_select(0, envs), "ret": ret, "x0": self.x0.index_select(0, envs),
                "off": self.off.index_select(0, envs), "length": mc.carry_length.index_select(0, envs)}

    def update(self, mc: MacroChain, obs_buf: dict[str, torch.Tensor], x0: torch.Tensor, off_policy: torch.Tensor | None = None,
               v_search: torch.Tensor | None = None) -> None:
        """Takes the window's open transitions (``mc.carry_out``): an env whose open node is one of the window's (``carry_src``
        >= 0) stores that node's row data from ``obs_buf`` (``[T + 1, N, ...]`` per table), ``x0`` (``[T + 1, N]`` bool: the
        rows' class), ``off_policy`` and ``v_search`` (``[T, N]``; None: False, NaN); one whose carried-in transition is still
        open keeps its own; the others hold none (their data is never read). Call it after `closed`."""
        src = mc.carry_src
        new = mc.carry_out.open & (src >= 0)
        at = src.clamp_min(0)
        envs = torch.arange(self.n, device=src.device)
        for k, buf in self.obs.items():
            got = obs_buf[k][at, envs]
            self.obs[k] = torch.where(new.view(-1, *([1] * (got.dim() - 1))), got, buf)
        self.x0 = torch.where(new, x0[at, envs], self.x0)
        self.off = torch.where(new, False if off_policy is None else off_policy[at, envs], self.off)
        vs = torch.full_like(self.vs, float("nan")) if v_search is None else v_search[at, envs].to(self.vs.dtype)
        self.vs = torch.where(new, vs, self.vs)
        self.chain = mc.carry_out

    def stats(self, mc: MacroChain) -> list[float]:
        """The window's carry counts (`MACRO_CARRY_SUMS`, this rank's; one host sync): the transitions carried in, those
        closed with a W target (and of them the ``x0`` ones), those a truncation dropped, the closed ones' env steps (whole
        transitions), the transitions carried out (and of them the ones carried in and still open: longer than a window).
        Call it before `update` (it reads the carried-in transitions)."""
        o = mc.carry_out
        closed = mc.carry_trained
        sums = [self.chain.open.sum(), closed.sum(), (closed & self.x0).sum(), mc.carry_dropped.sum(), mc.carry_length.sum(),
                o.open.sum(), (o.open & (mc.carry_src < 0)).sum()]
        return torch.stack([x.double() for x in sums]).tolist()


# `MacroCarryStore.stats`' sums, in order (``ppo.py --macro-carry 1``'s ``chains/carry_*`` scalars).
MACRO_CARRY_SUMS = ("carry_in", "carry_closed", "carry_closed_x0", "carry_dropped", "carry_closed_steps", "carry_out", "carry_long")


@dataclass
class CardCarry:
    """The card chain's open node per env (`card_chain`; module docs "The card chain"), ``[N]`` each: ``open`` (bool: the env
    holds one), ``r`` the rewards of its transition summed so far (unshaped), ``w`` the driver's ``W_drv`` at the node, ``v`` the
    drafter's old value at it, ``length`` the transition's env steps so far (long). The trainer keeps the node's row data
    beside it (`sts_train.ccr.CarryStore`)."""

    open: torch.Tensor
    r: torch.Tensor
    w: torch.Tensor
    v: torch.Tensor
    length: torch.Tensor

    @staticmethod
    def empty(n: int, dtype=torch.float32, device=None) -> "CardCarry":
        """No env holds an open node (a run's start)."""
        return CardCarry(open=torch.zeros(n, dtype=torch.bool, device=device), r=torch.zeros(n, dtype=dtype, device=device),
                         w=torch.zeros(n, dtype=dtype, device=device), v=torch.zeros(n, dtype=dtype, device=device),
                         length=torch.zeros(n, dtype=torch.long, device=device))


@dataclass
class CardChain:
    """`card_chain`'s result. ``[T, N]`` over the window's slots: ``adv`` the trained nodes' advantages (0 elsewhere), ``ret``
    the value targets ``v_node + adv`` (``v_node`` where untrained), ``trained`` the nodes closed in the window, ``carried`` the
    node carried out of it (at most one per env: its last), ``dropped`` the nodes a truncation dropped, ``length`` the trained
    or carried transitions' env steps (so far for a carried one), ``r_sum`` their rewards summed (unshaped), ``shaped`` the
    trained nodes' ``R_k`` (``r_sum`` plus the potential's term). ``[N]`` for the node carried in: ``carry_trained``,
    ``carry_dropped``, ``carry_adv``, ``carry_ret``, ``carry_length``, ``carry_r_sum``, ``carry_shaped`` (its whole transition's,
    the windows before included; 0 where not trained). ``carry_out`` the open node after the window (`CardCarry`) and
    ``carry_src`` ``[N]`` (long) its slot in the window, -1 for the node carried in and still open (read where
    ``carry_out.open``)."""

    adv: torch.Tensor
    ret: torch.Tensor
    trained: torch.Tensor
    carried: torch.Tensor
    dropped: torch.Tensor
    length: torch.Tensor
    r_sum: torch.Tensor
    shaped: torch.Tensor
    carry_trained: torch.Tensor
    carry_dropped: torch.Tensor
    carry_adv: torch.Tensor
    carry_ret: torch.Tensor
    carry_length: torch.Tensor
    carry_r_sum: torch.Tensor
    carry_shaped: torch.Tensor
    carry_out: CardCarry
    carry_src: torch.Tensor


def card_chain(
    r: torch.Tensor, w_drv: torch.Tensor, v_node: torch.Tensor, node: torch.Tensor, term: torch.Tensor, trunc: torch.Tensor,
    lam: float, c: float, carry: CardCarry | None = None,
) -> CardChain:
    """The card chain (module docs "The card chain"): ``r`` ``[T, N]`` the steps' rewards (the Heart term, the dense events'),
    ``w_drv`` and ``v_node`` ``[T, N]`` (or ``[T + 1, N]``: slot ``T`` is never read) the driver's routed value at every row
    and the drafter's old value at the nodes (anything elsewhere), ``node`` ``[T, N]`` (or ``[T + 1, N]``) bool the rows of a
    trained kind, ``term`` and ``trunc`` ``[T, N]`` bool (the step ended its episode for good / cut it; exclusive), ``lam`` the
    chain's lambda (gamma 1), ``c`` the potential's coefficient, ``carry`` the nodes carried in (None: none). T >= 1."""
    T, N = r.shape
    if T < 1:
        raise ValueError("card_chain: a window of at least one step")
    w_drv, v_node, node = w_drv[:T], v_node[:T], node[:T]
    dev, dt = r.device, r.dtype
    carry = CardCarry.empty(N, dt, dev) if carry is None else carry
    zero = torch.zeros(N, dtype=dt, device=dev)
    lzero = torch.zeros(N, dtype=torch.long, device=dev)
    true = torch.ones(N, dtype=torch.bool, device=dev)
    adv, r_sum, shaped = torch.zeros_like(r), torch.zeros_like(r), torch.zeros_like(r)
    trained, carried, dropped = (torch.zeros(T, N, dtype=torch.bool, device=dev) for _ in range(3))
    length = torch.zeros(T, N, dtype=torch.long, device=dev)
    # The transition's tail beyond step t, per env: its rewards so far, the next node's W_drv and value (0 after a terminal),
    # its advantage, the steps, whether a node or a terminal closes it (ok), whether it runs into the window's end (open_).
    R, Wn, Vn, An, L, ok, open_ = zero, zero, zero, zero, lzero, ~true, true

    def reset(t1: int):
        """A node at slot ``t1`` starts a fresh tail for the steps before it (its own advantage is the lambda term)."""
        nxt = node[t1]
        return (torch.where(nxt, zero, R), torch.where(nxt, w_drv[t1], Wn), torch.where(nxt, v_node[t1], Vn),
                torch.where(nxt, adv[t1], An), torch.where(nxt, lzero, L), ok | nxt, open_ & ~nxt)

    for t in reversed(range(T)):
        if t + 1 < T:
            R, Wn, Vn, An, L, ok, open_ = reset(t + 1)
        # Step t: its reward joins the tail; an end of the episode inside the transition ends it (a terminal: no bootstrap,
        # W_drv 0; a truncation drops the node).
        end = term[t] | trunc[t]
        R = torch.where(end, zero, R) + r[t]
        Wn = torch.where(term[t], zero, Wn)
        Vn = torch.where(term[t], zero, Vn)
        An = torch.where(end, zero, An)
        L = torch.where(end, lzero, L) + 1
        ok = torch.where(term[t], true, torch.where(trunc[t], ~true, ok))
        open_ = open_ & ~end
        # Row t a node: its target, or why it has none.
        here = node[t]
        s = R + c * (Wn - w_drv[t])
        trained[t] = here & ok
        carried[t] = here & open_
        dropped[t] = here & ~ok & ~open_
        adv[t] = torch.where(trained[t], s + Vn - v_node[t] + lam * An, zero)
        shaped[t] = torch.where(trained[t], s, zero)
        kept = trained[t] | carried[t]
        length[t] = torch.where(kept, L, lzero)
        r_sum[t] = torch.where(kept, R, zero)
    # The node carried in: a virtual node before slot 0, its transition continuing from step 0 (a node at slot 0 closes it).
    R, Wn, Vn, An, L, ok, open_ = reset(0)
    cin = carry.open
    Rc, Lc = carry.r + R, carry.length + L
    s_c = Rc + c * (Wn - carry.w)
    c_trained, c_open = cin & ok, cin & open_
    c_adv = torch.where(c_trained, s_c + Vn - carry.v + lam * An, zero)
    # The node carried out: the window's carried one (its last node, open at slot T), else the one carried in, still open.
    has = carried.any(0)
    src = torch.where(has, carried.long().argmax(0), torch.full_like(lzero, -1))
    at = src.clamp_min(0)[None]
    pick = lambda x: x.gather(0, at)[0]  # noqa: E731
    out = CardCarry(
        open=has | c_open,
        r=torch.where(has, pick(r_sum), torch.where(c_open, Rc, zero)),
        w=torch.where(has, pick(w_drv), torch.where(c_open, carry.w, zero)),
        v=torch.where(has, pick(v_node), torch.where(c_open, carry.v, zero)),
        length=torch.where(has, pick(length), torch.where(c_open, Lc, lzero)),
    )
    return CardChain(
        adv=adv, ret=v_node + adv, trained=trained, carried=carried, dropped=dropped, length=length, r_sum=r_sum, shaped=shaped,
        carry_trained=c_trained, carry_dropped=cin & ~ok & ~open_, carry_adv=c_adv, carry_ret=torch.where(c_trained, carry.v + c_adv, zero),
        carry_length=torch.where(c_trained, Lc, lzero), carry_r_sum=torch.where(c_trained, Rc, zero),
        carry_shaped=torch.where(c_trained, s_c, zero), carry_out=out, carry_src=src,
    )


def live_moments(adv: torch.Tensor, live: torch.Tensor) -> tuple[torch.Tensor, torch.Tensor]:
    """The mean and the unbiased standard deviation (as ``adv.std()``) of ``adv`` over the rows
    ``live`` alone, without a host sync (a weighted sum, not a boolean index): the minibatch's
    statistics under the two chains, where a row without an advantage (a node a truncation or the
    cut rule dropped) must not pull the mean toward 0."""
    n = live.sum().to(adv.dtype)
    w = live.to(adv.dtype)
    mean = (adv * w).sum() / n.clamp_min(1.0)
    var = (((adv - mean) * w) ** 2).sum() / (n - 1.0).clamp_min(1.0)
    return mean, var.sqrt()


def normalize_batch(adv: torch.Tensor, live: torch.Tensor, eps: float = 1e-8) -> torch.Tensor:
    """``(adv - mean) / (std + eps)`` with the statistics over the rows ``live`` alone
    (`live_moments`; ``--adv-norm batch`` under the two chains). Every row is transformed; the
    caller masks the dead ones out of the loss."""
    mean, std = live_moments(adv, live)
    return (adv - mean) / (std + eps)


__all__ = ["CHAINS", "MACRO_CARRY_SUMS", "V_ROWS", "CardCarry", "CardChain", "MacroCarry", "MacroCarryStore", "MacroChain", "Rows",
           "TurnChain", "card_chain", "classify", "combat_chain", "leave_steps", "live_moments", "macro_chain", "map_rows", "mix_targets",
           "normalize_batch", "split_search_value", "turn_carry_start", "turn_chain", "turn_start_rows", "waypoint_rows"]
