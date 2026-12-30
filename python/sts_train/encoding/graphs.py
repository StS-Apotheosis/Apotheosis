"""The jagged layout's runner (`TransformerAgent.use_layout("jagged")`): one host sync per call,
and the inference passes of up to ``graph_batch`` samples replayed as CUDA graphs.

The padded layout sizes everything by the data: a `nonzero` per token type, a `torch.unique` per
table, the longest sample per length bucket, the legal actions in the heads. Each waits for the
GPU, and between the waits the CPU launches about two thousand small kernels, so a call costs
about 8 ms whatever its batch (the search's late plies and the macro lines run hundreds of small
passes per rollout step). Here a small pass counts each variable token type's tokens and the
sequence's; one host sync reads those numbers, and every shape of the pass (`Featurizer.forward`
with ``caps``, `TransformerAgent.forward_jagged`) follows from them:

- **exact** (training, inference passes above ``graph_batch``, the CPU, an uncompiled trunk): the numbers as they
  are; with gradients each distinct bag is embedded once and shared, as before (``dedup``).
- **graphed** (CUDA inference up to ``graph_batch`` samples): the batch is padded to a bucket
  (`bucket`) with empty samples, and each number is rounded up to its quota times a power of two
  (`QUOTA`, per sample of the padded batch), so the key (batch bucket, slots per type, sequence
  length) repeats from call to call; each key is captured once as a CUDA graph (the graphs share
  one memory pool; the inputs live in per-bucket buffers, the cached embedding weight in place)
  and replayed. The slots past the tokens are zero vectors, dropped.

**Identical rows** (`row_groups`, `group_index`; the search's ``--search-dedup``): a pass may
group its batch's identical rows (every table it reads equal, byte for byte) by a 64-bit hash
computed on the device, verified row by row against each group's first row; with ``rows=
"dedup"`` each distinct row is evaluated once and its outputs are scattered back to its copies,
with ``rows="count"`` the distinct rows are only counted (``--search-profile``). Both ride on the
pass's one host sync; a hash collision (a group whose rows differ) falls back to the whole batch.
A row's outputs are then its representative's, which differ from its own pass in the whole batch
by batch composition alone (other shapes, other positions in the sequence: float reassociation).

**Two stacks** (`model` module docs, ``stacks="shared"``): every pass takes ``stack`` (None, the
routed value; "macro" or "combat"). A graph captures `TransformerAgent.jagged_heads`, both
critics' outputs, and the runner routes after the replay (`TransformerAgent.route`, a `where`
over ``[B]`` outside the graph), so the graph's key and count do not depend on ``stack``; an exact
pass routes inside `TransformerAgent.forward_jagged`. Under ``stacks="one"`` the graph's W is None
and the routing returns V: the passes of before.

**Two trunks** (``stacks="two"``): a graph runs one stack (`jagged_heads` with the stack; the
key's last entry), and a routed pass (``stack`` None) splits the batch by ``scalars.turn`` into
the combat and macro sub-batches, each padded to its own bucketed shape and replayed through its
stack's graph (two replays when both are present), the outputs scattered back to row order
(`StaticRunner.split`). The sub-batches' sizes (the combat rows, their tokens and per-type
totals; the macro's are the complement) ride on the call's one host sync (`sizes` with ``on``),
and the split itself is a stable sort of the flags sliced by the count (`TransformerAgent.
split_rows`): no second sync. A pass with a stack named runs the whole batch through that stack
as one replay. Neither trunk runs on a row of the other stack; the cost over ``shared`` is the
second replay's launch, the padding of two smaller sub-batches instead of one batch (the bucket
quotas round each up), one `index_select` per table and two `index_copy` per routed call, and
up to twice the captures (a shape per stack).

**The W tower** (``stacks="shared"`` with ``w_tower``; `model` module docs "The W tower"): routed as ``"two"`` is
(`TransformerAgent.split_routing`): the combat sub-batch's graph runs the trunk, the policy and V; the macro sub-batch's
the same trunk and policy, the tower and W; a graph per shape and stack. ``w_rows`` join the macro sub-batch as under
``"two"``. **The V tower** (``v_tower``; `model` module docs "The V tower") routes the same way, the tower on the combat
sub-batch's graph (trunk, policy, V tower, V); with both towers each sub-batch runs its own.

**A pass's host work** (speed track C; notes/design.md "Speed track C as built"): a batch the
search hands over as a `HostBatch` (its tables laid out one after another in one pinned buffer) is
copied to the device with one copy and viewed as its tables there (the same bytes as a copy per
table); a pass's set-up (`StaticRunner.setup`: the row groups, their order, the combat rows of a
routed two-stack pass, the numbers its one host sync reads) is one compiled function on a compiled
CUDA agent (Inductor's horizontally fused kernels: about 16 launches for a deduplicated pass's
set-up instead of about 190), eager elsewhere; integer work, the same numbers either way. The
compiled hash takes the tables' integer elements rather than their reinterpreted words (the same
equality), and `group_order` partitions by running counts instead of a sort (the same order).

**The macro critic at some rows, in the same pass** (`TransformerAgent.forward_with_w`, the
trainer's ``--learn-fold-x0``; speed track B): ``runner(obs, None, w_rows=rows)`` is the routed
pass plus W at ``rows`` (exact passes). Under ``"two"`` the rows are appended to the macro
sub-batch (their tokens and per-type totals ride on the call's one sync: `sizes` with ``extra``),
one macro pass serves both, and the tail of its values is their W; under ``"shared"`` the one
pass's ``w`` at the rows. The calls without ``w_rows`` are untouched.

**The advantage head** (`model` module docs "The advantage head"): a graph of an agent with the head captures its output A
beside the logits and the critics' (one more ``[rows, 256]`` output buffer, which `cache_stats` counts), so the keys, the
captures and the routing are those of before; ``runner(obs, stack, adv=True)`` returns ``(logits, value, A)``, a routed
pass scattering A back to row order as it does the logits (`split`), an exact pass computing it in
`TransformerAgent.forward_jagged`. A call without ``adv`` returns the pair of before and reads nothing more; `from_host`
(the search's) never returns A, and ``w_rows`` refuses it. The option architecture (``a_arch="option"``) runs in the
padded eager pass alone: its graphs capture no A (the headless model's outputs), and ``adv=True`` raises
NotImplementedError.
"""

from __future__ import annotations

import time
import types
from collections import OrderedDict
from dataclasses import dataclass

import numpy as np
import torch

from . import envsizes, gauntlet, indexed, jagged, xattn

# The row hash's mixing constant between tables (odd, 63 bits) and its coefficients' seed.
_MIX = 0x5851F42D4C957F2D
_COEF_SEED = 0x5EED
_coef_cache: dict[tuple, torch.Tensor] = {}


_WORDS = ((torch.int32, 4), (torch.int16, 2), (torch.uint8, 1))


def _words(x: torch.Tensor) -> torch.Tensor:
    """The rows of ``x [B, ...]`` as ``[B, W]`` integer words, bit for bit: int32 where a row's
    bytes allow it (the fewest words to hash), else int16, else the bytes (uint8); 8-byte
    elements as int64."""
    flat = x.reshape(x.shape[0], -1)
    if flat.element_size() == 8:
        return flat.view(torch.int64)
    nbytes = flat.shape[1] * flat.element_size()
    for dt, size in _WORDS:
        if flat.element_size() <= size and nbytes % size == 0:
            return flat.view(dt) if flat.dtype != dt else flat
    return flat.view(torch.uint8)


def _coef(i: int, n: int, device) -> torch.Tensor:
    """Table ``i``'s hash coefficients: ``n`` odd int64 values from a fixed seed, per device."""
    key = (i, n, str(device))
    c = _coef_cache.get(key)
    if c is None:
        g = torch.Generator().manual_seed(_COEF_SEED + i)
        c = (torch.randint(0, 1 << 62, (n,), generator=g, dtype=torch.int64) * 2 + 1).to(device)
        _coef_cache[key] = c
    return c


def _cells(x: torch.Tensor, words: bool) -> torch.Tensor:
    """The rows of ``x [B, ...]`` as ``[B, W]``: its words (`_words`), or with ``words`` False its
    elements as they are where that is the same equality (an integer table: equal elements, equal
    bytes), which a compiled hash fuses without reinterpreting the bytes."""
    if words or x.is_floating_point():
        return _words(x)
    return x.reshape(x.shape[0], -1)


def hash_coefs(obs: dict[str, torch.Tensor], names: list[str], words: bool = True) -> list[torch.Tensor]:
    """Every table's hash coefficients (`_coef`), made ahead of a compiled `row_hash`."""
    return [_coef(i, _cells(obs[name], words).shape[1], obs[name].device) for i, name in enumerate(names)]


def row_hash(obs: dict[str, torch.Tensor], names: list[str], coefs: list[torch.Tensor] | None = None, words: bool = True) -> torch.Tensor:
    """A 64-bit hash ``[B]`` (int64, wrapping arithmetic) of each row's bytes in the tables
    ``names``: per table a dot product of its words (``words`` False: its integer elements,
    `_cells`) with random odd coefficients (``coefs``, else `_coef`'s), the tables chained by an
    odd multiplier. Equal rows hash equal; `row_groups` verifies the converse."""
    h = None
    for i, name in enumerate(names):
        w = _cells(obs[name], words)
        hk = (w.to(torch.int64) * (_coef(i, w.shape[1], w.device) if coefs is None else coefs[i])).sum(1)
        h = hk if h is None else h * _MIX + hk
    return h


def row_groups(obs: dict[str, torch.Tensor], names: list[str], coefs: list[torch.Tensor] | None = None, words: bool = True):
    """The batch's identical rows (every table of ``names`` equal), on the device with no host
    sync: ``(rep [B] long: each row's group's first row, is_rep [B] bool, distinct [] long, ok []
    bool)``. ``ok`` is False when a group holds rows that differ (a hash collision): the groups
    must not be used then. The groups are the rows' equality classes whatever the hash (a group's
    first row in batch order, the stable sort's), so `row_hash`'s coefficients, and hashing words
    or elements (``words``; the check compares the same cells), never change them."""
    h = row_hash(obs, names, coefs, words)
    B, dev = h.shape[0], h.device
    sh, order = torch.sort(h, stable=True)  # equal hashes keep their batch order
    first = torch.ones(B, dtype=torch.bool, device=dev)
    first[1:] = sh[1:] != sh[:-1]
    idx = torch.arange(B, device=dev)
    start = torch.where(first, idx, torch.zeros_like(idx)).cummax(0).values  # each sorted row's group start
    rep = torch.empty_like(order)
    rep[order] = order[start]  # the group's first row in batch order (the stable sort's first)
    is_rep = rep == idx
    # The check, bit for bit (a NaN equals itself here): a flag per row (a reduction across the
    # row, parallel over the rows), then whether any row's is set (a reduction over B alone; a
    # compiled set-up would otherwise reduce all B x W cells of a table into one scalar).
    bad = None
    for name in names:
        w = _cells(obs[name], words)
        row_bad = (w != w.index_select(0, rep)).any(1)
        bad = row_bad if bad is None else bad | row_bad
    ok = ~bad.any() if bad is not None else torch.ones((), dtype=torch.bool, device=dev)
    return rep, is_rep, is_rep.sum(), ok


def group_order(rep: torch.Tensor, is_rep: torch.Tensor) -> tuple[torch.Tensor, torch.Tensor]:
    """``(order [B], inv [B])``: the batch's representatives first, in batch order (then the
    copies, in batch order: the stable sort of the copy flags, made here by two running counts and
    a scatter, which a compiled set-up fuses), and each row's place among the representatives. No
    host sync; `group_index` slices ``order`` once the distinct count is known."""
    r = is_rep.to(torch.long)
    pos = torch.cumsum(r, 0) - 1  # a representative's place among them
    dest = torch.where(is_rep, pos, r.sum() + torch.cumsum(1 - r, 0) - 1)  # a copy's after them all
    order = torch.empty_like(dest).scatter_(0, dest, torch.arange(dest.shape[0], device=dest.device))
    return order, pos.index_select(0, rep)


def group_index(rep: torch.Tensor, is_rep: torch.Tensor, distinct: int) -> tuple[torch.Tensor, torch.Tensor]:
    """From `row_groups` and its distinct count (read on the host): ``(rows [U], inv [B])``, the
    distinct rows in batch order and each row's place among them (``x[rows][inv]`` is ``x``
    wherever the groups are right). No host sync."""
    order, inv = group_order(rep, is_rep)
    return order[:distinct], inv


# The counts that are no tokens: the deck evaluator's units (``--gauntlet``) and the per-option cross-attention's
# (``--xattn``; its widths reduce by their maximum, `xattn.reduce`).
NOT_TOKENS = frozenset(gauntlet.AUX) | frozenset(xattn.NAMES)


def size_parts(feat, obs: dict[str, torch.Tensor], groups=None, on: torch.Tensor | None = None, extra: torch.Tensor | None = None):
    """`StaticRunner.sizes`' numbers on the device, before its host sync: ``(parts [P] long,
    lengths [B], counts {type: [B]})``, ``parts`` the batch's tokens and per-type totals, then
    with ``groups`` (`row_groups`) the distinct rows' count, ``ok``, tokens and totals, with ``on``
    the combat rows' count, tokens and totals (and the distinct combat rows'), with ``extra``
    those rows' tokens and totals (`StaticRunner._read_sizes` reads them)."""
    counts = feat.counts(obs)
    # A sample's tokens: the deck evaluator's units (`gauntlet.AUX`, ``--gauntlet``) and the per-option cross-attention's
    # counts (`xattn.NAMES`, ``--xattn``) are counted, but are no tokens.
    lengths = sum(c for name, c in counts.items() if name not in NOT_TOKENS) + len(feat.fixed_types)
    red = xattn.reduce  # a sum, or a width's maximum
    parts = [lengths.sum()] + [red(n, c) for n, c in counts.items()]
    w = None
    if groups is not None:
        _, is_rep, n_distinct, ok = groups
        w = is_rep.to(lengths.dtype)
        parts += [n_distinct, ok.to(lengths.dtype), (lengths * w).sum()] + [red(n, c * w) for n, c in counts.items()]
    if on is not None:
        oc = on.to(lengths.dtype)
        parts += [oc.sum(), (lengths * oc).sum()] + [red(n, c * oc) for n, c in counts.items()]
        if w is not None:
            ow = oc * w
            parts += [ow.sum(), (lengths * ow).sum()] + [red(n, c * ow) for n, c in counts.items()]
        if extra is not None:
            # The deck evaluator's deck units (``--gauntlet``) and the cross-attention's units (``--xattn``) group
            # identical decks within a pass's rows: the rows appended to the macro sub-batch count their own groups.
            own = {}
            if gauntlet.AUX[0] in counts or xattn.AUX[0] in counts:
                sub = {k: v.index_select(0, extra) for k, v in obs.items()}
                own = feat.counts(sub)
            if gauntlet.AUX[0] in counts:
                # Every deck of them: an upper bound, since a hash collision with a macro row voids the groups of the
                # sub-batch they join (each row then its own unit).
                own[gauntlet.AUX[0]] = gauntlet.deck_groups(feat, sub)[1].long()
            parts += [lengths.index_select(0, extra).sum()] + [red(n, own[n] if n in own else c.index_select(0, extra))
                                                               for n, c in counts.items()]
    if gauntlet.AUX[0] in counts:  # ``--gauntlet``: the pass's evaluator widths, last (`gauntlet.widths`)
        parts += list(gauntlet.widths(feat, obs))
    return torch.stack(parts), lengths, counts


def _setup(agent, obs: dict[str, torch.Tensor], names: list[str], coefs, rows: str | None, routed: bool, words: bool = True):
    """A pass's set-up on the device (speed track C1): with ``rows`` the row groups (`row_groups`,
    hashing words or, ``words`` False, elements) and, for "dedup", their order (`group_order`);
    with ``routed`` the combat rows (``stacks="two"`` routed: `StaticRunner._on`); the numbers
    `StaticRunner.sizes` reads in its one host sync (`size_parts`). Returns ``(parts, lengths,
    counts, ones [B], groups or None, order or None, on or None)``. Integer work alone, so a
    compiled run (`StaticRunner.setup`) is bit for bit this."""
    groups = row_groups(obs, names, coefs, words) if rows is not None else None
    order = group_order(groups[0], groups[1]) if rows == "dedup" else None
    on = (agent.turns(obs) > 0) if routed else None
    parts, lengths, counts = size_parts(agent.featurizer, obs, groups, on)
    return parts, lengths, counts, torch.ones_like(lengths), groups, order, on


# One function per ``rows`` mode (each its own code object: Dynamo's cache and recompile limit are a
# code object's), compiled per featurizer config and gradient mode (`_compiled_setup`).
# The compiled set-up hashes elements (no byte reinterpretation in the fused kernels).
def _setup_plain(agent, obs, names, coefs, routed):
    return _setup(agent, obs, names, coefs, None, routed, False)


def _setup_count(agent, obs, names, coefs, routed):
    return _setup(agent, obs, names, coefs, "count", routed, False)


def _setup_dedup(agent, obs, names, coefs, routed):
    return _setup(agent, obs, names, coefs, "dedup", routed, False)


_SETUP = {None: _setup_plain, "count": _setup_count, "dedup": _setup_dedup}
_SETUP_COMPILED: dict[tuple, object] = {}
# `torch.compile`'s arguments for the set-up: automatic dynamic shapes (the first call static, the
# batch dynamic from the second batch size on; the tables' own dims stay static) and Inductor's
# horizontal fusion of the independent kernels (the tables' hash and check reductions): measured
# (tests/setup_bench.py, a 5090) 16 launches a dedup pass instead of 37, and 4 instead of 16 without.
SETUP_COMPILE: dict = {"dynamic": None, "options": {"combo_kernels": True}}


def _compiled_setup(rows: str | None, key: tuple):
    """`_SETUP[rows]` compiled (dynamic shapes) for ``key`` (the featurizer's config, the tables, the
    stacks, the gradient mode): each key its own copy of the code object, so the variants one
    trainer meets (routed or not, a 1-row batch) stay a handful per code object, far from Dynamo's
    recompile limit, however many configs a test session builds."""
    fn = _SETUP_COMPILED.get((rows, key))
    if fn is None:
        base = _SETUP[rows]
        code = base.__code__.replace(co_name=f"{base.__name__}_{len(_SETUP_COMPILED)}")
        fresh = types.FunctionType(code, base.__globals__, code.co_name, base.__defaults__, base.__closure__)
        fn = _SETUP_COMPILED[(rows, key)] = torch.compile(fresh, dynamic=SETUP_COMPILE.get("dynamic"), options=_setup_options())
    return fn


def _setup_options() -> dict | None:
    """`SETUP_COMPILE`'s Inductor options this torch knows: ``combo_kernels`` is experimental, and a
    torch without it would refuse the whole compile, so an unknown option is left out, said once
    (the set-up then runs about 37 launches a deduplicated pass instead of 16; the same numbers)."""
    import torch._inductor.config as inductor_config

    opts = dict(SETUP_COMPILE.get("options") or {})
    unknown = [k for k in opts if not hasattr(inductor_config, k)]
    if unknown:
        if not _SETUP_WARNED:
            print(f"graphs: Inductor has no option {unknown}: the compiled set-up runs without it", flush=True)
            _SETUP_WARNED.append(True)
        for k in unknown:
            opts.pop(k)
    return opts or None


_SETUP_WARNED: list = []


MIN_BATCH = 16  # dynamic shapes specialise sizes 0 and 1
# Per sample of the padded batch: the slots of each variable token type and the sequence's tokens
# a graphed pass starts from (doubled until the batch fits; the means on act episodes are about
# 1.1 monsters, 11 cards, 1.5 powers, 2.8 relics, 2.6 potions, 0.3 options, 1.5 map nodes, 6.1
# actions, 30 tokens). ORB's 6 (the training session's call, 2026-11-24; it was 4 at draft 16) is measured, not a mean of
# a trained Defect's games (none exists yet): ORB holds one token per orb SLOT, empty slots included, so the quota is about
# `max_orbs`. On Defect rows (port1, 2026-11-24, `orb-quota.md`): random runs from Neow 3.04 slots per fight decision (98%
# exactly 3), survival-like combats with a Capacitor 4.21, built decks with Capacitor+ 5.35, with Inserter 8.08. By this
# file's cost model, 6 is the cheapest (or within 0.3%) on two guesses at a trained Defect's stream (4.8 and 6.4 slots),
# costing +0.5-1% where slots stay at 3; 4 cost +4-7% per pass there under the tight key, +8-50% under coarse. The
# Ironclad's keys are identical at quotas 3 to 8 (NONE_STAYS_NONE). RE-MEASURE once a trained Defect exists, from the
# trainer's per-type token means (quota about ORB's mean over the largest other type's mean-to-quota ratio, rounded up);
# revisit only if the stream sits above about 6.4. It sizes the graphed passes' buffers only (a row is never truncated;
# padding enters no sum), so no checkpoint holds it and no output depends on it.
# INTENT's 8 (draft 17) is a first guess, four a monster at MONSTER's quota of 2
# (a monster shows one NOW row and its script's NEXT outcomes, at most `spec_data.INTENT_CAP` of each; 3.7 a combat row
# on the tests' random play): re-measure on the trainer's per-type token means.
QUOTA = {"MONSTER": 2, "INTENT": 8, "CARD": 16, "POWER": 4, "RELIC": 8, "POTION": 4, "ORB": 6, "OPTION": 4, "MAPNODE": 8, "ACTION": 12}
QUOTA_TOTAL = 40
# The token types of which a batch with none gets no slot, under every rule (`_cap`, `coarse_caps`, `tight_caps`), as the
# deck evaluator's units (`gauntlet.aux_cap`): the orb slots (draft 16), which only a Defect's rows have (three at a fight's
# start). So a batch without one keeps the shapes of before the type: its widths, its sequence, and in its key
# one more entry, always 0. A type not named here has its quota's slots whatever it holds. The INTENT tokens (draft 17)
# likewise: a batch of decisions out of combat holds none.
NONE_STAYS_NONE = frozenset({"ORB", "INTENT"})


def _cap(name: str, n: int, rows: int, obs, slots: int) -> int:
    """A graphed pass's slots for ``n`` of a token type (its quota), of the deck evaluator's units
    (`gauntlet.aux_cap`) or its width (`gauntlet.width_cap`)."""
    if name in ("XUNIT", "XROWS"):  # the cross-attention's evaluator and unit work run every slot: finer steps (1.5x, 2x)
        return bucket(n)
    if name in gauntlet.AUX or name in xattn.AUX:
        return gauntlet.aux_cap(n, rows)
    if name in gauntlet.WIDTHS:
        return gauntlet.width_cap(name, n, slots if name == gauntlet.WIDTHS[0] else obs["relics"].shape[1])
    if name in xattn.WIDTHS:  # the cross-attention's units: its coarse steps (`xattn.round_width`)
        return xattn.round_width(name, n, obs["relics"].shape[1])
    if n == 0 and name in NONE_STAYS_NONE:  # (the orb slots of a batch that has none)
        return 0
    return fit(n, rows * QUOTA.get(name, 1))


def combine_width(k: str, a: int, b: int, op) -> int:
    """`gauntlet.combine_width` for the cross-attention's widths too (``--xattn``): a width stays the batch's."""
    return a if k in xattn.WIDTHS else gauntlet.combine_width(k, a, b, op)


bucket = jagged.bucket  # the batch buckets: 8, 12, 16, 24, 32, 48, ... (`jagged.bucket`, shared with `xattn.round_caps`)

# Coarse keys (`StaticRunner(key_mode="coarse", coarse_rows=N)`, the trainer's ``--graph-key coarse --graph-coarse-rows N``;
# the speed pass of 2026-10-17). A graphed pass's key is its padded shape, and under the fine rule (`_cap`: every token
# type and every count of the block rounded on its own, `fit`) the block's six counts and two widths multiply the shapes
# into thousands per update (the recipe's smoke: 5,450 keys in one update of 32 steps, 2,800 in 16 steps at T 8, where
# the cache held 512: a capture per third pass of the macro tail, each a warm-up pass plus the capture plus two stream
# drains, ~12 ms, with the GPU idle; 1,549 of 2,048 held graphs had replayed at most once). The coarse rule pads a pass
# of up to ``coarse_rows`` rows with one shared multiplier for the token types (each its quota times it, the sequence
# total `COARSE_TOTAL` per row times it), one per family of the block's counts (below; `COARSE_AUX` per row times it, on the
# count steps `bucket`; all zero where the pass has no group) and the block's widths at the full tables, the multipliers on
# `COARSE_STEPS` (1, 1.5, 2, 3, ...: at most 1.5x of padding over the family's binding count): ~50-150 keys per batch
# bucket at the recipe (bench1's coarse4k2 arm: 1,672 over two updates, the top 800 serving 95% of the replays, 16
# captures per step in update 2), which a 2,048-graph cache holds. A larger pass keeps the fine rule (its padding is GPU time on a card the
# passes saturate; `coarse_rows` above the chunk graphs the big chunks too, for a card they do not). The slots past the
# tokens are zero vectors, dropped: a key changes what a pass computes by batch composition alone (float
# reassociation), as the fine keys do between themselves.
#
# The block's counts are two families with their own multipliers: the unit side (the candidate rows, the evaluator's
# units, the option and base groups: `COARSE_UNITS`) and the token side (the Y tokens and the candidate rows' tokens:
# `COARSE_TOKENS`), their bases the measured per-row medians of the recipe's passes (the fine keys' dump of 2026-10-17:
# XROWS ~0.01-0.03 per row, XUNIT 0.1-0.25, XOPT 0.06-0.25, XBASE 0.03-0.12, XY ~1, XTOK 0.5-2), so a typical pass sits
# at a multiplier of 1-2 on each. The first bases (one unit and four Y tokens per row) padded every pass's evaluator to
# the batch's rows: free on a small pass, but a graphed 8,192-row chunk ran ~8,000 units for ~500 real and took 35 ms
# against 23 exact (bench1's coarse8k arm). The padding of the block is GPU work in proportion.
COARSE_ROWS = 4096  # bench1 (2026-10-17): 4,096 rows 18.8 s per step against 20.4 at 1,024 and 22.6 under the fine rule
COARSE_TOTAL = 48
COARSE_UNITS = {"XROWS": 0.03, "XUNIT": 0.15, "XOPT": 0.12, "XBASE": 0.06}
COARSE_TOKENS = {"XY": 1.0, "XTOK": 1.0}
COARSE_AUX = {**COARSE_UNITS, **COARSE_TOKENS}  # every block count's base per row
COARSE_STEPS = (1.0, 1.5, 2.0, 3.0, 4.0, 6.0, 8.0, 12.0, 16.0, 24.0, 32.0, 48.0, 64.0)


def coarse_level(needs: list[float]) -> float:
    """The smallest of `COARSE_STEPS` (doubling on past them) at least every ratio in ``needs`` (a count over its base)."""
    top = max(needs, default=0.0)
    for m in COARSE_STEPS:
        if m >= top:
            return m
    m = COARSE_STEPS[-1]
    while m < top:
        m *= 2
    return m


def coarse_caps(totals: dict[str, int], rows: int, total: int, relic_rows: int, slots: int = 0) -> tuple[dict[str, int], int]:
    """The coarse rule's ``(caps, total)`` for a graphed pass of ``rows`` (a bucket) holding ``totals`` per type and
    ``total`` tokens (module comment above `COARSE_ROWS`). Every cap holds its count; the deck evaluator's entries
    (``--gauntlet``) keep the fine rule's."""
    tok = [n for n in totals if n not in gauntlet.AUX and n not in gauntlet.WIDTHS and n not in xattn.NAMES]
    m = coarse_level([total / (rows * COARSE_TOTAL)] + [totals[n] / (rows * QUOTA.get(n, 1)) for n in tok])
    caps = {}
    for n in totals:  # in the totals' order: the key's
        if n in tok:
            caps[n] = 0 if totals[n] == 0 and n in NONE_STAYS_NONE else int(rows * QUOTA.get(n, 1) * m)
        elif n in gauntlet.AUX:
            caps[n] = gauntlet.aux_cap(totals[n], rows)
        elif n in gauntlet.WIDTHS:
            caps[n] = gauntlet.width_cap(n, totals[n], slots if n == gauntlet.WIDTHS[0] else relic_rows)
        elif n in xattn.WIDTHS:
            caps[n] = xattn.round_width(n, 1 << 30, relic_rows)  # the full table
        else:
            caps[n] = 0  # the block's counts: below
    if xattn.AUX[0] in totals and totals["XOPT"] + totals["XBASE"] > 0:  # else no group: the pass runs no block
        base = {n: max(int(COARSE_AUX[n] * rows), 8) for n in xattn.AUX}
        for family in (COARSE_UNITS, COARSE_TOKENS):  # a multiplier per family
            mx = coarse_level([totals[n] / base[n] for n in family])
            for n in family:
                caps[n] = bucket(int(base[n] * mx))
    return caps, jagged.round_total(int(rows * COARSE_TOTAL * m))


# Tight keys (`StaticRunner(key_mode="tight")`, ``--graph-key tight``; 2026-11-12; the tools' default since 2026-11-13, the
# user's decision; another padded shape is another batch composition, the batch-shape numerics class, so a run recorded under
# another rule names it to resume). The coarse rule keys the sequence's length on the token types'
# shared multiplier (`COARSE_TOTAL` per row times it), and the multiplier is set by whichever type is fullest against its
# quota (the cards in nine passes of ten), on steps of 1.5x: measured on whole games (fastgen), the deep labeller's lines and
# the labelling search, a graphed pass ran 1.66-1.81x its real tokens, and its time on the card is proportional to the tokens
# it runs (a 5090: 0.112 ms per 1,000 tokens, 0.017 per 1,000 token-type slots, the rest under 1 ms of a 13 ms pass). The
# tight rule keys the two apart:
#   - the sequence on a grid of its own real tokens (`tight_total`: equal steps within each octave, so at most 1/steps of
#     padding and about a third of that on average), whatever the token types need; never under two blocks (torch 2.13's
#     FlexAttention takes its decoding kernel for a query under 128 tokens, a guard of the compiled pass: a one-block
#     sequence, which the coarse and fine rules never make, would compile a second variant of the whole pass);
#   - the token types with a quota on the coarse rule's one shared multiplier over the same quotas, on steps of 1/den from
#     the smallest that holds every one of them (`tight_level`; no floor at 1: the sequence no longer rides on it);
#   - a token type without a quota (ROOM: one a real row) on a slot a row (whole multiples of the rows), out of the
#     multiplier: with a quota of 1 it floored the multiplier at the bucket's fill (it set it in 3,850 of the search's
#     17,399 recorded passes: 11% of the slots there).
# The steps follow the pass's size (`tight_steps`): 16 an octave and eighths from `TIGHT_ROWS` rows up, halved with each
# halving of the rows down to 2 and halves. A key costs a capture whatever its size, a padded token costs card time in
# proportion to the pass, and the small passes are where the shapes scatter (the search's waves: 1,257 shapes in 17,399
# passes at the finest steps everywhere, 506 with the steps by size, for 1% more tokens run). Measured on a 5090 (kit
# `runs/analysis/2026-11-12-padding`): fastgen at 2 x 4,096 envs 86.1k -> 125.3k rows/s over the same steps (153 keys against
# 22), the passes at 1.02x their real tokens. The block's and the deck evaluator's entries are the coarse rule's.
# The cache's working set is several times the coarse rule's and, in the search, still growing after 27,000 passes (578
# shapes; the play's rows grow with the acts): `cache_summary` puts the counters in a run's last line (fastgen,
# critic_rows), and an eviction count above zero there says the cache (``--graph-cache``, 2,048) is too small.
TIGHT_ROWS = 1024  # a pass of at least this many rows gets the finest steps
TIGHT_OCTAVE = 16  # there: the sequence's steps an octave
TIGHT_DEN = 8  # there: the token types' multiplier on steps of 1/8


# The Phase 2 AMP leaves have more cards and powers than the mixed root and evaluation
# workload. With the usual ratios a full card bag reserves extra slots in every type.
# This alternate grid also coarsens small passes to limit graph captures. These are
# padding estimates only. Use the measured counts and fall back for unusual mixes.
# On tiny passes the action cap can change the policy projection's reduction order
# (e.g. 192 slots down to 144 on an H100). Keep the original grid for those passes.
INDEXED_MIN_ROWS = 64
INDEXED_ROWS = 2048
INDEXED_QUOTA = {"MONSTER": 2, "INTENT": 4, "CARD": 26, "POWER": 9, "RELIC": 10, "POTION": 2,
                 "ORB": 1, "OPTION": 1, "MAPNODE": 1, "ACTION": 9}


def tight_steps(rows: int, top: int, edge: int = TIGHT_ROWS) -> int:
    """Take top steps at or above the row threshold, halving with each halving of rows down to two steps."""
    while rows < edge and top > 2:
        top //= 2
        edge //= 2
    return max(top, 2)


def tight_total(total: int, steps: int) -> int:
    """``total`` tokens rounded up to the grid with ``steps`` equal steps in every octave (the octave's lower half-open end a
    power of two; multiples of `jagged.BLOCK`, so the steps are a block where the octave is too narrow for more), at least
    two blocks (the module comment: FlexAttention's decoding kernel under 128 tokens)."""
    block = jagged.BLOCK
    total = max(int(total), 2 * block)
    top = 1 << (total - 1).bit_length()  # the power of two at or above the total
    low = top // 2
    step = jagged.round_total(-(-low // steps))
    return min(jagged.round_total(low + -(-(total - low) // step) * step), jagged.round_total(top))


def tight_level(needs: list[tuple[int, int]], den: int) -> tuple[int, int]:
    """The token types' multiplier as a fraction ``(k, den)``: the smallest multiple of 1/``den`` at least every ratio in
    ``needs`` (a count over its base, both integers), from 1/``den`` to 2; past 2, `COARSE_STEPS`' steps (3, 4, 6, ...)."""
    k = max([-(-int(n) * den // int(base)) for n, base in needs] + [1])
    if k <= 2 * den:
        return k, den
    m = coarse_level([k / den])
    return int(m), 1  # (the steps past 2 are whole numbers)


def tight_caps(totals: dict[str, int], rows: int, total: int, relic_rows: int, slots: int = 0, *,
               indexed: bool = False) -> tuple[dict[str, int], int]:
    """The tight rule's ``(caps, total)`` for a graphed pass of ``rows`` (a bucket) holding ``totals`` per type and ``total``
    tokens (module comment above `TIGHT_ROWS`). Every cap holds its count and the sequence its tokens; the block's counts
    and widths and the deck evaluator's entries are `coarse_caps`'."""
    caps, _ = coarse_caps(totals, rows, total, relic_rows, slots)
    tok = [n for n in totals if n not in gauntlet.AUX and n not in gauntlet.WIDTHS and n not in xattn.NAMES]
    indexed = indexed and rows >= INDEXED_MIN_ROWS
    quota = INDEXED_QUOTA if indexed else QUOTA
    edge = INDEXED_ROWS if indexed else TIGHT_ROWS
    den = tight_steps(rows, 4 if indexed else TIGHT_DEN, edge)
    k, den = tight_level([(totals[n], rows * quota[n]) for n in tok if n in quota], den)
    if indexed and k > 2 * den:
        # A wider mix (e.g. an unusually large option set) gets the original token slot grid.
        quota = QUOTA
        k, den = tight_level([(totals[n], rows * quota[n]) for n in tok if n in quota], tight_steps(rows, TIGHT_DEN))
    for n in tok:
        if totals[n] == 0 and n in NONE_STAYS_NONE:  # (the orb slots of a batch that has none)
            caps[n] = 0
        elif n in quota:
            caps[n] = int(-(-rows * quota[n] * k // den))
        else:  # no quota (ROOM: one a real row): a slot a row, in whole multiples of the rows
            caps[n] = int(rows * max(1, -(-int(totals[n]) // rows)))
    return caps, tight_total(total, tight_steps(rows, TIGHT_OCTAVE, edge))


# The frequent large leaf passes at 512 environments. Sizes here only choose
# a cache key. A miss on any dimension runs the original uncaptured pass.
# These are per 256 padded tokens. ROOM has one slot per padded row.
_LARGE_QUOTA = {
    "combat": dict(MONSTER=8, INTENT=19, CARD=106, POWER=39, RELIC=42, POTION=11, ORB=0, OPTION=1, ACTION=38),
    "macro": dict(MONSTER=8, INTENT=20, CARD=112, POWER=31, RELIC=35, POTION=12, ORB=0, OPTION=2, ACTION=41),
}


def _large_plan(stack: str, n: int, total: int, totals: dict[str, int], fixed: int, w_tiles: int | None):
    """Round a frequent shape up, never truncate a table or a W document."""
    if not 4096 < n <= 8192 or stack not in _LARGE_QUOTA or (stack == "macro") != (w_tiles is not None):
        return None
    step = 512 if stack == "combat" else 1024
    rows = -(-n // step) * step
    extra = (rows - n) * fixed
    tokens = -(-(total + extra) // 8192) * 8192
    if tokens > 1 << 20:  # avoid retaining graphs for long outliers
        return None
    caps = {}
    quotas = _LARGE_QUOTA[stack]
    for name, size in totals.items():
        if name == "ROOM":
            cap = rows
        elif name in quotas:
            cap = 0 if size == 0 and name in NONE_STAYS_NONE else quotas[name] * (tokens // 256)
        else:
            return None
        if cap < size:
            return None
        caps[name] = cap
    if w_tiles is not None:
        # Empty graph input rows also have turn 0. Their adjacent documents
        # form one interval, starting up to 15 tokens into its first tile.
        need = w_tiles + ((extra + 30) // 16 if extra else 0)
        w_tiles = -(-need // 1024) * 1024
        if w_tiles * 16 > tokens:
            return None
    return rows, tokens, caps, w_tiles



def cache_summary(agent) -> dict | None:
    """The graph cache's counters of ``agent``'s runner for a run's last line (`StaticRunner.cache_stats`; fastgen,
    critic_rows): the rule, the captures and evictions, the graphs held, the distinct shapes met and the held outputs' GiB;
    None for an agent without a runner. Evictions above zero: the working set outgrew ``--graph-cache``."""
    runner = getattr(getattr(agent, "_orig_mod", agent), "static", None)
    if runner is None:
        return None
    s = runner.cache_stats()
    return {"key": runner.key_mode, "captures": int(s["graph_captures"]), "evictions": int(s["graph_evictions"]),
            "held": int(s["graphs_held"]), "shapes": int(s["graph_keys"]), "out_gib": round(s["graph_out_gib"], 3)}


def fit(n: int, base: int) -> int:
    """``base`` times the smallest power of two that holds ``n``."""
    c = max(base, 1)
    while c < n:
        c *= 2
    return c


class HostBatch:
    """A batch of tables in one host buffer (speed track C3; `StaticRunner.from_host`): table
    ``name`` is the ``[rows, *shape]`` array of ``dtype`` at byte ``layout[name][0]`` of ``flat`` (a
    1-D uint8 tensor, pinned on the search's CUDA path), each C-contiguous, at offsets aligned to
    `ALIGN` bytes. `to_device` copies the bytes the asked tables span with one copy and views them
    there: the same tables, byte for byte, as a copy per table. A read-only mapping of the tables
    (CPU tensors sharing the buffer) for the callers that take a dict (`dict(host)`)."""

    __slots__ = ("flat", "layout", "rows", "_np")

    def __init__(self, flat: torch.Tensor, layout: dict[str, tuple[int, torch.dtype, tuple[int, ...]]], rows: int, arrays=None):
        self.flat, self.layout, self.rows, self._np = flat, layout, int(rows), arrays

    def is_pinned(self) -> bool:
        return self.flat.is_pinned()

    def _view(self, buf: torch.Tensor, name: str) -> torch.Tensor:
        off, dtype, shape = self.layout[name]
        n = self.rows * _numel(shape) * _itemsize(dtype)
        return buf[off : off + n].view(dtype).view(self.rows, *shape)

    def __getitem__(self, name: str) -> torch.Tensor:
        if self._np is not None:
            return torch.from_numpy(self._np[name])
        return self._view(self.flat, name)

    def __iter__(self):
        return iter(self.layout)

    def __len__(self) -> int:
        return len(self.layout)

    def __contains__(self, name) -> bool:
        return name in self.layout

    def keys(self):
        return self.layout.keys()

    def items(self):
        return [(name, self[name]) for name in self.layout]

    def end(self, names) -> int:
        """The byte just past the last of ``names`` (the copy's length)."""
        return max(off + self.rows * _numel(shape) * _itemsize(dtype) for off, dtype, shape in (self.layout[n] for n in names))

    def to_device(self, device, names) -> tuple[dict[str, torch.Tensor], torch.Tensor]:
        """``(tables, buffer)``: the tables ``names`` on ``device`` as views of one buffer (one
        copy of the bytes they span, non-blocking from pinned memory), and that buffer."""
        dev = self.flat[: self.end(names)].to(device, non_blocking=True)
        return {name: self._view(dev, name) for name in names}, dev


# Table offsets in a `HostBatch` are multiples of this (16 is what Inductor's kernels assume of an
# input pointer; 64 keeps each table on its own cache lines).
ALIGN = 64
_ITEMSIZE: dict[torch.dtype, int] = {}


def _itemsize(dtype: torch.dtype) -> int:
    n = _ITEMSIZE.get(dtype)
    if n is None:
        n = _ITEMSIZE[dtype] = torch.empty((), dtype=dtype).element_size()
    return n


def _numel(shape: tuple[int, ...]) -> int:
    n = 1
    for s in shape:
        n *= int(s)
    return n


def _normal_tensors():
    """Under `torch.inference_mode` the runner's buffers, graphs and cached weight would become
    inference tensors, which a later call outside it could not write: the runner leaves inference
    mode (keeping gradients off) and returns normal tensors."""
    if torch.is_inference_mode_enabled():
        import contextlib

        stack = contextlib.ExitStack()
        stack.enter_context(torch.inference_mode(False))
        stack.enter_context(torch.no_grad())
        return stack
    import contextlib

    return contextlib.nullcontext()


@dataclass
class _Graph:
    graph: object  # torch.cuda.CUDAGraph
    logits: torch.Tensor
    value: torch.Tensor  # V (`TransformerAgent.jagged_heads`)
    w: torch.Tensor | None  # W under `stacks="shared"`, routed after the replay
    adv: torch.Tensor | None  # the advantage head's A (`TransformerAgent.a_head`), None without the head
    weight_ptr: int
    hits: int = 0  # the replays since its capture (`StaticRunner.cache_dump`)


class StaticRunner:
    """Runs ``agent``'s passes in the jagged layout (module docs). ``graph_batch``: the largest
    batch replayed as a CUDA graph (0: none); ``dedup``: "grad" (share the distinct bags' vectors
    when gradients are on, as the padded layout always did), "always" or "never" (exact passes
    only); ``max_graphs`` bounds the graph cache (the trainer's ``--graph-cache``; the least
    recently replayed fine key goes first, then the least recently replayed of all: a replay moves
    its key to the end of the dict, so with ``coarse_rows`` below ``graph_batch`` the coarse keys,
    which repeat from step to step, survive the big passes' churn of fine ones; at the tools' defaults
    every graphed pass is padded by the rule and this is plain LRU); ``key_mode`` and ``coarse_rows``: the
    padded shape's rule (the module comment at `COARSE_ROWS`; the class defaults are the fine rule's,
    the trainer and the eval pass theirs: "tight", the module comment at `TIGHT_ROWS`, which pads the
    same passes as "coarse", those of up to ``coarse_rows`` rows, by its own rule)."""

    def __init__(self, agent, graph_batch: int = 4096, dedup: str = "grad", max_graphs: int = 512, key_mode: str = "fine",
                 coarse_rows: int = COARSE_ROWS, sizes: str = "device", fused_tables: bool = False,
                 large_graphs: int = 0):
        if dedup not in ("grad", "always", "never"):
            raise ValueError(f"dedup must be grad, always or never, not {dedup!r}")
        if key_mode not in ("fine", "coarse", "tight"):
            raise ValueError(f"key_mode must be fine, coarse or tight, not {key_mode!r}")
        if sizes not in ("env", "device"):
            raise ValueError(f"sizes must be env or device, not {sizes!r}")
        self.agent = agent
        self.graph_batch = int(graph_batch)
        self.large_graphs = int(large_graphs)
        self.dedup = dedup
        self.max_graphs = int(max_graphs)
        self.key_mode = key_mode  # a graphed pass's padded shape: `_cap` per entry, or `coarse_caps` / `tight_caps` up to `coarse_rows`
        self.coarse_rows = int(coarse_rows)
        # A host batch's sizes and groups (`_from_host`): "env" from the env's derived tables `counts` and `hashes`
        # (schema 1.23) in numpy, with no set-up kernels and no host sync (`envsizes`; the trainer's
        # ``--search-sizes``), where the batch carries them and the agent has no deck evaluator; "device" the compiled
        # set-up and its sync (`setup`, `_read_sizes`), the rule of before. The same numbers but the block's bounds
        # (`envsizes` module docs), so the same graphs, groups and batches, bit for bit, without ``--xattn``; with the
        # block on, XUNIT and XY are bounded from above, so a graphed pass may pad a few more slots than under "device"
        # (another key: float reassociation, as between any two keys) while its groups and the exact passes are the same.
        # "device" is the default (the user, 2026-10-17): env measured 4.5% slower a recipe step on a 5090 (notes/design.md
        # "The row's derived tables and the env-side sizes as built").
        self.sizes_mode = sizes  # "env" or "device" (`wants_env_sizes`; not `sizes`, the method's name)
        self.fused_tables = bool(fused_tables)  # optional integer setup and graph input gather
        self.aux_names = list(envsizes.AUX_TABLES)
        self.verify_groups = envsizes.VERIFY  # the native call's byte check of the groups (`envsizes.VERIFY`)
        self._host_sizes = None  # `envsizes.HostSizes` of the agent's featurizer, made on first use (`_host_key`)
        self._host_key = None
        self.names = list(dict.fromkeys(agent.tables + ["mask"]))
        # `profiling.SearchProfile` (``--search-profile``), or None: every pass is recorded there.
        self.profile = None
        # A pass's set-up compiled on a compiled CUDA agent (`setup`; speed track C1); False: eager.
        self.compile_setup = True
        self._coefs: dict = {}  # the row hash's coefficients per device (`hash_coefs`)
        # ``--gauntlet``: the deck evaluator's units the passes without gradients asked for (`_read_sizes`; the
        # trainer reads and clears it every update).
        self.aux_units: dict[str, int] = {}
        self.reset()

    def padded_rows(self, n: int) -> int:
        """The rows a graphed pass of ``n`` samples is padded to (`bucket`; the bridge's runner has fewer sizes)."""
        return bucket(n, MIN_BATCH)

    def reset(self) -> None:
        """Drops every graph and buffer (the agent moved, or its trunk was recompiled)."""
        self._table_plan = None
        self._large_seen: dict[tuple, int] = {}
        self.inputs: dict[tuple, dict[str, torch.Tensor]] = {}
        self._dirty: dict[tuple, int] = {}  # per input buffer: the rows past which it is zero (`_fill`)
        self.graphs: OrderedDict[tuple, _Graph] = OrderedDict()  # least recently replayed first (`_replay`, `_capture`)
        self.stream = None
        self.side = None
        self.captures = 0
        self.calls = 0
        self.replays = 0
        # The cache's bookkeeping (`cache_stats`; the trainer's ``perf/graph_*``): the graphs evicted (each re-captured on
        # its next use; a cleared cache counts its graphs), every key ever captured (the working set the cache has to hold).
        self.evictions = 0
        self.keys_seen: set = set()
        self._cap_names: tuple = ()

    def drop_graphs(self) -> None:
        """Drops the graphs alone (each re-captured on its next use; the buffers stay): a tensor they read was reallocated (the
        embedding weight's cache, the fused blocks' weights: `_replay`, `TransformerAgent.jagged_heads`)."""
        self.evictions += len(self.graphs)
        self.graphs.clear()

    def _buffers(self, rows: int, obs: dict[str, torch.Tensor]) -> dict[str, torch.Tensor]:
        dev = obs["mask"].device
        key = (rows, dev)
        buf = self.inputs.get(key)
        if buf is None:
            buf = {k: torch.zeros((rows, *obs[k].shape[1:]), dtype=obs[k].dtype, device=dev) for k in self.names}
            self.inputs[key] = buf
        return buf

    def sizes(self, obs: dict[str, torch.Tensor], groups=None, on: torch.Tensor | None = None, extra: torch.Tensor | None = None):
        """``(tokens, per-type totals, lengths [B], counts, distinct, split)``: the batch's numbers
        (the one host sync of a call) and the trainer's diagnostics (`TransformerAgent.
        last_lengths`, ``last_counts``). With ``groups`` (`row_groups`), ``distinct`` is ``(rows,
        ok, tokens, per-type totals)`` of the batch's distinct rows, read in the same sync; else
        None. With ``on`` (``[B]`` bool: the rows of the combat stack, ``stacks="two"`` routed),
        ``split`` is ``(the combat rows' (count, tokens, per-type totals) of the batch, the same of
        the distinct rows or None)``, read in the same sync; else None. With ``on`` and ``extra``
        (long row indices: `TransformerAgent.forward_with_w`'s rows, which join the macro
        sub-batch) ``split`` has a third entry, ``(tokens, per-type totals)`` of those rows."""
        parts, lengths, counts = size_parts(self.agent.featurizer, obs, groups, on, extra)
        return self._read_sizes(parts, lengths, counts, torch.ones_like(lengths), groups is not None, on is not None, extra is not None)

    def _read_sizes(self, parts: torch.Tensor, lengths, counts, one, groups: bool, on: bool, extra: bool):
        """`sizes`' host sync (``parts.tolist()``, timed under the profile) and its reading of
        `size_parts`' numbers."""
        fixed = self.agent.featurizer.fixed_types
        n = 1 + len(counts)
        prof = self.profile
        t0 = time.perf_counter() if prof is not None else 0.0
        sizes = parts.tolist()
        if prof is not None:
            prof.add_wait("sizes_" + prof.tag, time.perf_counter() - t0)
        # ``--gauntlet``: the evaluator's widths ride last (`size_parts`); every totals dict below carries them (an
        # upper bound for each sub-batch: `gauntlet.combine_width`).
        widths = {}
        if gauntlet.AUX[0] in counts:
            widths = dict(zip(gauntlet.WIDTHS, sizes[-len(gauntlet.WIDTHS) :]))
            sizes = sizes[: -len(gauntlet.WIDTHS)]
        distinct = split = None
        at = n
        if groups:
            u = sizes[at : at + n + 2]
            distinct = (u[0], bool(u[1]), u[2], {**dict(zip(counts, u[3:])), **widths})
            at += n + 2
        if on:
            u = sizes[at : at + n + 1]
            split = ((u[0], u[1], {**dict(zip(counts, u[2:])), **widths}), None)
            if groups:
                u = sizes[at + n + 1 : at + 2 * n + 2]
                split = (split[0], (u[0], u[1], {**dict(zip(counts, u[2:])), **widths}))
            if extra:
                u = sizes[len(sizes) - n :]
                split = (*split, (u[0], {**dict(zip(counts, u[1:])), **widths}))
        totals = {**dict(zip(counts, sizes[1:n])), **widths}
        if gauntlet.AUX[0] in totals and not torch.is_grad_enabled():
            for name in gauntlet.AUX:
                self.aux_units[name] = self.aux_units.get(name, 0) + totals[name]
        if xattn.AUX[0] in totals and not torch.is_grad_enabled():  # ``--xattn``: the passes' units, groups, Y tokens
            for name in xattn.AUX:
                self.aux_units[name] = self.aux_units.get(name, 0) + totals[name]
        return sizes[0], totals, lengths, {**{name: one for name in fixed}, **counts}, distinct, split

    def setup(self, obs: dict[str, torch.Tensor], rows: str | None, routed: bool):
        """A pass's set-up on the device (`_setup`: the row groups, their order, the combat rows,
        `size_parts`' numbers), through one compiled function on a compiled CUDA agent (speed track
        C1: a few fused kernels instead of about 250 small ones a pass; integer work, bit for bit
        the eager functions'), else eagerly. Returns `_setup`'s tuple."""
        agent = self.agent
        compiled = self.compile_setup and agent.compiled and obs["mask"].is_cuda
        coefs = None
        if rows is not None:
            key = (obs["mask"].device, compiled)
            coefs = self._coefs.get(key)
            if coefs is None:
                coefs = self._coefs[key] = hash_coefs(obs, self.names, not compiled)
        if compiled:
            key = (repr(agent.featurizer.cfg), tuple(self.names), agent.stacks, torch.is_grad_enabled(), agent.featurizer.gauntlet_slots,
                   agent.featurizer.gauntlet_options, repr(agent.featurizer.xattn_cfg))
            return _compiled_setup(rows, key)(agent, obs, self.names, coefs, routed)
        return _setup(agent, obs, self.names, coefs, rows, routed)

    def _host_setup(self, obs, rows, routed):
        """Use the same integer reductions for a compiled CUDA pass with supported tables.

        One plan per schema and device. A different layout takes the regular path. The
        forecast used for graph capture and the learner's setup are unchanged.
        """
        if (self.fused_tables and self.compile_setup and self.agent.compiled and obs["mask"].is_cuda
                and 1 < len(obs["mask"]) <= 8192):
            from .leaf_tables import LeafTables

            if self._table_plan is None:
                self._table_plan = LeafTables.make(self.agent, self.names, obs)
            plan = self._table_plan
            if plan is not None and plan.accepts(self.agent, self.names, obs):
                return plan.setup(obs, rows, routed)
        return self.setup(obs, rows, routed)

    def takes_host(self, host) -> bool:
        """Whether `from_host` runs this batch (pinned host tensors or a pinned `HostBatch`, a
        CUDA agent, no gradient)."""
        pinned = host.is_pinned() if isinstance(host, HostBatch) else host["mask"].is_pinned()
        return self.agent.compiled and not torch.is_grad_enabled() and pinned and next(self.agent.parameters()).is_cuda

    def wants_env_sizes(self) -> bool:
        """Whether `from_host` reads a batch's sizes and groups from the env's derived tables when the batch carries
        them (``sizes="env"``; not with the deck evaluator, whose unit counts have no env column): the search then
        hands the leaf passes `aux_names` beside the agent's tables."""
        # (nor on a schema whose `counts` has no column of the INTENT tokens: one of before 2.1's `counts.intent`)
        feat = self.agent.featurizer
        return self.sizes_mode == "env" and not feat.gauntlet_slots and "intent" in feat.col.get("counts", {})

    @staticmethod
    def has_aux(host) -> bool:
        """Whether ``host`` carries the derived tables (`envsizes.AUX_TABLES`)."""
        return all(n in host for n in envsizes.AUX_TABLES)

    def _env_setup(self, host, rows: str | None, routed: bool, dev):
        """A host batch's sizes from its derived tables (`envsizes`; the module docs' ``sizes="env"``): no kernel but
        the gathers of the group order and the combat rows (one pinned copy each), no host sync. Returns ``(total,
        totals, lengths, counts, distinct, split)`` as `_read_sizes` (``lengths`` and ``counts`` CPU tensors of the
        numpy arrays, the search's diagnostics), ``order`` (``(sel [B], inv [B])`` on the device, or ``()``), ``on``
        (``[B]`` bool on the device, or None), the numpy order (``order_np`` or None: the distinct rows' diagnostics
        without a device gather) and the device tensors made (recorded on the current stream by the caller)."""
        feat = self.agent.featurizer
        hs = self._host_sizes
        key = (id(feat), repr(feat.xattn_cfg), tuple(self.names))  # a later `enable_xattn` changes the names and columns
        if hs is None or self._host_key != key:
            hs = self._host_sizes = envsizes.HostSizes(feat, feat.col["counts"])
            self._host_key = key
            self._tables = [feat.obs_tables.index(n) for n in self.names]
        B = host.rows if isinstance(host, HostBatch) else host["mask"].shape[0]
        # The chunk's rows as numpy views (no copy): the derived tables, the scalars and, for the groups' byte check,
        # every table of the agent's as bytes (from the one buffer when the batch is a `HostBatch`).
        if isinstance(host, HostBatch) and host._np is None:
            flat = host.flat.numpy()

            def table(name):
                off, dtype, shape = host.layout[name]
                n = B * _numel(shape) * _itemsize(dtype)
                return flat[off : off + n].reshape(B, -1)  # uint8 [B, bytes]

            counts_np = table("counts").view(np.int16)
            hashes_np = table("hashes").view(np.int32).reshape(B, -1, 2)
            scalars_np = table("scalars").view(np.int32)
            verify = [table(n) for n in self.names] if rows is not None and self.verify_groups else []
        else:
            np_of = lambda x: x.numpy() if isinstance(x, torch.Tensor) else np.asarray(x)  # noqa: E731
            counts_np, hashes_np, scalars_np = np_of(host["counts"]), np_of(host["hashes"]), np_of(host["scalars"])
            verify = [np_of(host[n]).view(np.uint8).reshape(B, -1) for n in self.names] if rows is not None and self.verify_groups else []
        total, totals, lengths_np, distinct, split, out = hs.sizes(counts_np, hashes_np, scalars_np, verify, self._tables, routed,
                                                                 rows is not None, self.verify_groups)
        # The block's units, groups and Y tokens of the passes without gradients (`_read_sizes` does the same; the
        # trainer's ``xattn/units|groups|ytokens``), the deck evaluator's likewise were it reachable here.
        for aux in (gauntlet.AUX, xattn.AUX):
            if aux[0] in totals and not torch.is_grad_enabled():
                for name in aux:
                    self.aux_units[name] = self.aux_units.get(name, 0) + totals[name]
        made = []
        order = ()
        order_np = None
        on = None
        if routed:
            on = torch.from_numpy(out["on"]).pin_memory().to(dev, non_blocking=True)
            made.append(on)
        if rows is not None:
            order_np = out["order"]
            if rows == "dedup":
                both = torch.from_numpy(np.concatenate([order_np, out["inv"]])).pin_memory().to(dev, non_blocking=True)
                made.append(both)
                order = (both[:B], both[B:])
        lengths = torch.from_numpy(lengths_np)
        # The diagnostics' per-row counts: int16 views of the env's columns as they are (the block's are its numbers
        # before the kinds) into the wave's block, which the next wave's pool call overwrites: ``agent.last_counts``
        # after an env-sized leaf pass are that pass's alone (nothing reads them after a leaf pass; the roots' pass
        # sets them again), while ``lengths`` is the native call's own array.
        counts_t = {n: torch.from_numpy(counts_np[:, c]) for n, c in hs.name_cols}
        sizes = (total, totals, lengths, {**{n: torch.ones_like(lengths) for n in feat.fixed_types}, **counts_t}, distinct, split)
        return sizes, order, on, order_np, made

    def can_defer_w(self) -> bool:
        """Only compiled indexed AMP macro passes with the 16-key readout path.
        A recovery may repeat a pass, so neither stack may consume randomness."""
        a = self.agent
        tower = getattr(a, "w_tower", None)
        return bool(
            a.macro_defer_w and a.d == 256 and a.compiled and a.combo_kernels and a.trunk.fused_gelu
            and tower is not None and tower.inputs is None and len(tower.blocks) > 0
            and a.cfg.value_token and a.indexed_bags and a.amp_encoder == 2 and a.gauntlet is None and a.xattn is None
            and a.trunk.block_kernel == "attn_flex" and a.trunk.attn == "flex_tuned" and not self.wants_env_sizes()
            and not any(b.drop and b.training for mod in (a.trunk, tower) for b in mod.blocks)
        )

    def from_host(
        self, host: dict[str, torch.Tensor], rows: str | None = None, stack: str | None = None, *,
        skip_macro: bool = False, defer_w: bool = False,
    ) -> tuple[torch.Tensor, torch.Tensor, torch.Tensor]:
        with _normal_tensors():
            return self._from_host(host, rows, stack, skip_macro=skip_macro, defer_w=defer_w)

    def _from_host(
        self, host: dict[str, torch.Tensor], rows: str | None = None, stack: str | None = None, *,
        skip_macro: bool = False, defer_w: bool = False,
    ) -> tuple[torch.Tensor, torch.Tensor, torch.Tensor]:
        """The pass of a batch in pinned host memory (`takes_host`): copied to the GPU and its
        tokens counted on a side stream, so the call's one host sync waits for that copy alone,
        not for the passes already queued on the current stream (another line set's: the search
        overlaps them with the pool, `search.Lookahead`); the pass itself runs on the current
        stream after the copy. ``host``: a dict of pinned tables (a copy per table) or a
        `HostBatch` (speed track C3: one copy of the bytes the agent's tables span, viewed as the
        tables on the device; the same bytes). ``rows``: None, "count" (the distinct rows counted
        for the profile) or "dedup" (each distinct row evaluated once; module docs), in the same
        sync. ``stack``: the two stacks' routing (module docs). Returns ``(logits, value, mask)``
        (the mask on the device); after a deduplicated pass ``agent.last_lengths``/``last_counts``
        are the whole batch's when it ran as one graph, else the distinct rows' (nothing reads them
        after a leaf pass). With ``skip_macro`` the caller will discard every macro row's logits and
        value and a separately routed macro pass may be omitted (zeros in those output rows).
        With ``defer_w``, return NaN for any omitted in-combat W. That caller retains the public
        inputs until its next wave can no longer require the value as a fallback."""
        agent = self.agent
        agent.check_stack(stack)
        if defer_w and not (stack == "macro" and agent.amp and not skip_macro and self.can_defer_w()):
            raise ValueError("deferred W needs an indexed AMP macro pass")
        dev = next(agent.parameters()).device
        cur = torch.cuda.current_stream(dev)
        if self.side is None:
            # High priority: its token counts (and row groups) are small kernels the host waits
            # for, which would otherwise queue behind the big passes of the current stream.
            # Scheduling only: the same kernels on the same inputs.
            self.side = torch.cuda.Stream(dev, priority=-1)
        env = self.wants_env_sizes() and self.has_aux(host)
        names = self.names + self.aux_names if env else self.names
        with torch.cuda.stream(self.side):
            if isinstance(host, HostBatch):
                obs, block = host.to_device(dev, names)
                made = (block,)  # the tables are views of it
            else:
                obs = {k: host[k].to(dev, non_blocking=True) for k in names}
                made = tuple(obs.values())
            order_np = None
            if env:
                # The sizes and groups from the env's derived tables, on the host (`_env_setup`): no set-up
                # kernels, no sync; the derived tables rode along in the one copy and are not the pass's.
                for k in self.aux_names:
                    obs.pop(k)
                sizes, order, on, order_np, extra = self._env_setup(host, rows, self._on_wanted(stack), dev)
                total, totals, lengths, counts, distinct, split = sizes
                made = (*made, *extra)
            else:
                # The row groups, their order (before the sync: only a slice after it), the combat rows
                # and the numbers, then the call's one host sync (it waits for the side stream alone).
                parts, lengths, counts, one, groups, order, on = self._host_setup(obs, rows, self._on_wanted(stack) or defer_w)
                order = () if order is None else order
                total, totals, lengths, counts, distinct, split = self._read_sizes(
                    parts, lengths, counts, one, groups is not None, on is not None, False
                )
        cur.wait_stream(self.side)
        for t in (*made, lengths, *counts.values(), *order, *(() if on is None else (on,))):
            if t.is_cuda:
                t.record_stream(cur)  # made on the side stream, read on this one
        B = obs["mask"].shape[0]
        self.calls += 1
        prof = self.profile
        ev = prof.begin_pass() if prof is not None else None
        deduped = rows == "dedup" and distinct[1] and distinct[0] < B
        combat = None if split is None else split[1 if deduped else 0]
        w_tiles = None
        if defer_w:
            n, tokens = (distinct[0], distinct[2]) if deduped else (B, total)
            # A retained document can straddle up to 15 extra tokens per end.
            # Count after dedup and use the same one host read as the regular pass.
            bound = tokens - combat[1] + 30 * (n - combat[0])
            tiles = max(128, ((bound + 511) // 512) * 32)
            if n > self.graph_batch and tiles * 16 <= tokens * 0.8:
                w_tiles = tiles
            split = on = combat = None  # all rows still use the macro stack
        omit = skip_macro and combat is not None and self._can_skip_macro(
            obs, distinct[0] if deduped else B, distinct[2] if deduped else total, distinct[3] if deduped else totals, combat
        )
        if deduped:
            sel, inv = order[0][: distinct[0]], order[1]
            if split is None and distinct[0] <= self.graph_batch:
                # One graphed pass: the distinct rows gathered straight into the graph's input
                # buffers and every row's outputs gathered from the graph's (speed track C3).
                U = distinct[0]
                rows_run = self.padded_rows(U)
                total_run = distinct[2] + (rows_run - U) * len(agent.featurizer.fixed_types)
                logits, value, _ = self._replay(obs, U, rows_run, total_run, distinct[3], stack=stack, gather=(sel, inv))
                agent.last_lengths, agent.last_counts = lengths, counts
                shape = (True, rows_run, *self._last_shape)
            else:
                if order_np is not None:  # the env's sizes: the diagnostics on the host
                    sel_np = order_np[: distinct[0]]
                    sub_counts = {k: c[sel_np] for k, c in counts.items()}
                    sub_lengths = lengths[sel_np]
                else:
                    sub_counts = {k: c.index_select(0, sel) for k, c in counts.items()}
                    sub_lengths = lengths.index_select(0, sel)
                sub_on = None if on is None else on.index_select(0, sel)
                logits, value, shape = self._pass(obs, distinct[0], distinct[2], distinct[3], sub_lengths, sub_counts,
                                                  stack, sub_on, combat, sel, omit, w_tiles)
                logits, value = logits.index_select(0, inv), value.index_select(0, inv)
        else:
            logits, value, shape = self._pass(obs, B, total, totals, lengths, counts, stack, on, combat, skip_macro=omit, w_tiles=w_tiles)
        if prof is not None:
            prof.end_pass(ev, B, total, shape, distinct, deduped, combat[1] if omit else None)
        return logits, value, obs["mask"]

    def _on(self, obs: dict[str, torch.Tensor], stack: str | None) -> torch.Tensor | None:
        """The rows of the combat stack ``[B]`` (``scalars.turn > 0``) when the pass routes by
        sub-batch (`_on_wanted`), else None: what `sizes` counts and `split` splits by."""
        return (self.agent.turns(obs) > 0) if self._on_wanted(stack) else None

    def _on_wanted(self, stack: str | None) -> bool:
        """Whether a pass with ``stack`` routes by sub-batch: no stack named, under ``stacks="two"`` or with the W tower
        (`TransformerAgent.split_routing`)."""
        return self.agent.split_routing and stack is None

    def _large(self, obs, n, total, totals, which, sel, w_tiles=None):
        """Capture a repeating shape only after two opportunities to use it.

        Called for a compiled, routed leaf without gradients. Keep training,
        FP32, smaller keys and uncommon shapes on their ordinary paths.
        """
        a = self.agent
        if not (self.graph_batch == 4096 and a.split_routing and a.amp and a.compiled and a.indexed_bags
                and a.amp_encoder == 2 and a.trunk.block_kernel == "attn_flex" and obs["mask"].is_cuda):
            return None
        plan = _large_plan(which, n, total, totals, len(a.featurizer.fixed_types), w_tiles)
        if plan is None:
            return None
        rows, tokens, caps, width = plan
        key = (rows, tokens, True, tuple(caps.values()), obs["mask"].device, width, which)
        hits = self._large_seen.get(key, 0)
        if hits < 2:
            self._large_seen[key] = hits + 1
            return None
        inp = self._fill(obs, n, rows, sel)
        logits, value, _ = self._replay(obs, n, rows, tokens, caps, inp=inp, stack=which, large_key=key)
        return logits, value, (True, rows, *self._last_shape)

    def _pass(self, obs, B: int, total: int, totals: dict[str, int], lengths, counts, stack: str | None = None, on=None, split=None,
              src=None, skip_macro: bool = False, w_tiles: int | None = None):
        """`_from_host`'s pass of ``B`` rows on the device: exact above ``graph_batch``, else
        graphed; under ``stacks="two"`` with no stack named each sub-batch its own (`split`:
        ``on`` the combat rows, ``split`` their numbers from `sizes`). Returns ``(logits, value,
        shape)``, ``shape`` = (graphed, rows run, tokens run, token-type slots run) for the
        profile. (The search's pass: the advantage head's A, which the graphs hold when the agent has the head, is not
        read.)"""
        agent = self.agent
        if split is not None:
            # Compose the representatives (src) with the stable stack selection on the indices alone.
            logits, value, _, shape = self._split(obs, B, total, totals, on, split, graphs_ok=True, dedup=False,
                                                  src=src, skip_macro=skip_macro)
            agent.last_lengths, agent.last_counts = lengths, counts
            return logits, value, shape
        if self.large_graphs >= 2 and stack == "macro" and w_tiles is not None:
            large = self._large(obs, B, total, totals, stack, src, w_tiles)
            if large is not None:
                agent.last_lengths, agent.last_counts = lengths, counts
                return large
        if src is not None:
            obs = {k: v.index_select(0, src) for k, v in obs.items()}
        if B > self.graph_batch:
            cap = jagged.round_total(total)
            logits, value = agent.forward_jagged(obs, totals, cap, stack=stack, max_docs=B + cap - total, w_tiles=w_tiles)
            return logits, value, (False, B, cap, sum(totals.values()))
        rows = self.padded_rows(B)
        total += (rows - B) * len(agent.featurizer.fixed_types)  # the empty samples' tokens
        logits, value, _ = self._replay(obs, B, rows, total, totals, stack=stack)
        agent.last_lengths = lengths
        agent.last_counts = counts
        return logits, value, (True, rows, *self._last_shape)

    def split(self, obs, B: int, total: int, totals: dict[str, int], lengths, counts, on, split, graphs_ok: bool, dedup: bool,
              extra=None, adv: bool = False):
        """The routed pass under ``stacks="two"`` (module docs): the combat rows (``on``; their
        ``(count, tokens, per-type totals)`` are ``split``, the macro rows' the complement) and the
        macro rows each through their own stack, graphed when ``graphs_ok`` and the sub-batch fits
        ``graph_batch``, else exact (``dedup`` as the exact pass's), the outputs scattered back to
        row order. A batch of one stack alone runs as one pass of that stack. Returns ``(logits,
        value, A, shape)``, ``shape`` as `_pass`'s (summed over the two passes; graphed when both were), ``A`` the
        advantage head's output scattered as the logits with ``adv``, else None.
        ``extra`` (`forward_with_w`): ``(rows, (their tokens, per-type totals))``, rows of ``obs``
        appended to the macro sub-batch; then ``(logits, value, shape, W [rows])``."""
        agent = self.agent
        out = self._split(obs, B, total, totals, on, split, graphs_ok, dedup, extra, adv)
        # The whole batch's diagnostics, after the passes: a capture's warm-up pass sets the
        # agent's to the padded buffer's (`jagged_heads`), as it does on every other path.
        agent.last_lengths = lengths
        agent.last_counts = counts
        return out

    def _split(self, obs, B: int, total: int, totals: dict[str, int], on, split, graphs_ok: bool, dedup: bool, extra=None,
               adv: bool = False, src=None, skip_macro: bool = False):
        # src, when given, names the B representatives in obs for a deduplicated host pass.
        agent = self.agent
        if B == 0:  # nothing to route: no pass at all (a pure pass would run the padding tokens alone)
            from .model import ACTIONS

            p = next(agent.parameters())
            if extra is not None:
                return p.new_zeros(0, ACTIONS), agent._value_zeros(p, 0), (False, 0, 0, 0), agent._value_zeros(p, 0)
            return p.new_zeros(0, ACTIONS), agent._value_zeros(p, 0), p.new_zeros(0, ACTIONS) if adv else None, (False, 0, 0, 0)
        n_c, tokens_c, totals_c = split
        parts = (("combat", n_c, tokens_c, totals_c), ("macro", B - n_c, total - tokens_c,
                                                        {k: combine_width(k, v, totals_c[k], int.__sub__) for k, v in totals.items()}))
        ew = agent.encoder.weight()  # once per routed call: with gradients its assembly is ~200 kernels and their backward
        if extra is not None:
            return self._split_extra(obs, B, on, parts, graphs_ok, dedup, ew, extra)
        if skip_macro and n_c == 0:
            p = next(agent.parameters())
            return p.new_zeros(B, obs["mask"].shape[1]), agent._value_zeros(p, B), None, (False, 0, 0, 0)
        if n_c in (0, B):
            which = "combat" if n_c == B else "macro"
            return self._one(obs, B, total, totals, which, graphs_ok, dedup, ew, adv, src)
        sel_c, sel_m = agent.split_rows(on, n_c)
        logits = value = advs = None
        shapes = []
        for (which, n, tok, tot), sel in zip(parts, (sel_c, sel_m)):
            idx = sel if src is None else src.index_select(0, sel)
            lg, v, ad, shape = self._one(obs, n, tok, tot, which, graphs_ok, dedup, ew, adv, idx)
            if logits is None:  # (a critic's output: [B], or [B, M] inside `TransformerAgent.value_logits`)
                logits, value = lg.new_zeros(B, lg.shape[1]), v.new_zeros(B, *v.shape[1:])
                advs = lg.new_zeros(B, lg.shape[1]) if adv else None
            logits = logits.index_copy(0, sel, lg)
            value = value.index_copy(0, sel, v)
            if adv:
                advs = advs.index_copy(0, sel, ad)
            shapes.append(shape)
            if skip_macro:  # combat went first. Leave zeros on the closed rows.
                break
        # The profile's one record per call: graphed when both parts were (a call with one graphed
        # and one exact part, a sub-batch above `graph_batch`, is recorded as exact; rare).
        return logits, value, advs, (all(s[0] for s in shapes), *(sum(s[i] for s in shapes) for i in (1, 2, 3)))

    def _split_extra(self, obs, B: int, on, parts, graphs_ok: bool, dedup: bool, ew: torch.Tensor, extra):
        """`_split` with ``extra`` (`split`): the rows ``extra[0]`` of ``obs`` run through the macro
        stack appended to the macro rows (one sub-batch, one pass: the macro rows first, in batch
        order, then the extra rows in theirs), the macro rows' outputs scattered back and the extra
        rows' value returned as their W: ``(logits, value, shape, W)``. The combat sub-batch is
        `_split`'s. A part with no rows runs no pass."""
        agent = self.agent
        rows, (tokens_x, totals_x) = extra
        (_, n_c, _, _), (_, n_m, tokens_m, totals_m) = parts
        sel_c, sel_m = agent.split_rows(on, n_c)
        macro = ("macro", n_m + rows.numel(), tokens_m + tokens_x,
                 {k: combine_width(k, v, totals_x[k], int.__add__) for k, v in totals_m.items()})
        logits = value = w = None
        shapes = []
        for (which, n, tok, tot), sel in ((parts[0], sel_c), (macro, torch.cat([sel_m, rows]))):
            if n == 0:
                continue
            sub = {k: v.index_select(0, sel) for k, v in obs.items()}
            lg, v, _, shape = self._one(sub, n, tok, tot, which, graphs_ok, dedup, ew)
            if logits is None:
                logits, value = lg.new_zeros(B, lg.shape[1]), v.new_zeros(B, *v.shape[1:])
            if which == "macro":
                w, lg, v, sel = v[n_m:], lg[:n_m], v[:n_m], sel_m
            logits = logits.index_copy(0, sel, lg)
            value = value.index_copy(0, sel, v)
            shapes.append(shape)
        if w is None:  # no extra rows and no macro rows
            w = value.new_zeros(0, *value.shape[1:])
        return logits, value, (all(s[0] for s in shapes), *(sum(s[i] for s in shapes) for i in (1, 2, 3))), w

    def _one(self, obs, B: int, total: int, totals: dict[str, int], which: str, graphs_ok: bool, dedup: bool, ew: torch.Tensor,
             adv: bool = False, sel=None):
        """`split`'s pass of one stack over ``B`` rows: graphed (`_replay`) or exact
        (`TransformerAgent.forward_jagged` with the stack, ``ew`` the call's embedding weight):
        ``(logits, value, A or None, shape)`` (``A`` with ``adv``).
        The agent's diagnostics (``last_lengths``, ``last_counts``) are the whole batch's, set by
        `split`."""
        agent = self.agent
        if graphs_ok and 0 < B <= self.graph_batch:
            rows = self.padded_rows(B)
            total += (rows - B) * len(agent.featurizer.fixed_types)
            # The stack is explicit, so routing reads no turns. The graph inputs are the only copy of these rows.
            inp = self._fill(obs, B, rows, sel)
            logits, value, ad = self._replay(obs, B, rows, total, totals, inp=inp, stack=which, adv=adv)
            return logits, value, ad, (True, rows, *self._last_shape)
        if self.large_graphs and which == "combat" and graphs_ok and not adv and not dedup and B > self.graph_batch:
            large = self._large(obs, B, total, totals, which, sel)
            if large is not None:
                logits, value, shape = large
                return logits, value, None, shape
        if sel is not None:
            obs = {k: v.index_select(0, sel) for k, v in obs.items()}
        cap = jagged.round_total(total)  # (the documents of the exact pass: the rows and the padding tokens, `forward_jagged`'s max_docs)
        out = agent.forward_jagged(obs, totals, cap, dedup=dedup, stack=which, ew=ew, adv=adv, max_docs=B + cap - total)
        logits, value, ad = out if adv else (*out, None)
        return logits, value, ad, (False, B, cap, sum(totals.values()))

    def __call__(self, obs: dict[str, torch.Tensor], stack: str | None = None, w_rows: torch.Tensor | None = None,
                 adv: bool = False):
        """The pass of ``obs`` on the device (`TransformerAgent.forward` under the jagged layout);
        ``stack``: the two stacks' routing (module docs). With ``w_rows``
        (`TransformerAgent.forward_with_w`) the routed pass and the macro critic's value at those
        rows: ``(logits, value, W)`` (`_call_w`). With ``adv`` (`TransformerAgent.forward`'s; not with ``w_rows``)
        ``(logits, value, A)``, ``A`` the advantage head's output (`model` module docs "The advantage head")."""
        with _normal_tensors():
            if w_rows is not None:
                if stack is not None:
                    raise ValueError("w_rows goes with the routed pass (stack None)")
                if adv:
                    raise ValueError("w_rows (the learner's x0 rows) returns no advantages")
                return self._call_w(obs, w_rows)
            return self._call(obs, stack, adv)

    def _call_w(self, obs: dict[str, torch.Tensor], rows: torch.Tensor) -> tuple[torch.Tensor, torch.Tensor, torch.Tensor]:
        """`__call__` with ``w_rows`` (`TransformerAgent.forward_with_w`; module docs of `model`
        "The learner's host gaps"): exact passes (no graph), the one host sync of `_call`. Under
        ``stacks="two"`` and with the W tower the rows join the macro sub-batch (`split` with ``extra``: their tokens
        counted in the same sync); under ``"shared"`` their W is the one pass's
        (`TransformerAgent.forward_jagged` with ``w_rows``)."""
        agent = self.agent
        if agent.stacks == "one":
            raise ValueError("stacks='one' has no macro critic")
        B = obs["mask"].shape[0]
        grad = torch.is_grad_enabled()
        self.calls += 1
        prof = self.profile
        inp = {k: obs[k] for k in self.names}
        on = self._on(inp, None)
        total, totals, lengths, counts, _, split = self.sizes(inp, on=on, extra=rows if on is not None else None)
        dedup = self.dedup == "always" or (self.dedup == "grad" and grad)
        ev = prof.begin_pass() if prof is not None else None
        if split is not None:
            logits, value, shape, w = self.split(inp, B, total, totals, lengths, counts, on, split[0], False, dedup, (rows, split[2]))
        else:
            cap = jagged.round_total(total)
            logits, value, w = agent.forward_jagged(inp, totals, cap, dedup=dedup, w_rows=rows)
            shape = (False, B, cap, sum(totals.values()))
        if prof is not None:
            prof.end_pass(ev, B, total, shape)
        return logits, value, w

    def _call(self, obs: dict[str, torch.Tensor], stack: str | None = None, adv: bool = False) -> tuple[torch.Tensor, ...]:
        agent = self.agent
        agent.check_stack(stack)
        agent.check_adv(adv, jagged=True)  # (the option head: NotImplementedError, the padded pass alone)
        B = obs["mask"].shape[0]
        grad = torch.is_grad_enabled()
        # Graphs need the compiled trunk (eager FlexAttention builds host tensors as it runs); a graph holds the critics'
        # expectation, so none replays inside `TransformerAgent.value_logits`.
        graphs_ok = obs["mask"].is_cuda and not grad and agent.compiled and not getattr(agent, "_value_logits", False)
        graphed = graphs_ok and 0 < B <= self.graph_batch
        self.calls += 1
        prof = self.profile
        inp = {k: obs[k] for k in self.names}
        parts, lengths, counts, one, _, _, on = self.setup(inp, None, self._on_wanted(stack))
        total, totals, lengths, counts, _, split = self._read_sizes(parts, lengths, counts, one, False, on is not None, False)
        dedup = self.dedup == "always" or (self.dedup == "grad" and grad)
        ev = prof.begin_pass() if prof is not None else None
        if split is not None:
            logits, value, ad, shape = self.split(inp, B, total, totals, lengths, counts, on, split[0], graphs_ok, dedup, adv=adv)
            if prof is not None:
                prof.end_pass(ev, B, total, shape)
            return (logits, value, ad) if adv else (logits, value)
        if not graphed:
            cap = jagged.round_total(total)
            out = agent.forward_jagged(inp, totals, cap, dedup=dedup, stack=stack, adv=adv, max_docs=B + cap - total)
            if prof is not None:
                prof.end_pass(ev, B, total, (False, B, cap, sum(totals.values())))
            return out
        rows = self.padded_rows(B)
        logits, value, ad = self._replay(obs, B, rows, total + (rows - B) * len(agent.featurizer.fixed_types), totals, stack=stack,
                                         adv=adv)
        if prof is not None:
            prof.end_pass(ev, B, total, (True, rows, *self._last_shape))
        agent.last_lengths = lengths
        agent.last_counts = counts
        return (logits, value, ad) if adv else (logits, value)

    def _fill(self, obs: dict[str, torch.Tensor], B: int, rows: int, sel: torch.Tensor | None = None) -> dict[str, torch.Tensor]:
        """The bucket's input buffers holding ``obs`` (its rows ``sel``, gathered straight in, when
        given) in their first ``B`` rows and empty samples (zeros: GLOBAL, VALUE and PLAYER tokens
        only) after them. Rows past the high-water mark of the buffers' earlier fills are zero
        already, so only ``B`` up to that mark is cleared (speed track C3: the same buffers)."""
        inp = self._buffers(rows, obs)
        key = (rows, obs["mask"].device)
        dirty = self._dirty.get(key, rows)
        if self.fused_tables and obs["mask"].is_cuda and (sel is not None or B < dirty):
            from .leaf_tables import gather

            if gather(self.names, obs, inp, B, max(B, dirty), sel):
                self._dirty[key] = B
                return inp
        for k, buf in inp.items():
            if sel is None:
                buf[:B].copy_(obs[k])
            else:
                torch.index_select(obs[k], 0, sel, out=buf[:B])
            if dirty > B:
                buf[B:dirty].zero_()
        self._dirty[key] = B
        return inp

    def _graph_key(self, obs, rows, total, totals, which):
        """Key and caps for a graph of this stack and padded row count, without running it."""
        agent = self.agent
        if self.key_mode != "fine" and rows <= self.coarse_rows:  # the coarse or the tight rule (the module comments at `COARSE_ROWS`, `TIGHT_ROWS`)
            args = totals, rows, total, obs["relics"].shape[1], agent.featurizer.gauntlet_slots
            if self.key_mode == "tight":
                share = agent.amp and getattr(agent, "indexed_bags", False) and agent.amp_encoder == 2
                caps, total = tight_caps(*args, indexed=share)
            else:
                caps, total = coarse_caps(*args)
        else:
            # The deck evaluator's units (``--gauntlet``) round on their own (`gauntlet.aux_cap`: none stays none).
            caps = {name: _cap(name, n, rows, obs, agent.featurizer.gauntlet_slots) for name, n in totals.items()}
            total = jagged.round_total(fit(total, rows * QUOTA_TOTAL))
        key = (rows, total, bool(agent.amp), tuple(caps.values()), obs["mask"].device, which)
        return key, caps, total

    def _macro_norm_from_first_graph(self, obs, rows, total, totals, caps):
        """Use the original grid once, before capturing any indexed macro pass.

        Only the tight grid can change with indexed bags. The compact W
        variant compiles later on larger inputs but uses the same mixers.
        """
        if self.key_mode == "tight" and rows <= self.coarse_rows:
            caps, _ = tight_caps(totals, rows, total, obs["relics"].shape[1], self.agent.featurizer.gauntlet_slots)
        return indexed.small_macro_mixers(rows, caps)

    def _can_skip_macro(self, obs, n, total, totals, combat):
        """Only omit replays. The first batch to compile a dynamic pass can affect Inductor's
        choice of reduction kernels. Keep the captures, even when discarding their outputs."""
        n_c, t_c, caps_c = combat
        n_m = n - n_c
        if n_m <= 0 or n_m > self.graph_batch:
            return False
        agent = self.agent
        for mod in (agent.trunk_m or agent.trunk, agent.w_tower):
            if mod is not None and any(b.drop and b.training for b in mod.blocks):
                return False  # a dropout must consume its random draws
        rows = self.padded_rows(n_m)
        tokens = total - t_c + (rows - n_m) * len(agent.featurizer.fixed_types)
        counts = {k: combine_width(k, v, caps_c[k], int.__sub__) for k, v in totals.items()}
        key, _, _ = self._graph_key(obs, rows, tokens, counts, "macro")
        return key in self.graphs

    def _replay(
        self, obs, B: int, rows: int, total: int, totals: dict[str, int], inp=None, stack: str | None = None, gather=None,
        adv: bool = False, large_key: tuple | None = None,
    ) -> tuple[torch.Tensor, torch.Tensor, torch.Tensor | None]:
        """The graphed pass of ``B`` samples padded to ``rows`` (``total`` tokens with the empty
        samples', ``totals`` per type), its value routed by ``stack`` after the replay (module
        docs; ``obs`` is the unpadded batch, whose ``scalars.turn`` the routing reads). Under
        ``stacks="two"`` ``stack`` names the one stack the graph runs (the key's last entry).
        ``gather`` = ``(sel, inv)`` (a deduplicated pass, `_from_host`): the graph runs ``obs``'s rows
        ``sel`` (``B`` of them) and the outputs are every row of ``obs`` from its representative's
        (``inv``), the copies' turns their representatives'. Returns ``(logits, value, A)``, ``A`` the graph's advantage
        head output with ``adv`` (read from the graph's buffer as the logits are), else None."""
        agent = self.agent
        if inp is None:
            inp = self._fill(obs, B, rows, None if gather is None else gather[0])
        which = stack if agent.split_routing else None
        if large_key is None:
            key, caps, total = self._graph_key(obs, rows, total, totals, which)
        else:  # _large already passed rounded sizes and the W width as part of the key
            key, caps = large_key, totals
        if (which == "macro" and agent.amp and getattr(agent, "macro_defer_w", False)
                and agent.combo_kernels and agent._small_macro_mixers is None):
            first = self._macro_norm_from_first_graph(obs, rows, total, totals, caps)
            object.__setattr__(agent, "_small_macro_mixers", first)
        self._last_shape = (total, sum(caps.values()))  # what the graph runs (the profile's)
        w = agent.encoder.weight()  # refreshed outside the graph, which reads it in place
        moved = agent._fused_refresh()  # the fused blocks' bfloat16 weights likewise (`model.fused_refresh`); True: reallocated
        self._cap_names = tuple(caps)  # the key's cap values in this order (`cache_dump`)
        g = self.graphs.get(key)
        if moved or (g is not None and g.weight_ptr != w.data_ptr()):
            self.drop_graphs()  # the cache or the fused weights were reallocated (another dtype or device): the graphs read the old
            g = None
        if g is None:
            g = self._capture(key, inp, caps, total, w, which)
        else:
            self.graphs.move_to_end(key)  # least recently used first: `_capture` evicts from the front
        g.graph.replay()
        g.hits += 1
        self.replays += 1
        if gather is not None:  # each row from its representative's outputs (new tensors: no clone)
            inv = gather[1]
            v = g.value.index_select(0, inv)
            w = g.w.index_select(0, inv) if g.w is not None else None
            ad = g.adv.index_select(0, inv) if adv else None
            return g.logits.index_select(0, inv), agent.route(v, w, agent.turns(obs) if w is not None else None, stack), ad
        v = g.value[:B].clone()
        w = g.w[:B].clone() if g.w is not None else None
        ad = g.adv[:B].clone() if adv else None
        return g.logits[:B].clone(), agent.route(v, w, agent.turns(obs) if w is not None else None, stack), ad

    @staticmethod
    def _out_bytes(g: _Graph) -> int:
        return sum(t.numel() * t.element_size() for t in (g.logits, g.value, g.w, g.adv) if t is not None)

    def cache_stats(self) -> dict[str, float]:
        """The graph cache's counters: the captures and evictions so far, the graphs held, the distinct keys ever
        captured, and the held graphs' outputs in GiB (their inputs are per-bucket buffers shared by every key; the
        instantiated graphs' own memory, ~2.5 MB each at the recipe, is outside the allocator and not counted)."""
        return {"graph_captures": float(self.captures), "graph_evictions": float(self.evictions),
                "graphs_held": float(len(self.graphs)), "graph_keys": float(len(self.keys_seen)),
                "graph_out_gib": sum(self._out_bytes(g) for g in self.graphs.values()) / 2**30}

    def cache_dump(self) -> dict:
        """The cache's contents for a run's record (the trainer's ``graphs.json``): every key ever captured
        (``keys``: rows, tokens, amp, the caps' names and values, the device, the stack), the held graphs with their
        replays since their capture (``held``), and `cache_stats`."""
        names = list(self._cap_names)

        def row(key):
            rows, total, amp, caps, dev, *width, which = key
            row = {"rows": rows, "total": total, "amp": amp, "caps": dict(zip(names, caps)), "device": str(dev), "stack": which}
            if width:
                row["w_tiles"] = width[0]
            return row

        return {"cap_names": names, "keys": [row(k) for k in self.keys_seen],
                "held": [{**row(k), "hits": g.hits, "out_bytes": self._out_bytes(g)} for k, g in self.graphs.items()],
                **self.cache_stats()}

    def _is_fine(self, key) -> bool:
        """Whether ``key`` was padded by the fine rule (a pass above `coarse_rows`, or every pass under ``key_mode="fine"``)."""
        return self.key_mode == "fine" or key[0] > self.coarse_rows

    def _capture(self, key, inp, caps, total, w, which: str | None = None) -> _Graph:
        if len(self.graphs) >= self.max_graphs:
            # The least recently used fine key goes first (a fine key rarely repeats: the big chunks' shapes churn through
            # the cache; a coarse key repeats from step to step), else the least recently used (`_replay` moves a hit to
            # the end).
            victim = next((k for k in self.graphs if self._is_fine(k)), next(iter(self.graphs)))
            self.graphs.pop(victim)
            self.evictions += 1
        if self.stream is None:
            self.stream = torch.cuda.Stream()
        s, agent = self.stream, self.agent
        w_tiles = key[-2] if len(key) == 7 else None  # _large's extra key dimension
        s.wait_stream(torch.cuda.current_stream())
        with torch.cuda.stream(s):
            # Warm-up on the capture stream: compiles and autotunes the trunk for these shapes and
            # creates the stream's cuBLAS workspace, none of which may happen inside a capture.
            agent.jagged_heads(inp, caps, total, which=which, w_tiles=w_tiles)
            graph = torch.cuda.CUDAGraph()
            # "thread_local": only this thread's unsafe CUDA calls void the capture. Under the default "global" another
            # thread's pin_memory() or copy on its own stream (distill_train's batch producer, 2026-10-22: a W-tower refit on
            # the xxxxxx died in its first mid-training capture) invalidates it; that work is no part of the graph.
            # The allocator releases a shared pool with its last graph (drop_graphs, or
            # eviction with a one-entry cache). Only borrow a pool from a live graph.
            pool = next(iter(self.graphs.values())).graph.pool() if self.graphs else None
            graph.capture_begin(pool=pool, capture_error_mode="thread_local")
            try:
                logits, value, value_w, adv = agent.jagged_heads(inp, caps, total, which=which, w_tiles=w_tiles)
            finally:
                graph.capture_end()
        torch.cuda.current_stream().wait_stream(s)
        g = _Graph(graph, logits, value, value_w, adv, w.data_ptr())
        self.graphs[key] = g
        self.captures += 1
        self.keys_seen.add(key)
        return g
