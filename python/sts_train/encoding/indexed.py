"""Share the token mixer's output for identical, unweighted bags during AMP inference.
Also sum a ROOM token's four weighted bags in one pass over their shared slots.

A batch can contain tens of thousands of copies of the same card. A hash gives each bag
a candidate representative. Compare the *entire ordered list of indices*, including repeats
and padding, before sharing. A colliding row that differs is processed independently. The
choice of bucket winner only affects how much work is saved. All rows see the same arithmetic.

The number of representatives stays on the GPU. Scratch buffers and launches have capacity
for every row to be different, so CUDA graph replays work for different mixes of cards. No
weights, observations or embeddings are retained between calls. This path assumes indices
in range, like the featurizer's existing fused sum.
"""

from __future__ import annotations

import torch

try:
    import triton
    import triton.language as tl
    from torch.library import triton_op, wrap_triton
    from triton.language.extra.cuda import libdevice
except ImportError:  # pragma: no cover
    triton = None


# These tables repeat often in search. Explicit reduction layouts keep padding
# changes from also changing the normalization of the shared rows.
# ROOM has a weighted path. Fractional entries use the standard code.
TYPES = ("CARD", "POWER", "RELIC", "INTENT", "ACTION", "OPTION")


def small_macro_mixers(rows: int, caps: dict[str, int]) -> tuple[str, ...]:
    """Which reference macro mixers use two warps per 256-wide row.

    The pinned CUDA combo compiler groups equal reductions by the first
    member's size hint. A hint below 1024 after power-of-two rounding
    (at most 512 slots) selects two warps instead of one. Slot counts of
    0 and 1 compile as 2. This is a rounding match for the Phase 2 recipe,
    not a guarantee across compilers or cards.
    """
    groups = (("PLAYER",), ("MONSTER", "INTENT", "POWER", "RELIC"), ("POTION", "ORB"),
              ("CARD", "ACTION"), ("OPTION",), ("ROOM",))
    sizes = {"PLAYER": rows, **caps}
    return tuple(name for group in groups if sizes.get(group[0], 1024) <= 512 for name in group)


if triton is not None:

    @triton.jit(do_not_specialize=["M"])
    def _candidates(idx, bucket, winner, M, K: tl.constexpr, WIDTH: tl.constexpr, ROWS: tl.constexpr):
        i = tl.program_id(0) * ROWS + tl.arange(0, ROWS)
        j = tl.arange(0, WIDTH)
        v = tl.load(idx + i[:, None] * K + j[None, :], (i[:, None] < M) & (j[None, :] < K), 0).to(tl.uint32)
        w = j.to(tl.uint32) * 0x9e3779b9 + 0x85ebca6b
        w = (w ^ (w >> 16)) * 0x85ebca6b
        h = tl.sum(v * (w | 1), axis=1).to(tl.uint32)
        h = (h ^ (h >> 16)) * 0x7feb352d
        h = (h ^ (h >> 15)) * 0x846ca68b
        b = (((h ^ (h >> 16)).to(tl.uint64) * (2 * M).to(tl.uint64)) >> 32).to(tl.int32)
        tl.store(bucket + i, b, i < M)
        # Elect the last occurrence in each occupied bucket, even with concurrent writers.
        tl.atomic_max(winner + b, i, mask=i < M, sem="relaxed")

    @triton.jit(do_not_specialize=["M"])
    def _representatives(idx, bucket, winner, take, source, count, M, K: tl.constexpr, WIDTH: tl.constexpr, ROWS: tl.constexpr):
        i = tl.program_id(0) * ROWS + tl.arange(0, ROWS)
        j = tl.arange(0, WIDTH)
        b = tl.load(bucket + i, i < M, 0)
        p = tl.load(winner + b, i < M, 0)
        mask = (i[:, None] < M) & (j[None, :] < K)
        a = tl.load(idx + i[:, None] * K + j[None, :], mask, 0)
        c = tl.load(idx + p[:, None] * K + j[None, :], mask, 0)
        same = tl.max((a != c).to(tl.int32), 1) == 0
        keep = ((i == p) | ~same) & (i < M)
        n = keep.to(tl.int32)
        start = tl.atomic_add(count, tl.sum(n, axis=0), sem="relaxed")
        tl.store(take + start + tl.cumsum(n, 0) - 1, i, keep)
        tl.store(source + i, tl.where(same, p, i), i < M)

    @triton.jit
    def _ordered_sum(idx, take, count, weight, raw, K: tl.constexpr, ROWS: tl.constexpr):
        n = tl.load(count)
        start = tl.program_id(0) * ROWS
        if start >= n:
            return
        i = start + tl.arange(0, ROWS)
        row = tl.load(take + i, i < n, 0)
        j = tl.arange(0, 256)
        x = tl.full((ROWS, 256), 0., tl.float32)
        # Preserve the slot order without unrolling an entire 144-entry card bag.
        for group in range(tl.cdiv(K, 8)):
            for lane in tl.static_range(0, 8):
                k = group * 8 + lane
                entry = tl.load(idx + row * K + k, (i < n) & (k < K), 0)
                x += tl.load(weight + entry[:, None] * 256 + j[None, :], (entry != 0)[:, None], 0.)
        tl.store(raw + i[:, None] * 256 + j[None, :], x, (i < n)[:, None])

    @triton.jit
    def _normalize(raw, count, weight, bias, out, ROWS: tl.constexpr):
        n = tl.load(count)
        start = tl.program_id(0) * ROWS
        if start >= n:
            return
        i = start + tl.arange(0, ROWS)
        j = tl.arange(0, 256)
        offsets = i[:, None] * 256 + j[None, :]
        x = tl.load(raw + offsets, (i < n)[:, None], 0.)
        x = x - tl.sum(x, 1)[:, None] / 256.
        inv = libdevice.rsqrt(tl.sum(x * x, 1) / 256. + 1.e-5)
        y = x * inv[:, None] * tl.load(weight + j)[None, :] + tl.load(bias + j)[None, :]
        tl.store(out + offsets, y, (i < n)[:, None])

    @triton.jit
    def _linear(x, weight, bias, count, take, raw, out, UP: tl.constexpr, HIDDEN: tl.constexpr,
                BM: tl.constexpr, BN: tl.constexpr, BK: tl.constexpr):
        n = tl.load(count)
        start = tl.program_id(0) * BM
        if start >= n:
            return
        i = start + tl.arange(0, BM)
        j = tl.program_id(1) * BN + tl.arange(0, BN)
        K: tl.constexpr = 256 if UP else HIDDEN
        N: tl.constexpr = HIDDEN if UP else 256
        acc = tl.zeros((BM, BN), tl.float32)
        for k in range(K // BK):
            col = k * BK + tl.arange(0, BK)
            a = tl.load(x + i[:, None] * K + col[None, :], (i < n)[:, None], 0.)
            w = tl.load(weight + j[:, None] * K + col[None, :]).to(tl.bfloat16)
            acc = tl.dot(a, tl.trans(w), acc)
        # Keep both linear layers' BF16 rounding points. This GELU uses erf even when
        # the transformer uses the cuBLASLt GELU epilogue.
        acc += tl.load(bias + j).to(tl.bfloat16).to(tl.float32)[None, :]
        y = acc.to(tl.bfloat16).to(tl.float32)
        if UP:
            y = y * .5 * (1. + tl.erf(y * 0.7071067811865476))
            tl.store(out + i[:, None] * N + j[None, :], y, (i < n)[:, None])
        else:
            dest = tl.load(take + i, i < n, 0)
            skip = tl.load(raw + i[:, None] * 256 + j[None, :], (i < n)[:, None], 0.)
            tl.store(out + dest[:, None] * N + j[None, :], y + skip, (i < n)[:, None])

    @triton_op("sts_train::indexed_mixer", mutates_args={})
    def mixer(idx: torch.Tensor, weight: torch.Tensor, gamma: torch.Tensor, beta: torch.Tensor, up: torch.Tensor,
              up_bias: torch.Tensor, down: torch.Tensor, down_bias: torch.Tensor, small: bool = False) -> torch.Tensor:
        """Sum the bags in slot order, then apply the token mixer's residual branch and restore the original order."""
        torch._check(idx.is_cuda and idx.ndim == 2 and idx.is_contiguous() and idx.dtype == torch.int32,
                     lambda: "indexed mixer expects a contiguous CUDA int32 [M, K] index table")
        m, k = idx.shape
        torch._check(0 < k <= 256 and m * k < 2**31 and m * 512 < 2**31 and weight.numel() < 2**31,
                     lambda: "indexed mixer needs K in [1, 256] and flat offsets fitting int32")
        hidden = up.shape[0]
        torch._check(hidden in (256, 512), lambda: "indexed mixer expects hidden width 256 or 512")
        shapes = ((weight, (weight.shape[0], 256)), (gamma, (256,)), (beta, (256,)), (up, (hidden, 256)),
                  (up_bias, (hidden,)), (down, (256, hidden)), (down_bias, (256,)))
        for tensor, shape in shapes:
            torch._check(tensor.device == idx.device and tensor.is_contiguous() and tensor.dtype == torch.float32
                         and tuple(tensor.shape) == shape, lambda: "indexed mixer needs contiguous FP32 weights on the indices' GPU")
        if m == 0:
            return weight.new_empty((0, 256))
        count = idx.new_zeros((1,))
        bucket, winner = idx.new_empty((m,)), idx.new_zeros((m * 2,))
        take, source = idx.new_empty((m,)), idx.new_empty((m,))
        width = triton.next_power_of_2(k)
        rows = min(128, 4096 // width)
        grid = (triton.cdiv(m, rows),)
        wrap_triton(_candidates)[grid](idx, bucket, winner, m, k, width, rows)
        wrap_triton(_representatives)[grid](idx, bucket, winner, take, source, count, m, k, width, rows)
        raw = weight.new_empty((m, 256))
        h = torch.empty_like(raw, dtype=torch.bfloat16)
        u = h.new_empty((m, hidden))
        out = torch.empty_like(raw)
        wrap_triton(_ordered_sum)[(triton.cdiv(m, 8),)](idx, take, count, weight, raw, k, 8, num_warps=4)
        # Match the reduction selected for the corresponding group of mixer
        # inputs in the reference macro pass. Sharing a row must not change it.
        if small:
            wrap_triton(_normalize)[(m,)](raw, count, gamma, beta, h, 1, num_warps=2)
        else:
            wrap_triton(_normalize)[(triton.cdiv(m, 4),)](raw, count, gamma, beta, h, 4, num_warps=1)
        blocks = triton.cdiv(m, 64)
        wrap_triton(_linear)[(blocks, hidden // 128)](h, up, up_bias, count, take, raw, u, True, hidden, 64, 128, 64,
                                                      num_warps=4, num_stages=3)
        wrap_triton(_linear)[(blocks, 2)](u, down, down_bias, count, take, raw, out, False, hidden, 64, 128, 64,
                                          num_warps=4, num_stages=3)
        return out.index_select(0, source)


    @triton.jit
    def _room_kernel(ref, prob, group, enc, w, out, M, K: tl.constexpr):
        # One warp owns one ROOM row. Every type keeps its ordered FP32 accumulator.
        row = tl.program_id(0)
        col = tl.arange(0, 256)
        a = tl.zeros((256,), tl.float32)
        b = tl.zeros((256,), tl.float32)
        c = tl.zeros((256,), tl.float32)
        d = tl.zeros((256,), tl.float32)
        for base in range(tl.cdiv(K, 4)):
            for h in tl.static_range(4):
                k = base * 4 + h
                off = row * K + k
                kind = tl.load(group + off, k < K, -1).to(tl.int32)
                i = tl.load(ref + off, k < K, 0).to(tl.int32)
                valid = (kind >= 0) & (kind < 4) & (i != 0)
                p = tl.load(prob + off, valid, 0.).to(tl.float32)
                table = tl.where(kind < 2, enc + i * 256, w + i * 256)
                v = tl.load(table + col, valid, 0.)
                a = tl.where(kind == 0, tl.fma(v, p, a), a)
                b = tl.where(kind == 1, tl.fma(v, p, b), b)
                c = tl.where(kind == 2, tl.fma(v, p, c), c)
                d = tl.where(kind == 3, tl.fma(v, p, d), d)
        tl.store(out + row * 256 + col, a)
        tl.store(out + (M + row) * 256 + col, b)
        tl.store(out + (2 * M + row) * 256 + col, c)
        tl.store(out + (3 * M + row) * 256 + col, d)

    @triton_op("sts_train::room_sums", mutates_args={})
    def room_sums(ref: torch.Tensor, prob: torch.Tensor, group: torch.Tensor, enc: torch.Tensor, w: torch.Tensor) -> torch.Tensor:
        """Four weighted sums from Featurizer._bags in [4, M, 256]. Slot ids are valid for their own
        table only. Encounter groups use enc and the room and event groups use w. Ignore padding id 0.
        As in the compiled embedding bags, cast each probability to FP32 before multiplying.
        """
        torch._check(ref.ndim == 2 and ref.is_cuda and ref.dtype == torch.int64,
                     lambda: "room_sums expects CUDA int64 [M, K] references")
        m, k = ref.shape
        torch._check(prob.shape == group.shape == ref.shape and prob.dtype == torch.float64 and group.dtype == torch.int64,
                     lambda: "room_sums expects matching float64 probabilities and int64 groups")
        for t in (enc, w):
            torch._check(t.dtype == torch.float32 and t.ndim == 2 and t.shape[1] == 256 and t.numel() < 2**31,
                         lambda: "room_sums needs 256-wide FP32 tables with int32 offsets")
        for t in (ref, prob, group, enc, w):
            torch._check(t.is_contiguous() and t.device == ref.device, lambda: "room_sums needs contiguous tensors on one GPU")
        torch._check(m * 1024 < 2**31 and m * k < 2**31, lambda: "room_sums needs int32 offsets")
        out = w.new_empty((4, m, 256))
        if m:
            wrap_triton(_room_kernel)[(m,)](ref, prob, group, enc, w, out, m, k, num_warps=1, num_stages=2)
        return out
