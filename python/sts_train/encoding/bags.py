"""The token bags of a compiled leaf pass as one Triton kernel (`TransformerAgent.use_kernels`' ``fused_featurizer``; the
fused featurizer brief's item 2(b), docs/research/2026-10-24-fused-featurizer-brief.md).

The token encoder's bag of a token type is ``F.embedding_bag(idx [M, K], w, mode="sum", padding_idx=0)``: the sum of the
rows of the embedding weight ``w`` (row 0 zero) its K slots name, a slot of 0 naming no row. In a compiled pass it is an
extern kernel launched once per token type: Inductor cannot fuse it, each launch costs the compiled wrapper ~0.1 ms of host
(its argument checks, its offsets, its four outputs), and its kernel loads every slot's row, padding included (77% of the CARD
bags' slots and 89% of the ACTION bags' are padding at the leaf pass's rows). Written as gathers and an ordered sum instead,
Inductor fuses the bag into the mixer's LayerNorm, whose looped reduction gathers every row twice: the pass ran 50% slower
(notes/design.md "The leaf pass in fewer kernels").

`bags(idx, w)` is one Triton kernel behind `torch.library.triton_op` (Inductor launches it inside the compiled graph, and
fuses nothing into it): per program BLOCK_M bags by BLOCK_D columns, the slots in order, each slot's row loaded unless the
slot is 0, added to a float32 accumulator that starts at zero. The bag kernel adds the same rows in the same order from zero
and adds 0.0 for a padding slot, as the skipped load does here: the same sums, bit for bit, signed zeros included.
`bags_all(tables, w)` runs every token type's bags, by `LAYOUT`: "each" (the default) a launch per type, each type's sums a
buffer of its own: the compiled pass's outputs equal the pass of before bit for bit (tools/speed/combo_parity.py,
fused_probe.py); "one" every type's bags in one launch over the types' ``idx`` padded with zero slots to the largest K (ACTION's: 96 under the champion's encoding, 122 with ``route``),
the output split back by type: faster alone, but the compiled pass's float32 tokens of the three largest types (CARD, POTION,
ACTION) then moved in the last bits (not traced further; their eager sums are equal), so the pass is not bit for bit; "copy"
one launch copied out per type (as "one"). Measured alone (tools/speed/bag_bench.py, an RTX 5090, the leaf pass's bags of 8,192
rows): the bag kernel 2,144 us over 10 launches, this kernel 689 us over 10 ("each"), 434 us in one launch ("one").
"""

from __future__ import annotations

import torch

try:  # (an install without Triton has no fused featurizer: `use_kernels` refuses it off CUDA)
    import triton
    import triton.language as tl
    from torch.library import triton_op, wrap_triton
except ImportError:  # pragma: no cover
    triton = None

# The kernel's tiles: BLOCK_M bags by BLOCK_D columns a program (tools/speed/bag_bench.py's autotune on an RTX 5090 picked
# 4 x 128 for the two big bags, CARD and ACTION, at 2-4 warps).
CONFIG = {"BLOCK_M": 4, "BLOCK_D": 128, "num_warps": 4}
# `bags_all`'s layout (module docs; tools/speed/fused_probe.py): "each" a launch per type, each type's sums a buffer of its own
# (the pass bit for bit); "one" every type's bags in one launch, the types' sums views of its output; "copy" one launch, each
# type's sums copied out of it.
LAYOUT = "each"

if triton is not None:

    @triton.jit
    def _bags_kernel(idx_ptr, w_ptr, out_ptr, M, K: tl.constexpr, D: tl.constexpr, BLOCK_M: tl.constexpr, BLOCK_D: tl.constexpr):
        pm = tl.program_id(0)
        pd = tl.program_id(1)
        rows = pm * BLOCK_M + tl.arange(0, BLOCK_M)
        cols = pd * BLOCK_D + tl.arange(0, BLOCK_D)
        rmask = rows < M
        cmask = cols < D  # (a width below the tile's: the test agents' d_model 32)
        rows64 = rows.to(tl.int64)  # (the offsets in int64: an int32 row offset wraps past 2^31 elements of idx or out)
        acc = tl.zeros([BLOCK_M, BLOCK_D], dtype=tl.float32)
        for k in tl.static_range(K):
            i = tl.load(idx_ptr + rows64 * K + k, mask=rmask, other=0).to(tl.int64)
            v = tl.load(w_ptr + i[:, None] * D + cols[None, :], mask=(rmask & (i != 0))[:, None] & cmask[None, :], other=0.0)
            acc += v
        tl.store(out_ptr + rows64[:, None] * D + cols[None, :], acc, mask=rmask[:, None] & cmask[None, :])

    @triton_op("sts_train::bags", mutates_args={})
    def bags(idx: torch.Tensor, w: torch.Tensor) -> torch.Tensor:
        """``F.embedding_bag(idx, w, mode="sum", padding_idx=0)`` for ``idx [M, K]`` int32 (or int64) and ``w [R, D]``
        float32 (row 0 zero), both contiguous on one CUDA device: bit for bit (module docs). The ranks, layouts, dtypes and
        devices are checked (`torch._check`, which holds under fake tracing too: a non-contiguous argument would otherwise
        sum the wrong rows in silence, a bfloat16 weight return float32 sums of it); the slots' range (below R) is the
        caller's, as the featurizer's tables keep it (the kernel has no device assert: a slot past R reads outside ``w``)."""
        torch._check(idx.dim() == 2 and w.dim() == 2, lambda: f"bags: idx [M, K] and w [R, D], not {tuple(idx.shape)} and {tuple(w.shape)}")
        torch._check(idx.dtype in (torch.int32, torch.int64), lambda: f"bags: idx int32 or int64 (the slots), not {idx.dtype}")
        torch._check(w.dtype == torch.float32, lambda: f"bags: w float32 (the kernel's float32 sums), not {w.dtype}")
        torch._check(idx.is_contiguous() and w.is_contiguous(), lambda: "bags: idx and w contiguous (the kernel addresses them by row)")
        torch._check(idx.is_cuda and w.device == idx.device, lambda: f"bags: idx and w on one CUDA device, not {idx.device} and {w.device}")
        M, K = idx.shape
        D = w.shape[1]
        out = torch.empty((M, D), device=w.device, dtype=torch.float32)

        def grid(meta):
            return (triton.cdiv(M, meta["BLOCK_M"]), triton.cdiv(D, meta["BLOCK_D"]))

        wrap_triton(_bags_kernel)[grid](idx, w, out, M, K, D, BLOCK_M=CONFIG["BLOCK_M"], BLOCK_D=CONFIG["BLOCK_D"],
                                        num_warps=CONFIG["num_warps"])
        return out


def bags_all(tables: list[torch.Tensor], w: torch.Tensor) -> list[torch.Tensor]:
    """Every token type's bags through `bags`, by `LAYOUT` (module docs): a launch per type (the default), or one launch
    over ``tables`` (the types' ``idx [M_t, K_t]`` int32) padded to the largest K with zero slots and stacked, the sums
    split back by type; returns the types' sums ``[M_t, D]`` in the same order."""
    if LAYOUT == "each":
        return [bags(t.contiguous(), w.contiguous()) for t in tables]
    K = max(t.shape[1] for t in tables)
    flat = torch.cat([torch.nn.functional.pad(t, (0, K - t.shape[1])) for t in tables]).contiguous()
    parts = list(torch.split(bags(flat, w.contiguous()), [t.shape[0] for t in tables]))
    return [p.clone() for p in parts] if LAYOUT == "copy" else parts
