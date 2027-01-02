"""The shadow engine: our env and engine running the real game's seed alongside it.

Two views of one deterministic run, both from ``sts_env``:

- **the env** (``EnvEpisode``: one env slot, the machinery ``VecEnv`` steps, a Neow start at the
  run's seed and ascension): the policy's observation and legal mask, and the env conventions
  (masks, auto-steps) applied by construction, exactly as in training;
- **the engine replica** (``EngineEpisode``, the lockstep episode): the env's engine inputs
  replayed one at a time, which gives the decision kind, the legal inputs and the canonical state
  before and after every input. The bridge sends each input to the real game and compares.

After every agent action the env's new engine inputs (the action's own and every input the env
auto-applied after it) are the tail of its input log. ``set_rng`` sets a stream in both, the
bridge's resync from the real game after a frame-time hazard; ``set_card_cost`` sets a card's cost
fields in both, its soul-race repair (`agent.SoulRace`).

**A fight end's tail cut** (docs/DEVIATIONS.md §1 class 2; `agent.tail_cut_resync`): once every
monster is dying, the real game's death timer runs against the queue behind the kill, and when it
expires first ``endBattle`` drops the rest (Reaper's heal behind two Thorns hits and Charon's
Ashes); the engine drains the queue first (R-DEATH). Once the bridge knows where the game's
timer cut the queue it records the cut (``cut_sets``: armed before the agent action that ended the
fight, both engines' bridge-only ``set_tail_cut``), and `rebuild_env` replays the env's actions
with it.

**The Courier's restock** (DESIGN §4.12 R-COURIER): the real game draws the restocked card's index
from the unseeded ``MathUtils.random``, the engine from its own seeded ``logic_unseeded``. Once the
bridge knows the game's value it adds an override (``unseeded_overrides``: draw ``n`` returns
``k``, both engines' bridge-only ``set_unseeded_overrides``) and `rebuild_env` replays the env's
actions from its seed with every override and every ``set_rng`` and ``set_card_cost`` at the point
it was taken: the episode the policy would have played on a game that drew those values.

**Adopting the game's state** (the recovery, notes/communication-mod-notes.md "Recovering after losing
track"; `Shadow.adopt`): when the bridge has lost track of the real game, the mod writes the game's
state in the canonical format and the env and the replica both load it (``EnvEpisode.adopt``,
``EngineEpisode.adopt``). From then on the shadow is an episode that starts at that state: ``base``
holds what was loaded (the state, the side values and the hints, three JSON texts that describe the
adopted env completely), ``actions`` and every recorded set start again from there, ``offset`` counts
the agent actions before it, and `rebuild_env` replays from the base instead of from Neow.

**Where the shadow stops** (``stop``, the engine's protocol name): ``"act_end"`` (the default)
plays an act episode, Act 1 from Neow to the boss relic (the engine's ``ACT_END``) or a death;
``"none"`` (M5, ``launch --full-run``) a run episode, from Neow through the act transitions to the
run's ``VICTORY`` (the VictoryRoom after the Act-3 boss, after both at A20) or a death.

**The final act** (``final_act``; the bridge's heart runs, the user's default since 2026-10-07):
the env (``sts.final_act``) and the replica (``EngineEpisode(..., final_act=True)``) run with
``Settings.isFinalActAvailable`` on, as the real game does with the profile's three ``_WIN`` prefs
(`gamedir`): the keys (Recall, the burning elite's emerald key, a chest's sapphire key), and with all
three at the Act-3 boss SpireHeart's door into TheEnding, the run's ``VICTORY`` then the Heart's
death in the TrueVictoryRoom. Off (``launch --act3-only``), every config and episode is the one the
bridge played before (the API's default here: a caller names the final act).

**The class** (the multi-character port's step S9): the env's config may name ``sts.character``
(absent: the Ironclad); the replica is built as the same class (``EngineEpisode(...,
character)``), and ``Shadow.character`` names it. The real game is started as that class (`agent.start_command`,
branch ``mc/bridge-chars``): a network's class is its export's (``agent.json``'s ``env_config``), a random policy's
the job's (`with_character`, ``launch --character``).
"""

from __future__ import annotations

import copy
import json

import numpy as np

from sts_env._native import EngineEpisode, EnvEpisode
from sts_env.layout import END_TURN

from .mirror import TURN
from .networks import PLAY_CAPS
from .recover import decision_index, input_index  # noqa: F401 - the run's indexes across adoptions (re-exported)

_MASK64 = (1 << 64) - 1
KIND, FLOOR, MAP = 0, 3, 6  # scalars' decision kind and floor, and the kind MAP's code (frozen: crates/sts-env/src/schema.rs)


# The env's episode of each place the shadow stops (the engine's protocol names).
EPISODE = {"act_end": "act", "none": "run"}

# The base config of a shadow given none (`env_config`): the stage-1 run's.
DEFAULT_BASE = {"sts": {"episode": "act", "content": "masked:implemented"}, "stall_turns": 20}


def character_of(cfg: dict | None) -> str:
    """The class an env config plays (``sts.character``; absent: the Ironclad)."""
    return ((cfg or {}).get("sts") or {}).get("character", "ironclad")


def with_character(base: dict | None, character: str) -> dict | None:
    """``base`` (an env config, or None for `DEFAULT_BASE`) playing ``character`` (an env name: ``sts.character``): the
    Ironclad leaves ``base`` as it is (a config that names no class is the Ironclad's, byte for byte), another class is
    written into a copy."""
    if character == "ironclad" and character_of(base) == "ironclad":
        return base
    cfg = copy.deepcopy(base if base is not None else DEFAULT_BASE)
    cfg.setdefault("sts", {})["character"] = character
    return cfg


def env_config(ascension: int, base: dict | None = None, stop: str = "act_end", final_act: bool = False,
               free_kill: bool | None = None) -> dict:
    """The env config of a Neow start at ``ascension``: ``base`` (a run's env config, e.g. the
    exported network's ``agent.json["env_config"]``; by default the stage-1 run's) with every
    episode from Neow, an act episode for ``stop`` ``"act_end"`` and a run episode for ``"none"``
    (a checkpoint of either kind plays either: an act checkpoint never saw Acts 2-3, a run
    checkpoint's Act 1 is the same game). The scenario sampler's keys are dropped: a Neow start
    never reads them, and their file lives on the training box. ``sts.final_act`` is the shadow's
    ``final_act`` whatever ``base`` says (a heart-run checkpoint plays an act3-only run too), off
    written as ``false`` (the env's own default plays the final act in act and run episodes since
    track HEART-ROWS; module docs). ``free_kill`` True turns the env's free-kill export on
    (``sts.free_kill``: training's free-kill detector; the bridge keeps it off; no network input, the detector plays
    only clones); None keeps ``base``'s. The caps are ``base``'s (a run checkpoint records the
    training defaults, the decision cap 3,000 and the turn cap 30 since 2026-10-12): the mirror
    plays by the same rules as training and evaluation, and a real fight that passes the cap ends
    the shadow TRUNCATED, a loss, which the user chose over a bridge-only exception (the run is
    then abandoned in the game; notes/communication-mod-notes.md "The decision cap"). The key
    forfeit (``sts.key_forfeit``, schema 1.25, a training rule) is always off: the real game plays a
    run on whether or not its keys can still be held, and the evaluation never forfeits either. So is
    Runic Dome forced (``sts.force_runic_dome``, a training rule): the real game's boss chests are the
    network's to choose at.

    The play caps (``invincible_turn_plays``, ``turn_card_plays``: the user's rules of 2026-12-17 for the Silent; an export's
    ``env_config`` or its table entry's ``caps``, `sts_bridge.networks`) bind the network alone. In training the env ends a
    capped turn itself, an auto-step, which the bridge would send to the real game after a human's play too
    (`sts_bridge.advisor`). So the shadow's env holds them (``play_caps_hold``: the same code reads and counts them and masks
    nothing), and `Shadow.mask` and `Shadow.choose` give END TURN where one binds: the network's inputs are the masked env's,
    with one agent decision more a capped turn, and a human plays on past a cap. The network's play in copies of the env sees
    the caps too: `network_mask` (the advisor's second click, its win rates), `lines_config` (a search's lines).

    The ban (``sts.banned_cards``: ``launch --ban``, `sts_bridge.ban`) binds the network alone too, and is held the same way
    (``sts.banned_cards_hold``): the env masks nothing, its observation's flags read as under the ban, and `network_mask` takes
    the banned actions (``EnvEpisode.banned_actions``) out of the network's mask. A ban that leaves one action in a fight (END
    TURN, every card in hand banned) would otherwise be the env's own step, sent to the real game: `Shadow.ruled`.

    The rules of play are ``base``'s, its keys or their absence kept as they are: a key left out plays the
    env's default, on for all four since 2026-11-01 (Match and Keep by rule since 2026-10-31), as in
    every other component, and only an explicit ``false`` turns a rule off. The reward-potion convention
    (``sts.auto_claim_potions``, 2026-10-20): the env claims each reward potion a free slot can hold as an
    auto-step, and the claim reaches the real game as the gold claim does (an engine input of
    `take_inputs`). The convention of no potion verbs at DECK_SELECT (``sts.deck_select_no_potions``,
    2026-10-27): a mask-only rule the env applies, so the shadow's mask and ``potions`` table
    (`EnvEpisode.observation`, the player's and the search's) leave USE_POTION and DISCARD_POTION out at
    a card grid, and the bridge never sends a potion input there; the engine's legal set and the inputs
    taken are the same. The afterstate nodes (``sts.afterstate_nodes``, 2026-10-28): out of combat the
    forced steps are the network's decisions with one counted action (the search never roots one), whose
    inputs are those the env applied by itself before. Match and Keep by rule (``sts.match_game_auto``):
    the env's picks are auto-steps the translator sends through its board."""
    if stop not in EPISODE:
        raise ValueError(f"stop {stop!r}: \"act_end\" (Act 1) or \"none\" (the whole run)")
    cfg = copy.deepcopy(base if base is not None else DEFAULT_BASE)
    sts = cfg.setdefault("sts", {})
    if sts.get("episode") not in ("act", "run"):
        raise ValueError("the shadow plays act or run episodes (episode = \"act\" or \"run\")")
    sts["episode"] = EPISODE[stop]
    for k in ("sampler", "scenarios", "scenario_pick"):
        sts.pop(k, None)
    sts["neow_fraction"] = 1.0
    sts["neow_ascension"] = [ascension]
    sts["final_act"] = bool(final_act)  # written either way: the env's own default plays it (HEART-ROWS)
    if free_kill is not None:
        sts["free_kill"] = bool(free_kill)
    sts.pop("key_forfeit", None)  # a training rule: the real game never forfeits (module docs)
    sts.pop("force_runic_dome", None)  # a training rule: the real game's chests are the player's (module docs)
    if any(cfg.get(k) for k in PLAY_CAPS):
        cfg["play_caps_hold"] = True  # the network's END TURN, never an auto-step of the env's (module docs)
    if sts.get("banned_cards"):
        sts["banned_cards_hold"] = True  # (the same: "The ban")
    return cfg


def lines_config(cfg: dict) -> dict:
    """The shadow's env config for a search's own envs, where the network alone plays: the play caps and the ban mask there as
    in training (`env_config` "The play caps", "The ban")."""
    out = {k: v for k, v in cfg.items() if k != "play_caps_hold"}
    if "banned_cards_hold" in (out.get("sts") or {}):
        out["sts"] = {k: v for k, v in out["sts"].items() if k != "banned_cards_hold"}
    return out


def network_mask(env, mask: np.ndarray) -> np.ndarray:
    """The mask of the network's decision in ``env`` (an `EnvEpisode`, or a copy of the shadow's), ``mask`` the env's own there:
    END_TURN alone where a held play cap binds (`env_config` "The play caps"), else without the actions a held ban forbids
    ("The ban")."""
    if env.play_capped():
        out = np.zeros_like(mask)
        out[END_TURN] = 1
        return out
    banned = env.banned_actions()
    if not banned:
        return mask
    out = np.array(mask)
    out[banned] = 0
    return out


class Shadow:
    """The env and the engine replica at one seed (the game's long) and ascension, played to
    ``stop``, with the final act on or off (``final_act``; module docs) and the free-kill export
    as ``free_kill`` says (`env_config`)."""

    def __init__(self, seed: int, ascension: int, env_base: dict | None = None, stop: str = "act_end",
                 final_act: bool = False, free_kill: bool | None = None):
        self.seed_u64 = seed & _MASK64
        self.seed = self.seed_u64 - (1 << 64) if self.seed_u64 >> 63 else self.seed_u64
        self.ascension = ascension
        self.stop = stop
        self.final_act = final_act
        self.cfg = env_config(ascension, env_base, stop, final_act, free_kill)
        content = self.cfg["sts"].get("content", "exact")
        self.env = EnvEpisode(self.cfg, self.seed_u64)
        # The observation at the run's last MAP decision: what W said before the fight that follows is read there
        # (`sts_bridge.search_torch` "The pre-fight bound"), whoever played since and whether or not anything searched. None before
        # the first, and after an adoption that may have skipped one (`adopt`).
        self.map_row: dict[str, np.ndarray] | None = None
        self._look()
        self.actions: list[int] = []
        # The replica embarks as the env's class (``sts.character``, absent: the Ironclad), so a
        # Neow start of another class has its twin (`EngineEpisode`'s ``character``).
        self.character = character_of(self.cfg)
        self.replica = EngineEpisode(self.seed, ascension, content, stop, final_act, self.character)
        self.taken = 0  # engine inputs of the env already taken (`take_inputs`)
        self.resyncs: list[dict] = []
        # Every `set_rng` as (agent actions taken then, name, s0, s1, counter): `rebuild_env`
        # replays them where they were taken.
        self.rng_sets: list[tuple[int, str, int, int, int]] = []
        # Every `set_card_cost` (the soul-race repair) as (agent actions taken then, pile, index,
        # cost, cost_for_turn, is_cost_modified, is_cost_modified_for_turn): replayed as `rng_sets`.
        self.card_sets: list[tuple[int, str, int, int, int, bool, bool]] = []
        # Every tail cut (`agent.tail_cut_resync`) as (agent actions taken before the action that
        # ended the fight, the action-manager updates the fight end's tail got): the cut is armed
        # there (`EnvEpisode.set_tail_cut`), replayed as `rng_sets`.
        self.cut_sets: list[tuple[int, int]] = []
        # The Courier's draws the real game made otherwise: (draw index, value), set on both.
        self.unseeded_overrides: list[tuple[int, int]] = []
        self.rebuilds = 0  # `rebuild_env` calls
        # The steps taken as a human's move (`step`'s ``unmasked`` and ``input``; `sts_bridge.advisor`), by index in
        # ``actions``: (unmasked, the input in place of the action's own or None). `rebuild_env` replays them the same way.
        self.unmasked: dict[int, tuple[bool, str | None]] = {}
        # The state the shadow last adopted (`adopt`): (state, extras, hints) as JSON texts, None while it has
        # followed the game from Neow; the agent actions taken before it; one record per adoption.
        self.base: tuple[str, str, str] | None = None
        self.offset = 0
        self.inputs_offset = 0  # the engine inputs the replica had applied before the last adoption, summed (`input_index`)
        self.adoptions: list[dict] = []

    def _look(self) -> None:
        """The env's observation read anew; a MAP decision's kept as `map_row`."""
        self._obs = self.env.observation()
        if int(self._obs["scalars"][0][KIND]) == MAP:
            self.map_row = {k: np.array(v) for k, v in self._obs.items()}

    @property
    def done(self) -> bool:
        """The env's episode ended (terminal or truncated: a cap or the stall rule)."""
        return self.env.done

    @property
    def truncated(self) -> bool:
        return self.env.truncated

    @property
    def terminal(self) -> str | None:
        """The env's TERMINAL outcome (``DEATH``, ``ACT_END``; a run's ``VICTORY``), ``None``
        before it or truncated."""
        return self.env.terminal

    @property
    def inputs(self) -> list[str]:
        """Every engine input the env has applied, in order."""
        return self.env.inputs()

    def mask(self) -> np.ndarray:
        """The legal mask of the network's decision (``ACTION_COUNT`` bytes): the env's, or END_TURN alone where a play
        cap binds, or without a ban's actions (`env_config` "The play caps", "The ban"). A human may play on: their move is
        then one the mask leaves out (`step`'s ``unmasked``)."""
        return network_mask(self.env, self._obs["mask"][0])

    def cap_name(self, say=str) -> str | None:
        """The play cap that binds at the current decision, in words for the advisor's display, or None."""
        if not self.env.play_capped():
            return None
        hard = int(self.cfg.get("turn_card_plays") or 0)
        if hard and len(self.replica_state()["am"]["cards_played_this_turn"]) >= hard:
            return say("{}-card limit").format(hard)
        return say("{}-card Heart limit").format(self.cfg["invincible_turn_plays"])

    def ruled(self) -> int | None:
        """The one action a rule of the network's leaves at the current decision, else None: END_TURN where a play cap binds,
        and in a fight the action a ban leaves alone (in training the env plays both itself, asking no one)."""
        if self.env.play_capped():
            return END_TURN
        if int(self._obs["scalars"][0][TURN]) <= 0 or not self.env.banned_actions():
            return None
        left = np.flatnonzero(self.mask())
        return int(left[0]) if len(left) == 1 else None

    def choose(self, player) -> int:
        """The action of ``player`` (``player(shadow) -> action``) at the current decision; where a rule leaves one action
        (`ruled`) that one, unasked."""
        a = self.ruled()
        return player(self) if a is None else a

    def observation(self) -> dict[str, np.ndarray]:
        """The env's observation tables at the current decision (batch dimension 1)."""
        return self._obs

    def step(self, action: int, unmasked: bool = False, input: str | None = None) -> None:
        """Takes one agent action in the env; its engine inputs are then ``take_inputs()``. For the advisor (a
        human's move in the real game; `EnvEpisode.step`'s arguments, recorded in ``self.unmasked``): ``unmasked``,
        an action the engine allows though an env convention masks it; ``input``, the engine input the action
        applies in place of its own (another copy of a grid's identical cards)."""
        if self.done:
            raise RuntimeError("the env's episode is over")
        if not unmasked and not self.mask()[action]:
            raise ValueError(f"action {action} is masked out")
        human = unmasked or input is not None
        ended = self.env.step(int(action), unmasked, input) if human else self.env.step(int(action))
        if human:
            self.unmasked[len(self.actions)] = (unmasked, input)
        self.actions.append(int(action))
        if not ended:
            self._look()

    def take_inputs(self) -> list[str]:
        """The env's engine inputs not taken yet, in order (the replica has not applied them)."""
        inputs = self.env.inputs()
        new = inputs[self.taken :]
        self.taken = len(inputs)
        return new

    def set_rng(self, name: str, s0: int, s1: int, counter: int) -> None:
        """Sets RNG stream ``name`` (a Java field name) in the env's game and the replica: the
        bridge's resync from the real game after a frame-time hazard. The env must not have
        applied inputs past the replica's (``take_inputs`` all applied), or those inputs ran on the
        old stream."""
        self.env.set_rng(name, s0, s1, counter)
        self.replica.set_rng(name, s0, s1, counter)
        self.rng_sets.append((len(self.actions), name, s0, s1, counter))

    def set_card_cost(self, pile: str, index: int, cost: int, cost_for_turn: int, is_cost_modified: bool,
                      is_cost_modified_for_turn: bool) -> None:
        """Sets the cost fields of the card at ``index`` of the player's ``pile`` (``hand``,
        ``draw``, ``discard``, ``exhaust``: the canonical state's lists) in the env's game and the
        replica, and refreshes the policy's view (the env's mask and observation): the bridge's
        soul-race repair (`agent.SoulRace`). The env must be at the replica's decision (no env
        input past the replica's), or the pile is another state's; an env whose episode ended there
        (a cap or the stall rule) has no decision left and takes nothing."""
        self.replica.set_card_cost(pile, index, cost, cost_for_turn, is_cost_modified, is_cost_modified_for_turn)
        if self.env.done:
            return
        self.env.set_card_cost(pile, index, cost, cost_for_turn, is_cost_modified, is_cost_modified_for_turn)
        self.card_sets.append((len(self.actions), pile, index, cost, cost_for_turn, is_cost_modified,
                               is_cost_modified_for_turn))
        self._look()

    def adopt(self, state_json: str, extras_json: str, unsent: int = 0, hints: bool = True) -> list[str]:
        """The env and the replica become the game ``state_json`` describes (a canonical state, the real game's,
        with ``extras_json`` the values it leaves out), at its decision: the bridge's recovery after it lost
        track. What the env still knew and the state does not hold (the monsters' seen moves, the known
        draw-pile cards: `EnvEpisode.hints_json`) is carried over where it provably still applies. Raises
        ``ValueError`` and changes nothing when the state is refused (``unsupported ...``: outside the reader's
        scope, e.g. a screen up, so try a later moment; ``malformed ...``); a state the replica takes and the env
        does not (a refusal, or an engine error in the env's auto chain after its game was replaced) raises
        ``RuntimeError`` with the replica and the env both put back: nothing changed. Afterwards ``take_inputs()`` are the
        inputs of the env's auto chain at the adopted decision, if any (as after a step), ``actions`` and the
        recorded sets start again and ``offset`` counts the actions before, but for the last ``unsent`` of them (the
        agent's own action whose input never reached the game: the bridge's recovery after it failed there); the
        replica's own dump
        (``replica.state_json()``) is the state adopted when the load is exact, which the caller compares.
        ``hints`` false: none are carried (a resumed run's attach: its replica stands at the seed's Neow, no witness of
        the save's history; at floor 0 it would pass for one standing in the state's room). Returns what could not be
        carried over or rebuilt (the env's bookkeeping, by name)."""
        hints = self.env.hints_json(state_json) if hints else "null"
        before, inputs_before = self.replica.copy(), list(self.env.inputs())
        applied = self.replica.step
        approximate = set(self.replica.adopt(state_json, extras_json, hints))
        try:
            ended, more = self.env.adopt(state_json, extras_json, hints)
        except BaseException as e:
            # Both halves go back to where they stood: nothing changed. The env is unchanged after a refusal (a
            # ValueError: more potion slots than its layout holds); after an engine error in its auto chain (a
            # RuntimeError) its game was replaced and its episode is over, so it is replayed as `rebuild_env` replays it
            # (its input log, its config and an ended episode included: a copy has none of the three) and checked.
            self.replica = before
            if not isinstance(e, ValueError):
                env = self._replay(self.unseeded_overrides)
                if env.inputs() != inputs_before:
                    raise RuntimeError(f"the env could not be put back after a failed adoption ({e})") from e
                self.env = env
            if isinstance(e, ValueError):
                raise RuntimeError(f"the env refused a state the replica took: {e}") from e
            raise
        self.base = (state_json, extras_json, hints)
        self.offset += len(self.actions) - unsent
        self.inputs_offset += applied
        self.actions = []
        self.unmasked = {}
        self.rng_sets, self.card_sets, self.cut_sets = [], [], []
        self.unseeded_overrides = []
        self.taken = 0
        if not ended:
            self._look()
            if self.map_row is not None:
                # (Map screens may have gone by unseen, or, back in a fight the shadow had already left, been seen too early: a fight is
                # entered from the map of the floor before it, and no other row is its.)
                now = self._obs["scalars"][0]
                back = int(now[FLOOR]) - int(self.map_row["scalars"][0][FLOOR])
                if back != 1 and (int(now[TURN]) > 0 or back != 0):
                    self.map_row = None
        approximate |= set(more)
        self.adoptions.append({"at": self.offset, "inputs": self.inputs_offset, "approximate": sorted(approximate)})
        return sorted(approximate)

    def sets(self) -> list[tuple]:
        """Every `set_rng`, `set_card_cost` and tail cut in the order to replay them, each with the
        agent action count it came after (``rng_sets``', ``card_sets``' and ``cut_sets``' entries; at
        one count the RNG sets first, then the cards', then the cut's arming: the three touch
        different fields)."""
        order = {"rng": 0, "card": 1, "cut": 2}
        return sorted([("rng", *r) for r in self.rng_sets] + [("card", *c) for c in self.card_sets]
                      + [("cut", *c) for c in self.cut_sets], key=lambda e: (e[1], order[e[0]]))

    def rebuild_env(self, overrides: list[tuple[int, int]]) -> EnvEpisode:
        """A new env of this seed and config, at the adopted state if there is one (``base``), with the
        unseeded ``overrides`` (`EnvEpisode.set_unseeded_overrides`) set from its start, then this env's actions
        (those since the base) replayed with every
        `set_rng`, `set_card_cost` and tail cut at the point it was taken (`sets`): exactly the
        episode a game that drew those values and cut those fight ends would have given the same
        actions (each override changes only its own draw). The inputs
        the replica has applied must come out the same (a ``RuntimeError`` otherwise; an action
        the rebuilt env refuses raises too, and so does a tail cut whose action ended no fight with
        its queue still busy). Changes nothing here: `use_env` adopts it."""
        env = self._replay(overrides)
        applied = self.replica.step
        if env.inputs()[:applied] != self.env.inputs()[:applied]:
            raise RuntimeError(f"the rebuilt env's first {applied} inputs differ from the env's")
        return env

    def _replay(self, overrides: list[tuple[int, int]]) -> EnvEpisode:
        """`rebuild_env`'s env before its check against the replica: this seed and config, the base, ``overrides``, the
        actions since the base with every set where it was taken."""
        env = EnvEpisode(self.cfg, self.seed_u64)
        if self.base is not None:
            env.adopt(*self.base)  # the episode starts at the adopted state (module docs)
        env.set_unseeded_overrides(overrides)
        apply = {"rng": env.set_rng, "card": env.set_card_cost, "cut": env.set_tail_cut}
        sets = iter(self.sets())
        nxt = next(sets, None)
        for j, a in enumerate(self.actions + [None]):
            armed = False
            while nxt is not None and nxt[1] == j:
                apply[nxt[0]](*nxt[2:])
                armed = armed or nxt[0] == "cut"
                nxt = next(sets, None)
            if a is None:
                break
            if env.done:
                raise RuntimeError(f"the rebuilt env ended after {j} of {len(self.actions)} actions")
            if j in self.unmasked:
                env.step(a, *self.unmasked[j])
            else:
                env.step(a)
            if armed and env.tail_cut() != {"left": None, "cut": True}:
                raise RuntimeError(f"the rebuilt env's action {j} did not end a fight under its tail cut")
        return env

    def take_back(self) -> None:
        """The last action undone: one of the network's own of whose inputs the replica has applied none, which never reached the real game (the
        player moved first). The env stands at the replica's decision again. Raises, and changes nothing, where it cannot be."""
        if not self.actions:
            raise RuntimeError("no action since the last adoption")
        action = self.actions.pop()
        how = self.unmasked.pop(len(self.actions), None)
        try:
            env = self._replay(self.unseeded_overrides)
            if env.inputs() != self.env.inputs()[: self.replica.step]:
                raise RuntimeError(f"without action {action} the env's inputs are not the replica's {self.replica.step}")
        except BaseException:
            if how is not None:
                self.unmasked[len(self.actions)] = how
            self.actions.append(action)
            raise
        self.use_env(env, self.unseeded_overrides)

    def use_env(self, env: EnvEpisode, overrides: list[tuple[int, int]]) -> None:
        """Adopts ``env`` (`rebuild_env`'s, under ``overrides``): its inputs past the replica's
        are then `take_inputs`'s, and the observation is its decision's."""
        self.env = env
        self.unseeded_overrides = list(overrides)
        self.taken = self.replica.step
        if not env.done:
            self._look()
        self.rebuilds += 1

    def env_rng(self) -> dict:
        """The env's game's 13 RNG streams, ``{java name: (s0, s1, counter)}``."""
        return self.env.rng()

    def replica_state(self) -> dict:
        return json.loads(self.replica.state_json())


def heart_killed(state: dict) -> bool:
    """Whether a run's VICTORY state (canonical) is the Heart's death: the TrueVictoryRoom (TheEnding,
    act 4), not Act 3's VictoryRoom."""
    return state["room"]["class"].rsplit(".", 1)[-1] == "TrueVictoryRoom"


def simulate(seed: int, ascension: int, choose, env_base: dict | None = None, stop: str = "act_end",
             final_act: bool = False, free_kill: bool | None = None) -> dict:
    """The simulator's prediction for a seed: the env alone plays the run with ``choose(shadow)
    -> action`` to its end (``stop``, ``final_act``: module docs). Returns the terminal (``DEATH``,
    ``ACT_END``, a run's ``VICTORY``, or ``TRUNCATED``), the agent decisions, the engine inputs, and
    the floor and HP at the end (from the replica), and for a run (``stop`` ``"none"``) the act and,
    under the final act, whether the Heart died (``heart_killed``). ``free_kill``: `env_config`'s."""
    sh = Shadow(seed, ascension, env_base, stop, final_act, free_kill)
    while not sh.done:
        sh.step(sh.choose(choose))
    for x in sh.take_inputs():
        sh.replica.act(x)
    st = sh.replica_state()
    out = {
        # A cap or the stall rule ends the env's episode while the game goes on.
        "terminal": "TRUNCATED" if sh.truncated or sh.terminal is None else sh.terminal,
        "decisions": len(sh.actions),
        "inputs": len(sh.inputs),
        "floor": st["run"]["floor"],
        "hp": st["player"]["hp"],
    }
    if stop != "act_end":
        out["act"] = st["run"]["act"]
        if final_act:
            out["heart_killed"] = out["terminal"] == "VICTORY" and heart_killed(st)
    return out
