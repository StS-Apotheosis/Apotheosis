"""The jagged token layout: every sample's tokens back to back in one sequence, with attention
kept inside each sample by a block-sparse mask (FlexAttention), instead of a padded ``[B, L]``
batch with a key-padding bias.

The padded layout pays for its longest sample: a batch's lengths run from about 20 to over 100
(a MAP decision's nodes), mean 30, so a batch padded to its longest sample runs the trunk on
about three times its tokens, and the length buckets of `TransformerAgent.forward` recover only
part of that at the price of more passes. The jagged layout runs every linear layer on the real
tokens (plus a little padding up to a block multiple) and computes the relation bias of spec §2.5
inside the attention kernel (`relation_score_mod`) instead of materializing ``[B, H, L, L]``.

- `pack`: the bags' flat tokens (`Featurizer.forward`; type-major) at their places in the
  sequence: sample b's tokens at ``start[b] + pos``, in the spec's order; padding tokens after
  the last sample, each its own one-token sample (so no query row is ever empty).
- `block_mask`: the per-sample mask at `BLOCK`-token blocks (64; the tuned inference kernel's 16), built from the
  samples' extents with no host sync: query block i attends to the key blocks between the first token of its first
  sample and the last token of its last sample (a symmetric relation, so the transposed indices of the backward pass
  are the same arrays). Every block is partial: the mask function decides per pair.
- `relation_score_mod`: ``score + bias`` with the bias of `model.relations` and `model.Block`
  (two different tokens of one creature, an action and its source row, two different actions of
  one source row), summed in the same order; in bfloat16 the bias is rounded to bfloat16 first,
  as the padded layout's ``attn_mask`` is. With ``beta_intent`` (encoding draft 17, a network whose INTENT gate is open:
  `model.Block`) a fourth term, where the key is an INTENT token and the query is not, read from the source ids (an INTENT
  token's is the reserved `spec_data.INTENT_SRC`); without it (None: a closed network) the function of before, term for term.
- `attend`'s ``kernel`` (`KERNELS`; `TransformerAgent.use_kernels`, the trainer's ``--attn-kernel``): the inference
  passes' kernel; "flex_tuned" reads the three relations from one packed int32 per token (`pack_attr`,
  `packed_score_mod`) over the 16-token block mask at the tiles measured on a B200 (`TUNED_OPTIONS`). The learner's
  passes always run "flex".

The outputs equal the padded layout's up to float reassociation (another attention kernel, other
matmul shapes); in float32 the kernel's dot products are three TF32 products each (about float32's accuracy),
as the padded layout's SDPA kernel computes them.
"""

from __future__ import annotations

from dataclasses import dataclass

import torch
from torch.nn.attention.flex_attention import BlockMask, flex_attention

from . import spec_data as S
from .featurizer import cumsum1d

# The mask's block (and the kernel's tile): a sample is about 30 tokens, so a smaller block wastes
# fewer scores; 64 is the smallest whose backward tiles the kernel accepts.
BLOCK = 64
# Key blocks per query block in the mask's index arrays: a sample has at most 616 tokens (every
# table full), so the samples a block touches span at most 616 + BLOCK + 616 tokens. (The count is of before draft 16's
# 10 orb rows and draft 17's 60 intent rows, and it includes the 106 map rows, of which draft 11 makes no token: under
# the kept networks' switches a sample is at most 3 + 6 + 60 + 96 + 64 + 48 + 5 + 10 + 32 + 1 + 256 = 581 tokens.)
WIDTH = 2 + -(-(616 * 2) // BLOCK)
# Float32 dot products as three TF32 products ("tf32x3", about float32's accuracy on tensor cores,
# as the padded layout's SDPA kernel computes them); the tiles of the forward and backward kernels.
FLEX_OPTIONS = {"FLOAT32_PRECISION": "'tf32x3'", "BLOCK_M": 64, "BLOCK_N": 64, "BLOCK_M1": 32, "BLOCK_N1": 64, "BLOCK_M2": 64, "BLOCK_N2": 32}
# The inference kernels of `attend` (its ``kernel``; `TransformerAgent.use_kernels`, the trainer's ``--attn-kernel``):
# "flex" is the kernel above, the learner's too; "flex_tuned" is the same block-sparse kernel reading one int32 of
# attributes per token and the betas as ``[H]`` (`packed_score_mod`: two gathers per score instead of six int64 ones and
# three rows of the betas) over a block mask at `TUNED_BLOCK` tokens (a 64-token query block spans about three 30-token
# samples and attends to every key block they touch: about five scores computed per useful one; at 16 about two), at the
# tiles, warps and stages measured on a B200 (`TUNED_OPTIONS`; tools/speed/attn_bench.py, 2026-10-24, 8,192 samples of ~32
# tokens, bfloat16: 0.246 us a sample and layer for "flex", 0.047 for this (0.272 and 0.077 at 2,048 samples); the
# attributes packed alone 0.203, the 32-token mask at 32 x 16 tiles and 2 warps 0.060; on datacenter Blackwell the kernel is
# bound by its per-score instructions, not the tensor cores, so the smallest tiles and one warp win). The same bias, the
# same sum: the outputs differ from "flex"'s by the kernel's accumulation order alone (the softmax over another tile order).
# With gradients on, "flex" always (`kernel_in_use`).
KERNELS = ("flex", "flex_tuned")
TUNED_BLOCK = 16
TUNED_OPTIONS = {**FLEX_OPTIONS, "BLOCK_M": 16, "BLOCK_N": 16, "num_warps": 1, "num_stages": 2}


def kernel_in_use(kernel: str) -> str:
    """The kernel a pass runs: ``kernel`` without gradients, "flex" with them (the learner's passes are the kernel of before)."""
    if kernel not in KERNELS:
        raise ValueError(f"kernel must be one of {KERNELS}, not {kernel!r}")
    return "flex" if torch.is_grad_enabled() else kernel


def block_of(kernel: str) -> int:
    """The block mask's block for `kernel_in_use`'s kernel (`pack`'s ``block``)."""
    return TUNED_BLOCK if kernel_in_use(kernel) == "flex_tuned" else BLOCK


def width(block: int) -> int:
    """`WIDTH` at another block: the key blocks a query block can touch."""
    return 2 + -(-(616 * 2) // block)


@dataclass
class Jagged:
    """A batch in the jagged layout (module docs)."""

    x: torch.Tensor  # [T, d] token vectors, T a multiple of BLOCK
    doc: torch.Tensor  # [T] the token's sample; padding tokens: B + their index (each its own)
    creature: torch.Tensor  # [T]
    src: torch.Tensor  # [T]
    act: torch.Tensor  # [T] bool: an action token
    kv_num: torch.Tensor  # [1, 1, T / block] int32: key blocks per query block
    kv_idx: torch.Tensor  # [1, 1, T / block, width(block)] int32: their indices
    tok: torch.Tensor  # [M] each flat token's place in the sequence (T for a slot of no token)
    attr: torch.Tensor | None = None  # [T] int32: creature, src and act packed (`pack_attr`; the tuned kernel's), else None
    block: int = BLOCK  # the block mask's block (`BLOCK`, or `TUNED_BLOCK` under the tuned kernel); T is a multiple of it
    tok_start: torch.Tensor | None = None  # [T] each token's sample's first token (a padding token: itself), from `pack`
    tok_end: torch.Tensor | None = None  # [T] one past its sample's last token (a padding token: itself + 1), from `pack`


def round_total(n: int) -> int:
    return max(BLOCK, -(-n // BLOCK) * BLOCK)


def bucket(n: int, floor: int = 0) -> int:
    """The smallest of ``floor``, 8, 12, 16, 24, 32, 48, ... (powers of two and their 1.5x) that is
    at least ``n``: the graphed passes' batch buckets (`graphs.bucket`) and the cross-attention's
    count steps (`xattn.round_caps`), here where both modules import it."""
    if n <= floor:
        return floor
    if n <= 8:
        return 8
    p = 1 << (n - 1).bit_length()  # the power of two at or above n
    return p * 3 // 4 if n <= p * 3 // 4 else p


def pack(flat: torch.Tensor, b, pos, creature, src, action, lengths: torch.Tensor, total: int, block: int = BLOCK) -> Jagged:
    """Flat tokens (vectors ``flat [M, d]`` of samples ``b`` at positions ``pos``; ``pos`` < 0 for
    a slot of no token) in the jagged layout of ``total`` tokens (at least the batch's tokens, a
    multiple of BLOCK), its block mask at ``block`` tokens (`block_of`). No host sync."""
    dev = flat.device
    B = lengths.shape[0]
    start = cumsum1d(lengths) - lengths
    ok = pos >= 0
    tok = torch.where(ok, start[b] + pos, total)  # total: a spare row for the slots of no token
    x = flat.new_zeros(total + 1, flat.shape[1]).index_copy(0, tok, flat)[:total]
    every = torch.arange(total + 1, device=dev)

    def grid(base, v):
        return base.index_copy(0, tok, v)[:total]

    doc = grid(every + B, b)
    z = torch.zeros(total + 1, dtype=torch.long, device=dev)
    tok_start = grid(every, start[b])
    tok_end = grid(every + 1, start[b] + lengths[b])
    kv_num, kv_idx = block_mask(tok_start, tok_end, total, block)
    return Jagged(x, doc, grid(z, creature), grid(z, src), grid(z, (action >= 0).long()) != 0, kv_num, kv_idx, tok, block=block,
                  tok_start=tok_start, tok_end=tok_end)


def block_mask(tok_start: torch.Tensor, tok_end: torch.Tensor, total: int, block: int = BLOCK) -> tuple[torch.Tensor, torch.Tensor]:
    """The per-sample block mask's arrays (module docs) from each token's sample extent
    ``[tok_start, tok_end)``, at ``block`` tokens (``total`` a multiple of it)."""
    nq = total // block
    first = torch.arange(nq, device=tok_start.device) * block
    lo = tok_start[first] // block
    hi = (tok_end[first + block - 1] - 1) // block
    n = (hi - lo + 1).to(torch.int32)
    idx = (lo[:, None] + torch.arange(width(block), device=lo.device)).clamp(max=nq - 1).to(torch.int32)
    return n[None, None], idx[None, None]


def relation_score_mod(j: Jagged, beta_same: torch.Tensor, beta_src: torch.Tensor, beta_sib: torch.Tensor | None, round_bf16: bool,
                       beta_intent: torch.Tensor | None = None):
    """``score + bias`` (module docs). The betas are read through one row per key token (``[T, H]``,
    expanded): FlexAttention's backward accumulates a captured tensor's gradient with atomic adds
    in its key-block programs, and into the ``H`` entries of a bare beta every pair of the batch
    would add (about 40 ms per update step at 16k samples; by query row about 30). ``beta_intent``: draft 17's gate term
    (module docs), last in the sum; None: no term."""
    c, s, a = j.creature, j.src, j.act
    T = c.shape[0]
    rows = lambda t: t[None, :].expand(T, t.shape[0]).contiguous()  # noqa: E731
    bs, bsrc, bsib = rows(beta_same), rows(beta_src), None if beta_sib is None else rows(beta_sib)
    bint = None if beta_intent is None else rows(beta_intent)
    isrc = S.INTENT_SRC

    def score_mod(score, b, h, qi, ki):
        same = (c[qi] == c[ki]) & (c[qi] > 0) & (qi != ki)
        shared = (s[qi] == s[ki]) & (s[qi] > 0)
        bias = torch.where(same, bs[ki, h], 0.0) + torch.where(shared & (a[qi] != a[ki]), bsrc[ki, h], 0.0)
        if bsib is not None:
            bias = bias + torch.where(shared & a[qi] & a[ki] & (qi != ki), bsib[ki, h], 0.0)
        if bint is not None:  # (draft 17: the key an INTENT token, the query not one)
            bias = bias + torch.where((s[ki] == isrc) & (s[qi] != isrc), bint[ki, h], 0.0)
        if round_bf16:
            bias = bias.to(torch.bfloat16).to(torch.float32)
        return score + bias

    return score_mod


def pack_attr(creature: torch.Tensor, src: torch.Tensor, act: torch.Tensor) -> torch.Tensor:
    """One int32 per token for `packed_score_mod`: the creature in bits 0-7, the source row in bits 8-23 (a sample has at
    most 616 tokens, so a source row fits), the action flag in bit 24."""
    return (creature | (src << 8) | (act.to(torch.long) << 24)).to(torch.int32)


def packed_score_mod(attr: torch.Tensor, beta_same: torch.Tensor, beta_src: torch.Tensor, beta_sib: torch.Tensor | None, round_bf16: bool,
                     beta_intent: torch.Tensor | None = None):
    """`relation_score_mod` over `pack_attr`'s one int32 per token, the betas read as ``[H]`` (an inference kernel: no
    gradient reaches a beta here, so the backward's row layout is not needed). The same terms in the same order
    (``beta_intent``: draft 17's gate term, from the packed source ids; None: the three of before)."""
    isrc = S.INTENT_SRC

    def score_mod(score, b, h, qi, ki):
        aq, ak = attr[qi], attr[ki]
        cq, ck = aq & 0xFF, ak & 0xFF
        sq, sk = (aq >> 8) & 0xFFFF, (ak >> 8) & 0xFFFF
        tq, tk = (aq >> 24) & 1, (ak >> 24) & 1
        same = (cq == ck) & (cq > 0) & (qi != ki)
        shared = (sq == sk) & (sq > 0)
        bias = torch.where(same, beta_same[h], 0.0) + torch.where(shared & (tq != tk), beta_src[h], 0.0)
        if beta_sib is not None:
            bias = bias + torch.where(shared & (tq == 1) & (tk == 1) & (qi != ki), beta_sib[h], 0.0)
        if beta_intent is not None:  # (draft 17: the key an INTENT token, the query not one)
            bias = bias + torch.where((sk == isrc) & (sq != isrc), beta_intent[h], 0.0)
        if round_bf16:
            bias = bias.to(torch.bfloat16).to(torch.float32)
        return score + bias

    return score_mod


def mask(j: Jagged) -> BlockMask:
    doc = j.doc

    def mask_mod(b, h, qi, ki):
        return doc[qi] == doc[ki]

    T = doc.shape[0]
    return BlockMask(
        (T, T), j.kv_num, j.kv_idx, None, None, j.kv_num, j.kv_idx, None, None, BLOCK_SIZE=(j.block, j.block), mask_mod=mask_mod,
    )


def attend(q, k, v, j: Jagged, bm: BlockMask, beta_same, beta_src, beta_sib, kernel: str = "flex", beta_intent=None) -> torch.Tensor:
    """Attention of ``q, k, v [1, H, T, Dh]`` within each sample, with the relation bias; ``kernel`` one of `KERNELS`
    (`kernel_in_use`: the tuned one with gradients off alone; its mask is ``j``'s, packed at `block_of`'s block).
    ``beta_intent`` ``[H]``: draft 17's gate term (a block whose gate is open: `model.Block.forward_jagged`); None, the
    kernels of before."""
    if kernel_in_use(kernel) == "flex_tuned":
        if j.block != TUNED_BLOCK:
            raise ValueError(f"the tuned kernel's block mask is at {TUNED_BLOCK} tokens: pack with block_of(kernel), not {j.block}")
        attr = j.attr if j.attr is not None else pack_attr(j.creature, j.src, j.act)
        mod = packed_score_mod(attr, beta_same, beta_src, beta_sib, q.dtype == torch.bfloat16, beta_intent)
        return flex_attention(q, k, v, score_mod=mod, block_mask=bm, kernel_options=TUNED_OPTIONS)
    mod = relation_score_mod(j, beta_same, beta_src, beta_sib, q.dtype == torch.bfloat16, beta_intent)
    return flex_attention(q, k, v, score_mod=mod, block_mask=bm, kernel_options=FLEX_OPTIONS)


def doc_tiles(j: Jagged, max_docs: int) -> torch.Tensor:
    """The documents' query tiles for `fused_attn.doc_attn`'s ``tiles`` from the batch's extents (`pack`'s ``tok_start``,
    ``tok_end``: each token's document, a padding token its own): the table `fused_attn.doc_tiles` builds from ``doc`` with
    two scans (the oracle the tests compare this to), row for row, at a cumsum and a scatter: ``[N, 4]`` int32 rows ``(q_start,
    q_end, k_start, k_end)``, one per 16 tokens of each document (`TUNED_BLOCK`, the kernel's block; the last partial), in token
    order, ``N = T // 16 + max_docs`` rows, the unused ones -1 (``max_docs`` at or above the documents, padding tokens
    included: a device-side assert fires on a count below, as the oracle's does, instead of tiles landing in the dummy row and
    the scatter past the table). Built once per pass for the trunk and the tower (`model.TransformerAgent._jagged`)."""
    if j.tok_start is None or j.tok_end is None:
        raise ValueError("doc_tiles needs the batch's extents: a Jagged from pack")
    T = j.doc.shape[0]
    dev = j.doc.device
    ar = torch.arange(T, device=dev)
    head = (ar - j.tok_start) % TUNED_BLOCK == 0
    N = T // TUNED_BLOCK + max_docs
    torch._assert_async(head.sum() <= N, "doc_tiles: max_docs below the document count")
    slot = torch.where(head, torch.cumsum(head.to(torch.int64), 0) - 1, N)
    rows = torch.stack([ar, torch.minimum(ar + TUNED_BLOCK, j.tok_end), j.tok_start, j.tok_end], 1).to(torch.int32)
    return torch.full((N + 1, 4), -1, dtype=torch.int32, device=dev).index_copy_(0, slot, rows)[:N].contiguous()


def kv_range(j: Jagged) -> tuple[torch.Tensor, torch.Tensor]:
    """The fused attention kernel's key range per 16-token query block (`fused_attn.doc_attn`'s ``kv_lo``, ``kv_hi``: the
    first key block and one past the last that query block i may touch), from the block mask's arrays (`block_mask` fills
    ``kv_idx[i]`` as a range from its first entry) at `TUNED_BLOCK`, the kernel's block; both ``[T / 16]`` int32."""
    if j.block != TUNED_BLOCK:
        raise ValueError(f"the fused kernel's block mask is at {TUNED_BLOCK} tokens: pack with block {TUNED_BLOCK}, not {j.block}")
    lo = j.kv_idx[0, 0, :, 0]
    return lo.contiguous(), (lo + j.kv_num[0, 0]).contiguous()
