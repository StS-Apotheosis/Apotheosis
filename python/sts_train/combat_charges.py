"""Charging a fight's persistent changes at the action (``ppo.py --combat-charges``; "reward fix II", the user's design of
2026-10-19: docs/research/2026-10-19-persistent-charges-design.md; notes/design.md "Charging a fight's persistent changes at
the action (2026-10-19)"). Stage 1 the potions; stage 2 the gold and the max HP, **in hallway fights only** (the user's rule
of 2026-10-19).

**Why.** Under ``--chains semi --combat-exit const_diff`` a fight's change to the persistent state is priced only at its
exit, by ``C + W(y') - W(y°)`` (`sts_train.combat_exit`). The combat observation shows the potions held now, not those held
at the fight's start, so V cannot see the sunk part of its target (a potion drunk two turns ago is noise in V's target
there), and the combat search's 1-turn lines price a drink at about zero (V at the leaf does not carry that potion's
charge). Likewise the gold a thief escaped with (it is gone from the screen) and the max HP Feed gave.

**The items** (``--combat-charges`` takes a comma list of `CHARGE_ITEMS`; each must be among ``--combat-exit-reset``, or
the exit's residual would charge it again):

- ``potions``: the potion ids ``P`` (a use, a discard, a Fairy in a Bottle used up, an Entropic Brew's fills, a potion
  gained), a state read from the row;
- ``gold``: ``D_gold``, the fight's **permanent** gold change, from the step's events (schema 1.24, the env's ``"sts":
  {"gold_escrow": true}``, which the item requires): each step adds ``-escrow_lost - room_gold_x100 / 100 +
  combat_gold_gained``. A thief's steal is not a change (the gold is in its escrow, ``monsters.stolen_gold``), nor is a
  thief's death (its STOLEN_GOLD reward returns the escrow); an escape (``escrow_lost``) is, a Hand of Greed kill and
  Ceramic Fish's 9 (``combat_gold_gained``) are, and so is a forfeited room reward (``room_gold_lost``, at its expected
  gold). In practice the room's forfeit and a Smoke Bomb's land on the step that ends the fight (every monster gone, or
  the player gone), which the exit term prices: a hallway's in-fight gold changes are a thief escaping while another
  monster lives, Hand of Greed's non-final kills and Ceramic Fish (and, under Ectoplasm, a theft itself);
- ``max_hp``: ``D_max_hp``, the max HP at the row minus the max HP at the fight's first decision (Feed, Fruit Juice,
  Darkstone Periapt on an implanted curse), a state read from the row. HP itself is not in D (the combat chain's HP
  term prices it).

``deck`` is **exit-only** (refused here, `parse_items`): the env reports the fight's master-deck changes only as counts
(``events.cards_added``/``cards_removed``/``cards_upgraded``: Writhing Mass's Parasite, Lesson Learned's upgrade), not
which card, and Ritual Dagger's growth (the master card's ``misc``) not at all; the combat observation shows the piles, not
the master deck. So x0's deck rows cannot be edited to the fight's deck, and the exit term's ``deck`` reset keeps pricing
it (`DECK_REFUSAL` says what an env event would need).

**The room rule (the user, 2026-10-19): charges in hallway fights only.** The x0 price ``W(x0 (+) D) - W(x0 (+) D_start)``
includes the item's value in the current fight (a potion's option value there), so the search would overcharge a drink by
it, most at elites and bosses; the exit's true-up keeps every fight's total right, so the charges are shaping only. So a
fight is **charged** (``active``) only when its first decision's ``scalars.room_kind`` is MONSTER (a MonsterRoom: a map
``M`` node or a ``?`` that rolled a fight; ``room_kind`` is the current room's class at every decision, combat included):
elites (the burning elite too: its room is ELITE), bosses (an A20 double boss's second fight, the Heart), event fights
(EVENT) keep today's exit-only pricing: no charge, nothing to pay back. **The room is the fight's first decision's and
holds for the whole segment** (the consecutive combat rows): a fight that runs straight into another without a decision
out of combat between them (a Smoke Bomb's escape through a forced map edge into the next room's fight) follows its first
fight's room, as the exit snapshot's x0 does. An episode that starts in a fight has no x0: never charged, whatever its room.

**The rule** (potential-based inside a hallway fight; the fight's total is today's exactly). ``x0`` is the exit term's
snapshot row, **the last macro row before the fight** (``scalars.turn == 0`` and a kind of `search.MACRO_KINDS`, the row
`combat_exit.ExitSnapshots` takes its fields from; W's domain under both ``--macro-x0-node`` settings), here kept whole (every
table the agent reads). ``x0 (+) D`` is x0 edited to the fight's state ``D`` (`CombatCharges.edit`: the potion table to
``P``, the gold scalar to ``g_start + D_gold``, the max HP to ``max_hp_start + D_max_hp``; module docs "x0's edit"), W the
rollout's macro critic (``stack="macro"``, no gradient), and

    Phi(D) = W(x0 (+) D) - W(x0 (+) D_start)

with ``D_start`` the fight's state at its first decision (``P_start`` its potions, ``g_start`` its gold scalar, its max HP:
equal to x0's own unless the macro row's action changed them, Maw Bank's 12 or a potion claimed on a reward screen just
before a forced path into the fight; the exit term's blind spot, which stays the exit term's). Then, per env and charged
fight:

- **a combat step whose D changes** (row ``t`` and row ``t + 1`` in the same fight, the episode going on) pays
  ``Phi(D_{t+1}) - Phi(D_t)`` in the combat chain's reward at that step, **item by item** in `CHARGE_ITEMS`' order
  (potions, gold, max HP: ``W`` of D with the potions moved, then the gold, then the max HP; one row per item moved, so a
  Fruit Juice's step pays the potion's removal and the 5 max HP apart; the pieces telescope to the step's whole change).
  ``charged``, the fight's charges paid so far, is the potential as paid (the passes' float noise included);
- **the exit** (a leave step: row ``t + 1`` out of combat, the episode going on) pays ``[C + W(y') - W(y°)] - charged``: a
  change on the leaving step itself (a potion that kills, the last thief's escape, a Smoke Bomb) is not charged apart, the
  exit term prices it;
- **a fight's end without a bootstrap** (a death, the Heart's VICTORY, a keyless Act 3 kill, a cap: under the default
  ``--caps-lose 1`` a cap is a death; under ``--caps-lose 0 --cap-terminal 1`` a cap's cut is an end without a bootstrap; a
  cut with no final row) pays ``-charged``: the potential returns to 0, so a fight that ends the episode pays for its changes
  what it pays today (nothing). **The decided rule** (the user, 2026-10-19): a potion has no value after the run ends, so a
  drink's expected cost is its price times the chance of surviving the fight. A truncated step bootstrapped by V of its
  final row pays nothing more (V carries the rest): under ``--caps-lose 1`` only the engine's cuts (an UNIMPLEMENTED
  truncation's blank row, bootstrapped by V of the decision left; an ENGINE_ERROR's copied row), under ``--caps-lose 0
  --cap-terminal 0`` a cap's cut too; one whose final row is out of combat (the fight won on the cut step) takes the exit's
  rule. **A truncated step's own change is not charged** (its final row is not in the ring; about never);
- **no snapshot** (an episode that starts inside a fight: a row start): no charges, the exit term is exactly C as today;
  counted (``chains/charges_no_snapshot``).
- **after each network update** the open fights' potentials are re-based (`rebase`: ``W(x0 (+) D)`` and the price tables
  passed again with the new network, one pass per update), so the next charge prices the change with one network and W's
  drift between updates never lands on an action; ``charged`` (what the fight paid) is kept, so the identity below holds
  across updates. Under ``ppo.py --w-judge start`` (`w_judge`) there is none: ``w_fn`` is the frozen judge, which never moves.

Over a fight: the charges telescope to ``charged`` at the end, and the end pays the exit term (or 0) minus that, so **the
charges plus the end's payment equal today's exit term (or 0)** up to float addition: that is the identity the tests check,
and a fight outside a hallway pays exactly today's rewards. V's target at a hallway fight's row ``t`` becomes ``C + [W(y') -
W(y°) - Phi(D_T)] + (the charges still to come)``: the bracket, the **exit residual** (``chains/charges_exit_residual_*``),
is the price of the fight's other changes (the deck under ``--combat-exit-reset``, the room's gold reward the env claims
before y') and the items' price at y' against at x0, but no longer the changes already paid. W is not trained on the charges
(they live in the combat chain only). **V's targets carry the charges**, so ``value/ev`` and the in-run
``eval/value/combat_*`` are not comparable between a run with the flag and one without.

**The passes.** All on the host but the W passes, which run under ``no_grad`` with the rollout's network (``w_fn``: the
trainer's ``policy(obs, stack="macro")[1]``, the search's agent alike), batched over the envs of a step, after the env
step that made the change (`observe`), as `combat_exit.w_circ`'s run after the window: a step whose rows need none runs
none. Without the price table a charged fight runs a pass only at a change (``x0 (+) D_prev`` once, then a row per item
moved). With the **price table** (``table``: the search reads it) every charged fight's first decision runs its table's
rows, and every change the new table's: ``x0 (+) D`` itself (at the first decision; after a change its last piece), each
held slot's removal (``potions``), ``D`` with the gold moved by `GOLD_REF` (``gold``; ``-GOLD_REF`` near the encoder's 999
cap) and ``D`` with the max HP raised by `MAX_HP_REF` (``max_hp``). **The gold and max-HP rows only where the fight can
reach a change** (``reach_gold``, ``reach_max_hp``, from the first decision's row and each change's, never dropped within the
fight): gold where a thief is among the monsters (`GOLD_MONSTERS`: its escape), Hand of Greed is in the piles or Ceramic
Fish is held; max HP where Feed is in the piles, a Fruit Juice is held or Darkstone Periapt is; elsewhere the per-unit price
is 0, exact for the lines that cannot reach a change (a card a line generates, a Hand of Greed from a Jack of All Trades,
prices 0 in-line; the trainer's charges stay exact). A fight with no potion held and no reachable gold or max-HP change has
no table (no row at all). A change whose potion piece is a single removal of slot ``i`` takes the table's ``W(x0 (+) (D -
i))`` itself (no row): the trainer's charge for one use is then exactly the search's in-line price of that use. One host
sync per step that passed.

**The search's in-line charge** (`search.Lookahead`'s module docs "The combat charges"): a combat line's step pays the
change of its line's charge ``chg``, priced from its root's table (`state`): ``sum_i price[i]`` over the root's held slots
``i`` whose potion is gone or replaced, plus ``price_gold * D_gold_line`` (the line's own gold events since the root, in
gold) plus ``price_max_hp * (max_hp_line - max_hp_root)``. **The gold and max-HP prices are linear per unit** (one W row
each per table: ``(W(x0 (+) (D + ref)) - W(x0 (+) D)) / ref``), and two changes in one line sum their prices: both
approximate, where the training reward is exact (a W row per item at each real change). A potion gained in a line is
priced 0 there (the table has removal prices alone): an Entropic Brew's fills are underpriced. A step that ends the fight
pays ``-(charged_root + chg_parent)``, so over a line that ends the fight the in-line charges cancel: the in-line charge
moves only the lines whose leaf is V.

**x0's edit** (`CombatCharges.edit`; mirrors `combat_exit.ExitSnapshots.ycirc`'s potion, gold and max-HP edits in the other
direction): per slot whose id differs from x0's, the row is emptied (``slot_exists`` kept, every other column 0) and the
slot's potion verbs' mask bits (its seven USE_POTION bits, its DISCARD_POTION bit) cleared; a slot that holds a potion x0
did not (a gain, or a slot refilled) gets the env's out-of-combat encoding of it: ``slot_exists`` 1, ``potion_id``,
``target_required`` and ``potency`` from the combat row it came from (the definition's and ``getPotency()``: the same in and
out of combat), ``can_use_now`` and the untargeted USE bit 1 for the potions usable out of combat when untargeted
(`OOC_USABLE`: Blood Potion, Fruit Juice, Entropic Brew; `potions::can_use_out_of_combat_too`), ``can_discard`` and the
DISCARD bit 1 (outside We Meet Again, which no fight follows). Then, where a slot changed, each REWARD option row of the
potion reward type is re-judged as `ycirc` does (``enabled`` := a free slot or Sozu, its CHOOSE_OPTION bit := ``enabled !=
0 & kind != 0``); a shop's potion rows are not (as `ycirc`). **Under the env's discard rule** (``"sts":
{"discard_only_for_waiting_potion": true}``, on by default since 2026-11-02; the tracker's ``discard_rule``, set by its owner from the env
config; `combat_exit.WaitingPotionRule`, as `ycirc`) every slot's DISCARD bit and ``can_discard`` of a changed row are then
recomputed by the rule on the edited tables (the edited gold included): a slot emptied leaves the belt with room, so no
discard; a belt filled with a potion waiting on x0's screen, every held slot. The gold: ``scalars.gold`` := ``g_start + D_gold`` rounded to
the gold (half up: an expected 18.91 is 19), at least 0 (W's encoder reads no negative gold; the reward rows' gold items
are claimed by the env before any macro row shows them, so only the scalar). **A known approximation of the price:** where
x0 is a SHOP or an EVENT row (3.3% and 7.1% of hallway fights' starts in the review's probe, 2026-10-19: a purchase or an
event's choice that leads straight into the fight), only the scalar moves: the rows the gold gates there (a shop's items'
``enabled`` and mask bits, an event's gold-gated options) and the ``bags`` table stay x0's, so ``W(x0 (+) D)`` prices the
gold as if the screen did not read it. Shaping only: the exit's true-up keeps the fight's total (the identity) unaffected.
The max HP: ``scalars.max_hp`` := the fight's, ``scalars.hp`` := ``min(x0's hp, max_hp)`` (as `ycirc`). The tests check the
edit against the env's own rows.

**Telemetry** (``shadow``, the trainer's): per room kind (`ROOMS`, the fight's first decision's) and item, the fights, the
exits' x0 price and their exit residual ``W(y') - W(y°) - x0 price``: the gap between the x0 price and the exit's, which the
user's rule left out of the reward outside hallways. In a hallway the x0 price is what the fight was charged; **outside a
hallway it is computed at the exit and never paid** (the "shadow": at a leave step of a fight with an x0 whose D moved, one
row for ``x0 (+) D_start`` and one per item moved, item by item as a charge; ``xprice_hist``, ``room_hist``). Informational.

Numpy only at import (torch is imported by the pass), so the module imports anywhere.
"""

from __future__ import annotations

import numpy as np

# `ppo.py --combat-charges`'s items, in the order a step's change is charged (module docs).
CHARGE_ITEMS = ("potions", "gold", "max_hp")
# The exit term's items that are not charged at the action (module docs: the env does not say which card).
EXIT_ONLY_ITEMS = ("deck",)
DECK_REFUSAL = (
    "--combat-charges deck: the env reports a fight's master-deck changes only as counts (events cards_added, cards_removed, "
    "cards_upgraded: Writhing Mass's Parasite, Lesson Learned's upgrade), not which card, and Ritual Dagger's growth (its "
    "misc) not at all, while the combat observation shows the piles, not the master deck: x0's deck rows cannot be edited to "
    "the fight's deck. deck stays exit-only (the exit term's --combat-exit-reset deck prices it). Charging it needs an env "
    "event per change naming the card (its id, upgrades, misc and bottled flag, added, removed or upgraded from what)")
# The potions usable out of combat (their Java ids, the vocabulary's names): `canUse()` true outside combat when untargeted.
OOC_USABLE = ("BloodPotion", "Fruit Juice", "EntropicBrew")
# The room kinds of the telemetry, by the fight's first decision's `scalars.room_kind` (`room_symbol` codes); another room
# counts in none. Charged: the hallway alone (module docs "The room rule").
ROOMS = ("hallway", "elite", "boss", "event")
ROOM_SYMBOLS = ("MONSTER", "ELITE", "BOSS", "EVENT")
# The price table's reference changes (module docs "The passes"): Hand of Greed's gold, Feed's max HP.
GOLD_REF = 20
MAX_HP_REF = 3
GOLD_CAP = 999  # the encoder's top gold (spec_data's class G): a reference above it would read as less
# What a fight's row must show for its table to price a gold or max-HP change (module docs "The passes"; the vocabularies'
# names): a thief (its escape: Looter, Mugger), Hand of Greed in the piles, Ceramic Fish (its 9 at an implanted card); Feed
# in the piles, a Fruit Juice held, Darkstone Periapt (its 6 at an implanted curse).
GOLD_MONSTERS = ("Looter", "Mugger")
GOLD_CARDS = ("HandOfGreed",)
GOLD_RELICS = ("CeramicFish",)
MAX_HP_CARDS = ("Feed",)
MAX_HP_POTIONS = ("Fruit Juice",)
MAX_HP_RELICS = ("Darkstone Periapt",)
# `ppo.py --combat-charges`'s TensorBoard sums (`ppo.charge_sums`, `ppo.chain_scalars`): stage 1's 13, then per item the
# changes charged and their sum, then per room the fights, the priced exits, their x0 price and residual sums, and per item
# the priced exits that moved it and its price's sum.
ROOM_SUMS = 4 + 2 * len(CHARGE_ITEMS)
CHARGE_SUMS = 13 + 2 * len(CHARGE_ITEMS) + len(ROOMS) * ROOM_SUMS


def parse_items(spec) -> tuple[str, ...]:
    """The items of ``--combat-charges`` (a comma list or a sequence of names; empty: off), validated against
    `CHARGE_ITEMS` and put in their order; a name twice is one. ``deck`` is refused (`DECK_REFUSAL`). Raises ValueError."""
    if spec is None:
        return ()
    names = [s.strip() for s in spec.split(",")] if isinstance(spec, str) else [str(s).strip() for s in spec]
    names = [s for s in names if s]
    if "deck" in names:
        raise ValueError(DECK_REFUSAL)
    bad = [s for s in names if s not in CHARGE_ITEMS]
    if bad:
        raise ValueError(f"--combat-charges: unknown item(s) {bad}: the items are {', '.join(CHARGE_ITEMS)} (empty: off; "
                         f"{', '.join(EXIT_ONLY_ITEMS)} stays exit-only)")
    return tuple(s for s in CHARGE_ITEMS if s in names)


def check_settings(spec, chains: str, combat_exit: str, reset_items) -> tuple[str, ...]:
    """Refuses a ``--combat-charges`` the trainer and the search do not define (raises ValueError) and returns its items:
    any item needs ``--chains semi`` and ``--combat-exit const_diff`` (the exit pays the term minus the charges), and every
    item charged must be one the exit term resets (``reset_items``: `combat_exit.parse_reset`'s), or the exit's residual
    would charge it a second time. The env's side (``gold``'s events) is `check_env`'s."""
    items = parse_items(spec)
    if not items:
        return items
    if chains != "semi":
        raise ValueError(f"--combat-charges {','.join(items)} charges the combat chain with the macro critic W: it needs --chains semi, "
                         f"not {chains}")
    if combat_exit == "const":
        raise ValueError(f"--combat-charges {','.join(items)} re-times the exit term's W difference W(y') - W(y°), which "
                         "--combat-exit const removes (the exit pays the constant C alone): the two are refused together; use "
                         "--combat-exit const_diff with the charges, or --combat-charges '' with const")
    if combat_exit != "const_diff":
        raise ValueError(f"--combat-charges {','.join(items)} moves part of the exit term C + W(y') - W(y°) to the actions: it needs "
                         f"--combat-exit const_diff, not {combat_exit}")
    missing = [s for s in items if s not in tuple(reset_items)]
    if missing:
        raise ValueError(f"--combat-charges charges {missing}, which --combat-exit-reset ({','.join(reset_items)}) does not reset: an "
                         "item charged at the action must be reset in y°, or the exit would charge it again")
    return items


def gold_events_on(config: dict | None) -> bool:
    """Whether env config ``config`` writes the fight's permanent gold events (``"sts": {"gold_escrow": true}``, schema
    1.24)."""
    return bool(config) and config.get("game", "sts") == "sts" and bool((config.get("sts") or {}).get("gold_escrow"))


def check_env(items, config: dict | None, flag: str) -> None:
    """Refuses (ValueError naming ``flag``, the config's argument) charging ``gold`` on an env config without the gold
    events: the item reads ``events.escrow_lost``, ``room_gold_x100`` and ``combat_gold_gained``, which only ``"sts":
    {"gold_escrow": true}`` writes (0 otherwise: every gold change would read as none)."""
    if "gold" in tuple(items) and not gold_events_on(config):
        raise ValueError(f"--combat-charges gold reads the fight's gold events (schema 1.24), which the env writes only with "
                         f"\"sts\": {{\"gold_escrow\": true}}: {flag} lacks it")


def gold_of(base: np.ndarray, cents: np.ndarray) -> np.ndarray:
    """The gold scalar of ``base`` gold plus ``cents`` centigold (int64 arrays), rounded half up to the gold, at least 0
    (module docs "x0's edit")."""
    return np.maximum(np.asarray(base, dtype=np.int64) + np.floor_divide(np.asarray(cents, dtype=np.int64) + 50, 100), 0)


class CombatCharges:
    """The per-env tracker of the combat charges (module docs) for ``n`` envs of ``schema`` and ``items``: x0 per env (every
    table of ``names``), the open fight's state (its room, whether it has an x0, ``tracked``, and whether it is charged,
    ``active``: a hallway's; its potions, D_gold in centigold, max HP, and their values at its first decision), its charges
    so far (``charged``; per item ``item_charged``), W at its state (``w_ref``) and, with ``table``, the price table
    (``price [n, slots]``, float32, 0 at a slot without a potion or outside a charged fight; ``table_w`` the rows' W;
    ``price_gold`` and ``price_max_hp`` per unit). ``w_fn(obs) -> [B]``: W of a batch of rows (device tensors of ``names``;
    torch, under ``no_grad`` here). ``history`` T > 0 keeps per rollout step ``t`` (`observe`'s ``step``) the charge paid
    there (``charge_hist [T, n]``), the potential at its row (``phi_hist [T, n]``: what an end of the fight at step ``t``
    subtracts), the room of the fight at its row (``room_hist [T, n]`` int8, an index of `ROOMS`, ``len(ROOMS)`` another
    room, -1 none with an x0) and its x0 price per item (``xprice_hist [T, n, items]``: a hallway's charges so far; with
    ``shadow``, at the leave step of another room's fight, the price it was not charged). ``macro_kinds``: the macro
    decision kinds' names (None: `search.MACRO_KINDS`, imported then)."""

    def __init__(self, schema, n: int, items=("potions",), names=None, w_fn=None, history: int = 0, table: bool = False,
                 device=None, macro_kinds=None, shadow: bool = False, discard_rule: bool = False):
        import sts_env
        from sts_env import layout as L

        from .combat_exit import WaitingPotionRule

        if macro_kinds is None:
            from .search import MACRO_KINDS as macro_kinds
        self.items = parse_items(items)
        if not self.items:
            raise ValueError("CombatCharges needs an item to charge")
        # The env's discard rule (module docs "x0's edit"): the edited rows' DISCARD bits recomputed by it.
        self.discard_rule = bool(discard_rule)
        self.rule = WaitingPotionRule(schema) if self.discard_rule else None
        self.pot_on, self.gold_on, self.mh_on = ("potions" in self.items), ("gold" in self.items), ("max_hp" in self.items)
        self.n, self.w_fn, self.device, self.table = int(n), w_fn, device, bool(table)
        self.shadow = bool(shadow) and bool(history)
        kinds = schema.enums["decision_kind"]
        self.macro_kind = np.zeros(len(kinds), dtype=bool)
        self.macro_kind[[kinds.index(k) for k in macro_kinds if k in kinds]] = True
        self.names = list(dict.fromkeys(list(names) if names is not None else ["potions", "mask", "options", "relics", "scalars"]))
        for t in ("potions", "mask", "options", "relics", "scalars"):  # the edit's tables (the agent reads them all)
            if t not in self.names:
                self.names.append(t)
        sc = lambda c: schema.col("scalars", c)  # noqa: E731
        self.c_turn, self.c_kind, self.c_room = sc("turn"), sc("decision_kind"), sc("room_kind")
        self.c_gold, self.c_hp, self.c_max_hp = sc("gold"), sc("hp"), sc("max_hp")
        pc = lambda c: schema.col("potions", c)  # noqa: E731
        self.c_exists, self.c_pid, self.c_use, self.c_treq, self.c_disc, self.c_pot = (
            pc(c) for c in ("slot_exists", "potion_id", "can_use_now", "target_required", "can_discard", "potency"))
        self.c_okind, self.c_content, self.c_enabled = (schema.col("options", c) for c in ("kind", "content_id", "enabled"))
        self.c_relic = schema.col("relics", "relic_id")
        if self.gold_on:
            self.c_escrow, self.c_room_x100, self.c_gained = (
                schema.col("events", c) for c in ("escrow_lost", "room_gold_x100", "combat_gold_gained"))
        # The room of a fight: its `room_kind` code -> an index of ROOMS (len(ROOMS): another); the hallway's code.
        sym = schema.enums["room_symbol"]
        self.room_of = np.full(max(len(sym), 1) + 1, len(ROOMS), dtype=np.int8)
        for i, s in enumerate(ROOM_SYMBOLS):
            self.room_of[sym.index(s)] = i
        self.hallway = ROOMS.index("hallway")
        self.o_reward = schema.code("option_kind", "REWARD")
        vocab = sts_env.vocab_names()
        self.rt_potion = vocab["reward_type"].index("POTION") + 1  # a REWARD row's content_id: the type's code + 1
        self.sozu = vocab["relic"].index("Sozu") + 1  # relics.relic_id: the id + 1
        pots = vocab["potion"]
        self.ooc_usable = np.zeros(len(pots) + 2, dtype=bool)  # by potion_id (the id + 1; 0 empty)
        for name in OOC_USABLE:
            self.ooc_usable[pots.index(name) + 1] = True
        # The table's reach (module docs "The passes"): what can move a hallway fight's gold or max HP (ids + 1, as written).
        self.c_mid = schema.col("monsters", "monster_id")
        self.c_card, self.c_loc = schema.col("cards", "card_id"), schema.col("cards", "loc")
        self.loc_piles = np.array([schema.code("loc", c) for c in ("HAND", "DRAW", "DISCARD", "EXHAUST", "LIMBO", "SET_ASIDE", "SELECTED")])
        self.gold_monsters = np.array([vocab["monster"].index(m) + 1 for m in GOLD_MONSTERS])
        self.gold_cards = np.array([vocab["card"].index(c) + 1 for c in GOLD_CARDS])
        self.gold_relics = np.array([vocab["relic"].index(r) + 1 for r in GOLD_RELICS])
        self.mh_cards = np.array([vocab["card"].index(c) + 1 for c in MAX_HP_CARDS])
        self.mh_potions = np.array([pots.index(q) + 1 for q in MAX_HP_POTIONS])
        self.mh_relics = np.array([vocab["relic"].index(r) + 1 for r in MAX_HP_RELICS])
        self.S, self.C = schema["potions"].shape
        self.use0, self.disc0, self.tps = L.USE_POTION_BASE, L.DISCARD_POTION_BASE, L.TARGETS_PER_SOURCE
        self.opt = slice(L.CHOOSE_OPTION_BASE, L.CHOOSE_OPTION_BASE + L.OPTION_ROWS)
        self.x0 = {t: np.zeros((self.n, *schema[t].shape), dtype=np.dtype(schema[t].dtype)) for t in self.names}
        self.has_x0 = np.zeros(self.n, dtype=bool)
        self.in_fight = np.zeros(self.n, dtype=bool)
        self.tracked = np.zeros(self.n, dtype=bool)  # the open fight has an x0: its D is followed
        self.active = np.zeros(self.n, dtype=bool)  # ... and it is a hallway's: it is charged
        self.room = np.full(self.n, -1, dtype=np.int8)
        pdt = np.dtype(schema["potions"].dtype)
        self.pot = np.zeros((self.n, self.S), dtype=pdt)  # the fight's potion ids as last observed (= the current row's)
        self.pot_rows = np.zeros((self.n, self.S, self.C), dtype=pdt)  # the rows they came from (a gained potion's encoding)
        self.pot0 = np.zeros((self.n, self.S), dtype=pdt)  # at the fight's first decision
        self.pot0_rows = np.zeros((self.n, self.S, self.C), dtype=pdt)
        self.g0 = np.zeros(self.n, dtype=np.int64)  # the gold scalar at the fight's first decision
        self.dg = np.zeros(self.n, dtype=np.int64)  # D_gold so far, centigold
        self.mh0 = np.zeros(self.n, dtype=np.int64)  # the max HP at the fight's first decision
        self.mh = np.zeros(self.n, dtype=np.int64)  # ... as last observed
        self.charged = np.zeros(self.n, dtype=np.float32)
        self.item_charged = np.zeros((self.n, len(CHARGE_ITEMS)), dtype=np.float32)
        self.w_ref = np.full(self.n, np.nan, dtype=np.float32)  # W(x0 (+) D); NaN: not passed yet
        self.price = np.zeros((self.n, self.S), dtype=np.float32)
        self.table_w = np.full((self.n, self.S), np.nan, dtype=np.float32)
        self.price_gold = np.zeros(self.n, dtype=np.float32)  # per gold
        self.price_max_hp = np.zeros(self.n, dtype=np.float32)  # per max HP
        self.reach_gold = np.zeros(self.n, dtype=bool)  # the open fight can move its gold (its table prices it)
        self.reach_max_hp = np.zeros(self.n, dtype=bool)  # ... its max HP
        T = int(history)
        self.charge_hist = np.zeros((T, self.n), dtype=np.float32) if T else None
        self.phi_hist = np.zeros((T, self.n), dtype=np.float32) if T else None
        self.room_hist = np.full((T, self.n), -1, dtype=np.int8) if T else None
        self.xprice_hist = np.zeros((T, self.n, len(CHARGE_ITEMS)), dtype=np.float32) if T else None
        self.stats = self._zero_stats()

    @staticmethod
    def _zero_stats() -> dict[str, float]:
        out = {"fights": 0.0, "no_snapshot": 0.0, "changes": 0.0, "pass_rows": 0.0, "passes": 0.0, "reused": 0.0, "rebases": 0.0,
               "shadow_rows": 0.0}
        out |= {f"changes_{it}": 0.0 for it in CHARGE_ITEMS} | {f"sum_{it}": 0.0 for it in CHARGE_ITEMS}
        out |= {f"fights_{r}": 0.0 for r in ROOMS}
        return out

    def take_stats(self) -> dict[str, float]:
        """The counts since the last call (fights started with an x0 or not and per room, the changes charged and per item
        their count and sum, the W pass rows and passes, the shadow's rows among them, the changes whose W the table held,
        the re-bases), reset."""
        out, self.stats = self.stats, self._zero_stats()
        return out

    def reset(self) -> None:
        """Every env without an x0 or a fight (an env's reset: `observe` takes what follows)."""
        self.has_x0[:] = False
        self._end(np.ones(self.n, dtype=bool))

    def _end(self, m: np.ndarray) -> None:
        """The fights of envs ``m`` are over (or none was open): no potential, no table."""
        self.in_fight[m] = self.tracked[m] = self.active[m] = False
        self.room[m] = -1
        self.charged[m] = 0.0
        self.item_charged[m] = 0.0
        self.dg[m] = 0
        self.w_ref[m] = np.nan
        self.reach_gold[m] = self.reach_max_hp[m] = False
        self._clear_table(m)

    def _clear_table(self, m) -> None:
        self.price[m] = 0.0
        self.table_w[m] = np.nan
        self.price_gold[m] = 0.0
        self.price_max_hp[m] = 0.0

    def _wants_table(self) -> np.ndarray:
        """Per env, whether its charged fight has a price table: a potion held (``potions``), or a gold or max-HP change it
        can reach (``reach_gold``, ``reach_max_hp``: `_reach`)."""
        want = np.zeros(self.n, dtype=bool)
        if self.pot_on:
            want |= (self.pot != 0).any(1)
        if self.gold_on:
            want |= self.reach_gold
        if self.mh_on:
            want |= self.reach_max_hp
        return want & self.active & self.in_fight

    def _reach(self, ring: dict[str, np.ndarray], slot: int, envs: np.ndarray) -> None:
        """Adds to ``reach_gold`` and ``reach_max_hp`` of ``envs`` what their row ``slot`` shows can move the fight's gold
        (`GOLD_MONSTERS` among the monsters, `GOLD_CARDS` in the piles, `GOLD_RELICS` held) or max HP (`MAX_HP_CARDS` in the
        piles, `MAX_HP_POTIONS` held, `MAX_HP_RELICS` held): the table's gold and max-HP rows (module docs "The passes")."""
        if not (self.table and (self.gold_on or self.mh_on)) or not len(envs):
            return
        cards = ring["cards"][slot][envs]
        pile = np.isin(cards[..., self.c_loc], self.loc_piles)
        ids = np.where(pile, cards[..., self.c_card], 0)
        rel = ring["relics"][slot][envs][..., self.c_relic]
        if self.gold_on:
            mon = ring["monsters"][slot][envs][..., self.c_mid]
            self.reach_gold[envs] |= (np.isin(mon, self.gold_monsters).any(1) | np.isin(ids, self.gold_cards).any(1)
                                      | np.isin(rel, self.gold_relics).any(1))
        if self.mh_on:
            pot = ring["potions"][slot][envs][..., self.c_pid]
            self.reach_max_hp[envs] |= (np.isin(ids, self.mh_cards).any(1) | np.isin(pot, self.mh_potions).any(1)
                                        | np.isin(rel, self.mh_relics).any(1))

    def rebase(self) -> None:
        """After a network update (module docs): the open charged fights' ``W(x0 (+) D)`` and, with the table, their price
        tables passed again with the new network (one pass over the fights with a table; the others' ``w_ref`` dropped, so
        their next change passes its base). ``charged`` stays what the fights paid."""
        open_ = self.in_fight & self.active
        self.w_ref[open_] = np.nan
        self._clear_table(open_)
        self.stats["rebases"] += 1.0
        if not self.table:
            return
        envs = np.flatnonzero(self._wants_table())
        if len(envs):
            self._pass(envs, np.zeros(0, dtype=np.int64), None, None)

    def check(self, ring: dict[str, np.ndarray], slot: int) -> None:
        """Raises RuntimeError when the tracker has not observed ring row ``slot`` (the review's finding 6: a driver that never
        calls `observe` would leave every fight uncharged, silently): a row in combat whose fight the tracker never opened, or
        a fight with an x0 whose potions (or, with ``max_hp``, max HP) are not the row's. A skipped step whose only change was
        gold (an event, not a state) goes unseen here."""
        sc = ring["scalars"][slot]
        combat = sc[:, self.c_turn] > 0
        ids = ring["potions"][slot][..., self.c_pid]
        moved = (ids != self.pot).any(1)
        if self.mh_on:
            moved |= sc[:, self.c_max_hp].astype(np.int64) != self.mh
        stale = combat & (~self.in_fight | (self.tracked & moved))
        if stale.any():
            raise RuntimeError(f"the combat charges' tracker has not observed ring row {slot} (envs {np.flatnonzero(stale)[:8].tolist()}"
                               f"{' ...' if stale.sum() > 8 else ''}): its driver must call CombatCharges.observe after every env step, "
                               "before the search")

    def state(self, envs: np.ndarray) -> dict[str, np.ndarray]:
        """The search's view of ``envs``' roots (module docs "The search's in-line charge"): ``active`` (whether the root's
        fight is charged), ``pot`` (its potion ids), ``price`` (its slots' removal prices), ``charged`` (its charges so far),
        ``price_gold`` and ``price_max_hp`` (per unit) and ``max_hp`` (the root's)."""
        return {"active": self.active[envs], "pot": self.pot[envs], "price": self.price[envs], "charged": self.charged[envs],
                "price_gold": self.price_gold[envs], "price_max_hp": self.price_max_hp[envs], "max_hp": self.mh[envs]}

    def edit(self, envs: np.ndarray, ids: np.ndarray | None, src: np.ndarray | None, gold: np.ndarray | None = None,
             max_hp: np.ndarray | None = None, base: dict[str, np.ndarray] | None = None) -> dict[str, np.ndarray]:
        """``x0 (+) D`` of rows ``envs`` (``[B]``; module docs "x0's edit"): ``ids [B, slots]`` the potion ids wanted (None:
        x0's), ``src [B, slots, cols]`` the potion rows they come from (a slot gaining a potion takes its
        ``target_required`` and ``potency`` there), ``gold [B]`` the gold scalar wanted (None: x0's), ``max_hp [B]`` the
        max HP wanted (None: x0's). ``base``: the x0 rows (``[B, ...]`` per table; None: the tracker's, ``x0[t][envs]``).
        Returns the new tables ``[B, ...]``: ``potions``, ``mask`` and ``options`` with ``ids``, ``scalars`` with ``gold``
        or ``max_hp``."""
        x0 = base if base is not None else {t: self.x0[t][envs] for t in ("potions", "mask", "options", "relics", "scalars")}
        out: dict[str, np.ndarray] = {}
        if gold is not None or max_hp is not None:  # (first: the discard rule's shop case reads the edited gold)
            s_ = np.array(x0["scalars"], copy=True)
            if gold is not None:
                s_[:, self.c_gold] = np.maximum(np.asarray(gold, dtype=np.int64), 0).astype(s_.dtype)
            if max_hp is not None:
                mh = np.asarray(max_hp, dtype=np.int64).astype(s_.dtype)
                s_[:, self.c_max_hp] = mh
                s_[:, self.c_hp] = np.minimum(s_[:, self.c_hp], mh)
            out["scalars"] = s_
        if ids is not None:
            po = np.array(x0["potions"], copy=True)
            m = np.array(x0["mask"], copy=True)
            op = np.array(x0["options"], copy=True)
            old = po[..., self.c_pid]
            moved = np.zeros(len(po), dtype=bool)
            for s in range(self.S):
                r = np.flatnonzero(ids[:, s] != old[:, s])
                if not len(r):
                    continue
                moved[r] = True
                exists = po[r, s, self.c_exists].copy()
                po[r, s, :] = 0
                po[r, s, self.c_exists] = exists
                u = self.use0 + self.tps * s
                m[r, u:u + self.tps] = 0
                m[r, self.disc0 + s] = 0
                g = r[ids[r, s] != 0]  # a potion x0 did not hold in this slot
                if len(g):
                    pid = ids[g, s]
                    treq = src[g, s, self.c_treq]
                    usable = (self.ooc_usable[np.clip(pid, 0, len(self.ooc_usable) - 1)] & (treq == 0)).astype(po.dtype)
                    po[g, s, self.c_exists], po[g, s, self.c_pid], po[g, s, self.c_treq] = 1, pid, treq
                    po[g, s, self.c_use], po[g, s, self.c_disc], po[g, s, self.c_pot] = usable, 1, src[g, s, self.c_pot]
                    m[g, u] = usable.astype(m.dtype)
                    m[g, self.disc0 + s] = 1
            if moved.any():  # the potion items' claimability on x0's screen, as `ycirc` re-judges it
                rel = x0["relics"]
                free = ((po[..., self.c_exists] != 0) & (po[..., self.c_pid] == 0)).any(-1)
                free |= (rel[..., self.c_relic] == self.sozu).any(-1)
                pot = (op[..., self.c_okind] == self.o_reward) & (op[..., self.c_content] == self.rt_potion) & moved[:, None]
                op[..., self.c_enabled] = np.where(pot, free[:, None].astype(op.dtype), op[..., self.c_enabled])
                bits = (op[..., self.c_enabled] != 0) & (op[..., self.c_okind] != 0)
                m[:, self.opt] = np.where(pot, bits.astype(m.dtype), m[:, self.opt])
                if self.rule is not None:  # the env's discard rule on the changed rows (module docs "x0's edit"; x0 is out of
                    # combat, so its combat clause never acts: the cards where a caller's base holds them)
                    self.rule.apply(po, m, out.get("scalars", x0["scalars"]), op, np.asarray(x0["relics"]), moved,
                                    cards=x0.get("cards"))
            out |= {"potions": po, "mask": m, "options": op}
        return out

    def _moved(self) -> np.ndarray:
        """Per env, whether its open fight's D differs from its first decision's (the charged items')."""
        m = np.zeros(self.n, dtype=bool)
        if self.pot_on:
            m |= (self.pot != self.pot0).any(1)
        if self.gold_on:
            m |= self.dg != 0
        if self.mh_on:
            m |= self.mh != self.mh0
        return m

    def observe(self, ring: dict[str, np.ndarray], slot: int, done: np.ndarray, step: int | None = None) -> None:
        """The transition into ring row ``slot`` (each env's new decision after a step; ``done [n]``: that step ended its
        episode, so the row starts the next), ``step`` its rollout step (the history's index; None: no history). An episode's
        end closes its fight and drops x0, a row out of combat after a fight closes it (with ``shadow``, a fight of another
        room than the hallway whose D moved gets its x0 price for the telemetry), a macro row takes x0, a fight's first
        decision opens a fight (followed when an x0 exists, charged when it is a hallway's; the table's rows passed), a
        combat row whose D changed is charged (module docs). Then one W pass over the step's rows, if any. Observing a row
        twice charges its potions and max HP nothing more (states), **but not its gold**: the gold item reads the step's
        events, which a second `observe` of the row would add again, so a driver observes each step's row exactly once (and
        `check` cannot see a skipped step whose only change was gold)."""
        sc = ring["scalars"][slot]
        turn = sc[:, self.c_turn]
        done = np.asarray(done, dtype=bool)
        rows_now = ring["potions"][slot]
        ids = rows_now[..., self.c_pid]
        if step is not None and self.phi_hist is not None:
            self.phi_hist[step] = self.charged  # the potential at the step's row (before its own charge)
            self.charge_hist[step] = 0.0
            self.xprice_hist[step] = self.item_charged
            self.room_hist[step] = np.where(self.in_fight & self.tracked, self.room, -1)
        combat = turn > 0
        shadow = None
        if self.shadow and step is not None:  # another room's fight left alive with its D moved: its x0 price (telemetry)
            sh = np.flatnonzero(self.in_fight & ~combat & ~done & self.tracked & ~self.active & self._moved())
            if len(sh):
                shadow = (sh, {t: self.x0[t][sh].copy() for t in self.names},  # x0 as it stood (a macro row may replace it)
                          (self.pot0[sh].copy(), self.pot0_rows[sh].copy(), self.pot[sh].copy(), self.pot_rows[sh].copy(),
                           self.g0[sh].copy(), self.dg[sh].copy(), self.mh0[sh].copy(), self.mh[sh].copy()), step)
        self._end(done | (self.in_fight & ~combat))  # an episode's end, a fight left alive
        self.has_x0 &= ~done
        kind = np.clip(sc[:, self.c_kind], 0, len(self.macro_kind) - 1)
        macro = (turn == 0) & self.macro_kind[kind]
        if macro.any():
            idx = np.flatnonzero(macro)
            for t in self.names:
                self.x0[t][idx] = ring[t][slot][idx]
            self.has_x0[idx] = True
        start = combat & ~self.in_fight
        cont = combat & self.in_fight & self.tracked  # a followed fight goes on
        mh_now = sc[:, self.c_max_hp].astype(np.int64)
        moved_p = cont & (ids != self.pot).any(1)
        if not self.pot_on:  # the potions not charged: followed for the observation guard alone
            self.pot[moved_p], self.pot_rows[moved_p] = ids[moved_p], rows_now[moved_p]
            moved_p = np.zeros(self.n, dtype=bool)
        dg_step = np.zeros(self.n, dtype=np.int64)
        moved_g = np.zeros(self.n, dtype=bool)
        if self.gold_on and cont.any():  # (the step's events: a followed fight's gold)
            ev = ring["events"][slot]
            dg_step = (100 * (ev[:, self.c_gained].astype(np.int64) - ev[:, self.c_escrow].astype(np.int64))
                       - ev[:, self.c_room_x100].astype(np.int64))
            moved_g = cont & (dg_step != 0)
        moved_m = cont & (mh_now != self.mh) if self.mh_on else np.zeros(self.n, dtype=bool)
        moved = moved_p | moved_g | moved_m
        quiet = np.flatnonzero(moved & ~self.active)  # another room's fight: its D followed, nothing charged
        if len(quiet):
            self.pot[quiet], self.pot_rows[quiet] = ids[quiet], rows_now[quiet]
            self.dg[quiet] += dg_step[quiet]
            self.mh[quiet] = mh_now[quiet]
        change = moved & self.active
        if start.any():
            i0 = np.flatnonzero(start)
            self.in_fight[i0] = True
            self.tracked[i0] = self.has_x0[i0]
            room = self.room_of[np.clip(sc[i0, self.c_room], 0, len(self.room_of) - 1)]
            self.room[i0] = np.where(self.has_x0[i0], room, -1)
            self.active[i0] = self.has_x0[i0] & (room == self.hallway)
            self.pot[i0], self.pot_rows[i0] = ids[i0], rows_now[i0]
            self.pot0[i0], self.pot0_rows[i0] = ids[i0], rows_now[i0]
            self.g0[i0] = sc[i0, self.c_gold].astype(np.int64)
            self.dg[i0] = 0
            self.mh0[i0] = self.mh[i0] = mh_now[i0]
            self.charged[i0], self.w_ref[i0] = 0.0, np.nan
            self.item_charged[i0] = 0.0
            self.stats["fights"] += float(len(i0))
            self.stats["no_snapshot"] += float((~self.has_x0[i0]).sum())
            for r, name in enumerate(ROOMS):
                self.stats[f"fights_{name}"] += float((self.has_x0[i0] & (room == r)).sum())
        if self.table:  # what the new fights and the changed ones can reach (their tables' gold and max-HP rows)
            self._reach(ring, slot, np.flatnonzero((start & self.active) | change))
        tables = start & self._wants_table() if self.table else np.zeros(self.n, dtype=bool)  # a table to price
        if not (change.any() or tables.any() or shadow is not None):
            return
        new = (ids, rows_now, self.dg + dg_step, mh_now)
        self._pass(np.flatnonzero(tables), np.flatnonzero(change), new, step, shadow)

    def _pass(self, starts: np.ndarray, changes: np.ndarray, new, step: int | None, shadow=None) -> None:
        """The W rows of a step (module docs "The passes"): for each change its base ``x0 (+) D_prev`` (the fight's first, or
        after a re-base without a table) and one row per item moved, item by item (the potion piece from the table where it
        is a single removal); with the table, each start's ``x0 (+) D`` and every start's and change's table rows (each
        held slot's removal, the gold and max-HP references); with ``shadow``, each such fight's ``x0 (+) D_start`` and its
        items' pieces on the x0 kept at its exit. One pass, then the charges, ``w_ref``, the tables and the shadow's prices.
        ``new``: ``(ids, potion rows, D_gold, max_hp)`` per env, the changes' states after the step."""
        envs: list[int] = []
        rows_p: list = []  # each row's potion ids and their source rows (None: x0's own potions)
        rows_g: list = []  # its gold scalar (None: x0's)
        rows_m: list = []  # its max HP (None: x0's)
        tags: list = []  # (what, env, index)
        sh_rows: list[int] = []  # per row, its shadow index (-1: the tracker's x0)

        def add(e, st, tag, j=-1):
            p, prow, g, m = st
            envs.append(int(e))
            rows_p.append((p, prow) if self.pot_on else None)
            rows_g.append(g if self.gold_on else None)
            rows_m.append(m if self.mh_on else None)
            tags.append(tag)
            sh_rows.append(j)

        def gold_val(e, dg, g0=None):
            return int(gold_of(self.g0[e] if g0 is None else g0, dg))

        def cur(e):  # the tracker's state of env e
            return (self.pot[e], self.pot_rows[e], gold_val(e, self.dg[e]), int(self.mh[e]))

        new_ids = new_rows = new_dg = new_mh = None
        if new is not None:
            new_ids, new_rows, new_dg, new_mh = new
        nxt_of: dict[int, tuple] = {}
        pieces: dict[int, list] = {}  # env -> [(item index, value or None: the row's)]
        for e in changes.tolist():
            if np.isnan(self.w_ref[e]):
                add(e, cur(e), ("base", e, -1))
            st = cur(e)
            nxt = (new_ids[e], new_rows[e], gold_val(e, new_dg[e]), int(new_mh[e]))
            nxt_of[e] = nxt
            pieces[e] = []
            if self.pot_on and (new_ids[e] != self.pot[e]).any():
                st = (nxt[0], nxt[1], st[2], st[3])
                diff = np.flatnonzero(new_ids[e] != self.pot[e])
                if len(diff) == 1 and new_ids[e, diff[0]] == 0 and np.isfinite(self.table_w[e, diff[0]]):
                    pieces[e].append((0, float(self.table_w[e, diff[0]])))  # a single removal: the table's own row (no pass)
                    self.stats["reused"] += 1.0
                else:
                    pieces[e].append((0, None))
                    add(e, st, ("piece", e, 0))
            if self.gold_on and new_dg[e] != self.dg[e]:
                st = (st[0], st[1], nxt[2], st[3])
                pieces[e].append((1, None))
                add(e, st, ("piece", e, 1))
            if self.mh_on and new_mh[e] != self.mh[e]:
                st = (st[0], st[1], st[2], nxt[3])
                pieces[e].append((2, None))
                add(e, st, ("piece", e, 2))
        if self.table:
            for e in starts.tolist():  # W at a fight's first state (no change: no charge), beside its table's rows
                add(e, cur(e), ("new", e, -1))
            for e in np.concatenate([starts, changes]).astype(np.int64).tolist():
                st = nxt_of.get(e, cur(e))
                if self.pot_on:
                    for s in np.flatnonzero(st[0] != 0).tolist():
                        p = st[0].copy()
                        p[s] = 0
                        add(e, (p, st[1], st[2], st[3]), ("slot", e, s))
                if self.gold_on and self.reach_gold[e]:  # (a fight that cannot move its gold: priced 0)
                    ref = GOLD_REF if st[2] + GOLD_REF <= GOLD_CAP else -GOLD_REF
                    add(e, (st[0], st[1], st[2] + ref, st[3]), ("gold", e, ref))
                if self.mh_on and self.reach_max_hp[e]:
                    add(e, (st[0], st[1], st[2], st[3] + MAX_HP_REF), ("max_hp", e, MAX_HP_REF))
        if shadow is not None:  # another room's fight at its exit: x0 (+) D_start, then item by item to its D
            sh, _, (p0, p0r, p, pr, g0, dg, mh0, mh), _ = shadow
            for j, e in enumerate(sh.tolist()):
                st = (p0[j], p0r[j], gold_val(e, 0, g0[j]), int(mh0[j]))
                add(e, st, ("sbase", e, j), j)
                if self.pot_on and (p[j] != p0[j]).any():
                    st = (p[j], pr[j], st[2], st[3])
                    add(e, st, ("spiece", e, 0), j)
                if self.gold_on and dg[j] != 0:
                    st = (st[0], st[1], gold_val(e, dg[j], g0[j]), st[3])
                    add(e, st, ("spiece", e, 1), j)
                if self.mh_on and mh[j] != mh0[j]:
                    st = (st[0], st[1], st[2], int(mh[j]))
                    add(e, st, ("spiece", e, 2), j)
        w = self._w(np.asarray(envs, dtype=np.int64), rows_p, rows_g, rows_m, np.asarray(sh_rows, dtype=np.int64),
                    shadow) if envs else np.zeros(0, np.float32)
        got: dict[tuple, float] = {}
        for tag, v in zip(tags, w.tolist()):
            got[tag] = v
        for e in changes.tolist():  # the charge: W(x0 (+) D_new) - W(x0 (+) D_prev), item by item
            prev = float(self.w_ref[e]) if np.isfinite(self.w_ref[e]) else got[("base", e, -1)]
            total = np.float32(0.0)
            for k, v in pieces[e]:
                v = got[("piece", e, k)] if v is None else v
                c = np.float32(np.float32(v) - np.float32(prev))
                total = np.float32(total + c)
                self.item_charged[e, k] = np.float32(self.item_charged[e, k] + c)
                self.stats[f"changes_{CHARGE_ITEMS[k]}"] += 1.0
                self.stats[f"sum_{CHARGE_ITEMS[k]}"] += float(c)
                prev = v
            self.charged[e] = np.float32(self.charged[e] + total)
            if step is not None and self.charge_hist is not None:
                self.charge_hist[step, e] = total
            p, prow, _, m = nxt_of[e]
            self.pot[e], self.pot_rows[e] = p, prow
            self.dg[e] = new_dg[e]
            self.mh[e] = m
            self.w_ref[e] = np.float32(prev)
            self.stats["changes"] += 1.0
        for e in starts.tolist():
            if ("new", e, -1) in got:
                self.w_ref[e] = got[("new", e, -1)]
        if self.table:  # the new tables: each held slot's removal price, the per-unit gold and max-HP prices
            touched = np.unique(np.concatenate([starts, changes])).astype(np.int64)
            self._clear_table(touched)
            for (what, e, s), v in got.items():
                if what == "slot":
                    self.table_w[e, s] = v
                    self.price[e, s] = np.float32(np.float32(v) - self.w_ref[e])
                elif what == "gold":
                    self.price_gold[e] = np.float32((np.float32(v) - self.w_ref[e]) / np.float32(s))
                elif what == "max_hp":
                    self.price_max_hp[e] = np.float32((np.float32(v) - self.w_ref[e]) / np.float32(s))
        if shadow is not None:  # the x0 price outside a hallway, per item (telemetry: never paid)
            sh, *_, sstep = shadow
            for j, e in enumerate(sh.tolist()):
                prev = got[("sbase", e, j)]
                for k in range(len(CHARGE_ITEMS)):
                    if ("spiece", e, k) in got:
                        v = got[("spiece", e, k)]
                        self.xprice_hist[sstep, e, k] = np.float32(np.float32(v) - np.float32(prev))
                        prev = v

    def _w(self, envs: np.ndarray, rows_p: list, rows_g: list, rows_m: list, sh_rows: np.ndarray, shadow) -> np.ndarray:
        """W of the rows `_pass` gathered (numpy float32 ``[B]``): each row's x0 (the tracker's, or the shadow's kept one)
        edited to its potions, gold and max HP (`edit`), then one ``w_fn`` pass under ``no_grad``."""
        import torch

        if self.w_fn is None:
            raise RuntimeError("CombatCharges needs w_fn (W of a batch of rows) to price a change")
        obs = self.rows(envs, rows_p, rows_g, rows_m, sh_rows, shadow)
        t_obs = {t: torch.from_numpy(np.ascontiguousarray(a)) for t, a in obs.items()}
        if self.device is not None:
            t_obs = {t: x.to(self.device) for t, x in t_obs.items()}
        with torch.no_grad():
            w = self.w_fn(t_obs).float().cpu().numpy()
        self.stats["pass_rows"] += float(len(envs))
        self.stats["shadow_rows"] += float((sh_rows >= 0).sum())
        self.stats["passes"] += 1.0
        return w.astype(np.float32)

    def rows(self, envs: np.ndarray, rows_p: list, rows_g: list, rows_m: list, sh_rows: np.ndarray, shadow) -> dict[str, np.ndarray]:
        """The edited rows of `_w` (every table of ``names``, ``[B, ...]``)."""
        sh = sh_rows >= 0
        base = {}
        for t in self.names:
            a = self.x0[t][envs]
            if sh.any():
                a[sh] = shadow[1][t][sh_rows[sh]]
            base[t] = a
        ids = np.stack([p[0] for p in rows_p]) if self.pot_on else None
        src = np.stack([p[1] for p in rows_p]) if self.pot_on else None
        gold = np.asarray(rows_g, dtype=np.int64) if self.gold_on else None
        mh = np.asarray(rows_m, dtype=np.int64) if self.mh_on else None
        mod = self.edit(envs, ids, src, gold, mh, base=base)
        return {t: (mod[t] if t in mod else base[t]) for t in self.names}


__all__ = ["CHARGE_ITEMS", "CHARGE_SUMS", "CombatCharges", "DECK_REFUSAL", "EXIT_ONLY_ITEMS", "GOLD_CAP", "GOLD_REF", "MAX_HP_REF",
           "OOC_USABLE", "ROOMS", "ROOM_SUMS", "ROOM_SYMBOLS", "check_env", "check_settings", "gold_events_on", "gold_of", "parse_items"]
