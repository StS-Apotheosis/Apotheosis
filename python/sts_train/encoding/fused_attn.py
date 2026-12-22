"""The jagged attention of `jagged.attend` as one Triton kernel for packed short documents: `doc_attn`, the fused leaf
pass's attention (docs/research/2026-11-07-fused-leaf-pass-design.md "doc_attn"; its brief 2026-11-07-fused-attn-brief.md).
Not yet wired into `model.Block.forward_jagged` (a later brief): a kernel with its own API, tests and bench
(tools/speed/attn_bench.py's candidate ``doc``).

What FlexAttention does today (`jagged.packed_score_mod` under `jagged.TUNED_OPTIONS`): one program per (query block, head),
and per score two gathers of the packed attributes, the decode, the four relation formulas and the three selects: the same
integer work eight times over for the eight heads of a token pair. `doc_attn` runs one program per tile of 16 queries and a
**group of heads** (`CONFIG` ``heads``; every head at 0): the tile's ``attr`` is loaded once, and per key tile the mask and the
three relation indicators are computed once as ``[BLOCK_M, BLOCK_N]`` booleans and broadcast over the group's heads; the
scores, the online softmax and the output accumulator are three-dimensional tensors ``[heads, BLOCK_M, ...]`` (Triton's
batched `tl.dot`), so the head loop is the hardware's, not a loop of gathers. Two walks of the keys:

- the documents' tiles (``tiles``, `doc_tiles`: the fast path): one program per (document, 16 of its rows), walking that
  document's keys alone in BLOCK_N-token tiles from its first token; the mask is the last tile's tail past the document's end;
- the block ranges (``kv_lo``, ``kv_hi``, `jagged.kv_range`): one program per 16 consecutive rows of the sequence, walking the
  union of its 16-token blocks' key ranges from the block mask's arrays; the mask ``doc[q] == doc[k]`` handles a tile that
  straddles documents, and keys past T. At the labeller's rows a program walks 84 keys this way against 52 by documents
  (the tiles' only waste is a document's last partial tile), so the documents' tiles are 9% faster on a B200.

The bias: a pair's bias is one of six values (eight with the INTENT term, below), the sums the per-score formula forms for its relations (same, srcrel, sib, same
with srcrel, same with sib, none; srcrel and sib exclude each other), formed once per program in the formula's float32 order
and rounded once (under ``round_bias_bf16``), then chosen per score with selects: the formula's values at two instructions
less per score and head (measured 4-12% on a B200, where the kernel is bound by its instructions per score).

The arithmetic per score is FlexAttention's (torch/_inductor/kernel/flex/templates/common.py.jinja), in this order: ``s =
dot(q_h, k_h^T)`` (bfloat16 inputs on the tensor cores, float32 out; float32 inputs with ``input_precision="ieee"``: a float32
run is float32 arithmetic), ``s *= 1/sqrt(Dh)`` (float32), ``s += bias_h`` with ``bias_h = where(same, beta_same[h], 0) +
where(srcrel, beta_src[h], 0) + where(sib, beta_sib[h], 0)`` in float32 (rounded to bfloat16 and back first under
``round_bias_bf16``, as `packed_score_mod` rounds it in a bfloat16 pass), ``-inf`` outside the mask, ``*= log2(e)``
(`RCP_LN2`, FlexAttention's constant), the online softmax with ``exp2`` (``m`` and ``l`` float32 per row and head; a row with
every score masked so far keeps ``m = -inf`` and is rescaled from 0, as the template does), ``p`` cast to the inputs' dtype
for ``dot(p, v_h)`` into a float32 accumulator, then ``acc / l`` stored in the inputs' dtype (``l`` of 0 read as 1: no row of a
real token is empty, since a token attends to itself). With the same tiles and the same key order the outputs can equal
FlexAttention's bit for bit; in general they differ by float noise (another tile order of the same sums), which is why the
fused pass is a numerics flag. The relations (`jagged.packed_score_mod`'s bit layout: the creature in bits 0-7, the source row
in 8-23, the action flag in 24): ``same = (cq == ck) & (cq > 0) & (qi != ki)``; ``shared = (sq == sk) & (sq > 0)``; ``srcrel =
shared & (tq != tk)``; ``sib = shared & tq & tk & (qi != ki)``. Padding tokens are their own documents and query only
themselves: finite rows nothing reads.

**The INTENT term** (encoding draft 17; `model.Block`'s ``beta_intent``, which every block passes): with
``beta_intent`` the op compiles the kernel with ``GATE_SRC`` set to an INTENT token's source id (`spec_data.INTENT_SRC`; 0:
no term, the kernel of before, instruction for instruction: the switch is a constexpr as ``HAS_SIB`` is, and the gate's betas
ride a last pointer the kernel never reads without it). The term is `jagged.packed_score_mod`'s fourth, ``where(gate,
beta_intent[h], 0)`` with ``gate = (sk == GATE_SRC) & (sq != GATE_SRC)`` (the key an INTENT token, the query not one), last
in the float32 sum. An INTENT token holds its reserved source id and is no action, so a gated pair is neither ``srcrel`` nor
``sib``: its bias is one of two more values, the gate's alone or ``same``'s plus it, formed once per program beside the six
and chosen by one more select.

Shapes: ``qkv [T, 3 d]`` as `Block.qkv` writes it (``view(T, 3, H, Dh)``: q, k, v each ``[H, Dh]`` row-major), the output
``[T, d]`` with head h at columns ``h*Dh:(h+1)*Dh`` (`Block.forward_jagged`'s ``a`` after its transpose and reshape). The
kernel's block shapes are powers of two: H in {2, 4, 8, 16} and Dh in {16, 32, 64, 128} (Dh 16 works: `tl.dot`'s smallest
operand; the test agents' d 32 x 2 heads run), T a multiple of 16 (`jagged.TUNED_BLOCK`, the block arrays' block); the op
refuses the rest (`torch._check`: the checks hold under fake tracing, so a compiled pass refuses them too).

Tiles (`CONFIG`; `AUTOTUNE` through the environment variable ``STS_DOC_ATTN_AUTOTUNE=1`` tunes over `CONFIGS` per T, for the
bench): BLOCK_M queries (16 with ``tiles``, the table's block) by BLOCK_N keys a program, and ``heads`` heads per program (0:
every head, the design's shape, the mask and relations once per tile pair; a group of 4 or 2 computes them H/heads times but
holds a quarter or an eighth of the registers, so more programs are resident). Measured (tools/speed/attn_bench.py ``--calls
10``, bfloat16, d 256 x 8 heads, 2026-11-07; the tables in `CONFIG`'s comment): on a B200 1.5-1.6x over `flex_tuned`; on the
RTX 5090 level with it (its attention sits near its memory floor: both kernels move the same bytes). Where the B200's time
goes (the probes of 2026-11-07, `runs/probe_regs.py` in the session's scratch): the kernel is bound by the instructions its
key steps issue (~1,400 SASS instructions a 16 x 16 x 4-head step, ~44 a score and lane against ~20 of softmax, bias and
mask under the brief's exact per-score order; issue utilization ~90%) and by a per-program prologue chain (the table row,
then q from HBM, then the first k and v tiles: ~40% of the time at 8-16 resident one-warp programs an SM); one step over a
document's whole range (BLOCK_N 64-128) spills registers, several warps a program share one MMA tile (`warpsPerCTA` [2, 2, 1]:
half the rows wasted) and lock-step on barriers, several tiles a program in sequence serialize the prologues, and a program
per head group of 1 doubles the pair work: all measured slower.

`doc_attn_reference` is the tests' oracle: plain torch in float64 on the CPU over the dense per-pair bias of
`jagged.relation_score_mod`'s formulas, document by document (the mask keeps attention inside a document, so each document's
``[n, n]`` block is the dense ``[T, T]`` restricted to it; at a leaf pass's T a dense ``[T, T]`` would not fit). Its bias is
summed in float32 (the betas' dtype, the kernel's and FlexAttention's sum) before the optional bfloat16 rounding; the rest is
float64.
"""

from __future__ import annotations

import math
import os

import torch

from . import spec_data as S

try:  # (an install without Triton has no fused attention)
    import triton
    import triton.language as tl
    from torch.library import triton_op, wrap_triton
except ImportError:  # pragma: no cover
    triton = None

# The block arrays' block: `jagged.TUNED_BLOCK` (16 tokens; `jagged.kv_range`).
KERNEL_BLOCK = 16
# FlexAttention's log2(e) (its template's RCP_LN2 = 1.44269504: the same float32 as 1.4426950408889634).
RCP_LN2 = 1.44269504
# The kernel's tiles: BLOCK_M queries by BLOCK_N keys a program, ``heads`` heads per program (0: every head). The default is the
# configuration that won on a B200 (tools/speed/attn_bench.py ``--calls 10``, the kernel's time with the host's launch gap
# excluded; bfloat16, d 256 x 8 heads, the labeller's rows (47 +- 14, <= 100) and the training rows (30 +- 6, <= 56), the
# better of two runs on an idle card, 2026-11-07), in ms a layer; ``doc`` = this kernel over the documents' tiles unless said:
#
#   B200   rows                 flex   flex_tuned   doc 16,16,1,3,2   doc 16,16,1,3,4   doc 16,16,1,3,1   range walk 16,16,1,3,2
#          8,192 labeller       2.977    0.586          0.385             0.395             0.519             0.418
#          2,048 labeller       0.60     0.176          0.109             0.113             0.142
#   5090   rows                 flex   flex_tuned   doc 16,16,1,3,2   doc 16,16,1,3,4   doc 16,16,1,2,4   range walk 16,16,1,2,4
#          8,192 labeller       1.142    0.536          0.557             0.546             0.535             0.540
#          2,048 labeller       0.260    0.139          0.146             0.147             0.145             0.148
#          8,192 training       0.708    0.348          0.349             0.356             0.347
#          2,048 training       0.172    0.083          0.091             0.096             0.091
#
# (the 5090 is level with flex_tuned under every configuration: its attention sits near the card's memory floor)
# On the B200 the earlier default (16,16,1,2,4 over the block ranges) ran 0.493; its autotuner picked 16,16,1,3,4 (0.428); the
# documents' tiles took it to 0.410 and the bias table to 0.395, with head groups of 2 then ahead (0.385: 126 registers against
# 243, so twice the resident programs). Every head per program needs ~250 registers a thread at one warp (spills past that),
# 4 or 8 warps a program lose 2x (one MMA tile shared by the warps and barriers in lock-step), BLOCK_N 32 or 64 lose 1.2-2x
# (registers), 4-5 stages lose to 3. On the 5090 heads 4 at 2 stages and heads 2 at 3 stages were level (the module's earlier
# table). With one call a measurement (the eager op's dispatch and Triton's launcher in the span) every doc number is ~0.04 ms
# higher and flex_tuned's ~0.05: a compiled pass sees neither.
CONFIG = {"BLOCK_M": 16, "BLOCK_N": 16, "num_warps": 1, "num_stages": 3, "heads": 2}
# The compiled FlexAttention passes' key tiles, never rescheduled by the autotuner. One warp and the
# same key grouping preserve the reductions. Several heads share the document and relation tests.
FLEX_CONFIG = {
    16: {"BLOCK_M": 16, "BLOCK_N": 16, "num_warps": 1, "num_stages": 3, "heads": 4},
    64: {"BLOCK_M": 16, "BLOCK_N": 64, "num_warps": 1, "num_stages": 2, "heads": 2},
}
# `triton.autotune`'s set under `AUTOTUNE` (keyed on T), as (BLOCK_M, BLOCK_N, num_warps, num_stages, heads per program): the
# brief's ranges, BLOCK_M and BLOCK_N in {16, 32, 64}, 1-4 warps (8 for the 64-wide tiles, whose [H, 64, 64] scores would spill
# at 4), 1-3 stages, every head per program (16, the cap: `_prune` drops the groups above H) or groups of 4 and 2, thinned to a
# small set.
CONFIGS = [
    *[(16, 16, w, s, 16) for w in (1, 2, 4) for s in (1, 2, 3)],
    *[(16, 32, w, s, 16) for w in (2, 4) for s in (2, 3)],
    *[(32, 16, w, s, 16) for w in (2, 4) for s in (2, 3)],
    (32, 32, 4, 2, 16), (32, 32, 4, 3, 16), (32, 32, 8, 2, 16),
    (16, 64, 4, 2, 16), (64, 16, 4, 2, 16), (64, 16, 8, 2, 16), (64, 32, 8, 2, 16), (64, 64, 8, 2, 16),
    *[(16, 16, w, s, 4) for w in (1, 2, 4) for s in (2, 3, 4)],
    *[(16, 16, w, s, 2) for w in (1, 2) for s in (2, 3, 4)],
    (16, 16, 1, 3, 1), (16, 16, 1, 4, 1),
    (32, 16, 2, 2, 4), (32, 16, 4, 2, 4), (32, 16, 1, 2, 2), (32, 16, 2, 2, 2),
]
AUTOTUNE = os.environ.get("STS_DOC_ATTN_AUTOTUNE", "") not in ("", "0")
if triton is not None:

    @triton.jit
    def _attend_tile(qkv_ptr, attr_ptr, doc_ptr, out_ptr, T, offs_m, m_ok, start, end, k_hi, hd, bs, bsrc, bsib, bint,
                     SM_SCALE: tl.constexpr, D: tl.constexpr, DH: tl.constexpr, HP: tl.constexpr, HAS_SIB: tl.constexpr,
                     ROUND_BF16: tl.constexpr, IEEE: tl.constexpr, BLOCK_M: tl.constexpr, BLOCK_N: tl.constexpr, TILES: tl.constexpr,
                     GATE_SRC: tl.constexpr):
        """One query tile (the rows ``offs_m``, ``m_ok`` of them real) by the program's HP heads (``hd``: their columns) over the
        keys [start, end) in BLOCK_N tiles: the mask is ``offs_n < k_hi`` under TILES (every key the document's) and
        ``doc[q] == doc[k]`` otherwise; the result stored into ``out`` (module docs). ``GATE_SRC`` above 0: the INTENT
        term with the betas ``bint`` (module docs "The INTENT term"); 0: no term (``bint`` unread)."""
        LOG2E: tl.constexpr = 1.44269504  # RCP_LN2 (a jit function reads no plain module global)
        rows_m = offs_m.to(tl.int64)  # (the row offsets in int64: an int32 one wraps past 2^31 elements of qkv)
        # The query tile, this program's heads: [HP, BLOCK_M, DH]; its documents and packed attributes, decoded once.
        q = tl.load(qkv_ptr + rows_m[None, :, None] * (3 * D) + hd, mask=m_ok[None, :, None], other=0.0)
        if not TILES:
            qd = tl.load(doc_ptr + offs_m, mask=m_ok, other=-1)
        aq = tl.load(attr_ptr + offs_m, mask=m_ok, other=0)
        cq = aq & 0xFF
        sq = (aq >> 8) & 0xFFFF
        tq = (aq >> 24) & 1
        cq_pos = cq[:, None] > 0  # (the query side's predicates once per tile)
        sq_pos = sq[:, None] > 0
        tq_one = tq[:, None] == 1
        offs_bn = tl.arange(0, BLOCK_N)
        # A pair's bias is one of six values: the sums the per-score formula forms for its relations (`jagged.packed_score_mod`:
        # same alone, srcrel alone, sib alone, same with srcrel, same with sib; srcrel and sib exclude each other), formed once
        # per tile in the same float32 order and rounded once (under ROUND_BF16), then chosen per score with selects: the same
        # values as the formula's per-score selects, adds and roundings at two instructions less per score and head.
        v_s = bs + 0.0
        v_r = bsrc + 0.0
        v_sr = bs + bsrc
        if HAS_SIB:
            v_b = bsib + 0.0
            v_sb = bs + bsib
        if ROUND_BF16:
            v_s = v_s.to(tl.bfloat16).to(tl.float32)
            v_r = v_r.to(tl.bfloat16).to(tl.float32)
            v_sr = v_sr.to(tl.bfloat16).to(tl.float32)
            if HAS_SIB:
                v_b = v_b.to(tl.bfloat16).to(tl.float32)
                v_sb = v_sb.to(tl.bfloat16).to(tl.float32)
        if GATE_SRC > 0:
            # The INTENT term (module docs): a gated pair (the key an INTENT token, the query not one) is neither srcrel nor sib,
            # so its bias is the gate's value alone or same's plus it, the formula's sums ((same + 0) + 0) + gate in its order.
            v_g = bint + 0.0
            v_sg = bs + bint
            if ROUND_BF16:
                v_g = v_g.to(tl.bfloat16).to(tl.float32)
                v_sg = v_sg.to(tl.bfloat16).to(tl.float32)
            q_plain = sq[:, None] != GATE_SRC  # (the query side's predicate once per tile)
        m_i = tl.full([HP, BLOCK_M], float("-inf"), tl.float32)
        l_i = tl.zeros([HP, BLOCK_M], tl.float32)
        acc = tl.zeros([HP, BLOCK_M, DH], tl.float32)
        for n0 in range(start, end, BLOCK_N):
            offs_n = n0 + offs_bn
            n_ok = (offs_n >= 0) & (offs_n < T)
            rows_n = offs_n.to(tl.int64)
            # The mask and the three relation indicators, once per tile pair ([BLOCK_M, BLOCK_N], broadcast over the heads); Triton's
            # pipeliner prefetches these loads with the k and v tiles.
            ak = tl.load(attr_ptr + offs_n, mask=n_ok, other=0)
            if not TILES:
                kd = tl.load(doc_ptr + offs_n, mask=n_ok, other=-1)
            ck = ak & 0xFF
            sk = (ak >> 8) & 0xFFFF
            tk = (ak >> 24) & 1
            if TILES:  # every key of the walk is the document's: the last tile's tail past k_hi is masked
                keep = (offs_n < k_hi)[None, :] & (offs_m >= 0)[:, None]  # (the second factor is always true: it shapes keep [BM, BN])
            else:
                keep = qd[:, None] == kd[None, :]
            neq = offs_m[:, None] != offs_n[None, :]
            same = (cq[:, None] == ck[None, :]) & cq_pos & neq
            shared = (sq[:, None] == sk[None, :]) & sq_pos
            if HAS_SIB and not ROUND_BF16 and not IEEE and not TILES and BLOCK_N == 16:
                # In the aligned AMP pass we can add the same-creature term
                # directly. Source and sibling partition the distinct rows
                # sharing a positive source with at least one action. The
                # INTENT term requires different sources, so at most one
                # of these three terms applies. The rounded path below
                # keeps rounding the combined bias.
                action = tq_one | (tk[None, :] == 1)
                if GATE_SRC > 0:
                    gate = (sk[None, :] == GATE_SRC) & q_plain
                    gate_bias = tl.where(gate[None, :, :], bint[:, None, None], 0.0)
                else:
                    gate_bias = 0.0
                related = shared & action & neq
                sibling = tq[:, None] == tk[None, :]
                extra = tl.where(related[None, :, :],
                                 tl.where(sibling[None, :, :], bsib[:, None, None], bsrc[:, None, None]),
                                 gate_bias)
                bias = tl.where(same[None, :, :], bs[:, None, None], 0.0) + extra
            else:
                srcrel = shared & (tq[:, None] != tk[None, :])
                if HAS_SIB:
                    sib = shared & tq_one & (tk[None, :] == 1) & neq
                    t_no = tl.where(srcrel[None, :, :], v_r[:, None, None], tl.where(sib[None, :, :], v_b[:, None, None], 0.0))
                    t_same = tl.where(srcrel[None, :, :], v_sr[:, None, None], tl.where(sib[None, :, :], v_sb[:, None, None], v_s[:, None, None]))
                else:
                    t_no = tl.where(srcrel[None, :, :], v_r[:, None, None], 0.0)
                    t_same = tl.where(srcrel[None, :, :], v_sr[:, None, None], v_s[:, None, None])
                bias = tl.where(same[None, :, :], t_same, t_no)
                if GATE_SRC > 0:
                    gate = (sk[None, :] == GATE_SRC) & q_plain
                    bias = tl.where(gate[None, :, :], tl.where(same[None, :, :], v_sg[:, None, None], v_g[:, None, None]), bias)
            # The scores of the program's heads: [HP, BLOCK_M, BLOCK_N], FlexAttention's order of operations.
            k = tl.load(qkv_ptr + rows_n[None, :, None] * (3 * D) + D + hd, mask=n_ok[None, :, None], other=0.0)
            if IEEE:
                s = tl.dot(q, tl.permute(k, (0, 2, 1)), input_precision="ieee")
            else:
                s = tl.dot(q, tl.permute(k, (0, 2, 1)))
            s = s * SM_SCALE  # (a constexpr, as FlexAttention's SM_SCALE: an in-range float constant is float32)
            s = s + bias
            s = tl.where(keep[None, :, :], s, float("-inf"))
            s = s * LOG2E
            m_ij = tl.maximum(m_i, tl.max(s, 2))
            m_safe = tl.where(m_ij == float("-inf"), 0.0, m_ij)
            alpha = tl.math.exp2(m_i - m_safe)
            p = tl.math.exp2(s - m_safe[:, :, None])
            l_i = l_i * alpha + tl.sum(p, 2)
            acc = acc * alpha[:, :, None]
            v = tl.load(qkv_ptr + rows_n[None, :, None] * (3 * D) + 2 * D + hd, mask=n_ok[None, :, None], other=0.0)
            if IEEE:
                acc = tl.dot(p, v, acc, input_precision="ieee")
            else:
                acc = tl.dot(p.to(v.dtype), v, acc)
            m_i = m_ij
        l_i = tl.where(l_i == 0.0, 1.0, l_i)
        out = acc / l_i[:, :, None]
        tl.store(out_ptr + rows_m[None, :, None] * D + hd, out.to(out_ptr.dtype.element_ty), mask=m_ok[None, :, None])

    @triton.jit
    def _doc_attn_kernel(qkv_ptr, attr_ptr, doc_ptr, lo_ptr, hi_ptr, tiles_ptr, bs_ptr, bsrc_ptr, bsib_ptr, out_ptr, T, NT, bint_ptr,
                         SM_SCALE: tl.constexpr, H: tl.constexpr, DH: tl.constexpr, HP: tl.constexpr, HAS_SIB: tl.constexpr,
                         ROUND_BF16: tl.constexpr, IEEE: tl.constexpr, BLOCK_M: tl.constexpr, BLOCK_N: tl.constexpr, TILES: tl.constexpr,
                         GATE_SRC: tl.constexpr, FLEX_GRID: tl.constexpr, READOUT: tl.constexpr):
        D: tl.constexpr = H * DH  # (H every head, HP this program's: the heads [pid_h * HP, (pid_h + 1) * HP))
        KB: tl.constexpr = 16  # KERNEL_BLOCK: the block arrays' block
        MB: tl.constexpr = BLOCK_M // KB  # the tile's query blocks
        pid = tl.program_id(0)
        if READOUT:
            # This argument holds one count per query block on the aligned path.
            if tl.load(tiles_ptr + pid) == 0:
                return
        offs_h = tl.program_id(1) * HP + tl.arange(0, HP)
        offs_e = tl.arange(0, DH)
        hd = offs_h[:, None, None] * DH + offs_e[None, None, :]  # [HP, 1, DH]: head h's columns within q, k or v
        bs = tl.load(bs_ptr + offs_h)
        bsrc = tl.load(bsrc_ptr + offs_h)
        if HAS_SIB:
            bsib = tl.load(bsib_ptr + offs_h)
        else:
            bsib = bs
        if GATE_SRC > 0:  # (the INTENT term's betas: the last pointer, unread without the term)
            bint = tl.load(bint_ptr + offs_h)
        else:
            bint = bs
        if TILES:
            # One row of the table (`doc_tiles`): a document's query tile, its rows [q0, q_end) and its document's keys [k_lo, k_hi);
            # a row of -1 (an unused slot) does nothing. (Several rows per program in sequence were measured slower on the B200: the
            # programs' prologues then run one after the other instead of overlapping across programs.)
            q0 = tl.load(tiles_ptr + pid * 4, mask=pid < NT, other=-1)
            q_end = tl.load(tiles_ptr + pid * 4 + 1, mask=pid < NT, other=0)
            k_lo = tl.load(tiles_ptr + pid * 4 + 2, mask=pid < NT, other=0)
            k_hi = tl.load(tiles_ptr + pid * 4 + 3, mask=pid < NT, other=0)
            valid = q0 >= 0
            offs_m = tl.where(valid, q0, 0) + tl.arange(0, BLOCK_M)
            m_ok = (offs_m < q_end) & valid
            _attend_tile(qkv_ptr, attr_ptr, doc_ptr, out_ptr, T, offs_m, m_ok, tl.where(valid, k_lo, 0), tl.where(valid, k_hi, 0), k_hi, hd,
                         bs, bsrc, bsib, bint, SM_SCALE, D, DH, HP, HAS_SIB, ROUND_BF16, IEEE, BLOCK_M, BLOCK_N, TILES, GATE_SRC)
        else:
            # A tile of BLOCK_M consecutive rows; its key range the union of its 16-token blocks' ranges (`jagged.kv_range`), in
            # tokens.
            offs_m = pid * BLOCK_M + tl.arange(0, BLOCK_M)
            m_ok = offs_m < T
            if MB == 1:
                lo = tl.load(lo_ptr + pid)
                hi = tl.load(hi_ptr + pid)
            else:
                offs_b = pid * MB + tl.arange(0, MB)
                b_ok = offs_b < T // KB
                lo = tl.min(tl.load(lo_ptr + offs_b, mask=b_ok, other=2147483647), 0)
                hi = tl.max(tl.load(hi_ptr + offs_b, mask=b_ok, other=0), 0)
            # kv_lo and kv_hi count 16-token blocks. Start at the same aligned key tile as FlexAttention.
            # The last iteration reads the entire tile covering hi * KB - 1. Keys in other documents
            # are masked throughout. The narrower query tile only drops fully masked key tiles.
            if FLEX_GRID and BLOCK_N > KB:
                lo = (lo // (BLOCK_N // KB)) * (BLOCK_N // KB)
            _attend_tile(qkv_ptr, attr_ptr, doc_ptr, out_ptr, T, offs_m, m_ok, lo * KB, hi * KB, T, hd, bs, bsrc, bsib, bint,
                         SM_SCALE, D, DH, HP, HAS_SIB, ROUND_BF16, IEEE, BLOCK_M, BLOCK_N, TILES, GATE_SRC)

    def _prune(configs, named_args, **kwargs):
        """The autotuner's candidates for this call: the head groups at most H (every head at 16)."""
        H = kwargs.get("H", named_args.get("H"))
        tiles = kwargs.get("TILES", named_args.get("TILES"))
        return [c for c in configs if c.kwargs["HP"] <= H and (not tiles or c.kwargs["BLOCK_M"] == 16)]

    _doc_attn_tuned = triton.autotune(
        configs=[triton.Config({"BLOCK_M": bm, "BLOCK_N": bn, "HP": hp}, num_warps=w, num_stages=s) for bm, bn, w, s, hp in CONFIGS],
        key=["T", "TILES"], prune_configs_by={"early_config_prune": _prune},
    )(_doc_attn_kernel)

    _fixed: dict[tuple, object] = {}

    def _kernel_at(cfg: dict, heads: int):
        """The kernel at ``cfg`` (`CONFIG`'s keys) as a one-configuration `triton.autotune` wrapper, cached per configuration:
        belt and braces, so that a compiled pass runs the configuration the eager call runs (Inductor reads a kernel's warps and
        stages from its configs; the two would otherwise differ in the last bits, since the reduction order follows the warp
        count). Whether Inductor also keeps a bare jit launch's ``num_warps``/``num_stages`` kwargs is unsettled between two
        observations of 2026-11-07: the builder's probe (five configurations of this op's bare launch with the kwargs passed as
        ``**meta``, under ``torch.compile(lambda *a: doc_attn(*a), dynamic=False)`` and ``TORCH_LOGS=output_code``) printed
        ``configs=[{'num_warps': 4, 'num_stages': 2}]`` for its first three compiles and found the two 1-warp configurations one
        float32 ulp off eager while the 4-warp ones were bit-equal; the review's replication of the same launch (its own copy of
        the kernel inside a triton_op, the tiles walk, 1 warp, 3 stages) printed ``configs=[{'num_warps': 1, 'num_stages': 3}]``
        and compiled equal to eager (`TritonHOPifier` moves the kwargs into a one-config autotuner itself). One configuration:
        the autotuner benchmarks nothing, and the compile test pins a configuration off 4 warps and 2 stages."""
        key = (cfg["BLOCK_M"], cfg["BLOCK_N"], cfg["num_warps"], cfg["num_stages"], min(cfg.get("heads") or heads, heads))
        if key not in _fixed:
            bm, bn, w, st, hp = key
            _fixed[key] = triton.autotune(configs=[triton.Config({"BLOCK_M": bm, "BLOCK_N": bn, "HP": hp}, num_warps=w, num_stages=st)],
                                          key=[])(_doc_attn_kernel)
        return _fixed[key]

    @triton_op("sts_train::doc_attn", mutates_args={})
    def doc_attn(qkv: torch.Tensor, attr: torch.Tensor, doc: torch.Tensor, kv_lo: torch.Tensor, kv_hi: torch.Tensor,
                 beta_same: torch.Tensor, beta_src: torch.Tensor, beta_sib: torch.Tensor | None, heads: int,
                 round_bias_bf16: bool, tiles: torch.Tensor | None = None, beta_intent: torch.Tensor | None = None,
                 flex_block: int = 0, readout: torch.Tensor | None = None) -> torch.Tensor:
        """Attention within each document over ``qkv [T, 3 d]`` (bfloat16 or float32; `Block.qkv`'s layout) with the relation
        bias of the betas ``[heads]`` float32 (``beta_sib`` None: no sibling term), the documents ``doc [T]`` (int32 or int64),
        the packed attributes ``attr [T]`` int32 (`jagged.pack_attr`) and the key range per 16-token query block ``kv_lo``,
        ``kv_hi [T / 16]`` int32 (`jagged.kv_range`); ``round_bias_bf16`` rounds the bias to bfloat16 and back (a bfloat16
        pass's, as `jagged.attend` does). With ``tiles`` (`doc_tiles`' ``[N, 4]`` int32 table) the programs are the documents'
        query tiles, each walking its own document's keys (the faster path: module docs); ``doc``, ``kv_lo`` and ``kv_hi`` are
        then unread but still checked. With ``beta_intent`` ``[heads]`` float32 (a block's: module docs
        "The INTENT term") the INTENT term is compiled in; None, the kernel of before. Returns ``[T, d]`` in qkv's dtype.
        With ``readout`` on the aligned grid the result has just the indexed rows, in the requested order
        including repeats. Whole query blocks with no consumer may be skipped. Keys and values are unchanged.
        Every tensor contiguous on one CUDA device; the shapes, dtypes and layouts are checked (`torch._check`)."""
        torch._check(qkv.dim() == 2 and qkv.shape[1] % 3 == 0, lambda: f"doc_attn: qkv [T, 3 d], not {tuple(qkv.shape)}")
        torch._check(qkv.dtype in (torch.bfloat16, torch.float32), lambda: f"doc_attn: qkv bfloat16 or float32, not {qkv.dtype}")
        T = qkv.shape[0]
        d = qkv.shape[1] // 3
        torch._check(heads >= 2 and heads <= 16 and heads & (heads - 1) == 0, lambda: f"doc_attn: heads in (2, 4, 8, 16), not {heads}")
        torch._check(d % heads == 0, lambda: f"doc_attn: d {d} divisible by heads {heads}")
        dh = d // heads
        torch._check(dh >= 16 and dh <= 128 and dh & (dh - 1) == 0, lambda: f"doc_attn: the head dimension in (16, 32, 64, 128), not {dh}")
        torch._check(T % KERNEL_BLOCK == 0, lambda: f"doc_attn: T a multiple of {KERNEL_BLOCK} (the block arrays' block), not {T}")
        torch._check(attr.dtype == torch.int32 and attr.shape == (T,), lambda: f"doc_attn: attr [T] int32, not {tuple(attr.shape)} {attr.dtype}")
        torch._check(doc.dtype in (torch.int32, torch.int64) and doc.shape == (T,), lambda: f"doc_attn: doc [T] int32 or int64, not {tuple(doc.shape)} {doc.dtype}")
        if flex_block:
            torch._check(flex_block in (16, 64) and tiles is None and T % flex_block == 0,
                         lambda: "doc_attn: flex_block needs the block ranges and a sequence aligned to 16 or 64 keys")
            torch._check(dh == 32 and heads == 8 and qkv.dtype == torch.bfloat16,
                         lambda: "doc_attn: flex_block is for the bfloat16 pass with 8 heads of width 32")
        nb = T // KERNEL_BLOCK
        for name, t in (("kv_lo", kv_lo), ("kv_hi", kv_hi)):
            torch._check(t.dtype == torch.int32 and t.shape == (nb,), lambda: f"doc_attn: {name} [T / 16] int32, not {tuple(t.shape)} {t.dtype}")
        for name, t in (("beta_same", beta_same), ("beta_src", beta_src), ("beta_sib", beta_sib), ("beta_intent", beta_intent)):
            if t is not None:
                torch._check(t.dtype == torch.float32 and t.shape == (heads,), lambda: f"doc_attn: {name} [heads] float32, not {tuple(t.shape)} {t.dtype}")
        if tiles is not None:
            torch._check(tiles.dtype == torch.int32 and tiles.dim() == 2 and tiles.shape[1] == 4, lambda: f"doc_attn: tiles [N, 4] int32, not {tuple(tiles.shape)} {tiles.dtype}")
            torch._check(AUTOTUNE or CONFIG["BLOCK_M"] == KERNEL_BLOCK, lambda: f"doc_attn: with tiles BLOCK_M is the table's block {KERNEL_BLOCK}, not {CONFIG['BLOCK_M']}")
        tensors = ([qkv, attr, doc, kv_lo, kv_hi, beta_same, beta_src] + ([] if beta_sib is None else [beta_sib]) + ([] if tiles is None else [tiles])
                   + ([] if beta_intent is None else [beta_intent]))
        torch._check(all(t.is_contiguous() for t in tensors), lambda: "doc_attn: every tensor contiguous (the kernel addresses them by row)")
        torch._check(qkv.is_cuda and all(t.device == qkv.device for t in tensors), lambda: "doc_attn: every tensor on qkv's CUDA device")
        out = torch.empty((T, d), dtype=qkv.dtype, device=qkv.device)
        sib = beta_src if beta_sib is None else beta_sib  # (a pointer the kernel never reads without HAS_SIB)
        gate = beta_src if beta_intent is None else beta_intent  # (a pointer the kernel never reads without GATE_SRC)
        tiles_arg = kv_lo if tiles is None else tiles  # (a pointer the kernel never reads without TILES)
        if readout is not None:
            torch._check(tiles is None and flex_block != 0 and FLEX_CONFIG[flex_block]["BLOCK_M"] == KERNEL_BLOCK,
                         lambda: "doc_attn: readout needs the aligned query grid")
            torch._check(readout.ndim == 1 and readout.device == qkv.device and readout.dtype in (torch.int32, torch.int64),
                         lambda: "doc_attn: readout must be a vector of row indices on the query device")
            # The value of this count is immaterial. Only the presence of a requested row matters.
            tiles_arg = torch.zeros_like(kv_lo)
            tiles_arg.scatter_add_(0, readout.long() // KERNEL_BLOCK, torch.ones_like(readout, dtype=torch.int32))
        n_tiles = kv_lo.shape[0] if tiles is None else tiles.shape[0]
        # Pass every constexpr explicitly. A default in the Triton signature alone can
        # leave the compiled launcher short one argument on the ordinary document path.
        meta = dict(H=heads, DH=dh, HAS_SIB=beta_sib is not None, ROUND_BF16=round_bias_bf16, IEEE=qkv.dtype == torch.float32,
                    TILES=tiles is not None, GATE_SRC=0 if beta_intent is None else S.INTENT_SRC, FLEX_GRID=flex_block != 0, READOUT=readout is not None)

        def grid(m):  # (the tiles, the head groups and the warps come from the kernel's one configuration, or the autotuner's)
            return (n_tiles if tiles is not None else triton.cdiv(T, m["BLOCK_M"]), heads // m["HP"])

        if flex_block:
            kernel = _kernel_at(FLEX_CONFIG[flex_block], heads)
        else:
            kernel = _doc_attn_tuned if AUTOTUNE else _kernel_at(CONFIG, heads)
        wrap_triton(kernel)[grid](qkv, attr, doc, kv_lo, kv_hi, tiles_arg, beta_same, beta_src, sib, out, T, n_tiles, gate,
                                  SM_SCALE=1.0 / math.sqrt(dh), **meta)
        return out if readout is None else out.index_select(0, readout)

    def best_config() -> dict | None:
        """The configuration `AUTOTUNE`'s last tuning chose (None before the first call, or without `AUTOTUNE`)."""
        cfg = getattr(_doc_attn_tuned, "best_config", None)
        if cfg is None:
            return None
        return {"BLOCK_M": cfg.kwargs["BLOCK_M"], "BLOCK_N": cfg.kwargs["BLOCK_N"], "num_warps": cfg.num_warps, "num_stages": cfg.num_stages,
                "heads": cfg.kwargs["HP"]}


def doc_tiles(doc: torch.Tensor, max_docs: int) -> torch.Tensor:
    """The documents' query tiles for `doc_attn`'s ``tiles``: ``[N, 4]`` int32 rows ``(q_start, q_end, k_start, k_end)``, one per
    16 rows of each document (`KERNEL_BLOCK`; the last partial), in token order; ``N = T // 16 + max_docs`` rows, the unused ones -1
    (a document adds at most one partial tile, so ``max_docs`` at or above the number of documents, padding tokens included,
    makes the table large enough: the integration passes the batch's rows plus its padding tokens, ``cap - real tokens``; a
    device-side assert fires on a count below, instead of the silent drop of a tile into the dummy row). The documents are
    contiguous runs of equal ``doc`` (the layout's); built with no host sync (a dummy row takes the scatter of the tokens that
    head no tile, as `jagged.pack` does)."""
    T = doc.shape[0]
    dev = doc.device
    ar = torch.arange(T, device=dev)
    change = doc[1:] != doc[:-1]
    one = torch.ones(1, dtype=torch.bool, device=dev)
    start_tok = torch.cummax(torch.where(torch.cat([one, change]), ar, 0), 0).values  # each token's document start
    end_tok = torch.flip(torch.cummin(torch.flip(torch.where(torch.cat([change, one]), ar + 1, T), [0]), 0).values, [0])  # one past its end
    block = KERNEL_BLOCK
    head = (ar - start_tok) % block == 0
    N = T // block + max_docs
    torch._assert_async(head.sum() <= N, "doc_tiles: max_docs below the document count")
    slot = torch.where(head, torch.cumsum(head.to(torch.int64), 0) - 1, N)
    rows = torch.stack([ar, torch.minimum(ar + block, end_tok), start_tok, end_tok], 1).to(torch.int32)
    return torch.full((N + 1, 4), -1, dtype=torch.int32, device=dev).index_copy_(0, slot, rows)[:N].contiguous()


def relation_indicators(attr: torch.Tensor, idx: torch.Tensor) -> tuple[torch.Tensor, torch.Tensor, torch.Tensor]:
    """The three relations among the tokens ``idx`` of one document as ``[n, n]`` booleans (``same``, ``srcrel``, ``sib``), from
    the packed attributes (`jagged.packed_score_mod`'s formulas; module docs)."""
    a = attr[idx].to(torch.int64)
    c, s, t = a & 0xFF, (a >> 8) & 0xFFFF, (a >> 24) & 1
    eye = torch.eye(idx.numel(), dtype=torch.bool, device=a.device)
    same = (c[:, None] == c[None, :]) & (c[:, None] > 0) & ~eye
    shared = (s[:, None] == s[None, :]) & (s[:, None] > 0)
    return same, shared & (t[:, None] != t[None, :]), shared & (t[:, None] == 1) & (t[None, :] == 1) & ~eye


def documents(doc: torch.Tensor) -> list[torch.Tensor]:
    """Each document's token indices in order (padding tokens: one-token documents)."""
    order = torch.argsort(doc, stable=True)
    _, counts = torch.unique_consecutive(doc[order], return_counts=True)
    return list(torch.split(order, counts.tolist()))


def gate_indicator(attr: torch.Tensor, idx: torch.Tensor) -> torch.Tensor:
    """The INTENT term's indicator among the tokens ``idx`` of one document, ``[n, n]`` bool (rows the queries): the key an
    INTENT token (its packed source id `spec_data.INTENT_SRC`) and the query not one (module docs "The INTENT term")."""
    s = (attr[idx].to(torch.int64) >> 8) & 0xFFFF
    return (s[None, :] == S.INTENT_SRC) & (s[:, None] != S.INTENT_SRC)


def doc_attn_reference(qkv: torch.Tensor, attr: torch.Tensor, doc: torch.Tensor, beta_same: torch.Tensor, beta_src: torch.Tensor,
                       beta_sib: torch.Tensor | None, heads: int, round_bias_bf16: bool = False,
                       beta_intent: torch.Tensor | None = None) -> torch.Tensor:
    """`doc_attn`'s result in float64 on the CPU, document by document (module docs): ``[T, d]`` float64. ``beta_intent``:
    the INTENT term, last in the float32 sum (None: no term)."""
    T, d3 = qkv.shape
    d = d3 // 3
    dh = d // heads
    x = qkv.detach().to("cpu", torch.float64).view(T, 3, heads, dh)
    attr, doc = attr.detach().cpu(), doc.detach().cpu()
    bs, bsrc = (b.detach().to("cpu", torch.float32) for b in (beta_same, beta_src))
    bsib = None if beta_sib is None else beta_sib.detach().to("cpu", torch.float32)
    bint = None if beta_intent is None else beta_intent.detach().to("cpu", torch.float32)
    out = torch.zeros(T, heads, dh, dtype=torch.float64)
    for idx in documents(doc):
        same, srcrel, sib = relation_indicators(attr, idx)
        bias = torch.where(same, bs[:, None, None], 0.0) + torch.where(srcrel, bsrc[:, None, None], 0.0)  # [H, n, n] float32
        if bsib is not None:
            bias = bias + torch.where(sib, bsib[:, None, None], 0.0)
        if bint is not None:
            bias = bias + torch.where(gate_indicator(attr, idx), bint[:, None, None], 0.0)
        if round_bias_bf16:
            bias = bias.to(torch.bfloat16)
        q, k, v = (x[idx, i].transpose(0, 1) for i in range(3))  # [H, n, dh]
        scores = q @ k.transpose(1, 2) / math.sqrt(dh) + bias.to(torch.float64)
        out[idx] = (torch.softmax(scores, -1) @ v).transpose(0, 1)
    return out.reshape(T, d)
