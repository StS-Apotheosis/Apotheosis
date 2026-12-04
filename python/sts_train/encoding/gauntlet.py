"""The frozen deck evaluator's feature path (``ppo.py --gauntlet PATH``; off by default, and then the network is
the one of before bit for bit: no module, no buffer, no work).

**What it adds.** A deck evaluator ``GauntletNet`` (`sts_train.gauntlet_net`, trained apart by `gauntlet_train`,
frozen here; `sts_train/gauntlet_stub.py`, a stand-in of the same interface, remains for tests and costing) predicts
how a deck with its relics fights every encounter now and at later milestones. The user's research idea: the
drafting policy should see, for each card it is offered, how taking it changes those predictions; and the macro
critic W, which prices a card pick at the next fight's first decision (the search's leaf) and is read at every
fight's end (the combat exit term), should see the deck's tableau there too. So the evaluator runs on

- every observation's current deck, at every decision, by the evaluator's own builder's rule
  (`gauntlet_net.batch_from_obs`; `deck_counts` mirrors it card for card, a test compares them): out of combat its
  DECK rows (the master deck, written at every out-of-combat decision of act and run episodes:
  `crates/sts-env/src/sts/encode.rs`), in combat (no DECK row) the union of its piles' rows (`PILE_LOCS`: the hand,
  draw, discard and exhaust piles, the cards in play, held aside or picked; not a grid's rows, which repeat a pile's,
  nor a card choice's) less the status cards and less the surplus over the master deck's size taken from the hand
  (the cards a fight's start made); each row expanded by its count, upgrades included; the relics; the scalars max
  HP, act, floor, gold, divided by `SCALAR_DIV`: ``u(deck)``, injected into the GLOBAL token through ``gauntlet_g``;
- the deck plus each offered card, for every OFFER_REWARD or OFFER_SHOP card row that a legal SELECT_CARD action
  addresses (a card reward's picks, the shop's cards; the reward screen's card items are CHOOSE_OPTION actions on
  their item, so their cards get none): ``u(deck + card) - u(deck)``, injected into that SELECT_CARD action's token
  through ``gauntlet_a``;
- the deck minus one copy of each removable card, at a deck grid whose ``select_purpose`` is REMOVE (Neow's
  removal, the shop's purge, the events' removals): GRID rows of ``group`` DECK addressed by a legal SELECT_CARD;
  the copy removed is the first deck card with the row's id and upgrades: ``u(deck - card) - u(deck)``, into that
  SELECT_CARD's token through the same ``gauntlet_a``.

The options exist only where DECK rows do (out of combat). A sample with no card row at all (an empty slot of a
padded batch) has no unit. **Not handled (follow-ups):** the upgrade grid (a Smith, Apotheosis-like events: UPGRADE,
deck - card + card+, as simple as a remove), the transform grids (TRANSFORM: Neow's, Astrolabe's, the events'; the
result is random, so an expectation over the pool), the duplicate grid (Dolly's Mirror: DUPLICATE, an add), The
Library's twenty (GRID rows of ``group`` OFFER_GRID: an add), and the removal's later picks seeing the picks before
them (each pick is priced against the full deck).

**Options at the roots** (``--gauntlet-options``, `TransformerAgent.gauntlet_line`). By default (``roots``) the
options are priced at the trainer's own decisions (the rollout's roots, the learner's minibatches, evaluation) and
so at every search root, whose prior and value are the trainer's own pass; the search's line passes (every leaf
and line node of `search.Lookahead`, combat and macro, the exit term's W passes included) price none, while every
deck is still evaluated (W reads the tableau at every leaf). **The mismatch this makes:** a pick taken inside a
search line (a card reward a macro line meets, a shop at a later ply) is made by the policy with zero deltas on its
SELECT_CARD tokens, as a flag-off model would see it, so the lines play a slightly different (delta-blind) policy
than the roots, and a leaf reached through such a pick is valued as that policy's continuation. The roots' own
choices, which the targets train, see the deltas. ``all`` prices the options inside the lines too (measured: most
of the feature's cost, the macro lines' many offers).

**The features.** ``u = LayerNorm(features) / sqrt(F)`` (no affine; ``F`` the evaluator's feature width,
`GauntletNet.feature_dim`: 2,080 = 5 x 68 x 6 + 5 x 8; the stub's 2,070): the evaluator's units are HP and
probabilities, its width two thousand, and Adam moves every
weight by about the learning rate per step whatever the gradient's scale, so a projection of raw features would
move the tokens by ``lr * sum |f|`` per step (hundreds of times an embedding row's); normalized and scaled, the
projection's first steps move a token about as much as the encoder's own rows do. A delta is the difference of two
normalized vectors, so a card that changes nothing reads exactly zero.

**The projections.** ``gauntlet_g`` and ``gauntlet_a`` are bias-free ``F -> d`` maps whose weights start at exactly
zero (built from ``torch.zeros``: no draw from the global RNG, so a fresh model's other weights are the flag-off
model's), so a checkpoint grown into the flag (``--init-ckpt`` with ``--init-grow 1``: `eval.grow_state` keeps the
new parameters' initial values; `TransformerAgent.zero_on_grow` names them) computes the checkpoint's function
exactly: every injected vector is zero, added to the token's vector. The trainer's optimizer and the EMA see them
as any other parameter, but for their rate: ``--gauntlet-lr-mult M`` other than 1 (the default: one group, as
before) gives them an Adam group of their own at M times the learning rate (`ppo.make_optimizer`).

**The evaluator is frozen**: built from PATH (`load_evaluator`, under a forked RNG), eval mode, no parameter
requiring a gradient, called under ``torch.no_grad``; it is kept out of the agent's module registry (`Evaluator`
held as a plain attribute, as the compiled trunks are), so it is in no state dict, no ``parameters()``, no
optimizer, no EMA, no rank broadcast; ``TransformerAgent._apply`` moves it with the agent. The checkpoint's args
carry ``gauntlet`` (the path) and ``gauntlet_sha256`` (the file's digest): `models.build_agent` rebuilds the agent
with the evaluator from the path and refuses a file whose digest differs, so evaluation (`eval.load_checkpoint`),
the EMA's checkpoints and the side loops know it. `export_numpy` refuses such a checkpoint (the bridge's numpy
pass has no evaluator: notes/communication-mod-notes.md's TODO).

**How it rides the passes.** The evaluator's work units are three auxiliary "types" of the featurizer (`AUX`):
``GDECK`` (one per group of identical decks), ``GOPT`` (one per group of identical options) and ``GBASE`` (one per
deck group with an option: its deck again, beside the options). They are counted beside the token types
(`Featurizer.exists`, `Featurizer.counts`), so the one host sync of a jagged pass reads their totals with the
tokens' (`graphs.size_parts`; they are not tokens: a sample's length leaves them out), and a graphed pass rounds each
total up (`aux_cap`, else the bucket's rows / 32, at least 8, times a power of two) and captures per key as for the
tokens. `TransformerAgent.jagged_heads` then builds the units eagerly, before the pass (`Featurizer.gauntlet_units`:
integer work, static shapes, every type at least 2 slots, invalid past its units), evaluates them (`evaluate`, in
chunks; eager by default: `Evaluator`) and hands the units' indices (`INDEX_KEYS`) and the features to the policy's
compiled function as inputs, whose featurizer does no unit work: the
function keeps one input structure whatever the batch holds (no unit, no option, a line's or a root's pass), so it
compiles as often as without the flag (the review's finding: unit work inside it multiplied its variants past
Dynamo's recompile limit, each caps pattern, each size class of the options' sort). The padded layout's pass
(eager) builds and evaluates its units in its featurizer. The model adds the projected vectors after the token
encoder (`inject`), before the trunk, in both layouts; the search's pool batches go through the same passes. A deck
of more than `DECK_SLOTS` cards is cut to its first `DECK_SLOTS` in the table's row order (in combat, a piles' union
past 64 cards, an Anger loop's, loses its last piles' rows: a follow-up could cut by priority).

**Identical decks** (`deck_groups`). Most rows of a pass share their deck with another row (the search's lines of one
root, a fight's decisions in the learner's minibatches), so a pass evaluates each distinct deck once: every sample's
deck becomes sorted slot keys (the evaluator is a set function; the sort only fixes the order), and the samples whose
slots, relics, scalars and combat flag are equal form a group whose first sample (in batch order) holds the group's
unit; a 64-bit hash sorts them on the device and a check of every member against its group's first voids the groups
(every sample its own unit) on a collision, as `graphs.row_groups` does. The count of groups rides the pass's one host
sync (a group's first row is always a distinct row of the runner's row dedup, and the combat flag keeps groups inside
one stack, so every sub-batch's count is the batch's; the rows `forward_with_w` appends to the macro sub-batch count
their own groups: `graphs.size_parts`).

**Identical options** (`option_groups`). The search's macro lines price the offers of many rows (a reward screen in
every determinized world, a shop at every ply of a line), so the options are grouped too, by exact key: the deck
group, the card with its upgrades, add or remove; each group is evaluated once, at its first pair, and every
SELECT_CARD of the group reads it (``act_unit``). Each deck group with an option is evaluated a second time beside
the options (``GBASE``), at their precision, and an option's delta is its unit minus its group's base.

**Widths** (`WIDTHS`, `widths`). The evaluator reads each unit's deck slots and relics; padded to the tables'
sizes (`DECK_SLOTS` + 1 slots, 48 relic rows) most of its tokens would be padding, so a pass reads the largest deck
and the most relics of its batch in the same host sync (`graphs.size_parts`, last; an upper bound for every
sub-batch: `combine_width`) and the units carry that many: the sorted slots hold every card first, the relics are
moved to the front. A graphed pass rounds them to 8, 16, 24, 32, 48 or 64 (`width_cap`) and captures per key; the
padded layout (no host sync of its own for them) reads the tables' sizes. The evaluator is a set function, so a
width changes nothing but float reassociation.

**Precision.** The decks (every decision's, the bulk of the work: every row of every search pass) run under
bfloat16 autocast on CUDA by default (``--gauntlet-bf16 1``; `Evaluator`); the options and the bases run in float32,
since a delta is the small difference of two near vectors, which bfloat16's rounding (about 2e-3 relative per
operation) would blur (``--gauntlet-bf16 2`` runs them in bfloat16 too, 0 everything in float32).
"""

from __future__ import annotations

import hashlib
import importlib

import torch
import torch.nn.functional as F
from torch import nn

from .. import gauntlet_net

# The featurizer's auxiliary unit types (module docs): the deck groups, the option groups, the deck groups with options
# (their bases); and the pass's evaluator widths (module docs "Widths": maxima, read in the same host sync).
AUX = ("GDECK", "GOPT", "GBASE")
WIDTHS = ("GWCARD", "GWRELIC")
# `--gauntlet-options`: where the options are priced (module docs).
OPTION_MODES = ("roots", "all")
# The deck's slots per evaluation (an added card takes one more).
DECK_SLOTS = 64
# The scalars the evaluator reads, in its order (`scalars` columns), and their divisors (the evaluator's input is the
# value divided by them: `gauntlet_net.scalars_of`).
SCALAR_COLUMNS = gauntlet_net.SCALARS
SCALAR_DIV = gauntlet_net.SCALAR_DIV
# Card rows whose SELECT_CARD adds the card to the deck.
ADD_LOCS = ("OFFER_REWARD", "OFFER_SHOP")
# In combat (no DECK rows) the deck is the union of the piles' rows: the hand, the draw pile (its known and grouped
# rows), the discard and exhaust piles, the cards in play, held aside or picked by a hand select. A grid's rows
# (GRID) repeat a pile's cards and a card choice's (OFFER_CHOICE) are none yet, so neither counts.
PILE_LOCS = ("HAND", "DRAW", "DISCARD", "EXHAUST", "LIMBO", "SET_ASIDE", "SELECTED")


def file_digest(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def load_evaluator(path: str, expect: str | None = None) -> nn.Module:
    """The evaluator saved at ``path`` (`gauntlet_net.GauntletNet.save`'s format, or the stub's ``{"module", "class",
    "args", "state"}``), frozen, on the CPU. Built under a forked RNG (its layers' initialisation draws nothing from
    the trainer's stream). ``expect``: the digest the checkpoint recorded (`file_digest`); a file that differs is
    refused."""
    if expect is not None:
        got = file_digest(path)
        if got != expect:
            raise RuntimeError(f"--gauntlet {path}: its sha256 {got[:16]} is not the {expect[:16]} the checkpoint was trained with")
    ck = torch.load(path, map_location="cpu", weights_only=False)
    with torch.random.fork_rng(devices=[]):
        if ck.get("format") == gauntlet_net.FORMAT:  # the real evaluator's own file (`GauntletNet.save`)
            net = gauntlet_net.GauntletNet.load(path, map_location="cpu")
        else:  # ``{"module", "class", "args", "state"}`` (the stub's)
            net = getattr(importlib.import_module(ck["module"]), ck["class"])(**ck["args"])
            net.load_state_dict(ck["state"])
    net.eval()
    net.requires_grad_(False)
    return net


class Projection(nn.Module):
    """A bias-free ``F -> d`` map whose weight starts at zero (module docs)."""

    def __init__(self, f: int, d: int):
        super().__init__()
        self.weight = nn.Parameter(torch.zeros(d, f))

    def forward(self, x: torch.Tensor) -> torch.Tensor:
        return F.linear(x, self.weight)


# The evaluator's inputs among a batch's units (`units`), in its argument order.
INPUTS = ("cards", "upgrades", "card_mask", "relics", "relic_mask", "scalars")


class Evaluator(nn.Module):
    """The frozen evaluator and the features' normalization (module docs): ``units -> u [U, F]`` (float32, or the
    evaluator's own float dtype if wider). ``bf16`` (``--gauntlet-bf16``): 0 float32; 1 (the default) the decks under
    bfloat16 autocast on CUDA, the options and their bases in float32; 2 all of them in bfloat16 (the normalization in
    float32 always); a call may override it (`inject`). Building one turns torch's fused fast path of
    ``nn.TransformerEncoderLayer`` off for the process (`torch.backends.mha.set_fastpath_enabled`): the fused kernel
    materializes every attention matrix, 4 GiB for a large search pass, where the plain path's SDPA does not; the
    policy uses no ``nn.MultiheadAttention``.

    It runs outside the policy's compiled function (`evaluate`, called by `TransformerAgent.jagged_heads` before the
    compiled pass, whose input its features are: a graph break inside would leave the rest of the pass eager) and feeds
    the evaluator `CHUNK` units at a time, so a search pass of ten thousand units holds one chunk's activations (the
    CUDA graphs capture the chunks' kernels as any others: an eager evaluator replays bit for bit). **Eager by
    default** (``--gauntlet-compile 0``): `compile` (``--gauntlet-compile 1``, with the trunk's,
    `TransformerAgent.compile_trunk`) compiles the evaluator's own function with dynamic shapes (the chunk, the deck
    slots, the relics), 1.7x faster per unit (2.2 against 3.8 us at 2,048 units of 37 cards and 16 relics, bf16, a
    5090), but Inductor failed on one of its dynamic-width specializations in the first gauntlet run (g8, update 5:
    ``CantSplit: 128*s2 + 128*s63 + 128 not divisible by s2 + s63 + 1``, a token count of two symbols), so a run
    uses it only knowingly."""

    CHUNK = 2048

    def __init__(self, net: nn.Module, bf16: int = 1):
        super().__init__()
        self.net = net.eval().requires_grad_(False)
        self.dim = int(net.feature_dim)
        self.scale = self.dim**-0.5
        mode = int(bf16)
        if mode not in (0, 1, 2):
            raise ValueError(f"--gauntlet-bf16 is 0, 1 or 2, not {bf16}")
        self.bf16, self.bf16_options = mode >= 1, mode >= 2
        self._features = None  # `compile`'s function, or None: the net's own
        torch.backends.mha.set_fastpath_enabled(False)

    def compile(self, **kwargs) -> None:
        self._features = torch.compile(self.net.features, dynamic=True, **kwargs)

    def forward(self, g: dict, bf16: bool | None = None) -> torch.Tensor:
        dev = g["cards"].device.type
        bf16 = self.bf16 if bf16 is None else bf16
        fn = self._features or self.net.features
        n = g["cards"].shape[0]
        outs = []
        with torch.no_grad():
            for a in range(0, n, self.CHUNK):
                with torch.autocast(dev, dtype=torch.bfloat16, enabled=bf16 and dev == "cuda"):
                    f = fn(*(g[k][a : a + self.CHUNK] for k in INPUTS))
                outs.append(f.float() if f.dtype in (torch.bfloat16, torch.float16) else f)
            if not outs:
                return g["scalars"].new_zeros(0, self.dim)
            f = outs[0] if len(outs) == 1 else torch.cat(outs)
            return F.layer_norm(f, (self.dim,)) * self.scale


def aux_cap(n: int, rows: int) -> int:
    """A graphed pass's slots for ``n`` units of an auxiliary type in a bucket of ``rows`` samples (module docs)."""
    if n == 0:
        return 0
    c = max(8, rows // 32)
    while c < n:
        c *= 2
    return c


def width_cap(name: str, n: int, full: int) -> int:
    """A graphed pass's evaluator width for a maximum ``n`` (`WIDTHS`): the smallest of 8, 16, 24, 32, 48, 64 (and
    ``full``, the table's) that holds it, so few keys repeat."""
    for c in (8, 16, 24, 32, 48, 64):
        if c >= n:
            return min(c, full)
    return full


def without_aux(caps: dict) -> dict:
    """``caps`` without the evaluator's entries (a pass with no deck)."""
    return {k: v for k, v in caps.items() if k not in AUX and k not in WIDTHS}


def combine_width(k: str, a: int, b: int, op) -> int:
    """`graphs.StaticRunner`'s sums and differences of per-type totals between sub-batches: a width (`WIDTHS`, an
    upper bound) stays the batch's, every count combines by ``op``."""
    return a if k in WIDTHS else op(a, b)





def deck_counts(feat, cards: torch.Tensor, scalars: torch.Tensor) -> torch.Tensor:
    """``[B, R]`` long: each card row's cards in its sample's deck (module docs), `gauntlet_net.batch_from_obs`'s
    rule to the card: out of combat the DECK rows' counts; in combat (no DECK row) the piles' rows (`PILE_LOCS`) less
    the status cards (`gauntlet_net.STATUS_IDS`) and less the surplus over ``scalars.deck_size`` taken from the hand
    (the cards whose cost this turn is below their cost first, then the hand's first rows). Static shapes and no
    host tensor (a CUDA graph captures it): the codes are Python constants."""
    cc, L = feat.col["cards"], feat.enum["loc"]
    B, R = cards.shape[0], cards.shape[1]
    cid = cards[:, :, cc["card_id"]].long()
    loc = cards[:, :, cc["loc"]].long()
    deck = (loc == L["DECK"]) & (cid > 0)
    has_deck = deck.any(1, keepdim=True)
    pile = torch.zeros_like(deck)
    for name in PILE_LOCS:
        pile = pile | (loc == L[name])
    pile = pile & (cid > 0) & ~has_deck
    for s in gauntlet_net.STATUS_IDS:
        pile = pile & (cid - 1 != s)
    cnt = torch.where(deck | pile, cards[:, :, cc["count"]].long().clamp(min=0), 0)
    surplus = torch.where(has_deck[:, 0], 0, cnt.sum(1) - scalars[:, feat.col["scalars"]["deck_size"]].long()).clamp(min=0)
    hand = pile & (loc == L["HAND"])
    cost, cft = cards[:, :, cc["cost"]].long(), cards[:, :, cc["cost_for_turn"]].long()
    r = torch.arange(R, device=cards.device, dtype=torch.float32)
    score = torch.where(hand, 2.0 * ((cft < cost) & (cost >= 0)).float() + (R - r) / (R + 1), torch.full_like(r, -1.0))
    # Each hand row's rank in batch_from_obs's stable descending argsort of the scores, without a sort (Inductor's
    # in-kernel sort over a dynamic row count sends ptxas into minutes): the rows scoring higher, plus the earlier
    # rows scoring the same. The hand is the table's first `HAND_ROWS` rows (the encoder's layout), so only those
    # are ranked; every other row scores -1, below every hand row, and is never cut.
    H = min(HAND_ROWS, R)
    sh = score[:, :H]
    j = torch.arange(R, device=cards.device)
    ahead = (score[:, None, :] > sh[:, :, None]) | ((score[:, None, :] == sh[:, :, None]) & (j[None, None, :] < j[:H, None]))
    rank = ahead.long().sum(2)  # [B, H]
    cut = torch.cat([hand[:, :H] & (rank < surplus[:, None]), torch.zeros_like(hand[:, H:])], 1)
    return torch.where(cut, 0, cnt)


def widths(feat, obs: dict[str, torch.Tensor]) -> tuple[torch.Tensor, torch.Tensor]:
    """The pass's evaluator widths (`WIDTHS`, module docs "Widths"): the largest deck (cut at `DECK_SLOTS`) and the
    most relics of any sample, as 0-dim tensors (an upper bound for every subset of the batch)."""
    z = obs["cards"].new_zeros(1, dtype=torch.long)
    deck = deck_counts(feat, obs["cards"], obs["scalars"]).sum(1).clamp(max=feat.gauntlet_slots)
    rel = (obs["relics"][:, :, feat.col["relics"]["relic_id"]] != 0).long().sum(1)
    return torch.cat([deck, z]).max(), torch.cat([rel, z]).max()


# The card table's hand rows (rows 0-9: `crates/sts-env/src/layout.rs` MAX_HAND), the only rows `deck_counts` cuts.
HAND_ROWS = 10


def compact_relics(feat, relics: torch.Tensor) -> torch.Tensor:
    """``[B, Rr]`` long: the relic ids (``relic_id`` + 1, 0 none) moved to the front in row order, as
    `gauntlet_net.batch_from_obs`'s stable sort does (a running count and a scatter: no sort, see `deck_counts`)."""
    rid = relics[:, :, feat.col["relics"]["relic_id"]].long()
    B, Rr = rid.shape
    ok = rid != 0
    pos = torch.where(ok, ok.long().cumsum(1) - 1, Rr)
    return torch.zeros(B, Rr + 1, dtype=torch.long, device=rid.device).scatter(1, pos, torch.where(ok, rid, 0))[:, :Rr]


# A deck slot's key: the card's id column (id + 1) times KEY plus its upgrades (clamped); EMPTY past the deck.
KEY = 256
EMPTY = 1 << 40
# The deck groups' hash: odd coefficients from a fixed seed, one per word (the slots, the relic rows, the scalars, the
# turn flag: at most HASH_WORDS).
HASH_SEED, HASH_WORDS = 0x6A71, 256


def hash_coefs(device=None) -> torch.Tensor:
    """The deck groups' hash coefficients (`HASH_WORDS` odd int64 from `HASH_SEED`): `Featurizer.enable_gauntlet`'s
    ``g_coef``, made afresh (for a featurizer without the flag: `xattn_units`)."""
    g = torch.Generator().manual_seed(HASH_SEED)
    return (torch.randint(0, 1 << 62, (HASH_WORDS,), generator=g) * 2 + 1).to(device)


def deck_slots(feat, obs: dict[str, torch.Tensor], n: int) -> tuple[torch.Tensor, torch.Tensor]:
    """Each sample's deck as sorted slot keys (`deck_groups`' first step): ``(slots [B, n] long, has [B] bool)``, the
    cards of `deck_counts` (each row its count times, cut at ``n`` in row order) as keys (`KEY`: the card's id column
    times `KEY` plus its upgrades), sorted, `EMPTY` past the deck; ``has``: the sample has a card. Integer work,
    static shapes, no host sync."""
    cc = feat.col["cards"]
    cards = obs["cards"]
    B, R = cards.shape[0], cards.shape[1]
    dev = cards.device
    NC = n
    cnt = deck_counts(feat, cards, obs["scalars"])
    cum = cnt.cumsum(1)
    # Each slot's group row: every group row with cards marks its first slot with its row index, a running max fills
    # the slots after it (no searchsorted: Inductor's lowering fails fused with the sort below).
    start = cum - cnt
    on = (cnt > 0) & (start < NC)
    marks = torch.full((B, NC + 1), -1, dtype=torch.long, device=dev).scatter(
        1, torch.where(on, start, NC), torch.where(on, torch.arange(R, device=dev).expand(B, -1), -1))
    row = marks[:, :NC].cummax(1).values.clamp(min=0)
    j = torch.arange(NC, device=dev)
    ok = j[None, :] < cum[:, -1:]
    key = cards[:, :, cc["card_id"]].long().gather(1, row) * KEY + cards[:, :, cc["upgrades"]].long().gather(1, row).clamp(0, KEY - 1)
    slots = torch.where(ok, key, EMPTY).sort(1).values
    return slots, ok[:, 0]


def deck_groups(feat, obs: dict[str, torch.Tensor]):
    """Each sample's deck as the evaluator reads it and the samples whose decks are evaluated (module docs, "Identical
    decks"): ``(slots [B, DECK_SLOTS] long, has [B] bool, unit [B] bool, rep [B] long)``. ``slots`` holds the deck's
    cards (`deck_counts`, each row its count times, cut at `DECK_SLOTS` in row order) as sorted keys (`KEY`, `EMPTY`);
    ``has``: the sample has a card; ``unit``: the sample's deck is evaluated, the first sample (in batch order) of each
    group whose slots, relics and scalars are equal, every sample with a deck if a hash collision put two different
    inputs in one group; ``rep``: the sample whose evaluation a sample reads (itself then). Integer work, static
    shapes, no host sync (`graphs.row_groups`' scheme)."""
    cards = obs["cards"]
    B = cards.shape[0]
    dev = cards.device
    slots, has = deck_slots(feat, obs, feat.gauntlet_slots)
    # The evaluator's inputs, and whether the sample is in combat: a group never spans the two stacks' rows (a routed
    # pass of ``--stacks two`` splits the batch by ``scalars.turn``; each sub-batch's groups are then the batch's).
    turn = obs["scalars"][:, feat.col["scalars"]["turn"]].long().clamp(0, 1)[:, None]
    words = torch.cat([slots, obs["relics"][:, :, feat.col["relics"]["relic_id"]].long(),
                       obs["scalars"].index_select(1, feat.g_scal_cols).long(), turn], 1)
    h = (words * feat.g_coef[: words.shape[1]]).sum(1)
    sh, order = torch.sort(h, stable=True)
    first = torch.ones(B, dtype=torch.bool, device=dev)
    first[1:] = sh[1:] != sh[:-1]
    idx = torch.arange(B, device=dev)
    start = torch.where(first, idx, torch.zeros_like(idx)).cummax(0).values
    rep = torch.empty_like(order)
    rep[order] = order.index_select(0, start)
    same = ~(words != words.index_select(0, rep)).any(1).any()  # every group's inputs equal: no collision
    rep = torch.where(same, rep, idx)
    return slots, has, has & (rep == idx), rep


def option_groups(feat, obs: dict[str, torch.Tensor], rep: torch.Tensor):
    """The priced options and their groups (module docs, "Identical options"): ``(priced [B, R] bool, add [B, R] bool,
    first [B, R] bool, orep [B * R] long)``. ``priced``: an OFFER_REWARD or OFFER_SHOP row, or a GRID row of group DECK
    at a REMOVE grid, addressed by a legal SELECT_CARD action, of a sample with DECK rows; ``add``: the row adds its
    card (else it removes it); an option's key is its deck group (``rep``, `deck_groups`), its card and upgrades, and
    whether it adds: ``first`` marks the first priced pair (in sample, then row order) of each key, ``orep`` names each
    pair's first (its flat index ``b * R + r``). Exact keys: no hash."""
    cc, L = feat.col["cards"], feat.enum["loc"]
    cards = obs["cards"]
    B, R = cards.shape[0], cards.shape[1]
    dev = cards.device
    loc = cards[:, :, cc["loc"]]
    deck = (loc == L["DECK"]).any(1, keepdim=True)
    legal = (obs["mask"].index_select(1, feat.g_sel_idx) != 0).long()
    addressed = torch.zeros(B, R, dtype=torch.long, device=dev).scatter(1, feat.g_sel_row.expand(B, -1), legal) != 0
    add = (loc == L[ADD_LOCS[0]]) | (loc == L[ADD_LOCS[1]])
    purpose = obs["scalars"][:, feat.col["scalars"]["select_purpose"]]
    rem = (loc == L["GRID"]) & (cards[:, :, cc["group"]] == L["DECK"]) & (purpose == feat.enum["select_purpose"]["REMOVE"])[:, None]
    priced = (add | rem) & addressed & deck
    ckey = cards[:, :, cc["card_id"]].long() * KEY + cards[:, :, cc["upgrades"]].long().clamp(0, KEY - 1)
    key = torch.where(priced, (rep[:, None] * (2 * KEY * KEY) + ckey * 2 + add.long()), -1).flatten()
    sk, order = torch.sort(key, stable=True)
    n = key.shape[0]
    head = torch.ones(n, dtype=torch.bool, device=dev)
    head[1:] = sk[1:] != sk[:-1]
    idx = torch.arange(n, device=dev)
    start = torch.where(head, idx, torch.zeros_like(idx)).cummax(0).values
    orep = torch.empty_like(order)
    orep[order] = order.index_select(0, start)
    first = priced & (orep == idx).view(B, R)
    return priced, add, first, orep


def unit_parts(feat, obs: dict[str, torch.Tensor], options: bool | None = None) -> tuple[dict, tuple]:
    """`unit_exists`' flags and the groups they came from (`deck_groups`, `option_groups`), which `units` reads
    instead of computing them again: ``(flags, (slots, has, rep, priced, add, orep))``."""
    slots, has, unit, rep = deck_groups(feat, obs)
    priced, add, first, orep = option_groups(feat, obs, rep)
    B = rep.shape[0]
    with_opt = torch.zeros(B, dtype=torch.long, device=rep.device).scatter_reduce(0, rep, priced.any(1).long(), "amax") > 0
    # ``options`` None reads the featurizer's switch (False in a search line's pass under --gauntlet-options roots:
    # module docs): an eager read (`Featurizer.gauntlet_units`, the set-up's counts), never inside the policy's
    # compiled function.
    if not (feat.gauntlet_options if options is None else options):
        priced = torch.zeros_like(priced)
        flags = {"GDECK": unit[:, None], "GOPT": torch.zeros_like(first), "GBASE": torch.zeros_like(unit)[:, None]}
    else:
        flags = {"GDECK": unit[:, None], "GOPT": first, "GBASE": (unit & with_opt)[:, None]}
    return flags, (slots, has, rep, priced, add, orep)


def unit_exists(feat, obs: dict[str, torch.Tensor], options: bool | None = None) -> dict[str, torch.Tensor]:
    """The deck evaluator's units (`AUX`; module docs): ``GDECK [B, 1]`` the samples whose deck is evaluated (one per
    group of identical decks, `deck_groups`), ``GOPT [B, R]`` the priced options evaluated (one per group of identical
    options, `option_groups`), ``GBASE [B, 1]`` the deck groups with an option, whose deck is evaluated again beside
    them (in float32 by default)."""
    return unit_parts(feat, obs, options)[0]


def units(feat, obs: dict[str, torch.Tensor], present: dict, width: tuple[int, int] | None = None,
          parts: tuple | None = None) -> dict[str, torch.Tensor]:
    """The evaluator's inputs and the injection's indices (module docs), from the featurizer's ``present`` of each
    `AUX` type and of the ACTION slots (``name -> (samples, rows, validity or None)``; ACTION's rows are its action
    indices; without ACTION no ``act_unit``). Units ``0..Ud-1`` are the decks (one per group of identical decks), ``Ud..Ud+Uo-1`` the options (one per
    group of identical options), ``Ud+Uo..`` the bases (a deck group's deck again, for its options' deltas: `inject`).
    ``glob_unit [B]`` names each sample's deck unit (-1: no deck), ``opt_base [Uo]`` each option's base among the bases,
    ``act_unit`` each ACTION slot's option unit (-1: none). ``width``: the deck slots and the relics the evaluator
    reads (`WIDTHS`; None: `DECK_SLOTS` and every relic row). ``parts``: `unit_parts`' groups (else computed here,
    with the featurizer's switch). Integer work and static shapes."""
    cc, L = feat.col["cards"], feat.enum["loc"]
    cards = obs["cards"]
    B, R = cards.shape[0], cards.shape[1]
    (bd, _rd, vd), (bo, ro, vo), (bb, _rb, vb) = (present[n] for n in AUX)
    dev = bd.device
    Ud, Uo, Ub = bd.shape[0], bo.shape[0], bb.shape[0]
    true = lambda t: torch.ones_like(t, dtype=torch.bool)  # noqa: E731
    vd, vo, vb = (true(x) if v is None else v for v, x in ((vd, bd), (vo, bo), (vb, bb)))
    slots, has, rep, priced, add_all, orep = unit_parts(feat, obs)[1] if parts is None else parts
    wc, wr = (feat.gauntlet_slots, obs["relics"].shape[1]) if width is None else width
    ub = torch.cat([bd, bo, bb])
    key = slots[:, :wc].index_select(0, ub)  # [U, wc]: the sorted slots hold every card first
    ok = key != EMPTY
    oc = cards[bo, ro].long()  # [Uo, C]: the option's row
    o_key = oc[:, cc["card_id"]] * KEY + oc[:, cc["upgrades"]].clamp(0, KEY - 1)
    add_o = add_all[bo, ro]
    no_d, no_b = torch.zeros(Ud, dtype=torch.bool, device=dev), torch.zeros(Ub, dtype=torch.bool, device=dev)
    add = torch.cat([no_d, add_o, no_b])
    rem = torch.cat([no_d, ~add_o, no_b])
    empty = lambda n: torch.full((n,), EMPTY, dtype=torch.long, device=dev)  # noqa: E731
    extra = torch.cat([empty(Ud), o_key, empty(Ub)])
    hit = ok & rem[:, None] & (key == extra[:, None])
    ok = ok & ~(hit & (hit.long().cumsum(1) == 1))  # a remove: the first matching copy out
    mask = torch.cat([ok, add[:, None]], 1)
    allkey = torch.cat([key, extra[:, None]], 1)
    ids = torch.where(mask, torch.div(allkey, KEY, rounding_mode="floor") - 1, 0).clamp(min=0)
    ups = torch.where(mask, allkey % KEY, 0)
    rel = compact_relics(feat, obs["relics"])[:, :wr].index_select(0, ub)  # the relics to the front, in row order
    scal = (obs["scalars"].index_select(0, ub).index_select(1, feat.g_scal_cols).double() / feat.g_scal_div).float()
    # The samples' and the pairs' unit indices (-1 none; the invalid static slots write past the end).
    scatter = lambda n, at, valid: torch.full((n + 1,), -1, dtype=torch.long, device=dev).scatter(  # noqa: E731
        0, torch.where(valid, at, n), torch.arange(at.shape[0], device=dev))[:n]
    dix, bix, oix = scatter(B, bd, vd), scatter(B, bb, vb), scatter(B * R, bo * R + ro, vo)
    glob_unit = torch.where(has, dix.index_select(0, rep), -1)
    opt_base = bix.index_select(0, rep.index_select(0, bo))
    out = {"cards": ids, "upgrades": ups, "card_mask": mask, "relics": (rel - 1).clamp(min=0), "relic_mask": rel != 0,
           "scalars": scal, "deck_b": bd, "glob_unit": glob_unit, "opt_valid": vo, "opt_base": opt_base}
    if "ACTION" in present:  # the ACTION slots' option units (`Featurizer.gauntlet_units` with an ACTION cap)
        ba, aa, va = present["ACTION"]
        va = true(ba) if va is None else va
        sel = feat.lay_verb.index_select(0, aa) == feat.verb["SELECT_CARD"]
        flat = ba * R + feat.lay_src.index_select(0, aa).clamp(0, R - 1)
        on = sel & va & priced.flatten().index_select(0, flat)
        out["act_unit"] = torch.where(on, oix.index_select(0, orep.index_select(0, flat)), -1)
    return out


# What `inject` reads of the units (`units`): their indices alone, so the policy's compiled function, which takes
# them as inputs, sees no width of the evaluator's inputs (no symbol of theirs in its guards).
INDEX_KEYS = ("deck_b", "glob_unit", "opt_valid", "opt_base", "act_unit")


def evaluate(agent, g: dict[str, torch.Tensor]) -> dict[str, torch.Tensor]:
    """The evaluator's normalized features of a pass's units (`units`): ``{"deck": [Ud, F], "option": [Uo + Ub, F]}``
    (the options then the bases). Runs eagerly (`Evaluator`); the compiled pass takes them as an input."""
    Ud, U = g["deck_b"].shape[0], g["cards"].shape[0]
    part = lambda a, b: {k: g[k][a:b] for k in INPUTS}  # noqa: E731
    ev = agent.gauntlet
    return {"deck": ev(part(0, Ud)), "option": ev(part(Ud, U), bf16=ev.bf16_options)}


def inject(agent, flat: torch.Tensor, bags, feats: dict[str, torch.Tensor], g: dict | None = None) -> torch.Tensor:
    """``flat [M, d]`` (the token encoder's vectors in the bags' order) plus the evaluator's projected features
    (``feats``, `evaluate`'s) at the GLOBAL tokens of the samples with a deck and the deltas at the priced SELECT_CARD
    tokens (module docs). ``g``: the units (`units`; the bags' own, ``bags.gauntlet``, by default)."""
    g = bags.gauntlet if g is None else g
    Ud, Uo = g["deck_b"].shape[0], g["opt_valid"].shape[0]
    if Ud:
        gv = agent.gauntlet_g(feats["deck"].to(flat.dtype))  # [Ud, d]
        gu = g["glob_unit"]
        add = torch.where((gu >= 0)[:, None], gv.index_select(0, gu.clamp(min=0)), 0.0)  # [B, d]
        gs = bags.slices["GLOBAL"]
        flat = flat.index_add(0, torch.arange(gs.start, gs.stop, device=flat.device), add)
    if Uo and feats["option"].shape[0] > Uo:  # the options and their bases
        uo = feats["option"].to(flat.dtype)
        delta = uo[:Uo] - uo[Uo:].index_select(0, g["opt_base"].clamp(min=0))
        av = torch.where((g["opt_valid"] & (g["opt_base"] >= 0))[:, None], agent.gauntlet_a(delta), 0.0)
        au = g["act_unit"]
        sl = bags.slices["ACTION"]
        add = torch.where((au >= 0)[:, None], av.index_select(0, au.clamp(min=0)), 0.0)
        flat = flat.index_add(0, torch.arange(sl.start, sl.stop, device=flat.device), add)
    return flat


def check_layout(feat) -> None:
    """The SELECT_CARD actions address card rows one each (the env's layout: 111 + row)."""
    rows = feat.g_sel_row
    if rows.numel() == 0 or rows.unique().numel() != rows.numel():
        raise ValueError("--gauntlet: the action layout's SELECT_CARD indices do not address distinct card rows")

