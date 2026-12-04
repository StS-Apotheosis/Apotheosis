"""The per-option cross-attention's evaluator units (docs/research/2026-10-16-option-xattn-design.md 1.2 and 2.2, track
T2): pure torch functions over a batch's observation tables, no model code. What each legal action does to the deck
comes from the env's ``act_deck`` table (2.1, track T1); the frozen deck evaluator (``gauntlet_v3``: (max HP, act) x
now, `gauntlet_net`) prices the deck after every option against the run's next encounters, and the block (T3) reads
the chosen statistics as Y tokens.

**The table as coded against** (T1's specification as amended on 2026-10-16; `ACT_DECK_COLUMNS`): ``act_deck [64, 8]``
int16 per sample, columns ``slot, change, card_id, upgrades, relic_id, max_hp_delta, enc_id, p_permille``. One row per
**atomic effect**: an option (an action) may have several rows, applied in table order; rows sorted by ``slot`` (the
action's index in the flat layout, `sts_env.layout`: SELECT_CARD 111-206, CHOOSE_OPTION 207-238), so an option's rows
are adjacent; zero rows after the last (a zero row's ``slot`` 0 is END_TURN, never deck-relevant: ``slot > 0`` marks a
written row). ``change`` is an enum of `CHANGES`; ``card_id``, ``relic_id``, ``enc_id`` hold id + 1 (0 none);
``upgrades`` the card's upgrades **after** the action; ``p_permille`` a FIGHT row's probability in 1/1000; zero in
combat. The columns are read by name from the schema when it has the table (`table_columns`), the enum's codes from
the schema's enum holding every name of `CHANGES` (`change_codes`); until then the specification's order.

**v1's scope** (the user, 2026-10-16): the env writes rows only at CARD_REWARD, SHOP, DECK_SELECT (remove, upgrade,
duplicate grids) and BOSS_RELIC, and the model gates the samples by ``scalars.decision_kind`` (``--xattn-kinds``,
`kind_mask`; ``kinds`` here applies it to the units and the counts). No event or Neow rows, so no FIGHT or UPGRADE_ALL
row occurs in v1 data: those paths are kept (the layout and the enum have them; events come later without a schema
bump), minimal and tested synthetically (Mind Bloom).

**The options** (`option_rows`). An option of a sample is a distinct legal slot among its written rows, in table order
(by slot): option ``a`` is the a-th (at most ``max_options``, default the table's 64 rows; later ones are dropped). A
row naming an action the mask does not allow is **filtered**, not asserted (an assert would sync with the host; the env
should never write one; ``stale`` says where it did); an option's rows share its slot, so they are filtered together.
An action without a row (SKIP, leave, cancel, CONFIRM, a potion or a merchant's potion) changes nothing: it is a
**baseline action**, ``D(o) = D``, priceable in every class: every legal one of an eligible sample has a Y group
(`OptionUnits.base_action`), whose unit is the current deck's (`OptionUnits.base_unit`) against the sample's base
encounters.

**The deck after an option** (`option_units`). The current deck is `gauntlet.deck_slots`' sorted keys (the card's id
column times `gauntlet.KEY` plus its upgrades; `gauntlet.DECK_SLOTS` slots) with the relics (`gauntlet.compact_relics`)
and the evaluator's scalars (``scalars``, default `SCALARS`, gauntlet_v3's (max HP, act)). The option's rows apply in
order, each to the deck the rows before it made:

- ADD_CARD and DUPLICATE_CARD insert ``(card_id, upgrades)``; REMOVE_CARD removes one copy of ``(card_id, upgrades)``;
- UPGRADE_CARD replaces one copy of ``(card_id, upgrades - 1)`` by ``(card_id, upgrades)``;
- UPGRADE_ALL raises every card that can upgrade by one (``AbstractCard.canUpgrade``: not a CURSE or STATUS, by the
  static ``card_meta`` table's ``type`` (`upgrade_table`), and not yet upgraded, except Searing Blow, which always can);
- ADD_RELIC appends ``relic_id`` to the relics (after the sample's own and the rows' before it, then compacted); a
  relic's curse is its own ADD_CARD row; Black Blood is the starter swap (BossRelicSelectScreen.java:205-206 replaces
  the slot): its row drops Burning Blood (`STARTER_SWAPS`, by name through the vocabulary) before appending;
- MAX_HP adds its ``max_hp_delta`` to the max HP scalar (ignored when the evaluator reads no max HP; the column is read
  on MAX_HP rows only);
- FIGHT changes no deck: its encounter joins the option's encounters (`encounter_set`);
- NONE leaves the deck as it is; RANDOM and plain DEFERRED leave it as it is and make the option **unpriceable**
  (`FLAG_RANDOM`, `FLAG_DEFERRED`). A multi-pick grid comes as a plain DEFERRED (the env's rule): Empty Cage with three
  or more purgeable cards is unpriceable, so its class (RELICS) is off there; with at most two the env writes its
  REMOVE_CARD rows;
- DEFERRED_REMOVE, DEFERRED_UPGRADE and DEFERRED_DUPLICATE (a grid that follows: the shop's purge, a Smith, Dolly's
  Mirror) are **resolved** by the evaluator (`FLAG_RESOLVED`): one candidate unit per distinct ``(card, upgrades)`` of
  the current deck the grid would offer (a removal: the purgeable cards, ``CardGroup.getPurgeableCards``: not
  Necronomicurse, Curse of the Bell or Ascender's Bane (`UNPURGEABLE`, by name through the vocabulary), and at a SHOP
  decision not a bottled card either, ``getGroupWithoutBottledCards`` (a group is offered while a copy of it is not
  bottled: ``cards_b.bottled`` on the DECK rows; a single-pick removal elsewhere keeps bottled cards in); an upgrade: the cards
  that can upgrade; a duplicate, Dolly's Mirror: every card), each the option's other rows applied to the current deck and then the candidate's removal, upgrade or
  duplicate (so a deferred row acts after its option's other rows, wherever it sits); `resolve` points the option at
  the candidate whose deck minimizes ``sum_x p(x) mean(D', x)`` over the sample's base encounters (the evaluator's
  ``mean``). At most `MAX_RESOLVED` resolved options per sample and one deferred row per option; past them, or with no
  candidate, the option is unpriceable (`FLAG_UNRESOLVED`);
- a removal or an upgrade whose card the deck does not hold then (or a card row naming no card) leaves the deck as it is
  and sets `FLAG_MISSING` (an env bug, or a deck past the 64 slots); an option with more deck rows than `MAX_STEPS`
  applies the first `MAX_STEPS` and is unpriceable (`FLAG_OVERFLOW`).

The deck has ``DECK_SLOTS + MAX_STEPS + 1`` slots (each step may insert one card), sorted, `gauntlet.EMPTY` past it;
`UnitParts.widths` bounds what any unit of the pass holds (read in the host sync: `evaluator_inputs`' ``width``).

**All or none, per class** (``class_rule``, default on; the user's fairness rule, 2026-10-16). A sample's options fall
in `CLASSES` by their first row, but at a DECK_SELECT grid by the grid's ``scalars.select_purpose`` (`GRID_CLASS_OF`:
REMOVE -> REMOVALS, UPGRADE -> UPGRADES, DUPLICATE -> DUPLICATES; one grid is one class: Bonfire's offering grid writes
each card's reward row before its REMOVE_CARD, in the game's order, which first-row classing would split; another
purpose, a TRANSFORM grid's, keeps first-row classing): CARDS (ADD_CARD: a reward's or a shop's card), RELICS (ADD_RELIC: boss relics, shop
relics), REMOVALS (REMOVE_CARD, DEFERRED_REMOVE), UPGRADES (UPGRADE_CARD, DEFERRED_UPGRADE), DUPLICATES (DUPLICATE_CARD,
DEFERRED_DUPLICATE), OTHER (anything else: NONE-, RANDOM-, DEFERRED-, MAX_HP-, UPGRADE_ALL- or FIGHT-headed options,
events' and Neow's effects; v1's data never produces it but for a TRANSFORM grid's RANDOM rows). A class with an
unpriceable option is **off** for the sample: none of its options gets a group (``has_group`` False, no unit, the plain
logit); the other classes stay on; the sample is **eligible** when it is out of combat (``scalars.turn == 0``, the
stacks' rule), of one of ``kinds`` (when given), and some class with options is on. So a boss relic screen with
Astrolabe is ineligible, a shop with War Paint keeps its cards and its purge and drops its relics, a card draft is
always on. Off (``class_rule=False``), every option of a sample with a non-NONE legal row has a group but a resolution
that failed, and the unpriceable ones read their deck rows' unit with their flags.

**Identical units** (`unit_parts`, the counts' half, before the host sync). The current decks of the eligible samples
are grouped by `gauntlet.deck_groups`' scheme: the slots, the compacted relics and the scalars as words, a 64-bit hash
with `gauntlet.hash_coefs` (the deck groups' coefficients), a device sort and a check of every member against its
group's first, which voids the groups (each sample its own) on a collision. A deck unit is a sample's current deck
(its column 0) or the deck after one of its options with a group (column 1 + a; not a resolved one), keyed by ``(the
deck group, the max HP delta, the option's deck rows in order)`` (ADD_CARD and DUPLICATE_CARD one kind; NONE, FIGHT,
RANDOM and DEFERRED rows left out: an option whose rows change nothing by their kind keys as the current deck), hashed
with the same coefficients and checked word for word, a collision voiding the groups again; a resolved option's
candidates are keyed exactly by ``(its pre-grid deck's group, the operation, the card)``. The first of each key in
batch order is the unit and every other reads it, so the K worlds of a root and the plies of a line evaluate each
(deck, option) once. Not caught: two *different* current decks whose results coincide (deck D + X in one sample, D + X
as another sample's current deck), and an option whose rows fail (`FLAG_MISSING`): units of their own (the design's
device cache, keyed by a unit hash across passes, is where the first would meet).

**Counts and static shapes** (as the gauntlet's units: `gauntlet.unit_exists`, `gauntlet.aux_cap`). `unit_exists`
gives ``XUNIT [B, 1 + A]`` (the current decks and the options' decks), ``XCAND [B, MAX_RESOLVED, DECK_SLOTS]`` (the
resolved options' candidates), ``XOPT [B, A]`` (the options with a group, one Y group each) and ``XBASE [B, n_act]``
(the baseline actions, one Y group each, reading the current deck's unit): a caller sums them in its pass's one host
sync (`graphs.size_parts`), with `UnitParts.widths`, rounds the units' total up (`gauntlet.aux_cap`)
and calls `option_units` with ``cap`` (and ``parts``, the same `unit_parts`, so nothing is computed twice): every
output then has a static shape, the unit slots past the count are invalid, and nothing syncs. Without ``cap``
`option_units` reads the count itself (one host sync: tests, eager callers). The units are the decks' first, then the
candidates'.

**The encounters** (`encounter_set`): the sample's **base** set, its live next encounters with their probabilities from
the observation: the ``bags`` table's bag 1 (NEXT_MONSTER, role `HALLWAY`) and bag 2 (NEXT_ELITE, role `ELITE`)
entries with ``p > 0`` (``bags.id`` the EncounterId + 1, ``bags.p`` in 1/10000), the boss ``scalars.act_boss_id`` at
p 1 (role `BOSS`), and in Act 3 at ascension 20 the act's other two bosses (`ACT3_BOSSES`, ids from
`sts_env.vocab_names()`) at p 1/2 each (the second boss: the list is shuffled at the act's start and the map shows its
head, TheBeyond.java:143-159, ProceedButton.java:104-105; only this public rule, never the hidden identity), each
boss while it is still ahead, by ``scalars.floor`` and ``scalars.turn`` (`base_encounters`: at A20 the first boss's
reward screen keeps only the other two, the second boss's room shows it alone); and per option its **extras**, the encounters its FIGHT rows start (role `FIGHT`, p ``p_permille / 1000``). Option a's set is
its extras then the base set (`option_encounters` lays them out flat, ``[B, A, F + M]``).

**The pass, in order**: `unit_parts` and `unit_exists` (counts, widths) -> the host sync -> `option_units` (cap) ->
`unit_tableau` -> `encounter_set` -> `resolve` (the resolved options' winners; ``unit_of``, ``has_group`` and
``base_action`` final) ->
`read_stats` (``[B, A, M, len(stats)]``, zeros where the option or the encounter is padding).
"""

from __future__ import annotations

from typing import NamedTuple

import torch

from .. import gauntlet_net
from . import gauntlet
from .featurizer import cummax1d, cumsum1d

ACT_DECK = "act_deck"
ACT_DECK_COLUMNS = ("slot", "change", "card_id", "upgrades", "relic_id", "max_hp_delta", "enc_id", "p_permille")
ACT_DECK_ROWS = 64
CHANGES = ("NONE", "ADD_CARD", "REMOVE_CARD", "UPGRADE_CARD", "UPGRADE_ALL", "DUPLICATE_CARD", "ADD_RELIC", "MAX_HP", "FIGHT",
           "RANDOM", "DEFERRED", "DEFERRED_REMOVE", "DEFERRED_UPGRADE", "DEFERRED_DUPLICATE")
# `OptionUnits.flags` bits; an option with one of `UNPRICEABLE`'s turns its class off (`class_rule`).
FLAG_RANDOM, FLAG_DEFERRED, FLAG_MISSING, FLAG_OVERFLOW, FLAG_RESOLVED, FLAG_UNRESOLVED = 1, 2, 4, 8, 16, 32
UNPRICEABLE = FLAG_RANDOM | FLAG_DEFERRED | FLAG_OVERFLOW | FLAG_UNRESOLVED
# The option classes (`class_rule`), by an option's first row.
CLASSES = ("CARDS", "RELICS", "REMOVALS", "UPGRADES", "DUPLICATES", "OTHER")
CLASS_OF = {"ADD_CARD": 0, "ADD_RELIC": 1, "REMOVE_CARD": 2, "DEFERRED_REMOVE": 2, "UPGRADE_CARD": 3, "DEFERRED_UPGRADE": 3,
            "DUPLICATE_CARD": 4, "DEFERRED_DUPLICATE": 4}
# A DECK_SELECT grid's options are classed by its ``scalars.select_purpose`` (one grid, one class), not by their
# first rows.
GRID_CLASS_OF = {"REMOVE": 2, "UPGRADE": 3, "DUPLICATE": 4}
# The deck rows applied per option (and keyed); the resolved options per sample.
MAX_STEPS = 12
MAX_RESOLVED = 2
# The cards a removal grid never offers (CardGroup.getPurgeableCards).
UNPURGEABLE = ("Necronomicurse", "CurseOfTheBell", "AscendersBane")
# The encounters' roles (`encounter_set`; FIGHT: an option's own fight) and the bags they come from (`bags.bag` codes,
# crates/sts-env/src/schema.rs).
ROLES = ("HALLWAY", "ELITE", "BOSS", "FIGHT")
HALLWAY, ELITE, BOSS, FIGHT = range(4)
BAG_NEXT_MONSTER, BAG_NEXT_ELITE = 1, 2
BAG_UNIT = 10000  # bags.p's unit
P_UNIT = 1000  # act_deck.p_permille's
# Each act's boss floor (the boss room's ``scalars.floor``; at A20 Act 3's second boss is on the next): `base_encounters`.
BOSS_FLOORS = {1: 16, 2: 33, 3: 50}
# The Act 3 bosses by their encounter names (TheBeyond.initializeBoss; `sts_env.vocab_names()["encounter"]`).
ACT3_BOSSES = ("Awakened One", "Time Eater", "Donu and Deca")
SEARING_BLOW = "Searing Blow"
# The boss relics that replace the starter relic (BossRelicSelectScreen.java:205-206): (the new, the replaced).
STARTER_SWAPS = (("Black Blood", "Burning Blood"),)
# gauntlet_v3's scalars (design 2.2): what `option_units` writes by default.
SCALARS = ("max_hp", "act")
# The decision kinds where the env writes the table in v1: `kind_mask`'s default, the model's ``--xattn-kinds``.
XATTN_KINDS = ("CARD_REWARD", "SHOP", "DECK_SELECT", "BOSS_RELIC")
# The counts a pass reads (`unit_exists`): the decks' units, the candidates' units, the options with a group, the
# baseline actions (legal, no row: each a group of the current deck's unit).
AUX = ("XUNIT", "XCAND", "XOPT", "XBASE")
DECK_SLOTS = gauntlet.DECK_SLOTS
KEY, EMPTY = gauntlet.KEY, gauntlet.EMPTY
# A deck row's word: op (3 bits) | card code (9) | upgrades (8) | relic code (9).
_INSERT, _REMOVE, _UPGRADE, _UPGRADE_ALL, _RELIC = 1, 2, 3, 4, 5
_ID_MAX = 511
_MHP = 1 << 15

_coef_cache: dict[str, torch.Tensor] = {}
_codes: dict[tuple, tuple] = {}


def table_columns(feat) -> dict[str, int]:
    """The ``act_deck`` table's column offsets by name: the schema's (``feat.col["act_deck"]``, every name of
    `ACT_DECK_COLUMNS` required) when the featurizer's schema has the table, else the specification's order."""
    cols = getattr(feat, "col", {}).get(ACT_DECK)
    if cols is None:
        return {c: i for i, c in enumerate(ACT_DECK_COLUMNS)}
    missing = [c for c in ACT_DECK_COLUMNS if c not in cols]
    if missing:
        raise ValueError(f"the schema's {ACT_DECK} table has no column {', '.join(missing)}")
    return {c: cols[c] for c in ACT_DECK_COLUMNS}


def change_codes(feat) -> dict[str, int]:
    """The ``change`` enum's codes by name: those of the featurizer's enum (``feat.enum``) that holds every name of
    `CHANGES`, else `CHANGES`' order (the specification's) while the schema has no ``act_deck`` table; a schema with the
    table and no such enum is refused (a renamed value would otherwise read silently as another)."""
    for vals in getattr(feat, "enum", {}).values():
        if all(c in vals for c in CHANGES):
            return {c: int(vals[c]) for c in CHANGES}
    if ACT_DECK in getattr(feat, "col", {}):
        raise ValueError(f"the schema has {ACT_DECK} but no enum with every change of {CHANGES}")
    return {c: i for i, c in enumerate(CHANGES)}


def _vocab_code(kind: str, names: tuple[str, ...], vocab: dict | None) -> tuple[int, ...]:
    """The codes (id + 1) of ``names`` in ``vocab[kind]`` (default `sts_env.vocab_names()`, read once); 0 for a name the
    vocabulary lacks."""
    if vocab is None:
        key = (kind, names)
        if key not in _codes:
            import sts_env

            _codes[key] = _vocab_code(kind, names, sts_env.vocab_names())
        return _codes[key]
    v = list(vocab[kind])
    return tuple(v.index(n) + 1 if n in v else 0 for n in names)


def act3_boss_codes(vocab: dict | None = None) -> tuple[int, int, int]:
    """The Act 3 bosses' encounter codes (EncounterId + 1, ``scalars.act_boss_id``'s and ``bags.id``'s coding), in
    `ACT3_BOSSES`' order, from ``vocab`` (``{"encounter": [name, ...]}``) or `sts_env.vocab_names()` (read once)."""
    return _vocab_code("encounter", ACT3_BOSSES, vocab)


def warm_codes() -> None:
    """Every vocabulary code the library reads with the default vocabulary (`_vocab_code`'s cache: Searing Blow, the
    unpurgeable curses, the Act 3 bosses, the starter swaps' relics), read now: a first read inside a compiled function
    is a graph break (`sts_env.vocab_names`), and a key added to the cache after a trace fails that trace's guards.
    `Featurizer.enable_xattn` calls it, before any compiled function of the flag (the set-up's counts read the bosses)."""
    _vocab_code("card", (SEARING_BLOW,), None)
    _vocab_code("card", UNPURGEABLE, None)
    act3_boss_codes()
    _vocab_code("relic", tuple(a for a, _ in STARTER_SWAPS), None)
    _vocab_code("relic", tuple(b for _, b in STARTER_SWAPS), None)


def upgrade_table(feat, vocab: dict | None = None) -> tuple[torch.Tensor, int]:
    """``(can [L] bool, searing)``: per card code (CardId + 1, the observation's coding; L the static ``card_meta``
    rows) whether ``AbstractCard.canUpgrade`` allows a first upgrade, the type not CURSE nor STATUS (the featurizer's
    ``ctype`` buffer, `Featurizer._card_table`, from ``card_meta.type``; code 0 and unused rows, type NONE, cannot), and
    Searing Blow's code (which can upgrade again). ``can`` is the featurizer's ``x_upgradable`` buffer where it has one
    (`Featurizer.enable_xattn`: made once, so no pass recomputes it)."""
    own = getattr(feat, "x_upgradable", None)
    return (upgradable(feat) if own is None else own), _vocab_code("card", (SEARING_BLOW,), vocab)[0]


def upgradable(feat) -> torch.Tensor:
    """`upgrade_table`'s ``can`` from the featurizer's ``ctype`` buffer as it stands."""
    ct = getattr(feat, "ctype", None)
    if ct is None:
        raise ValueError("xattn units: upgrades read the card types (the featurizer's ctype buffer from card_meta)")
    t = feat.enum["card_type"]
    return (ct != t["CURSE"]) & (ct != t["STATUS"]) & (ct != t["NONE"])


def kind_mask(feat, obs: dict[str, torch.Tensor], kinds: tuple[str, ...] = XATTN_KINDS) -> torch.Tensor:
    """``[B]`` bool: the sample's ``scalars.decision_kind`` is one of ``kinds`` (names of the ``decision_kind`` enum;
    an unknown name raises). The model's ``--xattn-kinds`` (default `XATTN_KINDS`, where the env writes the table in
    v1). Python constants: no host tensor, no sync."""
    codes = [feat.enum["decision_kind"][k] for k in kinds]
    dk = obs["scalars"][:, feat.col["scalars"]["decision_kind"]].long()
    out = torch.zeros_like(dk, dtype=torch.bool)
    for c in codes:
        out = out | (dk == c)
    return out


def _coefs(device) -> torch.Tensor:
    key = str(device)
    c = _coef_cache.get(key)
    if c is None:
        c = _coef_cache[key] = gauntlet.hash_coefs(device)
    return c


def _compact(x: torch.Tensor) -> torch.Tensor:
    """``x [N, R]`` (codes, 0 none) with its nonzero entries moved to the front in order (a running count and a scatter)."""
    N, R = x.shape
    ok = x != 0
    pos = torch.where(ok, ok.long().cumsum(1) - 1, R)
    return torch.zeros(N, R + 1, dtype=x.dtype, device=x.device).scatter(1, pos, torch.where(ok, x, 0))[:, :R]


def _groups(words: torch.Tensor, coef: torch.Tensor) -> torch.Tensor:
    """``rep [N]``: each row's group's first row (batch order) among the rows of ``words [N, W]`` equal word for word
    (a 64-bit hash, a stable sort, a check of every member against its first; a collision voids the groups: every row
    its own). No host sync (`graphs.row_groups`' scheme)."""
    N = words.shape[0]
    dev = words.device
    if words.shape[1] > coef.shape[0]:
        raise ValueError(f"xattn units: {words.shape[1]} hash words, more than gauntlet.HASH_WORDS {coef.shape[0]}")
    h = (words * coef[: words.shape[1]]).sum(1)
    sh, order = torch.sort(h, stable=True)
    head = torch.ones(N, dtype=torch.bool, device=dev)
    head[1:] = sh[1:] != sh[:-1]
    idx = torch.arange(N, device=dev)
    start = cummax1d(torch.where(head, idx, torch.zeros_like(idx)))  # two-level: a compiled scan of one long vector is one program
    rep = torch.empty_like(order)
    rep[order] = order.index_select(0, start)
    ok = ~(words != words.index_select(0, rep)).any(1).any()
    return torch.where(ok, rep, idx)


def _exact_groups(key: torch.Tensor) -> torch.Tensor:
    """``rep [N]``: each entry's first entry (batch order) with an equal int64 ``key`` (a stable sort; exact)."""
    N = key.shape[0]
    sk, order = torch.sort(key, stable=True)
    head = torch.ones(N, dtype=torch.bool, device=key.device)
    head[1:] = sk[1:] != sk[:-1]
    idx = torch.arange(N, device=key.device)
    start = cummax1d(torch.where(head, idx, torch.zeros_like(idx)))  # two-level: a compiled scan of one long vector is one program
    rep = torch.empty_like(order)
    rep[order] = order.index_select(0, start)
    return rep


def _scatter3(B: int, A: int, K: int, b, o, k, ok, val, dtype=torch.long) -> torch.Tensor:
    """``[B, A, K]`` zeros with ``val`` written at ``(b, o, k)`` where ``ok`` (the rest to a dump slot)."""
    n = B * A * K
    at = torch.where(ok, (b * A + o) * K + k, n)
    return torch.zeros(n + 1, dtype=dtype, device=val.device).scatter(0, at.flatten(), val.flatten().to(dtype))[:n].view(B, A, K)


def _word(op, card, upg, relic):
    return (((((op << 9) + card) << 8) + upg) << 9) + relic


# ---- the options ---------------------------------------------------------------------------------------------------
class OptionRows(NamedTuple):
    """`option_rows`: per option ``[B, A]``: ``on`` a live option: a legal slot with a written row, of a sample out of
    combat (of ``kinds``) with at least one non-NONE legal row; an option whose rows are all NONE is one too (its deck
    is the current one, its class OTHER), and so is one whose class the rule later turns off (`UnitParts.has_group`
    says which have a group); ``slot`` its action index (-1 off), ``flags`` its RANDOM / DEFERRED /
    OVERFLOW / RESOLVED / UNRESOLVED bits (UNRESOLVED here: more than one deferred row, or past `MAX_RESOLVED`),
    ``klass`` its class (`CLASSES`), ``defer`` its resolved operation (0 none; the deck row op of its DEFERRED_* row),
    ``rslot`` its place among the sample's resolved options (-1 none), ``mhp`` its MAX_HP rows' delta, ``steps`` its
    deck rows; ``content [B, A, MAX_STEPS]`` its deck rows' words in order (0 past them), ``fight_enc``, ``fight_p``
    ``[B, A, F]`` its FIGHT rows' encounters (EncounterId + 1) and probabilities in order; ``live [B]`` a sample with an
    option; per table row ``row_option [B, R]`` its option (-1 none) and ``stale [B, R]`` a written row whose action the
    mask does not allow (filtered out)."""

    on: torch.Tensor
    slot: torch.Tensor
    flags: torch.Tensor
    klass: torch.Tensor
    defer: torch.Tensor
    rslot: torch.Tensor
    mhp: torch.Tensor
    steps: torch.Tensor
    content: torch.Tensor
    fight_enc: torch.Tensor
    fight_p: torch.Tensor
    live: torch.Tensor
    row_option: torch.Tensor
    stale: torch.Tensor


def option_rows(feat, obs: dict[str, torch.Tensor], max_options: int | None = None, max_fights: int = 4,
                kinds: tuple[str, ...] | None = None) -> OptionRows:
    """The options of each sample and what their rows say (module docs, "The options"): the distinct legal slots of a
    sample's written rows (out of combat, of ``kinds`` when given, `kind_mask`, and with a non-NONE legal row), the
    first ``max_options`` (default `ACT_DECK_ROWS`), each with its first `MAX_STEPS` deck rows and its first
    ``max_fights`` FIGHT rows. The class rule and the eligibility are `unit_parts`' (they need the deck). Static
    shapes, no host sync."""
    c, code = table_columns(feat), change_codes(feat)
    t = obs[ACT_DECK].long()
    B, R = t.shape[0], t.shape[1]
    A = R if max_options is None else min(int(max_options), R)
    dev = t.device
    slot, ch = t[..., c["slot"]], t[..., c["change"]]
    mask = obs["mask"]
    n_act = mask.shape[1]
    written = slot > 0
    legal = (mask.gather(1, slot.clamp(0, n_act - 1)) != 0) & (slot < n_act)
    ooc = obs["scalars"][:, feat.col["scalars"]["turn"]].long() == 0
    live = written & legal & ooc[:, None]
    sample = (live & (ch != code["NONE"])).any(1)
    if kinds is not None:
        sample = sample & kind_mask(feat, obs, kinds)
    live = live & sample[:, None]
    # Each live row's option: a new one where the slot changes (an option's rows are adjacent and share its legality).
    prev = torch.cat([torch.full((B, 1), -1, dtype=slot.dtype, device=dev), slot[:, :-1]], 1)
    new = live & (slot != prev)
    opt = new.long().cumsum(1) - 1
    row_ok = live & (opt < A)
    row_option = torch.where(row_ok, opt, -1)
    o = row_option.clamp(min=0)
    b = torch.arange(B, device=dev)[:, None].expand(B, R)
    zero = torch.zeros(B, R, dtype=torch.long, device=dev)
    on = torch.arange(A, device=dev)[None, :] < new.long().sum(1, keepdim=True).clamp(max=A)
    head = row_ok & new  # each option's first row

    def first_of(val: torch.Tensor) -> torch.Tensor:
        return _scatter3(B, A, 1, b, o, zero, head, val)[..., 0]

    def per_option(sel: torch.Tensor, val: torch.Tensor) -> torch.Tensor:
        """``[B, A]``: the sum of ``val`` over each option's rows where ``sel``."""
        at = torch.where(sel, b * A + o, B * A).flatten()
        return torch.zeros(B * A + 1, dtype=torch.long, device=dev).scatter_add(0, at, val.long().flatten())[:-1].view(B, A)

    def rank(sel: torch.Tensor) -> torch.Tensor:
        """Each selected row's place among its option's selected rows (table order)."""
        before = sel.long().cumsum(1) - sel.long()
        return before - first_of(before).gather(1, o)

    is_ = lambda name: ch == code[name]  # noqa: E731
    one = torch.ones(B, R, dtype=torch.long, device=dev)
    slot_o = torch.where(on, first_of(slot), -1)
    head_ch = first_of(ch)
    klass = torch.full_like(head_ch, CLASSES.index("OTHER"))
    for name, k in CLASS_OF.items():
        klass = torch.where(head_ch == code[name], k, klass)
    sc = obs["scalars"]
    grid = sc[:, feat.col["scalars"]["decision_kind"]].long() == feat.enum["decision_kind"]["DECK_SELECT"]
    purpose = sc[:, feat.col["scalars"]["select_purpose"]].long()
    for name, k in GRID_CLASS_OF.items():
        klass = torch.where((grid & (purpose == feat.enum["select_purpose"][name]))[:, None], k, klass)
    deck_row = row_ok & (is_("ADD_CARD") | is_("DUPLICATE_CARD") | is_("REMOVE_CARD") | is_("UPGRADE_CARD") | is_("UPGRADE_ALL")
                         | is_("ADD_RELIC"))
    defer_row = row_ok & (is_("DEFERRED_REMOVE") | is_("DEFERRED_UPGRADE") | is_("DEFERRED_DUPLICATE"))
    fight_row = row_ok & is_("FIGHT") & (t[..., c["enc_id"]] > 0)
    steps = per_option(deck_row, one)
    mhp = per_option(row_ok & is_("MAX_HP"), t[..., c["max_hp_delta"]])
    n_defer = per_option(defer_row, one)
    dop = (torch.where(is_("DEFERRED_REMOVE"), _REMOVE, 0) + torch.where(is_("DEFERRED_UPGRADE"), _UPGRADE, 0)
           + torch.where(is_("DEFERRED_DUPLICATE"), _INSERT, 0))
    defer = torch.where(n_defer == 1, per_option(defer_row, dop), 0)
    resolved = on & (n_defer == 1)
    rslot = torch.where(resolved, resolved.long().cumsum(1) - 1, -1)
    flags = (torch.where(per_option(row_ok & is_("RANDOM"), one) > 0, FLAG_RANDOM, 0)
             | torch.where(per_option(row_ok & is_("DEFERRED"), one) > 0, FLAG_DEFERRED, 0)
             | torch.where(steps > MAX_STEPS, FLAG_OVERFLOW, 0)
             | torch.where(resolved, FLAG_RESOLVED, 0)
             | torch.where((n_defer > 1) | (rslot >= MAX_RESOLVED), FLAG_UNRESOLVED, 0))
    rslot = torch.where(rslot < MAX_RESOLVED, rslot, -1)
    defer = torch.where(rslot >= 0, defer, 0)
    # The deck rows' words, in order.
    card = t[..., c["card_id"]].clamp(0, _ID_MAX)
    upg = t[..., c["upgrades"]].clamp(0, KEY - 1)
    relic = t[..., c["relic_id"]].clamp(0, _ID_MAX)
    op = (torch.where(is_("ADD_CARD") | is_("DUPLICATE_CARD"), _INSERT, 0) + torch.where(is_("REMOVE_CARD"), _REMOVE, 0)
          + torch.where(is_("UPGRADE_CARD"), _UPGRADE, 0) + torch.where(is_("UPGRADE_ALL"), _UPGRADE_ALL, 0)
          + torch.where(is_("ADD_RELIC"), _RELIC, 0))
    cardish = (op == _INSERT) | (op == _REMOVE) | (op == _UPGRADE)
    word = _word(op, torch.where(cardish, card, 0), torch.where(cardish, upg, 0), torch.where(op == _RELIC, relic, 0))
    k = rank(deck_row)
    content = _scatter3(B, A, MAX_STEPS, b, o, k, deck_row & (k < MAX_STEPS), word)
    kf = rank(fight_row)
    F = int(max_fights)
    fsel = fight_row & (kf < F)
    fight_enc = _scatter3(B, A, F, b, o, kf, fsel, t[..., c["enc_id"]])
    fight_p = _scatter3(B, A, F, b, o, kf, fsel, t[..., c["p_permille"]].float() / P_UNIT, dtype=torch.float32)
    z = torch.zeros_like(steps)
    return OptionRows(on, slot_o, torch.where(on, flags, z), torch.where(on, klass, z), torch.where(on, defer, z), torch.where(on, rslot, -1),
                      torch.where(on, mhp, z), torch.where(on, steps, z), content, fight_enc, fight_p, sample, row_option, written & ~legal)


class UnitParts(NamedTuple):
    """`unit_parts`' groups, which `option_units` reads (module docs, "Identical units"). Deck candidates are
    ``[B, C]`` with ``C = 1 + A`` (column 0 the sample's current deck, column 1 + a its option a); the resolved options'
    candidates ``[B, MAX_RESOLVED, DECK_SLOTS]`` (the k-th resolved option, the current deck's slot j's card)."""

    rows: OptionRows
    slots: torch.Tensor  # [B, DECK_SLOTS] the current decks' sorted keys
    relics: torch.Tensor  # [B, Rr] the relic codes, compacted
    scal: torch.Tensor  # [B, S] long: the raw scalars `scalars` names
    scalars: tuple[str, ...]
    eligible: torch.Tensor  # [B] (module docs, "All or none, per class")
    has_group: torch.Tensor  # [B, A] an option with a Y group
    class_on: torch.Tensor  # [B, len(CLASSES)] a class with options, all priceable (with the class rule)
    flags: torch.Tensor  # [B, A] the rows' flags, with UNRESOLVED for a resolution without a candidate
    valid: torch.Tensor  # [B, C] a deck candidate (an eligible sample's current deck, an option with a group but not resolved)
    first: torch.Tensor  # [B, C] the unit of its key (the first candidate in batch order)
    crep: torch.Tensor  # [B * C] each candidate's unit candidate (its flat index)
    cand_valid: torch.Tensor  # [B, MAX_RESOLVED, DECK_SLOTS]
    cand_first: torch.Tensor
    cand_rep: torch.Tensor  # [B * MAX_RESOLVED * DECK_SLOTS]
    cand_word: torch.Tensor  # [B, MAX_RESOLVED, DECK_SLOTS] the candidate's own deck row (a word)
    cand_option: torch.Tensor  # [B, MAX_RESOLVED] the resolved option (its index; -1 none)
    deck_rep: torch.Tensor  # [B] the current deck's group (its first eligible sample; non-eligible samples themselves)
    widths: tuple[torch.Tensor, torch.Tensor]  # 0-dim: the most cards and relics any unit holds (an upper bound)
    base_action: torch.Tensor  # [B, n_act] a legal action without a row of an eligible sample (a group of base_unit)


def unit_parts(feat, obs: dict[str, torch.Tensor], scalars: tuple[str, ...] = SCALARS, max_options: int | None = None,
               max_fights: int = 4, kinds: tuple[str, ...] | None = None, class_rule: bool = True,
               vocab: dict | None = None) -> UnitParts:
    """The options' classes and groups, the eligibility, the resolved options' candidates, every unit's key and group
    (module docs): everything before the pass's host sync. ``vocab``: for Searing Blow's and the unpurgeable curses'
    codes (default `sts_env.vocab_names()`). Integer work, static shapes, no host sync."""
    rows = option_rows(feat, obs, max_options, max_fights, kinds)
    B, A = rows.on.shape
    dev = rows.on.device
    slots, _has = gauntlet.deck_slots(feat, obs, DECK_SLOTS)
    rel = gauntlet.compact_relics(feat, obs["relics"])
    sc = feat.col["scalars"]
    scal = torch.stack([obs["scalars"][:, sc[n]].long() for n in scalars], 1) if scalars else obs["scalars"][:, :0].long()
    # The resolved options' candidates: each distinct card of the current deck the grid would offer.
    K = MAX_RESOLVED
    rk = rows.rslot
    cand_option = torch.full((B, K + 1), -1, dtype=torch.long, device=dev).scatter(
        1, torch.where(rk >= 0, rk, K), torch.where(rk >= 0, torch.arange(A, device=dev).expand(B, A), -1))[:, :K]
    op = torch.where(cand_option >= 0, rows.defer.gather(1, cand_option.clamp(min=0)), 0)  # [B, K]
    distinct = (slots != EMPTY) & torch.cat([torch.ones(B, 1, dtype=torch.bool, device=dev), slots[:, 1:] != slots[:, :-1]], 1)
    code = torch.div(slots, KEY, rounding_mode="floor").clamp(0, _ID_MAX)
    u = slots % KEY
    can, searing = upgrade_table(feat, vocab)
    can = can.to(dev)
    upgradable = can.index_select(0, code.clamp(max=can.shape[0] - 1).flatten()).view_as(code) & ((u == 0) | (code == searing)) & (u < KEY - 1)
    purgeable = torch.ones_like(distinct)
    for cc in _vocab_code("card", UNPURGEABLE, vocab):
        if cc:
            purgeable = purgeable & (code != cc)
    # The shop's purge leaves the bottled cards out too (ShopScreen.java:1020, getGroupWithoutBottledCards): a group is
    # offered while it holds a copy that is not bottled (``cards_b.bottled`` on the DECK rows; at most three bottles).
    if "cards_b" not in obs or "bottled" not in feat.col.get("cards_b", {}):
        raise ValueError("xattn units: the shop's purge reads cards_b.bottled: pass the cards_b table with the observation")
    cc_, L = feat.col["cards"], feat.enum["loc"]
    cards = obs["cards"].long()
    brow = (cards[..., cc_["loc"]] == L["DECK"]) & (cards[..., cc_["card_id"]] > 0) & (obs["cards_b"][..., feat.col["cards_b"]["bottled"]] != 0)
    bkey = cards[..., cc_["card_id"]].clamp(0, _ID_MAX) * KEY + cards[..., cc_["upgrades"]].clamp(0, KEY - 1)
    NB = 4
    bpos = torch.where(brow, brow.long().cumsum(1) - 1, NB).clamp(max=NB)
    bk = torch.full((B, NB + 1), -1, dtype=torch.long, device=dev).scatter(1, bpos, torch.where(brow, bkey, -1))[:, :NB]
    bn = torch.zeros(B, NB + 1, dtype=torch.long, device=dev).scatter(1, bpos, torch.where(brow, cards[..., cc_["count"]].long(), 0))[:, :NB]
    bottled = ((slots[:, :, None] == bk[:, None, :]).long() * bn[:, None, :]).sum(2)  # [B, NC] bottled copies of each slot's card
    gid = (distinct.long().cumsum(1) - 1).clamp(min=0)
    run = torch.zeros(B, slots.shape[1], dtype=torch.long, device=dev).scatter_add(1, gid, (slots != EMPTY).long()).gather(1, gid)
    shop = obs["scalars"][:, sc["decision_kind"]].long() == feat.enum["decision_kind"]["SHOP"]
    purgeable = purgeable & ~(shop[:, None] & (run - bottled <= 0))
    offer = torch.where((op == _REMOVE)[:, :, None], purgeable[:, None, :],
                        torch.where((op == _UPGRADE)[:, :, None], upgradable[:, None, :], (op == _INSERT)[:, :, None]))
    cvalid = distinct[:, None, :] & offer & (op > 0)[:, :, None]  # [B, K, NC]
    no_cand = (op > 0) & ~cvalid.any(2)
    fail = torch.zeros(B, A + 1, dtype=torch.bool, device=dev).scatter(1, torch.where(no_cand, cand_option, A), no_cand)[:, :A]
    flags = rows.flags | torch.where(fail & rows.on, FLAG_UNRESOLVED, 0)
    # The class rule.
    unpriceable = rows.on & ((flags & UNPRICEABLE) != 0)
    NK = len(CLASSES)
    k_of = torch.where(rows.on, rows.klass, NK)
    has_opt = torch.zeros(B, NK + 1, dtype=torch.long, device=dev).scatter_add(1, k_of, rows.on.long())[:, :NK] > 0
    bad = torch.zeros(B, NK + 1, dtype=torch.long, device=dev).scatter_add(1, k_of, unpriceable.long())[:, :NK] > 0
    if class_rule:
        class_on = has_opt & ~bad
        has_group = rows.on & class_on.gather(1, rows.klass.clamp(max=NK - 1))
    else:
        class_on = has_opt
        has_group = rows.on & ((flags & FLAG_UNRESOLVED) == 0)
    eligible = has_group.any(1)
    has_group = has_group & eligible[:, None]
    cvalid = cvalid & has_group.gather(1, cand_option.clamp(min=0))[:, :, None] & (cand_option >= 0)[:, :, None]
    coef = _coefs(dev)
    idx = torch.arange(B, device=dev)
    # The current decks' groups (the non-eligible samples each their own, by a word of their own).
    rep = _groups(torch.cat([slots, rel, scal, torch.where(eligible, 0, idx + 1)[:, None]], 1), coef)
    # The deck candidates: the deck group, the max HP delta, the deck rows' count (capped: an overflowing option is its
    # own, by its flat index) and words; resolved options are keyed apart (their candidates are the units).
    C = A + 1
    z1 = torch.zeros(B, 1, dtype=torch.long, device=dev)
    mhp = torch.cat([z1, rows.mhp], 1)
    steps = torch.cat([z1, rows.steps], 1)
    content = torch.cat([torch.zeros(B, 1, MAX_STEPS, dtype=torch.long, device=dev), rows.content], 1)
    fidx = torch.arange(B * C, device=dev).view(B, C)
    over = torch.where(steps > MAX_STEPS, fidx + 1, 0)
    words = torch.cat([rep[:, None].expand(B, C)[..., None], (mhp + _MHP)[..., None], steps.clamp(max=MAX_STEPS + 1)[..., None],
                       over[..., None], content], 2)
    res = torch.cat([torch.zeros(B, 1, dtype=torch.bool, device=dev), rows.rslot >= 0], 1)
    valid = torch.cat([eligible[:, None], has_group], 1) & ~res
    crep = _groups(torch.where(valid[..., None], words, -1).view(B * C, -1), coef)
    first = valid & (crep == fidx.flatten()).view(B, C)
    # The resolved options' pre-grid decks (their own rows applied), grouped alike; the candidates' exact keys.
    pres = res & torch.cat([torch.zeros(B, 1, dtype=torch.bool, device=dev), has_group], 1)
    prep = _groups(torch.where(pres[..., None], words, -1).view(B * C, -1), coef).view(B, C)
    pre_of = prep.gather(1, (cand_option + 1).clamp(min=0))  # [B, K]
    cword = torch.where((op == _UPGRADE)[:, :, None], _word(op[:, :, None], code[:, None, :], (u + 1)[:, None, :], 0),
                        _word(op[:, :, None], code[:, None, :], u[:, None, :], 0))
    ckey = torch.where(cvalid, (pre_of[:, :, None] << 32) + cword, -1).flatten()
    cand_rep = _exact_groups(ckey)
    cand_first = cvalid & (cand_rep == torch.arange(ckey.shape[0], device=dev)).view_as(cvalid)
    # The widths (upper bounds): the deck's cards plus the inserting steps (a duplicate candidate one more), the relics
    # plus the relic steps.
    opw = rows.content >> 26
    ins = torch.cat([z1, ((opw == _INSERT) & (rows.content != 0)).long().sum(2)], 1)
    radd = torch.cat([z1, (opw == _RELIC).long().sum(2)], 1)
    n_cards = torch.where(valid | pres, (slots != EMPTY).long().sum(1)[:, None] + ins + res.long(), 0)
    n_rel = torch.where(valid | pres, (rel != 0).long().sum(1)[:, None] + radd, 0)
    zero = torch.zeros((), dtype=torch.long, device=dev)
    widths = (n_cards.max() if B else zero, n_rel.max() if B else zero)
    # The baseline actions: legal, no row at all (a row-less action belongs to every class: on when any class is).
    mask = obs["mask"]
    n_act = mask.shape[1]
    tslot = obs[ACT_DECK][..., table_columns(feat)["slot"]].long()
    at = torch.where((tslot > 0) & (tslot < n_act), tslot, n_act)
    has_row = torch.zeros(B, n_act + 1, dtype=torch.bool, device=dev).scatter(1, at, torch.ones_like(at, dtype=torch.bool))[:, :n_act]
    base_action = eligible[:, None] & (mask != 0) & ~has_row
    return UnitParts(rows, slots, rel, scal, tuple(scalars), eligible, has_group, class_on, torch.where(rows.on, flags, 0), valid, first,
                     crep, cvalid, cand_first, cand_rep, torch.where(cvalid, cword, 0), cand_option, rep, widths, base_action)


def eligible_rows(feat, obs: dict[str, torch.Tensor], kinds: tuple[str, ...] | None = None, class_rule: bool = True,
                  vocab: dict | None = None) -> torch.Tensor:
    """``[B]`` bool: the sample is eligible (module docs, "All or none, per class"): out of combat, of ``kinds`` when
    given (`kind_mask`), and with a class of options that is on under ``class_rule`` (the model's
    ``--xattn-class-rule``, default on; off: any non-NONE legal row but a failed resolution). `unit_parts`' own."""
    return unit_parts(feat, obs, (), kinds=kinds, class_rule=class_rule, vocab=vocab).eligible


def unit_exists(feat, obs: dict[str, torch.Tensor], scalars: tuple[str, ...] = SCALARS, max_options: int | None = None,
                parts: UnitParts | None = None, kinds: tuple[str, ...] | None = None, class_rule: bool = True) -> dict[str, torch.Tensor]:
    """The pass's counts (`AUX`; module docs, "Counts and static shapes"): ``XUNIT [B, 1 + A]`` the decks' units (a
    sample's current deck in column 0, its options' decks after), ``XCAND [B, MAX_RESOLVED, DECK_SLOTS]`` the resolved
    options' candidates' units, ``XOPT [B, A]`` the options with a group (one Y group each), ``XBASE [B, n_act]`` the
    baseline actions (legal, no row, of an eligible sample: one Y group each, reading ``base_unit``). A caller sums them
    in its host sync; the units' total is XUNIT's plus XCAND's, the Y groups' XOPT's plus XBASE's. The group counts are
    **before** `resolve`: a resolution that fails afterwards (a candidate's rows failing) leaves its option's slot, and
    its class's, an invalid group slot rather than a smaller count."""
    p = unit_parts(feat, obs, scalars, max_options, kinds=kinds, class_rule=class_rule) if parts is None else parts
    return {"XUNIT": p.first, "XCAND": p.cand_first, "XOPT": p.has_group, "XBASE": p.base_action}


class OptionUnits(NamedTuple):
    """`option_units`' result. Units ``[U, ...]`` (``U`` the cap, or the count; the decks' units first, then the
    candidates'), batch tensors ``[B, ...]``.

    - ``unit_slots [U, DECK_SLOTS + MAX_STEPS + 1]`` long: the deck as sorted keys (`gauntlet.KEY`), `gauntlet.EMPTY`
      past it (and on invalid slots);
    - ``unit_relics [U, Rr + MAX_STEPS + 1]`` long: the relic codes (id + 1), compacted (the added relics after the
      sample's);
    - ``unit_scalars [U, S]`` float32: the evaluator's scalars (`unit_parts`' ``scalars``) divided by their
      `gauntlet_net.SCALAR_DIV`, the max HP delta applied;
    - ``unit_valid [U]``; ``unit_b [U]`` the sample it was built from (-1 invalid); ``unit_missing [U]`` a row of its
      failed (`FLAG_MISSING`);
    - ``unit_of [B, A]``: each option's unit (-1 no group; a resolved option's is -1 until `resolve`); ``base_unit [B]``:
      each eligible sample's current deck's unit (-1 not eligible);
    - ``cand_unit [B, MAX_RESOLVED, DECK_SLOTS]``: each candidate's unit (-1 none); ``cand_option [B, MAX_RESOLVED]``: the
      resolved option it prices (-1 none);
    - ``has_group [B, A]``: an option with a Y group (`unit_parts`; `resolve` may clear a class whose resolution failed);
      ``klass [B, A]``: each option's class (`CLASSES`);
    - ``option_slot [B, A]``: each option's action index (-1 not an option); ``flags [B, A]``; ``n_options [B]``: the
      options with a group per sample, before `resolve` (`unit_exists`' XOPT: a group `resolve` clears is then an
      invalid slot);
    - ``base_action [B, n_act]``: the baseline actions (module docs, "The options": legal, no row, of an eligible
      sample), each a Y group whose unit is ``base_unit`` against the base encounters."""

    unit_slots: torch.Tensor
    unit_relics: torch.Tensor
    unit_scalars: torch.Tensor
    unit_valid: torch.Tensor
    unit_b: torch.Tensor
    unit_missing: torch.Tensor
    unit_of: torch.Tensor
    base_unit: torch.Tensor
    cand_unit: torch.Tensor
    cand_option: torch.Tensor
    has_group: torch.Tensor
    klass: torch.Tensor
    option_slot: torch.Tensor
    flags: torch.Tensor
    n_options: torch.Tensor
    base_action: torch.Tensor


def option_units(feat, obs: dict[str, torch.Tensor], cap: int | None = None, parts: UnitParts | None = None,
                 scalars: tuple[str, ...] = SCALARS, max_options: int | None = None, vocab: dict | None = None,
                 kinds: tuple[str, ...] | None = None, class_rule: bool = True) -> OptionUnits:
    """The evaluator's input of every unit and the options' indices into them (module docs; `OptionUnits`). ``cap``:
    the unit slots (at least the units' count, `unit_exists`' ``XUNIT`` and ``XCAND`` summed; units past it are
    dropped); None reads the count (one host sync). ``parts``: `unit_parts` of the same batch (else computed here with
    ``scalars``, ``max_options``, ``kinds``, ``class_rule``; pass ``scalars=net.cfg.scalars``, the evaluator's own, to
    `unit_parts` or here: `unit_tableau` checks). ``vocab``: for Searing Blow's code (`upgrade_table`).
    With a cap: static shapes, no host sync."""
    p = unit_parts(feat, obs, scalars, max_options, kinds=kinds, class_rule=class_rule, vocab=vocab) if parts is None else parts
    B, C = p.first.shape
    A = C - 1
    K, NC = p.cand_first.shape[1], p.cand_first.shape[2]
    dev = p.first.device
    N1, N2 = B * C, B * K * NC
    flat = torch.cat([p.first.flatten(), p.cand_first.flatten()])
    n = flat.long().sum()
    U = int(n) if cap is None else cap  # a compiled caller's cap stays symbolic (int() would specialize on each value)
    rank = cumsum1d(flat.long()) - 1
    at = torch.where(flat & (rank < U), rank, U)
    cells = torch.zeros(U + 1, dtype=torch.long, device=dev).scatter(0, at, torch.arange(N1 + N2, device=dev))[:U]
    valid = torch.arange(U, device=dev) < n
    is_c = cells >= N1
    d = cells.clamp(max=N1 - 1)
    cc = (cells - N1).clamp(min=0)
    ub = torch.where(is_c, torch.div(cc, K * NC, rounding_mode="floor"), torch.div(d, C, rounding_mode="floor"))
    # Each unit's option (-1 the current deck): its rows, and a candidate's own row after them.
    uj = d - torch.div(d, C, rounding_mode="floor") * C
    ck = torch.div(cc, NC, rounding_mode="floor") - ub * K
    a = torch.where(is_c, p.cand_option.flatten().index_select(0, (ub * K + ck).clamp(0, B * K - 1)), uj - 1)
    has_a = a >= 0
    ai = (ub * A + a.clamp(min=0)).clamp(max=B * A - 1)
    content = torch.where(has_a[:, None], p.rows.content.view(B * A, MAX_STEPS).index_select(0, ai), 0)
    extra = torch.where(is_c, p.cand_word.flatten().index_select(0, cc.clamp(max=N2 - 1)), 0)
    content = torch.cat([content, extra[:, None]], 1)
    mhp = torch.where(has_a, p.rows.mhp.flatten().index_select(0, ai), 0)
    S = MAX_STEPS + 1
    slots = torch.cat([p.slots.index_select(0, ub), torch.full((U, S), EMPTY, dtype=torch.long, device=dev)], 1)
    Rr = p.relics.shape[1]
    rel = torch.cat([p.relics.index_select(0, ub), torch.zeros(U, S, dtype=torch.long, device=dev)], 1)
    missing = torch.zeros(U, dtype=torch.bool, device=dev)
    needs_all = bool(((content >> 26) == _UPGRADE_ALL).any()) if cap is None else True
    if needs_all:
        can, searing = upgrade_table(feat, vocab)
        can = can.to(dev)
    col = torch.arange(NC + S, device=dev)
    rcol = torch.arange(Rr + S, device=dev)
    swaps = [(n, o) for n, o in zip(_vocab_code("relic", tuple(a for a, _ in STARTER_SWAPS), vocab),
                                    _vocab_code("relic", tuple(b for _, b in STARTER_SWAPS), vocab)) if n and o]
    for k in range(S):
        w = content[:, k]
        op = w >> 26
        card = (w >> 17) & _ID_MAX
        upg = (w >> 9) & (KEY - 1)
        key = card * KEY + upg
        # Insert into this step's own slot.
        ins = (op == _INSERT) & (card > 0)
        slots = torch.where((col == NC + k)[None, :] & ins[:, None], key[:, None], slots)
        # Remove one copy (the first match).
        rem = (op == _REMOVE) & (card > 0)
        hit = (slots == key[:, None]) & rem[:, None]
        slots = torch.where(hit & (hit.long().cumsum(1) == 1), EMPTY, slots)
        # Upgrade one copy of (card, upgrades - 1).
        upc = (op == _UPGRADE) & (card > 0) & (upg > 0)
        hit_u = (slots == (key - 1)[:, None]) & upc[:, None]
        slots = torch.where(hit_u & (hit_u.long().cumsum(1) == 1), key[:, None], slots)
        missing = missing | (rem & ~hit.any(1)) | ((op == _UPGRADE) & ~hit_u.any(1)) | (((op == _INSERT) | (op == _REMOVE)) & (card == 0))
        # Upgrade every card that can.
        if needs_all:
            every = op == _UPGRADE_ALL
            code = torch.div(slots, KEY, rounding_mode="floor").clamp(0, can.shape[0] - 1)
            uu = slots % KEY
            up_ok = (slots != EMPTY) & can.index_select(0, code.flatten()).view_as(slots) & ((uu == 0) | (code == searing)) & (uu < KEY - 1)
            slots = torch.where(every[:, None] & up_ok, slots + 1, slots)
        # A relic after the others.
        rid = w & _ID_MAX
        for new, old in swaps:  # the starter swap: the replaced relic out first
            rel = torch.where(((op == _RELIC) & (rid == new))[:, None] & (rel == old), 0, rel)
        rel = torch.where((rcol == Rr + k)[None, :] & (op == _RELIC)[:, None], rid[:, None], rel)
    unit_slots = torch.where(valid[:, None], slots.sort(1).values, EMPTY)
    unit_relics = torch.where(valid[:, None], _compact(rel), 0)
    raw = p.scal.index_select(0, ub)
    if "max_hp" in p.scalars:
        k = p.scalars.index("max_hp")
        raw = torch.cat([raw[:, :k], raw[:, k : k + 1] + mhp[:, None], raw[:, k + 1 :]], 1)
    # Each column by its divisor as a Python float (the same float64 division; no host tensor: a CUDA graph captures this).
    raw = raw.double()
    scaled = torch.stack([raw[:, i] / gauntlet_net.SCALAR_DIV[gauntlet_net.SCALARS.index(s)] for i, s in enumerate(p.scalars)], 1) \
        if p.scalars else raw
    unit_scalars = torch.where(valid[:, None], scaled.float(), 0.0)
    missing = missing & valid
    # Every candidate's unit, and the options' flags (a unit's failed row flags every option that reads it).
    uix = torch.full((N1 + N2 + 1,), -1, dtype=torch.long, device=dev).scatter(0, torch.where(valid, cells, N1 + N2),
                                                                                torch.arange(U, device=dev))[: N1 + N2]
    of = torch.where(p.valid.flatten(), uix[:N1].index_select(0, p.crep), -1).view(B, C)
    cand_unit = torch.where(p.cand_valid.flatten(), uix[N1:].index_select(0, p.cand_rep), -1).view(B, K, NC)
    unit_of = torch.where(p.has_group & (p.rows.rslot < 0), of[:, 1:], -1)
    if U:
        miss = torch.where(unit_of >= 0, missing.index_select(0, unit_of.clamp(min=0).flatten()).view_as(unit_of), False)
    else:
        miss = torch.zeros_like(unit_of, dtype=torch.bool)
    flags = p.flags | torch.where(miss, FLAG_MISSING, 0)
    cand_option = torch.where((p.cand_option >= 0) & p.has_group.gather(1, p.cand_option.clamp(min=0)), p.cand_option, -1)
    return OptionUnits(unit_slots, unit_relics, unit_scalars, valid, torch.where(valid, ub, -1), missing, unit_of, of[:, 0], cand_unit,
                       cand_option, p.has_group, p.rows.klass, p.rows.slot, flags, p.has_group.long().sum(1), p.base_action)


def resolve(u: OptionUnits, tableau: torch.Tensor, enc_id: torch.Tensor, p: torch.Tensor,
            class_rule: bool = True) -> tuple[torch.Tensor, torch.Tensor, torch.Tensor]:
    """The resolved options' winners (module docs, DEFERRED_*): ``(unit_of [B, A], has_group [B, A], base_action
    [B, n_act])``, ``u``'s with each
    resolved option pointed at its candidate whose deck minimizes ``sum_m p[b, m] * mean(D', enc_id[b, m])`` (the
    evaluator's ``mean`` statistic from ``tableau [U, E, S_all]``, `unit_tableau`; ``enc_id``, ``p`` the sample's base
    set ``[B, M]``, `base_encounters`), ties to the first candidate in deck order. A candidate whose rows failed
    (``unit_missing``) is passed over; an option left with none loses its group, and under ``class_rule`` its class
    does in that sample; a sample left with no option group loses its baseline actions' groups too (it is no longer
    eligible). Static shapes, no host sync."""
    B, K, NC = u.cand_unit.shape
    unit_of, has_group = u.unit_of, u.has_group
    A = unit_of.shape[1]
    if tableau.shape[0] == 0:
        has_group = has_group & ~(torch.zeros(B, A + 1, dtype=torch.bool, device=unit_of.device)
                                  .scatter(1, torch.where(u.cand_option >= 0, u.cand_option, A), u.cand_option >= 0)[:, :A])
        return torch.where(has_group, unit_of, -1), has_group, u.base_action & has_group.any(1, keepdim=True)
    mean = tableau[..., gauntlet_net.STATS.index("mean")]  # [U, E]
    cu = u.cand_unit
    ok = (cu >= 0) & ~u.unit_missing.index_select(0, cu.clamp(min=0).flatten()).view_as(cu)
    e = (enc_id.long() - 1).clamp(0, mean.shape[1] - 1)
    w = torch.where(enc_id > 0, p.float(), 0.0)  # [B, M]
    vals = mean[cu.clamp(min=0)[:, :, :, None], e[:, None, None, :]]  # [B, K, NC, M]
    score = (vals * w[:, None, None, :]).sum(-1)
    score = torch.where(ok, score, torch.full_like(score, float("inf")))
    best = score.argmin(-1)  # [B, K]
    win = torch.where(ok.any(-1), cu.gather(2, best[:, :, None])[..., 0], -1)
    opt = u.cand_option
    at = torch.where(opt >= 0, opt, A)
    unit_of = torch.cat([unit_of, torch.full((B, 1), -1, dtype=unit_of.dtype, device=unit_of.device)], 1).scatter(1, at, win)[:, :A]
    failed = (opt >= 0) & (win < 0)
    lost = torch.zeros(B, A + 1, dtype=torch.bool, device=unit_of.device).scatter(1, torch.where(failed, opt, A), failed)[:, :A]
    if class_rule:
        NK = len(CLASSES)
        kl = torch.where(lost, u.klass, NK)
        off = torch.zeros(B, NK + 1, dtype=torch.long, device=unit_of.device).scatter_add(1, kl, lost.long())[:, :NK] > 0
        lost = lost | (has_group & off.gather(1, u.klass.clamp(max=NK - 1)))
    has_group = has_group & ~lost
    return torch.where(has_group, unit_of, -1), has_group, u.base_action & has_group.any(1, keepdim=True)


def evaluator_inputs(u: OptionUnits, width: tuple[int, int] | None = None) -> dict[str, torch.Tensor]:
    """The units as the evaluator's inputs (`gauntlet.INPUTS`: ``cards`` (engine ids), ``upgrades``, ``card_mask``,
    ``relics``, ``relic_mask``, ``scalars``); ``width``: the deck slots and relics read (default all; `UnitParts.widths`
    bounds them: the sorted slots hold every card first, the relics are compacted)."""
    wc, wr = (u.unit_slots.shape[1], u.unit_relics.shape[1]) if width is None else width
    key = u.unit_slots[:, :wc]
    mask = key != EMPTY
    ids = torch.where(mask, torch.div(key, KEY, rounding_mode="floor") - 1, 0).clamp(min=0)
    ups = torch.where(mask, key % KEY, 0)
    rel = u.unit_relics[:, :wr]
    return {"cards": ids, "upgrades": ups, "card_mask": mask, "relics": (rel - 1).clamp(min=0), "relic_mask": rel != 0,
            "scalars": u.unit_scalars}


@torch.no_grad()
def unit_tableau(net, g: dict[str, torch.Tensor], chunk: int = 2048, bf16: bool = True, horizon: str = "now") -> torch.Tensor:
    """``[U, E, S]`` float32: the evaluator's tableau of ``horizon`` for the units' inputs ``g`` (`evaluator_inputs`),
    in chunks, under bfloat16 autocast on CUDA when ``bf16``: what `resolve` and `read_stats` read. The units' scalars
    must be the net's (`option_units` with ``scalars=net.cfg.scalars``): checked on the static shape."""
    if g["scalars"].shape[1] != net.cfg.n_scalars:
        raise ValueError(f"xattn units: {g['scalars'].shape[1]} scalars for a net reading {net.cfg.scalars}: "
                         "build the units with scalars=net.cfg.scalars")
    k = net.cfg.horizons.index(horizon)
    n = g["cards"].shape[0]
    dev = g["cards"].device.type
    outs = []
    for a in range(0, n, chunk):
        with torch.autocast(dev, dtype=torch.bfloat16, enabled=bf16 and dev == "cuda"):
            t = net(*(g[x][a : a + chunk] for x in gauntlet.INPUTS))
        outs.append(t[:, k].float())
    if not outs:
        return torch.zeros(0, net.cfg.n_encounters, gauntlet_net.N_RAW, device=g["cards"].device)
    return outs[0] if len(outs) == 1 else torch.cat(outs)


# ---- the encounters ------------------------------------------------------------------------------------------------
def _encounter_candidates(feat, obs: dict[str, torch.Tensor], boss_codes: tuple[int, int, int] | None = None):
    """Every candidate of the base set per sample, ``(enc [B, K], role [B, K], p [B, K] float32, valid [B, K],
    rank [B, K])``: the bag rows, the shown boss (while it is ahead), the three Act 3 bosses (at A20 in Act 3 before the
    second boss's room, when not the shown one): `base_encounters`' boss rule."""
    bc, sc = feat.col["bags"], feat.col["scalars"]
    bg = obs["bags"].long()
    bag, ident, pp = bg[..., bc["bag"]], bg[..., bc["id"]], bg[..., bc["p"]]
    hall = (bag == BAG_NEXT_MONSTER) & (pp > 0) & (ident > 0)
    elite = (bag == BAG_NEXT_ELITE) & (pp > 0) & (ident > 0)
    s = obs["scalars"]
    boss = s[:, sc["act_boss_id"]].long()
    act, asc = s[:, sc["act"]].long(), s[:, sc["ascension"]].long()
    floor, turn = s[:, sc["floor"]].long(), s[:, sc["turn"]].long()
    codes = act3_boss_codes() if boss_codes is None else boss_codes
    in_trio = (boss == codes[0]) | (boss == codes[1]) | (boss == codes[2])
    # The shown boss is behind the player out of combat on or past its floor (its reward screen, the boss chest) or in
    # a boss room (a Secret Portal's early one); at A20 the second Act 3 boss's room is floor 51 (the double boss adds a
    # floor) and shows that boss from its entry on (`act_boss_id` is bossKey).
    boss_floor = torch.zeros_like(act)
    for a, f in BOSS_FLOORS.items():
        boss_floor = torch.where(act == a, f, boss_floor)
    ooc = turn == 0
    room_boss = s[:, sc["room_kind"]].long() == feat.enum["room_symbol"]["BOSS"]
    beaten = ooc & (((boss_floor > 0) & (floor >= boss_floor)) | room_boss)
    second = (act == 3) & (floor > BOSS_FLOORS[3])
    a20 = (act == 3) & (asc >= 20) & in_trio & ~second
    extra = torch.stack([torch.full_like(boss, c) for c in codes], 1)
    x_ok = a20[:, None] & (extra != boss[:, None])
    B = boss.shape[0]
    one = torch.ones(B, 1, dtype=torch.float32, device=boss.device)
    enc = torch.cat([ident, boss[:, None], extra], 1)
    role = torch.cat([torch.where(elite, ELITE, HALLWAY), torch.full_like(boss[:, None], BOSS), torch.full_like(extra, BOSS)], 1)
    p = torch.cat([pp.float() / BAG_UNIT, one, one.expand(B, 3) * 0.5], 1)
    valid = torch.cat([hall | elite, ((boss > 0) & ~beaten)[:, None], x_ok], 1)
    rank = torch.cat([torch.where(elite, 2, 1), torch.full_like(boss[:, None], 4), torch.full_like(extra, 3)], 1)
    return enc, role, p, valid, rank


def base_encounters(feat, obs: dict[str, torch.Tensor], max_enc: int,
                    boss_codes: tuple[int, int, int] | None = None) -> tuple[torch.Tensor, torch.Tensor, torch.Tensor]:
    """Each sample's base set (module docs, "The encounters"): ``(enc_id [B, max_enc] long, role [B, max_enc] long,
    p [B, max_enc] float32)``, ``enc_id`` the EncounterId + 1 (0 padding, with p 0 and role 0).

    **The bosses** (``scalars.act_boss_id`` is the engine's bossKey: in Act 3 at A20 it stays the first boss through its
    fight and its reward screen and becomes the second only when the second boss's room is entered, floor 51): the shown
    boss at p 1 while it is ahead, that is but out of combat on or past its act's floor (`BOSS_FLOORS`: its reward
    screen, the boss chest) or in a boss room (a Secret Portal's); in Act 3 at A20, until the second boss's room
    (floor <= 50), the act's other two bosses at p 1/2 each. So at A20 in Act 3: floor <= 49, or 50 in combat, the
    shown boss and the other two; 50 out of combat (the first boss's reward), the other two only; 51 in combat, the
    shown boss (the second) alone; after it, out of combat, none (the fights ahead are Act 4's, the bags' if any). Below
    A20, the one boss until it is beaten. The same "until beaten" holds at the Act 1 and 2 boss rewards and chests.

    **Order**: the shown boss, then the other Act 3 bosses (A20, in `ACT3_BOSSES`' order), then the elites, then the
    hallway encounters, each role by descending p and ties in table order; padding last. **The cap**: past
    ``max_enc`` entries are dropped from the end (the least likely hallway fights first); `live_encounters` counts
    them before the cap. ``boss_codes``: the Act 3 bosses' codes (default `act3_boss_codes`). Static shapes, no host
    sync."""
    enc, role, p, valid, rank = _encounter_candidates(feat, obs, boss_codes)
    score = torch.where(valid, rank.double() * 2 + p.double(), -1.0)
    order = torch.sort(score, dim=1, descending=True, stable=True)[1]
    K = enc.shape[1]
    if max_enc > K:
        order = torch.cat([order, torch.zeros(enc.shape[0], max_enc - K, dtype=torch.long, device=enc.device)], 1)
    order = order[:, :max_enc]
    ok = valid.gather(1, order)
    if max_enc > K:
        ok[:, K:] = False
    return (torch.where(ok, enc.gather(1, order), 0), torch.where(ok, role.gather(1, order), 0),
            torch.where(ok, p.gather(1, order), 0.0))


class EncounterSet(NamedTuple):
    """`encounter_set`: the base set ``[B, M]`` (`base_encounters`) and each option's extras ``[B, A, F]`` (its FIGHT
    rows in table order: role `FIGHT`, ``fight_p`` = ``p_permille / 1000``; 0 padding)."""

    enc: torch.Tensor
    role: torch.Tensor
    p: torch.Tensor
    fight_enc: torch.Tensor
    fight_p: torch.Tensor


def encounter_set(feat, obs: dict[str, torch.Tensor], max_enc: int, max_options: int | None = None, max_fights: int = 4,
                  boss_codes: tuple[int, int, int] | None = None, rows: OptionRows | None = None,
                  kinds: tuple[str, ...] | None = None) -> EncounterSet:
    """Each sample's encounters (module docs, "The encounters"): its base set (``max_enc`` entries, `base_encounters`'
    order and cap) and its options' FIGHT extras (``max_fights`` per option; later FIGHT rows are dropped), option a
    being `option_rows`' option a (``rows``: those of the same batch, e.g. `UnitParts.rows`, else computed with
    ``max_options`` and ``kinds``). Option a's set is its extras then the base set (`option_encounters`). Static
    shapes, no host sync."""
    enc, role, p = base_encounters(feat, obs, max_enc, boss_codes)
    r = option_rows(feat, obs, max_options, max_fights, kinds) if rows is None else rows
    return EncounterSet(enc, role, p, r.fight_enc, r.fight_p)


def option_encounters(es: EncounterSet) -> tuple[torch.Tensor, torch.Tensor, torch.Tensor]:
    """``(enc_id, role, p)``, each ``[B, A, F + M]``: option a's extras (role `FIGHT`) then the base set, as
    `read_stats` reads them per option (``B x A x (F + M)`` entries: pass a tight ``max_options``)."""
    B, A, F = es.fight_enc.shape
    M = es.enc.shape[1]
    enc = torch.cat([es.fight_enc, es.enc[:, None, :].expand(B, A, M)], 2)
    role = torch.cat([torch.where(es.fight_enc > 0, FIGHT, 0), es.role[:, None, :].expand(B, A, M)], 2)
    p = torch.cat([es.fight_p, es.p[:, None, :].expand(B, A, M)], 2)
    return enc, role, p


def live_encounters(feat, obs: dict[str, torch.Tensor], boss_codes: tuple[int, int, int] | None = None) -> torch.Tensor:
    """``[B]`` long: each sample's live base encounters **before** `base_encounters`' cap: a group's Y encounters are
    ``min(live, max_enc)`` plus its option's FIGHT extras (at most ``max_fights``), each times the statistics read."""
    return _encounter_candidates(feat, obs, boss_codes)[3].long().sum(1)


def read_stats(tableau: torch.Tensor, enc_id: torch.Tensor, unit_of: torch.Tensor, stats: tuple[str, ...]) -> torch.Tensor:
    """``[B, A, M, len(stats)]`` float: the statistics ``stats`` (names of `gauntlet_net.STATS`: q05, q15, q30, q50,
    mean, p_death) of option a's unit (``unit_of [B, A]``, -1 none; after `resolve`) against encounter m, read from
    ``tableau [U, E, S_all]`` (`unit_tableau`); ``enc_id`` (the EncounterId + 1, 0 padding) is ``[B, M]`` (every option
    against the sample's set, e.g. the base) or ``[B, A, M]`` (each option its own, `option_encounters`). Zeros where
    the option or the encounter is padding. A gather of the cells alone: no ``[B, A, E, S]`` intermediate."""
    si = [gauntlet_net.STATS.index(s) for s in stats]
    B, A = unit_of.shape
    e3 = enc_id[:, None, :].expand(B, A, enc_id.shape[1]) if enc_id.dim() == 2 else enc_id
    M = e3.shape[2]
    if tableau.shape[0] == 0 or not si:
        return torch.zeros(B, A, M, len(si), dtype=tableau.dtype, device=tableau.device)
    t = torch.stack([tableau[..., k] for k in si], -1)  # [U, E, k]
    u = unit_of.clamp(min=0)[:, :, None].expand(B, A, M)
    e = (e3.long() - 1).clamp(0, tableau.shape[1] - 1)
    out = t[u, e]  # [B, A, M, k]
    on = (unit_of >= 0)[:, :, None] & (e3 > 0)
    return torch.where(on[..., None], out, torch.zeros((), dtype=out.dtype, device=out.device))
