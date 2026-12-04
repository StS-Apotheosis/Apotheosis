"""The per-option cross-attention block (``ppo.py --xattn PATH``; docs/research/2026-10-16-option-xattn-design.md
sections 1 and 2.3, track T3). Off by default, and then the network is the one of before bit for bit: no module, no
buffer, no work.

**What it adds.** At an eligible row (`xattn_units` module docs, "All or none, per class": a decision of
``--xattn-kinds`` out of combat with a class of options on under ``--xattn-class-rule``) every option with a group
(``has_group``: an action with ``act_deck`` rows) and every **base action** (a legal action of the row with no row:
skip, leave, a potion, ...; its deck is the current deck, ``D(o) = D``) gets a **group** of tokens ``[R', A'_o,
Y_o...]``: ``R'`` the row's GLOBAL trunk output, ``A'_o`` the option's ACTION token's, and one **Y token** per
``(encounter x of the option's set with p > 0, statistic s of --xattn-stats)``. The shared block `OptionXAttn` turns
each group into ``R''_o, A''_o``, and the option's logit gains ``<R''_o, P A''_o> / sqrt(d)`` at its action index
(``P`` bias-free, initialized at zero). Rows without a group, and options without one, get nothing; the trunk, the
critics and every value are untouched.

**The Y tokens** (design 1.2). A token's bag is the encounter's embedding as draft 11's bags read it (its
``E_encounter`` row plus its expected monsters' ``E_monster`` rows, `Featurizer._encounters`: the trunk's row is
trained as the residual beyond the monsters' sum) ``+ E_role[hallway | elite | boss | fight] + E_stat[s] + N(value) +
N_O(Pr(x)) + E_type[Y]``: an HP
statistic (q05..q50, mean) on the shared Q number line in whole HP (``torch.round`` of the evaluator's float), P(death)
and Pr(x) each as an integer percent on the fractions' knots (class O, as the draw odds are), each a key of its own.
The rows other than the encounter's live in the block's own table (`OptionXAttn.ext_weight`: ``E_role`` 4 rows,
``E_stat`` one per chosen statistic, the HP key's projection onto the trunk's shared ``Z_Q`` code table, the two
percent keys' tables, the type row), assembled per pass; the slots are the featurizer's machinery (`Featurizer`
module docs, "How a bag is computed": a value matrix, one clamp, one compare, one add); the vectors are summed by
``embedding_bag`` and pass through a mixer of their own (``x + MLP(LayerNorm(x))``, the last layer zero), as every
token type's do (`TokenEncoder`). Y tokens are never part of the main sequence: the trunk's input and output ``X'``
are the flag-off model's bit for bit. That is ``--xattn-stat-tokens split``, the design's; ``merged``, **the default by
the user's decision of 2026-10-16** (no split ablation; the split path kept as it is), makes one Y token per encounter
instead, every chosen statistic a number key of its own (an HP statistic's projection of the Q line, P(death)'s percent
table) and no ``E_stat`` row: a third of the tokens at three statistics.

**The block** (design 1.3). ``L`` pre-norm layers (``--xattn-layers``, default 2; ``--xattn-heads`` 4): attention
with queries the group's tokens and keys and values the group's tokens plus every trunk output ``X'`` of the group's
row, **detached** (no gradient into the trunk through ``X'``; ``R'`` and ``A'_o`` carry gradients as any readout); the
K/V projections of ``X'`` are computed once per row and layer (the layer's own ``ln1`` and K/V weights, on the trunk's
final LayerNorm output) and shared by the row's groups; the score of a Y key adds ``lambda[l, h] * log Pr(x)`` (``lambda``
learned per layer and head from 1; ``--xattn-prior 0``: no bias, no parameter); then an MLP ``d -> 4d -> d`` with GELU;
a final LayerNorm. Initialized as the trunk's layers (`Trunk`: normal(0.02), zero biases, the residual outputs scaled
by ``(2L)^-0.5``), under a forked RNG (the rest of a fresh model draws as without the flag).

**Two attention kernels, one block.** The groups of a pass are **packed** (`prepare`: every group's tokens back to
back, ``2 G + NY`` of them, no padding to any option count) and every pointwise op (LayerNorms, projections, the MLP)
runs on the packed tokens; only the attention differs:

- `OptionXAttn.packed` (the jagged layout, compiled whole with the trunk and replayed in the CUDA graphs):
  FlexAttention over the packed queries against a key sequence of two regions, the group tokens (the queries
  themselves) and the eligible rows' ``X'`` packed by row; the block mask (`block_mask`) gives each query block its
  group range and its rows' ``X'`` range (no host sync; ``kv_indices`` of full width, so the transpose for the
  backward is FlexAttention's own); the mask is ``group id equal, or the key is an X' token of the query's row``;
- `OptionXAttn.dense` (the padded layout, eager: the parity reference): each group's tokens gathered to
  ``[G, Lg]`` (``Lg`` the longest group) against its row's ``X'`` padded to ``[Lx]``, SDPA with an additive mask.

**Counts** (`candidates`, `counts`). Before a pass's one host sync only reductions over each sample's ``act_deck`` rows
and tables run (no sort, no hash): the **candidate rows** (out of combat, of ``--xattn-kinds``, a legal written row
that is not NONE, at most `MAX_OPTIONS` options: a superset of the eligible rows; a row with more options gets no
group, as an ineligible row) and, for them, upper bounds of everything the pre-pass builds (`AUX`: the candidate rows,
the evaluator's units (decks and options' decks once per key, `_unit_keys`), the option and base groups, the Y tokens,
the candidate rows' tokens; `WIDTHS`: the units' card and relic widths). `counts` runs inside `Featurizer.counts`, so
the sync reads them with the tokens' (`graphs.size_parts`). Every static pass then rounds them onto a bounded set
(`round_caps`, in `TransformerAgent._xattn_pass`): a graphed pass's caps come rounded by its key (`graphs._cap`:
`gauntlet.aux_cap`'s powers of two, XTOK's too; the units and the candidate rows by `jagged.bucket`'s finer steps, since
the evaluator and the unit work run every slot; the widths by `round_width`), which `round_caps` leaves as they are, and
it captures per key (the flag adds these eight dimensions to a graph's key: `graphs.StaticRunner`, ``--graph-cache``);
an exact pass's (the search's passes above ``graph_batch``, the learner's) are rounded by `round_caps` itself (every
count onto `jagged.bucket`'s steps, at least 2; the widths onto `WIDTH_STEPS`, else the units' full slots), so the
compiled pre-pass halves and evaluator chunk see a bounded set of shapes (`RECOMPILE_LIMIT`). The padded layout's pass
(eager) takes the exact counts. The pre-pass reads the candidate rows again (`_candidate_rows`, the cheap half) and its
X' layout the samples' token counts (`Featurizer.exists`, as the set-up and the pass's featurizer do: three reads of the
tables' masks a pass; passing the set-up's into the graph is a follow-up).

**How it rides the passes** (`gauntlet`'s template). `TransformerAgent.jagged_heads` runs `prepare` eagerly before the
compiled pass: it gathers the candidate rows (``XROWS`` slots, the slots past them with no table row) and builds the
units there alone, once (`xattn_units`: the classes and eligibility, the deduplicated units, the frozen evaluator
``gauntlet_v3`` in chunks of `CHUNK` under bfloat16 on CUDA, `xattn_units.resolve`), then the Y bags and the packed
layout, mapped back to the batch's rows; static shapes, no sync, so a CUDA graph captures it; its tensors are the
compiled function's inputs. On a compiled agent its two integer halves (`prepare_units`, `prepare_groups`) and the
evaluator's chunk (`evaluator_raw`, the widths static: a code object per width pair, `EvaluatorChunks`) are compiled
too (`TransformerAgent.compile_trunk`): eager,
the pre-pass is hundreds of small kernels. A pass with no candidate row skips it all. The padded layout's pass runs
`prepare` with its own counts (a sync) and the dense kernel after the trunk.

**Not deduplicated:** identical groups (one ``(unit, encounter set)`` in several worlds of a root) build their Y bags
and run the block once each; the units are deduplicated by `xattn_units`.
"""

from __future__ import annotations

import contextlib
import math
import types
from dataclasses import dataclass

import torch
import torch.nn.functional as F
from torch import nn
from torch.nn.attention.flex_attention import BlockMask, flex_attention

from .. import gauntlet_net
from . import gauntlet, jagged
from . import spec_data as S
from . import xattn_units as X
from .featurizer import MISSING, _present_static, cummax1d, cumsum1d
from .gauntlet import Projection

# The pass's counts (per sample, summed in the host sync; upper bounds, `candidates`): the candidate rows, the evaluator's
# units (decks and resolved candidates), the option groups, the base groups, the Y tokens, the candidate rows' tokens
# (their X'); and the evaluator's widths (per sample, the batch's maximum read).
AUX = ("XROWS", "XUNIT", "XOPT", "XBASE", "XY", "XTOK")
WIDTHS = ("XWCARD", "XWRELIC")
NAMES = AUX + WIDTHS
DEFAULT_STATS = ("q15", "q50", "p_death")
STAT_TOKENS = ("split", "merged")
HP_STATS = ("q05", "q15", "q30", "q50", "mean")
# The base set's static slots (`xattn_units.base_encounters`; the smoke's largest live set was 14) and an option's
# FIGHT rows read (`xattn_units.option_rows`).
MAX_ENC = 14
MAX_FIGHTS = 4
# The options a candidate row may have (`candidates`; the smoke's largest real decision had 25: a row with more gets no
# group, as an ineligible row).
MAX_OPTIONS = 25
# The evaluator's chunk (`xattn_units.unit_tableau`).
CHUNK = 2048
BLOCK = jagged.BLOCK
ACTIONS = 256
# Dynamo's recompile limit (per code object) at least this under the flag (`TransformerAgent.compile_trunk`): by
# construction the evaluator compiles once per width pair, each its own code object (`EvaluatorChunks`: at most 4 x 4),
# `prepare_units` and `prepare_groups` a handful of variants each (the full widths' contiguity, a scan's one or more
# blocks), the pass `_jagged` about a dozen; the limit is the margin, and a hit stays an error under ``--learn-compile``
# (an eager fallback would run eager FlexAttention inside the CUDA-graph path).
RECOMPILE_LIMIT = 64


@dataclass(frozen=True)
class XattnConfig:
    """The block's settings (the trainer's ``--xattn-*``) and the evaluator's scalars (its ``cfg.scalars``)."""

    layers: int = 2
    heads: int = 4
    stats: tuple[str, ...] = DEFAULT_STATS
    prior: bool = True
    kinds: tuple[str, ...] = X.XATTN_KINDS
    class_rule: bool = True
    scalars: tuple[str, ...] = X.SCALARS
    max_enc: int = MAX_ENC
    max_fights: int = MAX_FIGHTS
    bf16: bool = True  # the evaluator under bfloat16 autocast on CUDA
    # ``--xattn-stat-tokens``: "merged" (the default, the user's decision of 2026-10-16) one Y token per encounter with
    # every statistic a number slot of its own, "split" one per (encounter, statistic) (the design's).
    stat_tokens: str = "merged"

    def __post_init__(self):
        bad = [s for s in self.stats if s not in gauntlet_net.STATS]
        if bad or not self.stats or len(set(self.stats)) != len(self.stats):
            raise ValueError(f"--xattn-stats {','.join(self.stats)}: a non-empty list of {', '.join(gauntlet_net.STATS)} without repeats")
        if self.layers < 1 or self.heads < 1:
            raise ValueError(f"--xattn-layers and --xattn-heads are at least 1, not {self.layers} and {self.heads}")
        if not self.kinds:
            raise ValueError("--xattn-kinds names at least one decision kind")
        if self.stat_tokens not in STAT_TOKENS:
            raise ValueError(f"--xattn-stat-tokens is {' or '.join(STAT_TOKENS)}, not {self.stat_tokens!r}")

    @property
    def per_encounter(self) -> int:
        """The Y tokens of one encounter: one per statistic ("split"), or one ("merged")."""
        return 1 if self.stat_tokens == "merged" else len(self.stats)


def split_list(s) -> tuple[str, ...]:
    """A comma list (a flag's value) as a tuple; a tuple or list as it is."""
    if isinstance(s, (tuple, list)):
        return tuple(s)
    return tuple(x.strip() for x in str(s).split(",") if x.strip())


def config_of(net, layers: int = 2, heads: int = 4, stats=DEFAULT_STATS, prior=1, kinds=X.XATTN_KINDS, class_rule=1,
              bf16=True, stat_tokens: str = "merged") -> XattnConfig:
    """The block's config from the trainer's flags (comma lists or tuples) and the evaluator's scalars and horizons
    (``net.cfg``: it must predict the ``now`` horizon)."""
    cfg = getattr(net, "cfg", None)
    if cfg is None or "now" not in tuple(getattr(cfg, "horizons", ())):
        raise ValueError("--xattn: the evaluator is a GauntletNet predicting the 'now' horizon (gauntlet_v3)")
    return XattnConfig(layers=int(layers), heads=int(heads), stats=split_list(stats), prior=bool(int(prior)), kinds=split_list(kinds),
                       class_rule=bool(int(class_rule)), scalars=tuple(cfg.scalars), bf16=bool(bf16), stat_tokens=str(stat_tokens))


def frozen(net: nn.Module) -> nn.Module:
    """The evaluator frozen (eval mode, no gradient), and torch's fused fast path of ``nn.TransformerEncoderLayer``
    off for the process, as `gauntlet.Evaluator` does (the fused kernel materializes every attention matrix)."""
    torch.backends.mha.set_fastpath_enabled(False)
    return net.eval().requires_grad_(False)


# The evaluator's width steps, each pass's card and relic widths rounded up to one (then the units' full slots): the
# compiled evaluator chunk keeps its widths static (`tableau`: a dynamic token count failed in Inductor), so each
# (cards, relics) pair is a compile; coarse steps keep them few (the recipe's smoke compiled 9 pairs of
# `gauntlet.width_cap`'s finer steps in its first minutes and hit Dynamo's limit).
WIDTH_STEPS = {WIDTHS[0]: (16, 32, 48), WIDTHS[1]: (8, 16, 32)}


def round_width(name: str, n: int, relic_rows: int) -> int:
    """A pass's evaluator width (`WIDTHS`) for a maximum ``n``: the first of `WIDTH_STEPS` that holds it, else the
    units' full slots (``relic_rows``: the relics table's rows)."""
    full = X.DECK_SLOTS + X.MAX_STEPS + 1 if name == WIDTHS[0] else relic_rows + X.MAX_STEPS + 1
    return min(next((c for c in WIDTH_STEPS[name] if c >= n), full), full)


def round_caps(caps: dict[str, int], relic_rows: int) -> dict[str, int]:
    """Every pass's caps on a bounded set of values (module docs "Counts"), the exact passes' as the graphed ones'
    (whose rounding, `graphs._cap`, is idempotent under this): the counts by `jagged.bucket` (at least 2: no size 0 or 1
    for the compiled functions), the widths by `round_width`. The compiled pre-pass halves and evaluator chunk then see
    a handful of shapes whatever the search's waves hold."""
    out = {k: max(jagged.bucket(int(caps[k])), 2) for k in AUX}
    out.update({k: round_width(k, max(int(caps[k]), 1), relic_rows) for k in WIDTHS})
    return out


def reduce(name: str, c: torch.Tensor) -> torch.Tensor:
    """A count's total over samples: the maximum for a width (`WIDTHS`, 0 for no sample), else the sum."""
    if name in WIDTHS:
        return torch.cat([c.reshape(-1), c.new_zeros(1)]).max()
    return c.sum()


def without(caps: dict) -> dict:
    """``caps`` without the block's entries."""
    return {k: v for k, v in caps.items() if k not in NAMES}


# ---- the candidate rows and the counts --------------------------------------------------------------------------
def parts_of(feat, obs: dict[str, torch.Tensor], xc: XattnConfig) -> X.UnitParts:
    """`xattn_units.unit_parts` with the block's settings (``max_options`` `MAX_OPTIONS`: the candidate rows have no
    more, `candidates`)."""
    return X.unit_parts(feat, obs, xc.scalars, MAX_OPTIONS, xc.max_fights, kinds=xc.kinds, class_rule=xc.class_rule)


# The tables the unit library reads of a sample (`prepare` gathers the candidate rows' alone).
UNIT_TABLES = ("scalars", "cards", "cards_b", "relics", "mask", "bags", X.ACT_DECK)


def candidates(feat, obs: dict[str, torch.Tensor], xc: XattnConfig, dedup: bool = False) -> dict[str, torch.Tensor]:
    """Per sample ``[B]``, by reductions over its ``act_deck`` rows and its tables (no sort, no hash: the counts' half
    of a pass, before its host sync; module docs "Counts"): ``cand`` a **candidate row** (out of combat, of
    ``--xattn-kinds``, a legal written row that is not NONE, at most `MAX_OPTIONS` options: a superset of the eligible
    rows, the rows the units are built from), and for the candidates the bounds of what the unit library builds of them:
    ``n_opt`` the options (distinct legal slots with rows), ``n_base`` the base actions (the legal actions with no row),
    ``units`` the units (the current deck, every option's deck, a resolved option's candidates: its deck's distinct card
    rows, no deduplication; with ``dedup`` the current decks and the options' decks counted once per key, `_unit_keys`),
    ``n_y`` the Y tokens (every group's live encounters, the base set's after `MAX_ENC`, the FIGHT rows, times the
    statistics), ``wcard``, ``wrelic`` the most cards and relics a unit holds."""
    cand, t, c, code, legal, new, n_opt = _candidate_rows(feat, obs, xc)
    ch = t[..., c["change"]]
    mask = obs["mask"]
    B, R = new.shape
    dev = new.device
    is_ = lambda name: ch == code[name]  # noqa: E731
    n_legal = (mask != 0).long().sum(1)
    n_base = n_legal - n_opt
    deferred = legal & (is_("DEFERRED_REMOVE") | is_("DEFERRED_UPGRADE") | is_("DEFERRED_DUPLICATE"))
    n_res = deferred.long().sum(1).clamp(max=X.MAX_RESOLVED)
    cc, L = feat.col["cards"], feat.enum["loc"]
    cards = obs["cards"].long()
    deck = (cards[..., cc["loc"]] == L["DECK"]) & (cards[..., cc["card_id"]] > 0)
    n_deck = deck.long().sum(1)
    deck_cards = torch.where(deck, cards[..., cc["count"]].clamp(min=0), 0).sum(1).clamp(max=X.DECK_SLOTS)
    # Each option's inserting and relic rows (`option_units`' steps), by option: the widest option's.
    opt = (new.long().cumsum(1) - 1).clamp(min=0)
    per_opt = lambda sel: torch.zeros(B, R + 1, dtype=torch.long, device=dev).scatter_add(  # noqa: E731
        1, torch.where(sel, opt, R), sel.long())[:, :R].max(1).values.clamp(max=X.MAX_STEPS)
    ins = per_opt(legal & (is_("ADD_CARD") | is_("DUPLICATE_CARD")))
    radd = per_opt(legal & is_("ADD_RELIC"))
    n_rel = (obs["relics"][..., feat.col["relics"]["relic_id"]] != 0).long().sum(1)
    n_enc = X.live_encounters(feat, obs).clamp(max=xc.max_enc)
    n_fight = (legal & is_("FIGHT") & (t[..., c["enc_id"]] > 0)).long().sum(1)
    on = cand.long()
    units = on * (1 + n_opt + n_res * n_deck)
    if dedup:  # the decks and the options' decks once per key; the resolved options' candidates as they are
        units = _unit_keys(feat, obs, xc, cand, legal, new, opt, t, c, cards, deck) + on * n_res * n_deck
    return {"cand": cand, "n_opt": on * n_opt, "n_base": on * n_base, "units": units,
            "n_y": on * ((n_opt + n_base) * n_enc + n_fight) * xc.per_encounter,
            "wcard": on * (deck_cards + ins + (n_res > 0).long()), "wrelic": on * (n_rel + radd)}


def _candidate_rows(feat, obs: dict[str, torch.Tensor], xc: XattnConfig):
    """`candidates`' ``cand`` and what it read: ``(cand [B], act_deck [B, R, 8] long, its columns, the change codes,
    legal [B, R] a legal written row, new [B, R] an option's first row, n_opt [B])``. The pre-pass needs ``cand`` alone
    (`prepare_units`): the bounds are the sync's."""
    c, code = X.table_columns(feat), X.change_codes(feat)
    t = obs[X.ACT_DECK].long()
    slot, ch = t[..., c["slot"]], t[..., c["change"]]
    mask = obs["mask"]
    B = slot.shape[0]
    n_act = mask.shape[1]
    legal = (slot > 0) & (slot < n_act) & (mask.gather(1, slot.clamp(0, n_act - 1)) != 0)
    ooc = obs["scalars"][:, feat.col["scalars"]["turn"]].long() == 0
    prev = torch.cat([torch.full((B, 1), -1, dtype=slot.dtype, device=slot.device), slot[:, :-1]], 1)
    new = legal & (slot != prev)  # an option's first row (`option_rows`: an option's rows are adjacent)
    n_opt = new.long().sum(1)
    cand = ooc & X.kind_mask(feat, obs, xc.kinds) & (legal & (ch != code["NONE"])).any(1) & (n_opt <= MAX_OPTIONS)
    return cand, t, c, code, legal, new, n_opt


# The unit keys' coefficients (`_unit_keys`): odd int64 from a fixed seed, one row per use (the DECK rows, the relic
# rows, -, an option's rows by rank), `KEY_WIDTH` each (more than any table's rows).
_KEY_SEED = 0x7A11
KEY_WIDTH = 256
_key_cache: dict[str, torch.Tensor] = {}


def key_coefs() -> torch.Tensor:
    """``[4, KEY_WIDTH]`` int64 on the CPU: the unit keys' coefficients (`Featurizer.enable_xattn` keeps them as a
    non-persistent buffer, so they move with the model and no compiled set-up makes one)."""
    return torch.stack([torch.randint(0, 1 << 62, (KEY_WIDTH,), generator=torch.Generator().manual_seed(_KEY_SEED + i), dtype=torch.int64) * 2 + 1
                        for i in range(4)])


def _key_coef(feat, n: int, which: int, device) -> torch.Tensor:
    """Row ``which`` of the coefficients, its first ``n``: the featurizer's buffer (`Featurizer.enable_xattn`), else
    made once per device (a featurizer-like object of a script)."""
    own = getattr(feat, "x_keys", None)
    if own is None:
        own = _key_cache.get(str(device))
        if own is None:
            own = _key_cache[str(device)] = key_coefs().to(device)
    if n > own.shape[1]:
        raise ValueError(f"xattn: {n} key coefficients wanted, {own.shape[1]} made")
    return own[which, :n]


_SCALAR_KEYS = tuple(int(x) * 2 + 1 for x in torch.randint(0, 1 << 61, (8,), generator=torch.Generator().manual_seed(_KEY_SEED + 2)))


def _unit_keys(feat, obs, xc: XattnConfig, cand, legal, new, opt, t, c, cards, deck) -> torch.Tensor:
    """``[B]`` long: each candidate row's units among the batch's distinct keys (counted at a key's first occurrence in
    batch order): the current deck (its DECK rows' card, upgrades and count in row order, its relic rows, the
    evaluator's scalars) and each option's deck (that key and the option's rows, each by its rank in the option); an
    option of more than `xattn_units.MAX_STEPS` deck rows counts once by itself, as the library keys it by its flat
    index (with ``--xattn-class-rule 0`` it is a unit; with the rule its class is off). A key is never coarser than the
    unit library's (`xattn_units.unit_parts`: sorted slots, compacted relics, the deck rows' words in order), so the
    count bounds its units but for a 64-bit hash collision, where a few units past the cap are dropped and their groups
    read as lost (no logit term). A hash, a sort of ``B x (1 + MAX_OPTIONS)`` keys, no host sync."""
    B, R = new.shape
    dev = new.device
    cc = feat.col["cards"]
    NR = cards.shape[1]
    word = (cards[..., cc["card_id"]] << 24) + (cards[..., cc["upgrades"]].clamp(0, 255) << 16) + cards[..., cc["count"]].clamp(0, 65535)
    deck_h = (torch.where(deck, word, 0) * _key_coef(feat, NR, 0, dev)).sum(1)
    rel = obs["relics"][..., feat.col["relics"]["relic_id"]].long()
    deck_h = deck_h + (rel * _key_coef(feat, rel.shape[1], 1, dev)).sum(1)
    sc = feat.col["scalars"]
    for name, k in zip(xc.scalars, _SCALAR_KEYS):  # Python constants (a compiled set-up traces no tensor read)
        deck_h = deck_h + obs["scalars"][:, sc[name]].long() * k
    # Each row's word (its change and every content column) by its rank in its option, summed per option.
    w = t[..., c["change"]]
    for name, bits in (("card_id", 10), ("upgrades", 8), ("relic_id", 10), ("max_hp_delta", 16), ("enc_id", 10)):
        w = (w << bits) + (t[..., c[name]] & ((1 << bits) - 1))
    first = torch.where(new, torch.arange(R, device=dev), 0).cummax(1).values  # each row's option's first row
    rank = (torch.arange(R, device=dev)[None, :] - first).clamp(0, R - 1)
    rw = torch.where(legal, w * _key_coef(feat, R, 3, dev).index_select(0, rank.flatten()).view(B, R), 0)
    A = MAX_OPTIONS
    at = torch.where(legal & (opt < A), opt, A)
    opt_h = torch.zeros(B, A + 1, dtype=torch.long, device=dev).scatter_add(1, at, rw)[:, :A]
    code = X.change_codes(feat)
    ch = t[..., c["change"]]
    deck_row = torch.zeros_like(legal)
    for name in ("ADD_CARD", "DUPLICATE_CARD", "REMOVE_CARD", "UPGRADE_CARD", "UPGRADE_ALL", "ADD_RELIC"):  # `option_rows`' deck rows
        deck_row = deck_row | (ch == code[name])
    steps = torch.zeros(B, A + 1, dtype=torch.long, device=dev).scatter_add(1, at, (legal & deck_row).long())[:, :A]
    n_opt = new.long().sum(1)
    keys = torch.cat([deck_h[:, None], deck_h[:, None] * 0x5851F42D4C957F2D + opt_h], 1)  # [B, 1 + A]
    is_opt = torch.arange(A, device=dev)[None, :] < n_opt[:, None]
    over = cand[:, None] & is_opt & (steps > X.MAX_STEPS)  # its own unit (the library's key holds its flat index)
    valid = cand[:, None] & torch.cat([torch.ones(B, 1, dtype=torch.bool, device=dev), is_opt & ~over], 1)
    flat = keys.flatten()
    ok = valid.flatten()
    big = torch.iinfo(torch.int64).max
    sk, order = torch.sort(torch.where(ok, flat, big), stable=True)
    n_ok = ok.long().sum()
    pos = torch.arange(flat.shape[0], device=dev)
    head = (pos < n_ok) & torch.cat([torch.ones(1, dtype=torch.bool, device=dev), sk[1:] != sk[:-1]])
    firsts = torch.zeros(flat.shape[0], dtype=torch.long, device=dev).scatter(0, order, head.long())
    return firsts.view(B, A + 1).sum(1) + over.long().sum(1)


@torch.no_grad()
def encounters_cut(feat, obs: dict[str, torch.Tensor], xc: XattnConfig) -> tuple[torch.Tensor, torch.Tensor]:
    """``(candidate rows, candidate rows whose live base set exceeds max_enc)`` (0-dim long): how often `MAX_ENC` cuts
    the least likely hallway fights (`xattn_units.base_encounters`' cap). The trainer's diagnostic (``ppo.py``)."""
    cand = _candidate_rows(feat, obs, xc)[0]
    return cand.long().sum(), (cand & (X.live_encounters(feat, obs) > xc.max_enc)).long().sum()


def counts(feat, obs: dict[str, torch.Tensor], xc: XattnConfig, lengths: torch.Tensor) -> dict[str, torch.Tensor]:
    """The pass's counts per sample, ``{name: [B] long}`` for every name of `NAMES` (module docs "Counts"), from
    `candidates` (upper bounds: the unit library's own counts, deduplicated, come in the pre-pass, under these caps);
    ``lengths [B]``: each sample's tokens (XTOK is a candidate row's). Integer work, static shapes, no host sync."""
    k = candidates(feat, obs, xc, dedup=True)
    return {"XROWS": k["cand"].long(), "XUNIT": k["units"], "XOPT": k["n_opt"], "XBASE": k["n_base"], "XY": k["n_y"],
            "XTOK": torch.where(k["cand"], lengths.long(), 0), "XWCARD": k["wcard"], "XWRELIC": k["wrelic"]}


# ---- the Y tokens' rows -------------------------------------------------------------------------------------------
class YRows:
    """The block's own table (`OptionXAttn.ext_weight`): row 0 none, then ``E_role`` (4), and under "split" ``E_stat``
    (one per statistic), the HP key's values 1..999 (class Q), P(death)'s 1..100 (class O); under "merged" one value key
    per statistic (an HP statistic's 1..999, class Q; P(death)'s 1..100, class O); then Pr(x)'s 1..100 (class O) and
    the type row. ``lo``, ``hi``, ``off``: each slot's `_Group` rule (``c = clamp(v, lo, hi)``, row ``c + off`` where
    ``c > lo``), the slots "split": role, statistic, HP, P(death), Pr(x), type; "merged": role, one value per statistic,
    Pr(x), type."""

    def __init__(self, stats: tuple[str, ...], merged: bool = False):
        self.q_hi, self.o_hi = int(S.KNOTS["Q"][-1]), int(S.KNOTS["O"][-1])
        if S.KNOTS["Q"][0] != 0 or S.KNOTS["O"][0] != 0:
            raise ValueError("xattn: the Q and O knots start at 0")
        self.merged = merged
        self.role = 1
        n = self.role + len(X.ROLES)
        lo, hi, off = [-1], [len(X.ROLES) - 1], [self.role]
        if not merged:
            self.stat = n
            self.hp = self.stat + len(stats)
            self.pd = self.hp + self.q_hi
            n = self.pd + self.o_hi
            lo += [-1, 0, 0]
            hi += [len(stats) - 1, self.q_hi, self.o_hi]
            off += [self.stat, self.hp - 1, self.pd - 1]
        else:
            self.value = []  # each statistic's first row
            for st in stats:
                self.value.append(n)
                top = self.q_hi if st in HP_STATS else self.o_hi
                lo.append(0)
                hi.append(top)
                off.append(n - 1)
                n += top
        self.p = n
        self.type = self.p + self.o_hi
        self.size = self.type + 1
        self.lo, self.hi, self.off = tuple(lo + [0, 0]), tuple(hi + [self.o_hi, 1]), tuple(off + [self.p - 1, self.type - 1])


def _ple(v: torch.Tensor, knots: torch.Tensor) -> torch.Tensor:
    """`model.ple`: spec §2.2's ``phi_j(v)``."""
    lo, hi = knots[:-1], knots[1:]
    return ((v[..., None] - lo) / (hi - lo)).clamp(0, 1)


# ---- the pre-pass -----------------------------------------------------------------------------------------------
@torch.no_grad()
def prepare(feat, net, obs: dict[str, torch.Tensor], xc: XattnConfig, caps: dict[str, int] | None = None, fns=None):
    """The pass's groups and Y bags (module docs), eagerly, before the policy's pass: a dict of tensors (`XIN`), or
    None when the pass has no group. ``caps``: every `NAMES` entry (the counts read in the host sync, or a graphed
    pass's rounded caps; at least the counts): static shapes, no host sync. None: the counts read here (one sync; the
    padded layout's pass, which packs no X'). ``fns``: `prepare_units` and `prepare_groups` as called (compiled twins on
    a compiled agent: `TransformerAgent.compile_trunk`), the evaluator between them eager."""
    if caps is None:
        zero = torch.zeros(obs["mask"].shape[0], dtype=torch.long, device=obs["mask"].device)
        sz = counts(feat, obs, xc, zero)
        vals = torch.stack([reduce(k, sz[k]) for k in NAMES]).tolist()
        caps = {**dict(zip(NAMES, (int(v) for v in vals))), "XTOK": 0}
    if int(caps["XOPT"]) + int(caps["XBASE"]) == 0:
        return None
    caps = {k: int(caps[k]) for k in NAMES}
    X._coefs(obs["mask"].device)  # the unit hash's coefficients on the device, made eagerly (the vocabulary's codes:
    # `xattn_units.warm_codes`, at `Featurizer.enable_xattn`)
    units, groups, raw = fns or (prepare_units, prepare_groups, None)
    with _no_duck() if fns else contextlib.nullcontext():
        rows_e, e_ok, p, es, u, g = units(feat, obs, xc, caps)
        tab = tableau(net, g, CHUNK, bf16=xc.bf16, fn=raw)
        return groups(feat, obs, xc, caps, rows_e, e_ok, p, es, u, tab)


def _no_duck():
    """The compiled pre-pass traced without duck sizing: two sizes equal by chance at a trace (the relics table's 48
    rows and a cap of 48, say) would otherwise be specialized as equal, a recompile each time they differ (the recipe's
    smoke). A torch without the switch (``torch.fx.experimental._config.use_duck_shape``) traces with duck sizing, as
    before."""
    import torch.fx.experimental._config as fx_config

    if not hasattr(fx_config, "use_duck_shape"):
        return contextlib.nullcontext()
    return fx_config.patch(use_duck_shape=False)


def evaluator_raw(net, cards, upgrades, card_mask, relics, relic_mask, scalars) -> torch.Tensor:
    """The evaluator's raw heads ``[n, H, E, 6]`` (float32) of a chunk of units: what `tableau` calls (under
    ``no_grad``), compiled per width pair on a compiled agent (`EvaluatorChunks`). A plain function: decorated with
    ``torch.no_grad`` it would compile on Dynamo's ``external_utils.inner`` frame (`torch.compile` wraps a callable
    whose code is in a skipped file through ``wrap_inline``), one code object, so one cache and one recompile limit,
    shared by every such callable of the process (a compiled ``nn.Module``'s forward among them)."""
    return net.raw(net.encode(cards, upgrades, card_mask, relics, relic_mask, scalars))


# `evaluator_raw` compiled per (width pair, compile arguments) (`EvaluatorChunks`), each its own code object.
_EVALUATORS: dict[tuple, object] = {}


class EvaluatorChunks:
    """`evaluator_raw` compiled once per width pair (the chunk's card and relic widths, `round_width`'s steps: at most
    4 x 4 pairs), each pair a copy of its own code object (`graphs._compiled_setup`'s pattern): Dynamo's cache and
    recompile limit are a code object's, so no pair's variants count against another's (or any other function's),
    and the static widths are a pair's by construction. The chunk's rows are dynamic from the first call (`tableau`
    marks them; the later chunks' storage offsets are symbolic too), so a pair compiles once (`tests/
    xattn_recompile_probe.py`). ``kwargs``: `torch.compile`'s (`TransformerAgent.compile_trunk`'s); the copies are
    shared by the agents of a process that compile alike."""

    def __init__(self, **kwargs):
        self.kwargs = kwargs
        self.tag = repr(sorted(kwargs.items()))

    def __call__(self, net, *xs) -> torch.Tensor:
        return self.compiled((int(xs[0].shape[1]), int(xs[3].shape[1])))(net, *xs)

    def compiled(self, width: tuple[int, int]):
        """The compiled copy for ``width`` (cards, relics), made on its first use."""
        key = (width, self.tag)
        fn = _EVALUATORS.get(key)
        if fn is None:
            base = evaluator_raw
            name = f"evaluator_raw_{width[0]}x{width[1]}"
            code = base.__code__.replace(co_name=name, co_qualname=name)
            fresh = types.FunctionType(code, base.__globals__, name, base.__defaults__, base.__closure__)
            fn = _EVALUATORS[key] = torch.compile(fresh, dynamic=None, **self.kwargs)
        return fn


def tableau(net, g: dict[str, torch.Tensor], chunk: int = CHUNK, bf16: bool = True, fn=None) -> torch.Tensor:
    """`xattn_units.unit_tableau` (the now row's ``[U, E, 6]``: q05, q15, q30, q50, mean, P(death)) with the
    quantiles' running sum written out (`gauntlet_net.GauntletNet.parts_of`'s ``cumsum`` over four values is a scan
    kernel over every (unit, encounter) row, a millisecond a pass): equal to it up to float reassociation. ``fn``: `evaluator_raw`
    as called (its compiled twins, `EvaluatorChunks`: the chunk's rows dynamic, the widths static); under ``no_grad``."""
    if g["scalars"].shape[1] != net.cfg.n_scalars:
        raise ValueError(f"xattn: {g['scalars'].shape[1]} scalars for a net reading {net.cfg.scalars}")
    k = net.cfg.horizons.index("now")
    nq = len(gauntlet_net.QUANTILES)
    n = g["cards"].shape[0]
    dev = g["cards"].device.type
    outs = []
    for a in range(0, n, chunk):
        xs = [g[x][a : a + chunk] for x in gauntlet.INPUTS]
        if fn is not None:  # the widths static (Inductor failed on a dynamic token count: `gauntlet.Evaluator`; the
            # widths come in `WIDTH_STEPS`, a code object each: `EvaluatorChunks`), the chunk's rows dynamic from the first
            # call (one compile per width pair)
            for x in xs:
                torch._dynamo.mark_dynamic(x, 0)
            for x in xs[:5]:
                torch._dynamo.mark_static(x, 1)
        with torch.no_grad(), torch.autocast(dev, dtype=torch.bfloat16, enabled=bf16 and dev == "cuda"):
            raw = (fn or evaluator_raw)(net, *xs)[:, k]  # [n, E, 6] float32
        q = [raw[..., 0]]
        for j in range(1, nq):
            q.append(q[-1] + F.softplus(raw[..., j]))
        outs.append(torch.stack([x * gauntlet_net.HP_UNIT for x in q] + [raw[..., nq] * gauntlet_net.HP_UNIT, torch.sigmoid(raw[..., nq + 1])], -1))
    if not outs:
        return torch.zeros(0, net.cfg.n_encounters, gauntlet_net.N_RAW, device=g["cards"].device)
    return outs[0] if len(outs) == 1 else torch.cat(outs)


def prepare_units(feat, full: dict[str, torch.Tensor], xc: XattnConfig, caps: dict[str, int]):
    """`prepare`'s first half: the candidate rows gathered (``caps["XROWS"]`` slots; the slots past them carry no table
    row: no option, no group) and their units (`xattn_units.unit_parts`, `option_units` under ``caps["XUNIT"]``, the
    encounter sets, the evaluator's inputs at the caps' widths). Integer work, static shapes, no host sync."""
    cand = _candidate_rows(feat, full, xc)[0]
    rows_e, _r, _k, _n, e_ok = _present_static(cand[:, None], caps["XROWS"])
    obs = {k: full[k].index_select(0, rows_e) for k in UNIT_TABLES if k in full}
    obs[X.ACT_DECK] = torch.where(e_ok[:, None, None], obs[X.ACT_DECK], torch.zeros((), dtype=obs[X.ACT_DECK].dtype, device=e_ok.device))
    p = parts_of(feat, obs, xc)
    es = X.encounter_set(feat, obs, xc.max_enc, rows=p.rows)
    u = X.option_units(feat, obs, cap=caps["XUNIT"], parts=p, scalars=xc.scalars)
    g = X.evaluator_inputs(u, (caps["XWCARD"], caps["XWRELIC"]))
    return rows_e, e_ok, p, es, u, g


def prepare_groups(feat, full: dict[str, torch.Tensor], xc: XattnConfig, caps: dict[str, int], rows_e, e_ok, p, es, u, tab):
    """`prepare`'s second half: `xattn_units.resolve` over the tableau, the groups, the Y bags, the packed layout, the
    X' layout, every index mapped back to the batch's rows (module docs). Static shapes, no host sync."""
    U, G1, G2, NY = (caps[k] for k in ("XUNIT", "XOPT", "XBASE", "XY"))
    TX = jagged.round_total(caps["XTOK"]) if caps["XTOK"] else 0
    base = p.base_action
    unit_of, has_group, base_live = X.resolve(u, tab, es.enc, es.p, xc.class_rule)
    obs = {"mask": full["mask"]}
    B, A = p.has_group.shape  # B: the candidate rows' slots (E)
    n_act = obs["mask"].shape[1]
    dev = p.has_group.device
    # The groups: the options with a group (before `resolve`: one lost there is an invalid slot after it), then the
    # base actions, sorted by (sample, action index).
    ob, oa, _k, _n, ook = _present_static(p.has_group, G1)
    bb, bs, _k, _n, bok = _present_static(base, G2)
    oi = ob * A + oa
    o_slot = u.option_slot.reshape(-1).index_select(0, oi)
    o_unit = unit_of.reshape(-1).index_select(0, oi)
    o_live = ook & has_group.reshape(-1).index_select(0, oi)
    F_ = es.fight_enc.shape[2]
    o_fenc = es.fight_enc.reshape(B * A, F_).index_select(0, oi)
    o_fp = es.fight_p.reshape(B * A, F_).index_select(0, oi)
    b_unit = u.base_unit.index_select(0, bb)
    G = G1 + G2
    gb = torch.cat([ob, bb])
    gslot = torch.cat([o_slot, bs])
    gunit = torch.cat([o_unit, b_unit])
    gvalid = torch.cat([ook, bok])
    b_live = bok & base_live.reshape(-1).index_select(0, bb * n_act + bs)
    glive = torch.cat([o_live, b_live]) & (gunit >= 0)
    fenc = torch.cat([o_fenc, o_fenc.new_zeros(G2, F_)])
    fp = torch.cat([o_fp, o_fp.new_zeros(G2, F_)])
    key = torch.where(gvalid, gb * (n_act + 1) + gslot.clamp(0, n_act), B * (n_act + 1) + torch.arange(G, device=dev))
    order = torch.sort(key, stable=True).indices
    gb, gslot, gunit, gvalid, glive, fenc, fp = (t.index_select(0, order) for t in (gb, gslot, gunit, gvalid, glive, fenc, fp))
    gb = torch.where(gvalid, gb, 0)
    # Each group's encounters: the option's fights, then the sample's base set.
    genc = torch.cat([fenc, es.enc.index_select(0, gb)], 1)  # [G, FM]
    grole = torch.cat([torch.where(fenc > 0, X.FIGHT, 0), es.role.index_select(0, gb)], 1)
    gp = torch.cat([fp, es.p.index_select(0, gb)], 1)
    ve = gvalid[:, None] & (genc > 0) & (gp > 0)
    St = xc.per_encounter  # the Y tokens per encounter
    FM = genc.shape[1]
    stats = X.read_stats(tab, genc[:, None, :], gunit[:, None], xc.stats)[:, 0]  # [G, FM, statistics]
    # The Y tokens, group by group (encounter, then statistic under "split"), compacted to NY slots.
    v3 = ve[:, :, None].expand(G, FM, St).reshape(-1)
    rank = cumsum1d(v3.long()) - 1
    at = torch.where(v3 & (rank < NY), rank, NY)
    cells = torch.zeros(NY + 1, dtype=torch.long, device=dev).scatter_(0, at, torch.arange(v3.shape[0], device=dev))[:NY]
    y_ok = torch.arange(NY, device=dev) < v3.long().sum()
    yg, ym, ys = torch.div(cells, FM * St, rounding_mode="floor"), torch.div(cells, St, rounding_mode="floor") % FM, cells % St
    enc, role, pp = genc[yg, ym], grole[yg, ym], gp[yg, ym].float()
    rows = YRows(xc.stats, xc.stat_tokens == "merged")
    miss = torch.full_like(ys, MISSING)
    if xc.stat_tokens == "merged":  # every statistic its own slot: whole HP, or P(death) in percent
        vals = stats[yg, ym].float()  # [NY, statistics]
        slots = [torch.where(y_ok, torch.round(vals[:, si] if st in HP_STATS else vals[:, si] * 100).long(), miss)
                 for si, st in enumerate(xc.stats)]
    else:
        val = stats[yg, ym, ys].float()
        hp = torch.zeros_like(ys, dtype=torch.bool)  # no host tensor anywhere here: a CUDA graph captures the pass
        for si, st in enumerate(xc.stats):
            if st in HP_STATS:
                hp = hp | (ys == si)
        slots = [torch.where(y_ok, ys, miss), torch.where(y_ok & hp, torch.round(val).long(), miss),
                 torch.where(y_ok & ~hp, torch.round(val * 100).long(), miss)]
    vm = torch.stack([torch.where(y_ok, role, miss)] + slots + [torch.where(y_ok, torch.round(pp * 100).long(), miss), torch.where(y_ok, 1, miss)], 1)
    cs = [vm[:, j].clamp(lo, hi) for j, (lo, hi) in enumerate(zip(rows.lo, rows.hi))]
    y_idx = torch.stack([torch.where(c > lo, c + off, 0) for c, lo, off in zip(cs, rows.lo, rows.off)], 1).to(torch.int32)
    ce = enc.clamp(0, feat.enc_monster.shape[0] - 1)  # a row of the encounter table (`Featurizer._encounters`)
    y_enc = torch.where(y_ok & (ce > 0), ce, 0)
    y_logp = torch.where(y_ok, torch.log(pp.clamp(min=1e-30)), 0.0)
    # The packed layout: group g's tokens R', A', its Y tokens at [qstart_g, qstart_g + 2 + ny_g).
    ny_g = ve.long().sum(1) * St
    ystart = cumsum1d(ny_g) - ny_g
    qstart = ystart + 2 * torch.arange(G, device=dev)
    qlen = torch.where(gvalid, 2 + ny_g, 0)
    TQ = jagged.round_total(2 * G + NY)
    i = torch.arange(TQ, device=dev)
    marks = torch.full((TQ + 1,), -1, dtype=torch.long, device=dev).scatter(
        0, torch.where(gvalid & (qstart < TQ), qstart, TQ), torch.arange(G, device=dev))[:TQ]
    grp = cummax1d(marks).clamp(min=0)
    real = i < qlen.sum()
    jl = i - qstart.index_select(0, grp)
    yi = (ystart.index_select(0, grp) + jl - 2).clamp(0, max(NY - 1, 0))
    q_src = torch.where(~real, 2 * G + NY, torch.where(jl == 0, grp, torch.where(jl == 1, G + grp, 2 * G + yi)))
    gb_full = rows_e.index_select(0, gb)  # the batch's rows from here on
    qb = gb_full.index_select(0, grp)
    xin = {
        "y_idx": y_idx, "y_enc": y_enc,
        "q_src": q_src,
        "q_gid": torch.where(real, grp, G + i),  # the mask's ids: a group's, a padding query's own
        "q_b": torch.where(real, qb, -1),
        "q_bk": torch.where(real, -(qb + 3), -1),  # the row's id among the X' keys' (`OptionXAttn.packed`)
        "q_gs": torch.where(real, qstart.index_select(0, grp), i),
        "q_ge": torch.where(real, qstart.index_select(0, grp) + qlen.index_select(0, grp), i + 1),
        # Each key's log Pr(x): the Y keys', 0 elsewhere and at the X' keys (region 2, `block_mask`).
        "kv_logp": torch.cat([torch.where(real & (jl >= 2), y_logp.index_select(0, yi) if NY else torch.zeros_like(i, dtype=torch.float32), 0.0),
                              torch.zeros(TX, dtype=torch.float32, device=dev)]),
        "g_q": torch.where(gvalid, qstart, TQ), "g_len": qlen, "g_b": torch.where(gvalid, gb_full, 0), "g_valid": gvalid, "g_live": glive,
        "g_slot": torch.where(gvalid, gslot, -1), "g_col": torch.where(glive & gvalid, gslot, ACTIONS), "g_unit": torch.where(gvalid, gunit, -1),
        "row_on": torch.zeros(full["mask"].shape[0], dtype=torch.long, device=dev).index_put((rows_e,), (p.eligible & e_ok).long(), accumulate=True) > 0,
    }
    if TX:  # the eligible rows' X' packed by row (`x_layout`): the jagged pass's region 2
        xin.update(x_layout(feat, full, xin["row_on"], TX))
    # Each group's ACTION slot among the pass's (the legal actions in sample, then action order: the featurizer's).
    legal = (full["mask"] != 0).long()
    nl = legal.sum(1)
    before = cumsum1d(nl) - nl
    rk = legal.cumsum(1) - 1
    xin["g_act"] = torch.where(gvalid, before.index_select(0, gb_full) + rk.reshape(-1).index_select(0, gb_full * n_act + gslot.clamp(0, n_act - 1)), 0)
    xin["n_units"] = u.unit_valid.long().sum()
    return xin


# ---- the block -----------------------------------------------------------------------------------------------------
class XLayer(nn.Module):
    """One pre-norm layer of the block (module docs)."""

    def __init__(self, d: int, heads: int, mlp_mult: int = 4):
        super().__init__()
        self.heads = heads
        self.ln1, self.ln2 = nn.LayerNorm(d), nn.LayerNorm(d)
        self.qkv = nn.Linear(d, 3 * d)
        self.proj = nn.Linear(d, d)
        self.mlp = nn.Sequential(nn.Linear(d, mlp_mult * d), nn.GELU(), nn.Linear(mlp_mult * d, d))


class OptionXAttn(nn.Module):
    """The Y tokens' tables and the block (module docs). Build it under a forked RNG (`TransformerAgent`)."""

    def __init__(self, d: int, cfg: XattnConfig, mixer: bool = True, mixer_mult: int = 2):
        super().__init__()
        if d % cfg.heads:
            raise ValueError(f"--xattn-heads {cfg.heads} does not divide d_model {d}")
        self.d, self.cfg = d, cfg
        merged = cfg.stat_tokens == "merged"
        self.rows = YRows(cfg.stats, merged)
        n_stats = len(cfg.stats)
        r = S.SHARED["Q"]
        to = len(S.KNOTS["O"]) - 1
        self.e_role = nn.Parameter(torch.randn(len(X.ROLES), d) * d**-0.5)
        self.e_stat = self.n_hp = self.n_pd = self.n_value = None
        if not merged:
            self.e_stat = nn.Parameter(torch.randn(n_stats, d) * d**-0.5)
        self.e_type = nn.Parameter(torch.randn(1, d) * d**-0.5)
        if not merged:
            self.n_hp = nn.Parameter(torch.randn(d, r) * (d * r) ** -0.5)  # the HP key's projection of the shared Q line
            self.n_pd = nn.Parameter(torch.randn(to, d) * (d * to) ** -0.5)
        else:  # one key per statistic: an HP statistic's projection of the shared Q line, P(death)'s table
            self.n_value = nn.ParameterDict({st: nn.Parameter(torch.randn(d, r) * (d * r) ** -0.5 if st in HP_STATS else
                                                              torch.randn(to, d) * (d * to) ** -0.5) for st in cfg.stats})
        self.n_p = nn.Parameter(torch.randn(to, d) * (d * to) ** -0.5)
        kq, ko = (torch.tensor(S.KNOTS[c], dtype=torch.float32) for c in ("Q", "O"))
        self.register_buffer("ple_q", _ple(torch.arange(1, self.rows.q_hi + 1, dtype=torch.float32), kq), persistent=False)
        self.register_buffer("ple_o", _ple(torch.arange(1, self.rows.o_hi + 1, dtype=torch.float32), ko), persistent=False)
        self.mixer = None
        if mixer:
            last = nn.Linear(mixer_mult * d, d)
            nn.init.zeros_(last.weight)
            nn.init.zeros_(last.bias)
            self.mixer = nn.Sequential(nn.LayerNorm(d), nn.Linear(d, mixer_mult * d), nn.GELU(), last)
        self.layers = nn.ModuleList([XLayer(d, cfg.heads) for _ in range(cfg.layers)])
        scale = (2 * cfg.layers) ** -0.5
        for layer in self.layers:
            for lin in (layer.qkv, layer.proj, layer.mlp[0], layer.mlp[2]):
                nn.init.trunc_normal_(lin.weight, std=0.02)
                nn.init.zeros_(lin.bias)
            for lin in (layer.proj, layer.mlp[2]):
                lin.weight.data.mul_(scale)
        self.lam = nn.Parameter(torch.ones(cfg.layers, cfg.heads)) if cfg.prior else None
        self.ln_f = nn.LayerNorm(d)
        self.readout = Projection(d, d)  # P: bias-free, from torch.zeros (no draw)

    # -- the Y tokens --
    def ext_weight(self, code_q: torch.Tensor) -> torch.Tensor:
        """The block's own rows (`YRows`): ``[rows.size, d]``; ``code_q`` the trunk encoder's shared Q code table."""
        z = self.e_role.new_zeros(1, self.d)
        codes = self.ple_q.to(code_q.dtype) @ code_q  # [999, r]
        o = lambda u: self.ple_o.to(u.dtype) @ u  # noqa: E731
        if self.n_value is None:
            parts = [self.e_stat, codes @ self.n_hp.T, o(self.n_pd)]
        else:
            parts = [codes @ self.n_value[st].T if st in HP_STATS else o(self.n_value[st]) for st in self.cfg.stats]
        return torch.cat([z, self.e_role, *parts, o(self.n_p), self.e_type])

    def embed_y(self, xin: dict, ew: torch.Tensor, code_q: torch.Tensor, encounters: tuple[torch.Tensor, torch.Tensor]) -> torch.Tensor:
        """``[NY, d]``: the Y tokens' vectors (module docs), ``ew`` the main embedding matrix (`TokenEncoder.weight`),
        ``encounters`` the encounter table's summands (`Featurizer._encounters`: each encounter's ``E_encounter`` row and
        its monsters' ``E_monster`` rows with their weights), summed as `TokenEncoder` sums them for draft 11's bags; the
        rows' sums in float32 (as the encoder's), the mixer under the caller's autocast (the block's)."""
        with torch.autocast(ew.device.type, enabled=False):
            w = self.ext_weight(code_q).to(ew.dtype)
            rows, ewt = encounters
            enc = F.embedding_bag(rows, ew, mode="sum", per_sample_weights=ewt.to(ew.dtype))  # [E, d], row 0 zero
            y = F.embedding_bag(xin["y_idx"], w, mode="sum", padding_idx=0) + enc.index_select(0, xin["y_enc"])
        if self.mixer is not None:
            y = y + self.mixer(y)
        return y

    def h0(self, R_g: torch.Tensor, A_g: torch.Tensor, Y: torch.Tensor, xin: dict) -> torch.Tensor:
        """The packed tokens' first vectors ``[TQ, d]``: each group's R', A' and Y tokens in place, zero padding."""
        src = torch.cat([R_g, A_g.to(R_g.dtype), Y.to(R_g.dtype), R_g.new_zeros(1, R_g.shape[1])])
        return src.index_select(0, xin["q_src"])

    # -- the layers --
    def _kv(self, layer: XLayer, x: torch.Tensor) -> tuple[torch.Tensor, torch.Tensor]:
        """The layer's K/V projections of ``X'`` (once per row and layer), normed by the layer's ``ln1`` as the group
        tokens are (pre-norm cross-attention norms its memory too)."""
        d = self.d
        return F.linear(layer.ln1(x), layer.qkv.weight[d:], layer.qkv.bias[d:]).chunk(2, -1)

    def run(self, h: torch.Tensor, kv_of, attend) -> torch.Tensor:
        for l, layer in enumerate(self.layers):
            q, k, v = layer.qkv(layer.ln1(h)).chunk(3, -1)
            kx, vx = kv_of(layer)
            h = h + layer.proj(attend(l, q, k, v, kx, vx))
            h = h + layer.mlp(layer.ln2(h))
        return self.ln_f(h)

    def read(self, hf: torch.Tensor, xin: dict) -> torch.Tensor:
        """``[G]``: ``<R''_g, P A''_g> / sqrt(d)`` (zero at an invalid group)."""
        TQ = hf.shape[0]
        hp = torch.cat([hf, hf.new_zeros(1, hf.shape[1])])
        gq = xin["g_q"]
        r = hp.index_select(0, gq)
        a = hp.index_select(0, (gq + 1).clamp(max=TQ))
        return (r * self.readout(a)).sum(-1) / math.sqrt(self.d)

    # -- the packed pass (FlexAttention) --
    def packed(self, R_g, A_g, X_, xin: dict, ew, code_q, encounters, amp: bool = False) -> torch.Tensor:
        """The block over the packed groups (module docs): ``R_g, A_g [G, d]`` the groups' trunk outputs, ``X_ [TX,
        d]`` the eligible rows' X' (detached) packed by row (`x_layout`: ``xin``'s ``x_seq``). Returns the groups' logit
        terms ``[G]`` (float32)."""
        with torch.autocast(R_g.device.type, dtype=torch.bfloat16, enabled=amp):  # the Y mixer with the block (bf16 leaves)
            Y = self.embed_y(xin, ew, code_q, encounters)
        h = self.h0(R_g, A_g, Y, xin)
        TQ, TX = h.shape[0], X_.shape[0]
        bm = block_mask(xin, TQ, TX)
        with torch.autocast(h.device.type, dtype=torch.bfloat16, enabled=amp):
            hf = self.run(h, lambda layer: self._kv(layer, X_), lambda l, q, k, v, kx, vx: self._flex(l, q, k, v, kx, vx, bm, xin["kv_logp"]))
            out = self.read(hf, xin)
        return out.float()

    def _flex(self, l, q, k, v, kx, vx, bm, kv_logp):
        TQ, d = q.shape
        H = self.cfg.heads
        K = torch.cat([k, kx.to(k.dtype)])
        V = torch.cat([v, vx.to(v.dtype)])
        q4, k4, v4 = (t.reshape(1, t.shape[0], H, d // H).transpose(1, 2) for t in (q, K, V))
        mod = None
        if self.lam is not None:
            rb = q.dtype == torch.bfloat16
            dt = torch.float64 if q.dtype == torch.float64 else torch.float32
            lp = kv_logp if kv_logp.dtype == dt else kv_logp.to(dt)  # a graph input: a fixed layout (`block_mask`)
            # lambda through one row per key (`jagged.relation_score_mod`'s reason: the backward accumulates a captured
            # tensor's gradient per key row), times the key's log Pr(x): the dense kernel's product.
            lam = self.lam[l].to(dt)[None, :].expand(lp.shape[0], H).contiguous()

            def mod(score, b, h, qi, ki):
                x = lam[ki, h] * lp[ki]
                if rb:  # as the dense kernel's bfloat16 mask (and the trunk's)
                    x = x.to(torch.bfloat16).to(torch.float32)
                return score + x

        o = flex_attention(q4, k4, v4, score_mod=mod, block_mask=bm, kernel_options=jagged.FLEX_OPTIONS)
        return o.transpose(1, 2).reshape(TQ, d)

    # -- the dense pass (the padded layout's reference) --
    def dense(self, R_g, A_g, Xd, x_valid, g_row, xin: dict, ew, code_q, encounters, amp: bool = False) -> torch.Tensor:
        """The block with each group's attention dense (module docs): ``Xd [R, Lx, d]`` the eligible rows' X'
        (detached) padded, ``x_valid [R, Lx]``, ``g_row [G]`` each group's row among them. Returns ``[G]``."""
        with torch.autocast(R_g.device.type, dtype=torch.bfloat16, enabled=amp):  # the Y mixer with the block (bf16 leaves)
            Y = self.embed_y(xin, ew, code_q, encounters)
        h = self.h0(R_g, A_g, Y, xin)
        TQ = h.shape[0]
        Lg = max(int(xin["g_len"].max()), 1)
        j = torch.arange(Lg, device=h.device)
        qd_valid = j[None, :] < xin["g_len"][:, None]
        qd_idx = torch.where(qd_valid, xin["g_q"][:, None] + j[None, :], TQ)
        with torch.autocast(h.device.type, dtype=torch.bfloat16, enabled=amp):
            hf = self.run(h, lambda layer: self._kv(layer, Xd),
                          lambda l, q, k, v, kx, vx: self._dense(l, q, k, v, kx, vx, qd_idx, qd_valid, x_valid, g_row, xin["kv_logp"]))
            out = self.read(hf, xin)
        return out.float()

    def dense_mask(self, l: int, qd_idx, qd_valid, x_valid, g_row, kv_logp, dtype) -> torch.Tensor:
        """``[G, H, 1, Lg + Lx]``: the dense kernel's additive mask (-inf off the group and its row, the log-prior bias
        at the Y keys)."""
        G = qd_idx.shape[0]
        valid = torch.cat([qd_valid, x_valid.index_select(0, g_row)], 1)
        m = torch.zeros(valid.shape, dtype=dtype, device=valid.device).masked_fill(~valid, float("-inf"))[:, None, None, :]
        if self.lam is None:
            return m
        lp = torch.cat([kv_logp, kv_logp.new_zeros(1)]).to(dtype)[qd_idx]  # [G, Lg] (the padded layout: no region 2)
        lp = torch.cat([lp, lp.new_zeros(G, x_valid.shape[1])], 1)
        return m + (lp[:, None, :] * self.lam[l].to(dtype)[None, :, None])[:, :, None, :]

    def _dense(self, l, q, k, v, kx, vx, qd_idx, qd_valid, x_valid, g_row, kv_logp):
        TQ, d = q.shape
        H = self.cfg.heads
        G, Lg = qd_idx.shape
        pad = lambda t: torch.cat([t, t.new_zeros(1, d)])  # noqa: E731
        qd, kg, vg = (pad(t)[qd_idx] for t in (q, k, v))
        kd = torch.cat([kg, kx.to(kg.dtype).index_select(0, g_row)], 1)
        vd = torch.cat([vg, vx.to(vg.dtype).index_select(0, g_row)], 1)
        mask = self.dense_mask(l, qd_idx, qd_valid, x_valid, g_row, kv_logp, torch.float32 if q.dtype != torch.float64 else torch.float64)
        h4 = lambda t: t.reshape(G, t.shape[1], H, d // H).transpose(1, 2)  # noqa: E731
        o = F.scaled_dot_product_attention(h4(qd), h4(kd), h4(vd), attn_mask=mask.to(q.dtype))
        o = o.transpose(1, 2).reshape(G * Lg, d)
        return q.new_zeros(TQ + 1, d).index_put((qd_idx.reshape(-1),), o.to(q.dtype))[:TQ]


def block_mask(xin: dict, TQ: int, TX: int) -> BlockMask:
    """The packed pass's block mask (module docs): query block i reads key blocks ``[lo1, hi1]`` (its groups' tokens,
    region 1) and ``TQ / BLOCK + [lo2, hi2]`` (its rows' X', region 2); within them a key counts when it is of the
    query's group (a key of region 1, by ``q_gid``) or an X' token of its row (region 2, ``x_id`` against ``q_bk``).
    Every tensor the mask and score functions read is a graph input (`prepare`, `x_layout`): Inductor's FlexAttention
    template indexes a captured tensor computed inside the graph only with a fixed layout, and cannot lower a
    captured pointwise ``cat`` at all, so the two regions are read apart. No host sync; the indices' width is every key
    block, so FlexAttention transposes them itself for the backward."""
    nq, nk = TQ // BLOCK, (TQ + TX) // BLOCK
    x_id, xs, xlen = xin["x_id"], xin["xs"], xin["xlen"]
    dev = x_id.device
    first = torch.arange(nq, device=dev) * BLOCK
    lo1 = torch.div(xin["q_gs"].index_select(0, first), BLOCK, rounding_mode="floor")
    hi1 = torch.div(xin["q_ge"].index_select(0, first + BLOCK - 1) - 1, BLOCK, rounding_mode="floor")
    n1 = hi1 - lo1 + 1
    qb = xin["q_b"].view(nq, BLOCK)
    bf, bl = qb[:, 0], qb.max(1).values
    bf0, bl0 = bf.clamp(min=0), bl.clamp(min=0)
    x_lo = xs.index_select(0, bf0)
    x_hi = xs.index_select(0, bl0) + xlen.index_select(0, bl0)
    has = (bf >= 0) & (x_hi > x_lo)
    base = TQ // BLOCK
    lo2 = base + torch.div(x_lo, BLOCK, rounding_mode="floor")
    hi2 = base + torch.div((x_hi - 1).clamp(min=0), BLOCK, rounding_mode="floor")
    n2 = torch.where(has, hi2 - lo2 + 1, 0)
    j = torch.arange(nk, device=dev)
    idx = torch.where(j[None, :] < n1[:, None], lo1[:, None] + j[None, :], lo2[:, None] + j[None, :] - n1[:, None]).clamp(0, nk - 1)
    q_gid, q_bk = xin["q_gid"], xin["q_bk"]

    def mask_mod(b, h, qi, ki):
        in1 = ki < TQ
        k1 = torch.where(in1, ki, 0)
        k2 = torch.where(in1, 0, ki - TQ)
        return torch.where(in1, q_gid[k1] == q_gid[qi], x_id[k2] == q_bk[qi])

    return BlockMask.from_kv_blocks((n1 + n2).to(torch.int32)[None, None], idx.to(torch.int32)[None, None], BLOCK_SIZE=(BLOCK, BLOCK),
                                    mask_mod=mask_mod, seq_lengths=(TQ, TQ + TX), compute_q_blocks=torch.is_grad_enabled())


def x_layout(feat, obs: dict[str, torch.Tensor], row_on: torch.Tensor, TX: int) -> dict[str, torch.Tensor]:
    """The eligible rows' X' packed by row (module docs; region 2 of `block_mask`), from the pass's token counts (each
    sample's tokens, `Featurizer.exists`: the jagged sequence holds sample b at ``[start_b, start_b + lengths_b)``,
    `jagged.pack`): ``x_seq [TX]`` each slot's place in the sequence (-1 padding), ``x_id [TX]`` its row's id
    (``-(b + 3)``; -2 padding), ``xs, xlen [B]`` each row's start and length among the slots (0 for a row not eligible).
    Static shapes, no host sync."""
    lengths = sum(e.long().sum(1) for e in feat.exists(obs, aux=False).values()) + len(feat.fixed_types)
    dev = lengths.device
    B = lengths.shape[0]
    L = torch.where(row_on, lengths, 0)
    xs = cumsum1d(L) - L
    start = cumsum1d(lengths) - lengths
    k = torch.arange(TX, device=dev)
    marks = torch.full((TX + 1,), -1, dtype=torch.long, device=dev).scatter(
        0, torch.where((L > 0) & (xs < TX), xs, TX), torch.arange(B, device=dev))[:TX]
    xb = cummax1d(marks)
    xb0 = xb.clamp(min=0)
    ok = (xb >= 0) & (k < xs.index_select(0, xb0) + L.index_select(0, xb0))
    return {"x_seq": torch.where(ok, start.index_select(0, xb0) + k - xs.index_select(0, xb0), -1),
            "x_id": torch.where(ok, -(xb + 3), -2), "xs": xs, "xlen": L}
