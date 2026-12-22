"""The LayerNorm + GEMM kernels of a transformer block (`model.Block`) as three Triton kernels (the fused leaf pass,
docs/research/2026-11-07-fused-leaf-pass-design.md; this module's brief, docs/research/2026-11-07-fused-mlp-brief.md). Each is
a `torch.library.triton_op` (Inductor launches it inside a compiled graph and fuses nothing into it), with `torch._check`s on
the shapes, dtypes, layouts and devices, as `bags.bags` has them. The integration into `Block.forward_jagged` is a later brief:
this module delivers the kernels, their plain-torch references (`ref_ln_linear`, `ref_linear_res`, `ref_ln_mlp`: the eager
formulas with the same rounding points, for the tests) and a bench (tools/speed/fused_mlp_bench.py).

- `ln_linear(x, ln_w, ln_b, eps, w, b)`: ``LayerNorm(x) @ w.T + b`` -> ``[T, N]`` bfloat16 (``ln1`` + ``qkv``, N = 3d). Each
  program reads its rows whole: the LayerNorm wants the row.
- `linear_res(x, a, w, b)`: ``x + (a @ w.T + b)`` in x's dtype (``proj`` + the residual, until the attention kernel takes
  the projection into its epilogue).
- `ln_mlp(x, ln_w, ln_b, eps, w_up, b_up, w_down, b_down)`: ``x + W_down gelu(W_up LayerNorm(x) + b_up) + b_down`` in x's
  dtype (``ln2`` + the GELU MLP + the residual): the hidden width in chunks of BLOCK_H, the hidden activation never leaving
  the program.

Shapes and dtypes. ``x [T, d]`` is the residual stream, bfloat16 or float32 (both work; **the dtype decides the stores**,
not the arithmetic: under the leaf passes' amp the stream enters in either). ``d`` is a power of two from 32 to 256 (256 at
the real network, 32 or 64 at the test agents; the program's accumulator is ``[BLOCK_M, d]`` float32 and the row's residual
and LayerNorm are local to it, so ``d`` is one tile). The GEMM operands (the weights as nn.Linear lays them out, ``[out, in]``;
``a``) come in bfloat16 on the bfloat16 path (the real passes: cast once, outside, as autocast casts a linear's inputs; a
float32 operand is refused there, since its tiles would take twice the shared memory and L2 traffic) and in bfloat16 or
float32 under ``ieee`` (cast to float32 inside the kernel); the biases and LayerNorm parameters float32. The hidden width
``Hd`` is a multiple of the card's BLOCK_H (`CONFIG`; 64 today), or itself a power of two from 16 to it (the chunk shrinks to it).
Everything contiguous, on one CUDA device. ``T`` is anything (a tile's rows past T are masked); T 0 returns an empty output.

Numerics: autocast's rounding points. `Block.forward_jagged` under autocast bfloat16 computes, per branch: LayerNorm in float32
(the statistics, the biased variance, eps, the affine) -> the linear's input rounded to bfloat16 -> a bfloat16 GEMM with
float32 accumulation and the bias in the epilogue -> the output rounded to bfloat16 -> (the MLP: the GELU on the bfloat16
pre-activation, in float32, rounded to bfloat16 -> the second GEMM -> bfloat16) -> the residual add in float32, stored in the
stream's dtype (a bfloat16 stream rounds the sum). The kernels keep those rounding points: the LayerNorm output is rounded
to bfloat16 before the dot, in both LayerNorm kernels (`ln_linear`, `ln_mlp`); each GEMM output is rounded once to bfloat16
(`ln_linear`'s output; `linear_res`'s and `ln_mlp`'s ``y`` before the residual add, which is then done in float32 and
stored in x's dtype). Two departures, and the orders:
- **the biases are added in float32 unrounded** (autocast rounds a linear's bias to bfloat16 first: a difference of at most
  half a bfloat16 ulp of the bias, below the output's own rounding);
- **the GELU is the erf GELU (`nn.GELU()`'s definition; `tl.erf` through libdevice) on the float32 accumulator plus bias,
  rounded once** (autocast rounds the pre-activation to bfloat16, applies the GELU, and rounds again: one rounding fewer
  here; the cuBLASLt flag `model.fused_gelu_linear` rounds once too but with the tanh approximation, which sits up to ~5e-4
  from erf near |u| 2.5: 4.7e-4 measured on a test block's pre-activations);
- the accumulation orders are the kernels' own (a GEMM's partial sums by K chunk; the LayerNorm's two-pass statistics
  against torch's Welford: a last-bit difference in a row's mean flips a few of its normalised values' roundings).
A compiled call (torch.compile) equals the eager call bit for bit: the same kernel source and tiles; ``eps`` is cast to float32
inside the kernel because Inductor passes a Python float as float64 where the eager launch passes float32.
The results differ from autocast's path by one bfloat16 rounding here and there (tools/speed/fused_mlp_bench.py and the tests
report the largest differences): a numerics flag at the integration, never bit for bit.

The float32 variant (``ieee=True``). For the tests: the same kernels with float32 GEMM operands and ``input_precision="ieee"``
dots (FMA, no tensor cores) and **no bfloat16 rounding anywhere** (`ln_linear`'s output float32): the eager float32
`Block.forward_jagged`'s arithmetic, which the tests check within 1e-5 per kernel and 1e-4 for a whole block. It runs on
`CONFIG_IEEE`'s small tiles (float32 operand tiles are twice the shared memory), speed irrelevant. The default is the bfloat16
path above: bfloat16 operands on the tensor cores.

Cards and paths. `CONFIG` is keyed by the card's family (`card`: the compute capability: "sm_100" datacenter Blackwell, the
B200 and xxxxxx; "sm_120" consumer Blackwell, the RTX 5090; every other card is "other" and takes the sm_120 table through `table`,
its plain kernels alone: `TMA_CARDS` names the two Blackwell families) and each kernel's entry names its path and holds both
paths' tiles; `PATH_OVERRIDE` forces one (the bench's A/B, the tests of the other path); every launch goes through a
one-configuration `triton.autotune` wrapper (`_kernel_at`) because Inductor launches a bare jit function at its own warps and
stages (fused_attn's finding), and with `AUTOTUNE` through the multi-configuration autotuners over `configs()` (the per-card
retune tool: keyed on the shapes, not on T). The two paths are one numerics class: the same rounding points, each within one
ulp of the rounded quantities plus the LayerNorm statistics' flip term (the plain kernels' chunked statistics against the TMA
kernels' whole-row ones: `ln_linear` plain against TMA 0.014-0.038% of the elements apart, at most 7.8e-3, measured by the
review on the 5090; `ln_mlp` bit-identical between the paths); the TMA kernels run the bfloat16 path alone (`select` never
routes the float32 variant to them).
- The plain kernels (``path`` "plain"; the 5090's): plain loads with masks. One program is BLOCK_M rows by the whole ``d``
  (`linear_res`, `ln_mlp`) or by BLOCK_N output columns (`ln_linear`: a one-dimensional grid with the column tile fastest, so
  a row tile's column programs run back to back and ``x`` is read from HBM once). The LayerNorm statistics are computed once
  per row tile (two chunked float32 passes: the mean, then the centred variance); K is taken whole at ``BLOCK_K = d`` (the
  normalised rows computed once; `ln_mlp` keeps them across the hidden chunks) or in BLOCK_K chunks, each recomputed from an
  L2-hot reload of ``x`` (Triton cannot slice a register tensor along K; the float32 variant's small tiles and the 5090's
  `ln_linear` at BLOCK_K 128, where the whole-K tile would not fit its 99 KB of shared memory with the pipeline's buffers).
- The TMA kernels (``path`` "tma"; the B200's): `tl.make_tensor_descriptor` for ``x`` (one ``[BLOCK_M, d]`` tile per program,
  normalised in registers once; rows past T zero-filled), for the weight tiles (``[BLOCK_N, d]`` of ``w``, ``[BLOCK_H, d]``
  of ``w_up`` and ``[d, BLOCK_H]`` of ``w_down``), streamed TMA -> shared memory -> tcgen05 MMA through `tl.range` loops
  ``num_stages`` deep, warp-specialized under ``WS``, and for the output (TMA stores clip the rows past T). Verified in the
  PTX (TRITON_KERNEL_DUMP on the B200): `_ln_mlp_tma_kernel` 56 tcgen05.mma, 9 cp.async.bulk.tensor, 49 mbarrier, no
  ldmatrix; `_ln_linear_tma_kernel` 32, 6, 25. The TMA kernels run on the 5090 too (slower than its plain ones), the
  tests cover both paths on both cards. `triton.set_allocator` is set at import (the descriptors' workspace).

Measured on xxxxxx's RTX 5090 (idle; tools/speed/fused_mlp_bench.py --calls 10, 2026-11-07; T 398,336, d 256, Hd 1024, the
stream and weights bfloat16; the torch equivalents under torch.compile with autocast bfloat16, as the leaf pass runs them):
`ln_linear` torch LayerNorm + addmm 1.174 ms -> 0.965 (1.22x; BLOCK_M 64, BLOCK_N 128, BLOCK_K 128, 4 warps, 3 stages);
`linear_res` torch addmm + add 0.704 -> 0.417 (1.69x; BLOCK_M 64, BLOCK_K 64, 4 warps, 3 stages); `ln_mlp` torch LayerNorm +
addmm + GELU + addmm + add 3.801 -> 2.590 (1.47x), the cuBLASLt GELU-epilogue path (`model.fused_gelu_linear`, the flag of
today) 2.710 -> 1.05x (BLOCK_M 64, BLOCK_H 64, K whole, 8 warps, 1 stage). A block's three: 3.97 ms against 5.68 (the plain
path) or 4.59 (with the cuBLASLt GELU). The autotuner's other forms (BLOCK_K chunks for `ln_mlp`, one program per row tile
looping over `ln_linear`'s column tiles, 128-row tiles) were level or lost; the TMA kernels there: `ln_mlp` 0.67 against 0.41 ms
at 65k tokens. The 5090's MLP GEMMs run near its tensor peak in cuBLAS too (the design's "Why"), so the gain is the
LayerNorm, cast and residual traffic, as the brief expected.

Measured on a B200 (`b200f`, idle; --calls 10; the same shapes): `ln_linear` torch 0.236 ms -> 0.438 (the TMA kernel:
BLOCK_M 128, BLOCK_N 128, 8 warps, 2 stages; the plain kernel 0.929; iteration 1's 0.958): 1.86x slower; `linear_res` torch
0.173 -> 0.206 (plain, BLOCK_M 64, BLOCK_K 64, 8 warps, 3 stages): 1.19x slower; `ln_mlp` torch 1.045, the cuBLASLt
GELU-epilogue path 0.758 -> 1.001 (the TMA kernel: BLOCK_M 128, BLOCK_H 64, 8 warps, 2 stages; the plain kernel 1.230;
iteration 1's 1.977): 1.32x slower than the cuBLASLt path. **On datacenter Blackwell the fused kernels lose to cuBLAS**, and
the loss is structural rather than a tiling matter: every TMA configuration (BLOCK_H 32-128, 1-4 stages, warp specialization
on or off, 16 warps 3-4x worse) lands within 10% of 1.0 ms, and an ablation of `ln_mlp` (the same kernel with parts removed,
the B200, raw kernel times) shows the MMAs are free and the scalar chain is the cost: as written 1.018 ms; without the second
MMA 1.075; without the first MMA 1.054; without the GELU 0.690; the tanh approximation instead of erf 0.851; the prologue and
epilogue alone (the LayerNorm, the x tile, the store; one CTA per SM, so no overlap between programs) 0.216. Each hidden chunk
runs the serialized chain MMA -> TMEM -> registers -> GELU -> shared memory -> MMA, ~2.4 us a chunk at 8 warps, and Triton
3.7.1 offers nothing to overlap it (a manual software pipeline issuing the next chunk's MMA before the GELU compiled but did
not help: 1.12 ms; at 2+ stages the pipeliner cannot predicate the TMA store in `ln_linear`'s loop). cuBLASLt's GELU-epilogue
kernels run warp-specialized consumer groups that overlap one tile's epilogue with the next's MMA. Even without any
activation the kernel (0.69 ms) would not reach 1.3x over the cuBLASLt path (0.58 ms): the integration keeps cuBLAS for the
MLP there and ships the attention kernel alone; the fused kernels stay the 5090's and the per-card table the switch.
"""

from __future__ import annotations

import torch
import torch.nn.functional as F

try:  # (an install without Triton has no fused kernels: the integration refuses them off CUDA)
    import triton
    import triton.language as tl
    from torch.library import triton_op, wrap_triton
except ImportError:  # pragma: no cover
    triton = None
else:
    try:
        from triton.language.extra.cuda import libdevice
    except ImportError:  # pragma: no cover
        libdevice = None  # Only the tower readout needs CUDA libdevice.

# The kernels' tiles, per card (`card`: the device's compute capability; module docs "Cards and paths") and per path:
# "plain" (plain loads and masks: the RTX 5090's kernels) or "tma" (TMA descriptors streaming the weight tiles, Blackwell's
# tcgen05 MMA fed from shared memory: the B200/xxxxxx kernels). Keys: BLOCK_M rows a program; BLOCK_N output columns
# (`ln_linear`; clamped to the next power of two above N); BLOCK_K the plain kernels' K chunk (clamped to d; at d the K is
# whole and the normalised rows are computed once and kept, else recomputed per dot); BLOCK_H the hidden chunk (`ln_mlp`;
# clamped to Hd); WS warp specialization of the TMA kernels' loop (`tl.range(warp_specialize=)`); BLOCK_M_FP32 the TMA
# kernels' rows for a float32 stream (its tile is twice the bytes); the warps and the pipeline's stages.
CONFIG = {
    "sm_120": {  # the RTX 5090 (consumer Blackwell: 99 KB of shared memory a block, mma.sync): the plain kernels win there
        "ln_linear": {"path": "plain",
                      "plain": {"BLOCK_M": 64, "BLOCK_N": 128, "BLOCK_K": 128, "num_warps": 4, "num_stages": 3},
                      "tma": {"BLOCK_M": 64, "BLOCK_M_FP32": 32, "BLOCK_N": 128, "WS": False, "num_warps": 4, "num_stages": 1}},
        "linear_res": {"path": "plain", "plain": {"BLOCK_M": 64, "BLOCK_K": 64, "num_warps": 4, "num_stages": 3}},
        "ln_mlp": {"path": "plain",
                   "plain": {"BLOCK_M": 64, "BLOCK_H": 64, "BLOCK_K": 256, "num_warps": 8, "num_stages": 1},
                   "tma": {"BLOCK_M": 64, "BLOCK_M_FP32": 32, "BLOCK_H": 64, "WS": False, "num_warps": 4, "num_stages": 1}},
    },
    "sm_100": {  # the B200 / xxxxxx (227 KB of shared memory a block, TMA, tcgen05): the TMA kernels, which still trail cuBLAS there
        "ln_linear": {"path": "tma",
                      "plain": {"BLOCK_M": 128, "BLOCK_N": 128, "BLOCK_K": 256, "num_warps": 8, "num_stages": 1},
                      "tma": {"BLOCK_M": 128, "BLOCK_M_FP32": 64, "BLOCK_N": 128, "WS": False, "num_warps": 8, "num_stages": 2}},
        "linear_res": {"path": "plain", "plain": {"BLOCK_M": 64, "BLOCK_K": 64, "num_warps": 8, "num_stages": 3}},
        "ln_mlp": {"path": "tma",
                   "plain": {"BLOCK_M": 128, "BLOCK_H": 64, "BLOCK_K": 256, "num_warps": 8, "num_stages": 2},
                   "tma": {"BLOCK_M": 128, "BLOCK_M_FP32": 64, "BLOCK_H": 64, "WS": False, "num_warps": 8, "num_stages": 2}},
    },
}
# The float32 variant's tiles (``ieee=True``; module docs): the plain kernels at small tiles, so the float32 operand tiles fit
# the shared memory on every supported shape and card; its speed does not matter.
CONFIG_IEEE = {
    "ln_linear": {"BLOCK_M": 32, "BLOCK_N": 64, "BLOCK_K": 32, "num_warps": 4, "num_stages": 1},
    "linear_res": {"BLOCK_M": 32, "BLOCK_K": 32, "num_warps": 4, "num_stages": 1},
    "ln_mlp": {"BLOCK_M": 32, "BLOCK_H": 32, "BLOCK_K": 32, "num_warps": 4, "num_stages": 1},
}
# The constexpr tile keys of each (path, kernel): a launch's one-configuration autotuner carries them (`_kernel_at`).
TILE_KEYS = {
    ("plain", "ln_linear"): ("BLOCK_M", "BLOCK_N", "BLOCK_K"),
    ("plain", "linear_res"): ("BLOCK_M", "BLOCK_K"),
    ("plain", "ln_mlp"): ("BLOCK_M", "BLOCK_H", "BLOCK_K"),
    ("tma", "ln_linear"): ("BLOCK_M", "BLOCK_N", "WS"),
    ("tma", "ln_mlp"): ("BLOCK_M", "BLOCK_H", "WS"),
}
# The cards whose Triton build compiles the TMA kernels (`tl.make_tensor_descriptor`): the two Blackwell families, and the tests
# run both paths there. Consumer Blackwell takes them too, slower than its plain kernels (the 5090: ln_mlp 0.67 against 0.41 ms
# at 65k tokens; Triton lowers the descriptors there without the datacenter MMA), so its path stays plain. Every other card
# (`card`'s "other": an A100, an H100, a 4090) runs the sm_120 table's plain kernels and never a TMA one.
TMA_CARDS = ("sm_100", "sm_120")
# A path forced on every card ("plain" or "tma"; None: the card's): the bench's A/B and the tests of the other path.
PATH_OVERRIDE = None
# With AUTOTUNE on, the bfloat16 path's launches go through `triton.autotune` over `configs()` (the bench's switch).
AUTOTUNE = False
# The residual stream's widths the kernels support (module docs "Shapes and dtypes").
WIDTHS = (32, 64, 128, 256)
_STREAM = (torch.bfloat16, torch.float32)


def card(device=None) -> str:
    """The device's family: "sm_100" for datacenter Blackwell (compute capability 10: the B200, the xxxxxx), "sm_120" for consumer
    Blackwell (capability 12: the RTX 5090), "other" for anything else (`table` gives it the sm_120 tiles; `TMA_CARDS` excludes
    it: untested cards take the plain kernels alone)."""
    major = torch.cuda.get_device_capability(device)[0]
    return "sm_100" if major == 10 else "sm_120" if major == 12 else "other"


def table(device=None) -> dict:
    """`CONFIG`'s table for the device: its family's, the sm_120 one for every other card."""
    return CONFIG.get(card(device), CONFIG["sm_120"])


def select(name: str, x: torch.Tensor, ieee: bool) -> tuple[str, dict]:
    """The path and tiles a launch takes: the float32 variant's plain tiles under ``ieee``; else the card's entry for ``name``
    (`table`) at `PATH_OVERRIDE` or its own path (a kernel without that path keeps its own), the TMA rows for a float32 stream."""
    if ieee:
        return "plain", dict(CONFIG_IEEE[name])
    entry = table(x.device)[name]
    path = PATH_OVERRIDE if PATH_OVERRIDE in entry else entry["path"]
    cfg = dict(entry[path])
    if path == "tma" and x.dtype == torch.float32:
        cfg["BLOCK_M"] = cfg.pop("BLOCK_M_FP32", cfg["BLOCK_M"])
    cfg.pop("BLOCK_M_FP32", None)
    return path, cfg


def _operands(ieee: bool) -> tuple:
    """The GEMM operands' dtypes: bfloat16 on the bfloat16 path, bfloat16 or float32 under ``ieee`` (module docs)."""
    return (torch.bfloat16, torch.float32) if ieee else (torch.bfloat16,)


def configs(name: str, path: str = "plain") -> list:
    """The autotuner's candidates for kernel ``name`` on ``path``: the plain kernels at BLOCK_M in {64, 128}, BLOCK_N in {128,
    256}, BLOCK_H in {32, 64, 128}, BLOCK_K in {64, 128, 256}, 4-8 warps, 1-3 stages; the TMA kernels at BLOCK_M 128 with 8 warps
    and 64 with 4-8, BLOCK_N in {64, 128, 256}, BLOCK_H in {32, 64, 128}, warp specialization on and off, 1-3 stages (the shared
    memory bounds the stages: the compiler rejects what does not fit). `_prune` drops the ones a shape cannot take."""
    if path == "tma":
        if name == "ln_linear":
            cfgs = [triton.Config({"BLOCK_M": 128, "BLOCK_N": bn, "WS": ws}, num_warps=8, num_stages=s) for bn in (64, 128) for ws in (False, True) for s in (2, 3)]
            cfgs += [triton.Config({"BLOCK_M": 128, "BLOCK_N": 256, "WS": ws}, num_warps=8, num_stages=s) for ws in (False, True) for s in (1, 2)]
            cfgs += [triton.Config({"BLOCK_M": 64, "BLOCK_N": bn, "WS": False}, num_warps=w, num_stages=2) for bn in (128, 256) for w in (4, 8)]
            return cfgs
        if name == "ln_mlp":
            cfgs = [triton.Config({"BLOCK_M": 128, "BLOCK_H": bh, "WS": ws}, num_warps=8, num_stages=s) for bh in (32, 64) for ws in (False, True) for s in (2, 3)]
            cfgs += [triton.Config({"BLOCK_M": 128, "BLOCK_H": 128, "WS": ws}, num_warps=8, num_stages=s) for ws in (False, True) for s in (1, 2)]
            cfgs += [triton.Config({"BLOCK_M": 64, "BLOCK_H": bh, "WS": False}, num_warps=w, num_stages=2) for bh in (64, 128) for w in (4, 8)]
            return cfgs
        raise ValueError((name, path))
    if name == "ln_linear":
        return [triton.Config({"BLOCK_M": bm, "BLOCK_N": bn, "BLOCK_K": bk}, num_warps=w, num_stages=s)
                for bm in (64, 128) for bn in (128, 256) for bk, s in ((128, 2), (128, 3), (256, 1), (256, 2)) for w in (4, 8)]
    if name == "linear_res":
        return [triton.Config({"BLOCK_M": bm, "BLOCK_K": bk}, num_warps=w, num_stages=s)
                for bm in (64, 128) for bk in (64, 128, 256) for w in (4, 8) for s in (2, 3)]
    if name == "ln_mlp":
        return [triton.Config({"BLOCK_M": bm, "BLOCK_H": bh, "BLOCK_K": 256}, num_warps=w, num_stages=s)
                for bm in (64, 128) for bh in (32, 64, 128) for w in (4, 8) for s in (1, 2)] + [
                triton.Config({"BLOCK_M": 64, "BLOCK_H": 64, "BLOCK_K": 64}, num_warps=w, num_stages=s) for w in (4, 8) for s in (1, 2)]
    raise ValueError((name, path))


def _prune(cfgs, named_args, **kwargs):
    """The autotuner's candidates a shape can take: BLOCK_K at most d, BLOCK_N at most the next power of two above N, BLOCK_H
    dividing Hd."""
    d = kwargs["D"]
    n = named_args.get("N")
    hd = kwargs.get("HD")
    keep = []
    for c in cfgs:
        kw = c.kwargs
        if kw.get("BLOCK_K", 1) > d:
            continue
        if n is not None and kw.get("BLOCK_N", 1) > triton.next_power_of_2(n):
            continue
        if hd is not None and (kw.get("BLOCK_H", 1) > hd or hd % kw.get("BLOCK_H", 1)):
            continue
        keep.append(c)
    return keep or list(cfgs)  # (a shape below every tile, the test agents' d 32: the kernels mask the excess)


def _check_stream(name: str, x: torch.Tensor) -> None:
    torch._check(x.dim() == 2, lambda: f"{name}: x [T, d], not {tuple(x.shape)}")
    torch._check(x.dtype in _STREAM, lambda: f"{name}: x bfloat16 or float32 (the residual stream), not {x.dtype}")
    torch._check(x.shape[1] in WIDTHS, lambda: f"{name}: d one of {WIDTHS} (the program holds a row: module docs), not {x.shape[1]}")
    torch._check(x.is_contiguous(), lambda: f"{name}: x contiguous (the kernel addresses it by row)")
    torch._check(x.is_cuda, lambda: f"{name}: x on a CUDA device, not {x.device}")


def _check_tensor(name: str, what: str, t: torch.Tensor, shape: tuple, dtypes: tuple, like: torch.Tensor) -> None:
    torch._check(tuple(t.shape) == tuple(shape), lambda: f"{name}: {what} {tuple(shape)}, not {tuple(t.shape)}")
    torch._check(t.dtype in dtypes, lambda: f"{name}: {what} {' or '.join(str(d) for d in dtypes)}, not {t.dtype}")
    torch._check(t.is_contiguous(), lambda: f"{name}: {what} contiguous (the kernel addresses it by row)")
    torch._check(t.device == like.device, lambda: f"{name}: {what} on x's device {like.device}, not {t.device}")


def _check_ln(name: str, x: torch.Tensor, ln_w: torch.Tensor, ln_b: torch.Tensor) -> None:
    d = x.shape[1]
    _check_tensor(name, "the LayerNorm weight", ln_w, (d,), (torch.float32,), x)
    _check_tensor(name, "the LayerNorm bias", ln_b, (d,), (torch.float32,), x)


# ---- The references (plain torch, the kernels' rounding points; module docs "Numerics") ----------------------------------


def _operand(t: torch.Tensor, ieee: bool) -> torch.Tensor:
    """A GEMM operand as the kernel takes it into the dot: bfloat16 (autocast's rounding of a float32 one) or, under
    ``ieee``, float32; returned as float32 so the reference's matmul accumulates in float32 with exact products."""
    return t.float() if ieee else t.to(torch.bfloat16).float()


def _gemm_out(y: torch.Tensor, ieee: bool) -> torch.Tensor:
    """A GEMM's float32 output (the bias added) as autocast's path rounds it: to bfloat16, back to float32 for what follows."""
    return y if ieee else y.to(torch.bfloat16).float()


def ref_layer_norm(x: torch.Tensor, ln_w: torch.Tensor, ln_b: torch.Tensor, eps: float, ieee: bool = False) -> torch.Tensor:
    """The LayerNorm as the kernels compute it: float32 statistics and affine, the output rounded to bfloat16 (returned as
    float32) unless ``ieee``."""
    return _operand(F.layer_norm(x.float(), (x.shape[1],), ln_w, ln_b, eps), ieee)


def gelu_erf(u: torch.Tensor) -> torch.Tensor:
    """`nn.GELU()`'s erf GELU in the tensor's dtype (float32 here)."""
    return F.gelu(u)


def ref_ln_linear(x, ln_w, ln_b, eps: float, w, b, ieee: bool = False) -> torch.Tensor:
    """`ln_linear`'s formula in plain torch with its rounding points (module docs)."""
    h = ref_layer_norm(x, ln_w, ln_b, eps, ieee)
    y = h @ _operand(w, ieee).t() + b
    return y if ieee else y.to(torch.bfloat16)


def ref_linear_res(x, a, w, b, ieee: bool = False) -> torch.Tensor:
    """`linear_res`'s formula in plain torch with its rounding points (module docs)."""
    y = _gemm_out(_operand(a, ieee) @ _operand(w, ieee).t() + b, ieee)
    return (x.float() + y).to(x.dtype)


def ref_ln_mlp(x, ln_w, ln_b, eps: float, w_up, b_up, w_down, b_down, ieee: bool = False) -> torch.Tensor:
    """`ln_mlp`'s formula in plain torch with its rounding points (module docs): the erf GELU on the float32 pre-activation,
    rounded once."""
    h = ref_layer_norm(x, ln_w, ln_b, eps, ieee)
    u = _operand(gelu_erf(h @ _operand(w_up, ieee).t() + b_up), ieee)
    y = _gemm_out(u @ _operand(w_down, ieee).t() + b_down, ieee)
    return (x.float() + y).to(x.dtype)


if triton is not None:

    @triton.jit
    def _tower_norm_kernel(x, w, b, out, T, eps: tl.constexpr, ROWS: tl.constexpr):
        # Match the persistent reduction on the full token matrix. A norm
        # fused with a small gather can split a row between warps instead.
        rows = tl.program_id(0) * ROWS + tl.arange(0, ROWS)
        cols = tl.arange(0, 256)
        index = rows[:, None] * 256 + cols[None, :]
        mask = rows[:, None] < T
        h = tl.load(x + index, mask, other=0.0)
        h = h - tl.sum(h, 1)[:, None] / 256.0
        inv = libdevice.rsqrt(tl.sum(h * h, 1)[:, None] / 256.0 + eps)
        y = h * inv * tl.load(w + cols)[None, :] + tl.load(b + cols)[None, :]
        tl.store(out + index, y, mask)

    @triton_op("sts_train::tower_norm", mutates_args={})
    def tower_norm(x: torch.Tensor, w: torch.Tensor, b: torch.Tensor, eps: float,
                   small: bool = False) -> torch.Tensor:
        """Normalize FP32 rows to the BF16 input of an inference MLP.
        Inductor assigns two warps per row to small groups of mixers. Use
        the same reduction tree for both macro passes.
        """
        if libdevice is None:
            raise RuntimeError("tower_norm requires triton.language.extra.cuda.libdevice (use the pinned train group)")
        T = x.shape[0]
        torch._check(x.is_cuda and x.dim() == 2, lambda: "tower_norm expects a CUDA matrix")
        torch._check(T < 2**23, lambda: "tower_norm expects fewer than 2**23 rows")
        _check_tensor("tower_norm", "x", x, (T, 256), (torch.float32,), x)
        _check_ln("tower_norm", x, w, b)
        out = torch.empty_like(x, dtype=torch.bfloat16)
        if T == 0:
            return out
        # Set both launch parameters here. A one-config autotuner would
        # also pass num_warps on direct calls, conflicting with the override.
        rows, warps = (1, 2) if small else (4, 4)
        wrap_triton(_tower_norm_kernel)[(triton.cdiv(T, rows),)](x, w, b, out, T, eps, rows, num_warps=warps, num_stages=1)
        return out

    @triton.jit
    def _row_stats(x_ptr, rows64, rmask, eps, D: tl.constexpr, BLOCK_M: tl.constexpr, BLOCK_K: tl.constexpr):
        """The rows' LayerNorm mean and ``1 / sqrt(var + eps)`` in float32 (the biased variance, centred on the mean, as
        `torch.nn.LayerNorm`'s): two chunked passes over ``x[rows, :]``. A masked row (past T) gets 0 and ``rsqrt(eps)``."""
        s = tl.zeros([BLOCK_M], dtype=tl.float32)
        for k0 in tl.static_range(0, D, BLOCK_K):
            kcols = k0 + tl.arange(0, BLOCK_K)
            xk = tl.load(x_ptr + rows64[:, None] * D + kcols[None, :], mask=rmask[:, None], other=0.0).to(tl.float32)
            s += tl.sum(xk, 1)
        mean = s / D
        v = tl.zeros([BLOCK_M], dtype=tl.float32)
        for k0 in tl.static_range(0, D, BLOCK_K):
            kcols = k0 + tl.arange(0, BLOCK_K)
            xk = tl.load(x_ptr + rows64[:, None] * D + kcols[None, :], mask=rmask[:, None], other=0.0).to(tl.float32)
            dk = xk - mean[:, None]
            v += tl.sum(dk * dk, 1)
        # (eps cast here: Inductor passes a Python float argument as float64 where the eager launch passes float32, and
        # ``v / D + eps`` would otherwise promote to float64 and round rsqrt differently; with the cast the compiled op equals
        # the eager one bit for bit)
        rstd = tl.rsqrt(v / D + eps.to(tl.float32))
        return mean, rstd

    @triton.jit
    def _ln_chunk(x_ptr, lnw_ptr, lnb_ptr, rows64, rmask, k0: tl.constexpr, mean, rstd, D: tl.constexpr, BLOCK_K: tl.constexpr):
        """The normalised rows' columns ``k0 .. k0 + BLOCK_K`` in float32: ``(x - mean) * rstd * w + b`` (the LayerNorm
        kernel's association), from a reload of ``x``'s chunk (L2-hot: `_row_stats` just read the tile)."""
        kcols = k0 + tl.arange(0, BLOCK_K)
        xk = tl.load(x_ptr + rows64[:, None] * D + kcols[None, :], mask=rmask[:, None], other=0.0).to(tl.float32)
        w = tl.load(lnw_ptr + kcols)
        b = tl.load(lnb_ptr + kcols)
        return (xk - mean[:, None]) * rstd[:, None] * w[None, :] + b[None, :]

    @triton.jit
    def _as_operand(t, IEEE: tl.constexpr):
        """A dot operand as the mode takes it: bfloat16 (a float32 one rounded, as autocast rounds a GEMM's input), or float32
        under IEEE (the float32 variant)."""
        if IEEE:
            t = t.to(tl.float32)
        else:
            t = t.to(tl.bfloat16)
        return t

    @triton.jit
    def _dot(a, b, acc, IEEE: tl.constexpr):
        """``acc + a @ b`` in float32: bfloat16 operands on the tensor cores, or under IEEE float32 operands and IEEE dots."""
        if IEEE:
            acc = tl.dot(_as_operand(a, IEEE), _as_operand(b, IEEE), acc, input_precision="ieee")
        else:
            acc = tl.dot(_as_operand(a, IEEE), _as_operand(b, IEEE), acc)
        return acc

    @triton.jit
    def _gelu(u):
        """The erf GELU in float32, `nn.GELU()`'s formula in torch's association: ``u * 0.5 * (1 + erf(u / sqrt(2)))``."""
        return u * 0.5 * (1.0 + tl.erf(u * 0.7071067811865476))

    @triton.jit(do_not_specialize=["T"])
    def _gelu_down_kernel(x, w, b, out, T, BM: tl.constexpr, BK: tl.constexpr):
        # One program writes all 256 output columns. Each of the 1024 hidden
        # activations is loaded and passed through GELU once, in its K tile.
        m = (tl.program_id(0) * BM + tl.arange(0, BM)).to(tl.int64)
        n = tl.arange(0, 256)
        acc = tl.zeros((BM, 256), tl.float32)
        for k in range(0, 1024 // BK):
            p = k * BK + tl.arange(0, BK)
            h = tl.load(x + m[:, None] * 1024 + p[None, :], mask=m[:, None] < T, other=0.)
            y = _gelu(h.to(tl.float32)).to(tl.bfloat16)
            wt = tl.load(w + n[:, None] * 1024 + p[None, :])
            acc = tl.dot(y, tl.trans(wt), acc)
        acc += tl.load(b + n).to(tl.float32)[None, :]
        tl.store(out + m[:, None] * 256 + n[None, :], acc.to(tl.bfloat16), mask=m[:, None] < T)

    @triton.jit
    def _gelu_rows(x, out):
        # The same float32 erf as the compiled pointwise kernel. ATen's eager
        # bfloat16 GELU rounds some small negative activations differently.
        p = tl.program_id(0) * 1024 + tl.arange(0, 1024)
        tl.store(out + p, _gelu(tl.load(x + p).to(tl.float32)).to(tl.bfloat16))

    @torch.library.custom_op("sts_train::gelu_down", mutates_args=())
    def gelu_down(x: torch.Tensor, w: torch.Tensor, b: torch.Tensor) -> torch.Tensor:
        """The ordinary AMP MLP's second linear layer, with its input GELU in registers.
        Both the first linear result and the erf GELU still round to bfloat16."""
        torch._check(x.is_cuda and x.dim() == 2, lambda: "gelu_down: expected a CUDA matrix")
        T = x.shape[0]
        _check_tensor("gelu_down", "x", x, (T, 1024), (torch.bfloat16,), x)
        _check_tensor("gelu_down", "w", w, (256, 1024), (torch.bfloat16,), x)
        _check_tensor("gelu_down", "b", b, (256,), (torch.bfloat16,), x)
        # Keep this choice inside the op. Specializing the whole dynamic graph on
        # the length would change which examples Inductor compiles the encoder with.
        if T < 8192:
            u = torch.empty_like(x)
            if T:
                _gelu_rows[(T,)](x, u)
            return torch.nn.functional.linear(u, w, b)
        out = x.new_empty((T, 256))
        _gelu_down_kernel[(triton.cdiv(T, 64),)](x, w, b, out, T, 64, 64, num_warps=4, num_stages=3)
        return out

    @gelu_down.register_fake
    def _gelu_down_fake(x, w, b):
        return x.new_empty((x.shape[0], 256))

    @triton.jit(do_not_specialize=["T"])
    def _ln_linear_kernel(x_ptr, lnw_ptr, lnb_ptr, w_ptr, b_ptr, out_ptr, T, N, eps, D: tl.constexpr, BLOCK_M: tl.constexpr,
                          BLOCK_N: tl.constexpr, BLOCK_K: tl.constexpr, IEEE: tl.constexpr):
        pid = tl.program_id(0)
        num_n = tl.cdiv(N, BLOCK_N)
        pn = pid % num_n  # the column tile runs fastest: a row tile's programs share its x in L2
        pm = pid // num_n
        rows = pm * BLOCK_M + tl.arange(0, BLOCK_M)
        rmask = rows < T
        rows64 = rows.to(tl.int64)  # (int64 row offsets: int32 wraps past 2^31 elements of x or out)
        ncols = pn * BLOCK_N + tl.arange(0, BLOCK_N)
        nmask = ncols < N
        mean, rstd = _row_stats(x_ptr, rows64, rmask, eps, D, BLOCK_M, BLOCK_K)
        acc = tl.zeros([BLOCK_M, BLOCK_N], dtype=tl.float32)
        for k0 in tl.static_range(0, D, BLOCK_K):  # (K whole at BLOCK_K = D: one chunk, the normalised rows computed once)
            hk = _ln_chunk(x_ptr, lnw_ptr, lnb_ptr, rows64, rmask, k0, mean, rstd, D, BLOCK_K)
            kcols = k0 + tl.arange(0, BLOCK_K)
            wk = tl.load(w_ptr + ncols[None, :] * D + kcols[:, None], mask=nmask[None, :], other=0.0)  # [BLOCK_K, BLOCK_N] of w^T
            acc = _dot(hk, wk, acc, IEEE)
        y = acc + tl.load(b_ptr + ncols, mask=nmask, other=0.0)[None, :]
        optr = out_ptr + rows64[:, None] * N + ncols[None, :]
        tl.store(optr, y.to(out_ptr.dtype.element_ty), mask=rmask[:, None] & nmask[None, :])

    @triton.jit(do_not_specialize=["T"])
    def _linear_res_kernel(x_ptr, a_ptr, w_ptr, b_ptr, out_ptr, T, D: tl.constexpr, BLOCK_M: tl.constexpr, BLOCK_K: tl.constexpr,
                           IEEE: tl.constexpr):
        pm = tl.program_id(0)
        rows = pm * BLOCK_M + tl.arange(0, BLOCK_M)
        rmask = rows < T
        rows64 = rows.to(tl.int64)
        dcols = tl.arange(0, D)
        acc = tl.zeros([BLOCK_M, D], dtype=tl.float32)
        for k0 in tl.static_range(0, D, BLOCK_K):
            kcols = k0 + tl.arange(0, BLOCK_K)
            ak = tl.load(a_ptr + rows64[:, None] * D + kcols[None, :], mask=rmask[:, None], other=0.0)
            wk = tl.load(w_ptr + dcols[None, :] * D + kcols[:, None])  # [BLOCK_K, D] of w^T
            acc = _dot(ak, wk, acc, IEEE)
        y = acc + tl.load(b_ptr + dcols)[None, :]
        if not IEEE:
            y = y.to(tl.bfloat16).to(tl.float32)  # autocast's rounding of the GEMM output
        xt = tl.load(x_ptr + rows64[:, None] * D + dcols[None, :], mask=rmask[:, None], other=0.0).to(tl.float32)
        tl.store(out_ptr + rows64[:, None] * D + dcols[None, :], (xt + y).to(out_ptr.dtype.element_ty), mask=rmask[:, None])

    @triton.jit(do_not_specialize=["T"])
    def _ln_mlp_kernel(x_ptr, lnw_ptr, lnb_ptr, wup_ptr, bup_ptr, wdn_ptr, bdn_ptr, out_ptr, T, eps, D: tl.constexpr,
                       HD: tl.constexpr, BLOCK_M: tl.constexpr, BLOCK_H: tl.constexpr, BLOCK_K: tl.constexpr, IEEE: tl.constexpr):
        pm = tl.program_id(0)
        rows = pm * BLOCK_M + tl.arange(0, BLOCK_M)
        rmask = rows < T
        rows64 = rows.to(tl.int64)
        dcols = tl.arange(0, D)
        mean, rstd = _row_stats(x_ptr, rows64, rmask, eps, D, BLOCK_M, BLOCK_K)
        if BLOCK_K == D:  # K whole: the normalised rows once, kept across the hidden chunks
            h_all = _as_operand(_ln_chunk(x_ptr, lnw_ptr, lnb_ptr, rows64, rmask, 0, mean, rstd, D, D), IEEE)
        acc = tl.zeros([BLOCK_M, D], dtype=tl.float32)
        for h0 in range(0, HD, BLOCK_H):  # the hidden chunks: a loop, so the weight tiles pipeline across it
            hcols = h0 + tl.arange(0, BLOCK_H)
            u = tl.zeros([BLOCK_M, BLOCK_H], dtype=tl.float32)
            if BLOCK_K == D:
                wt = tl.load(wup_ptr + hcols[None, :] * D + dcols[:, None])  # [D, BLOCK_H] of w_up^T
                u = _dot(h_all, wt, u, IEEE)
            else:  # K in chunks (the float32 variant's small tiles): the normalised chunk recomputed from an L2-hot reload of x
                for k0 in tl.static_range(0, D, BLOCK_K):
                    hk = _ln_chunk(x_ptr, lnw_ptr, lnb_ptr, rows64, rmask, k0, mean, rstd, D, BLOCK_K)
                    kcols = k0 + tl.arange(0, BLOCK_K)
                    wk = tl.load(wup_ptr + hcols[None, :] * D + kcols[:, None])  # [BLOCK_K, BLOCK_H] of w_up^T
                    u = _dot(hk, wk, u, IEEE)
            u = _gelu(u + tl.load(bup_ptr + hcols)[None, :])  # float32; `_dot` rounds it once to bfloat16
            wd = tl.load(wdn_ptr + dcols[None, :] * HD + hcols[:, None])  # [BLOCK_H, D] of w_down^T
            acc = _dot(u, wd, acc, IEEE)
        y = acc + tl.load(bdn_ptr + dcols)[None, :]
        if not IEEE:
            y = y.to(tl.bfloat16).to(tl.float32)  # autocast's rounding of the GEMM output
        xt = tl.load(x_ptr + rows64[:, None] * D + dcols[None, :], mask=rmask[:, None], other=0.0).to(tl.float32)
        tl.store(out_ptr + rows64[:, None] * D + dcols[None, :], (xt + y).to(out_ptr.dtype.element_ty), mask=rmask[:, None])

    # ---- The TMA kernels (datacenter Blackwell; module docs "Cards and paths") ----

    @triton.jit
    def _ln_rows_tma(x_desc, lnw_ptr, lnb_ptr, r0, eps, D: tl.constexpr):
        """The normalised rows ``[BLOCK_M, D]`` of x's tile at row ``r0`` from one TMA load (rows past T zero-filled: their
        values are never stored), the LayerNorm in float32 (`_row_stats`' formulas over the whole row at once), rounded to
        bfloat16 as the dot's operand (the TMA kernels run the bfloat16 path alone: `select` never routes the float32 variant to
        them)."""
        xt = x_desc.load([r0, 0]).to(tl.float32)
        mean = tl.sum(xt, 1) / D
        dx = xt - mean[:, None]
        rstd = tl.rsqrt(tl.sum(dx * dx, 1) / D + eps.to(tl.float32))
        cols = tl.arange(0, D)
        w = tl.load(lnw_ptr + cols)
        b = tl.load(lnb_ptr + cols)
        return (dx * rstd[:, None] * w[None, :] + b[None, :]).to(tl.bfloat16)

    @triton.jit(do_not_specialize=["T"])
    def _ln_linear_tma_kernel(x_ptr, lnw_ptr, lnb_ptr, w_ptr, b_ptr, out_ptr, T, N, eps, D: tl.constexpr, BLOCK_M: tl.constexpr,
                              BLOCK_N: tl.constexpr, WS: tl.constexpr):
        r0 = tl.program_id(0) * BLOCK_M
        x_desc = tl.make_tensor_descriptor(x_ptr, [T, D], [D, 1], [BLOCK_M, D])
        w_desc = tl.make_tensor_descriptor(w_ptr, [N, D], [D, 1], [BLOCK_N, D])
        out_desc = tl.make_tensor_descriptor(out_ptr, [T, N], [N, 1], [BLOCK_M, BLOCK_N])
        h = _ln_rows_tma(x_desc, lnw_ptr, lnb_ptr, r0, eps, D)
        for n0 in tl.range(0, N, BLOCK_N, warp_specialize=WS):  # the column tiles: the weight tiles stream TMA -> shared -> MMA
            wt = w_desc.load([n0, 0])  # [BLOCK_N, D] of w (rows past N zero-filled)
            acc = tl.dot(h, wt.T)
            ncols = n0 + tl.arange(0, BLOCK_N)
            y = acc + tl.load(b_ptr + ncols, mask=ncols < N, other=0.0)[None, :]
            out_desc.store([r0, n0], y.to(out_ptr.dtype.element_ty))  # (rows past T and columns past N clipped)

    @triton.jit(do_not_specialize=["T"])
    def _ln_mlp_tma_kernel(x_ptr, lnw_ptr, lnb_ptr, wup_ptr, bup_ptr, wdn_ptr, bdn_ptr, out_ptr, T, eps, D: tl.constexpr, HD: tl.constexpr,
                           BLOCK_M: tl.constexpr, BLOCK_H: tl.constexpr, WS: tl.constexpr):
        r0 = tl.program_id(0) * BLOCK_M
        x_desc = tl.make_tensor_descriptor(x_ptr, [T, D], [D, 1], [BLOCK_M, D])
        wup_desc = tl.make_tensor_descriptor(wup_ptr, [HD, D], [D, 1], [BLOCK_H, D])
        wdn_desc = tl.make_tensor_descriptor(wdn_ptr, [D, HD], [HD, 1], [D, BLOCK_H])
        out_desc = tl.make_tensor_descriptor(out_ptr, [T, D], [D, 1], [BLOCK_M, D])
        h = _ln_rows_tma(x_desc, lnw_ptr, lnb_ptr, r0, eps, D)
        dcols = tl.arange(0, D)
        acc = tl.zeros([BLOCK_M, D], dtype=tl.float32)
        for h0 in tl.range(0, HD, BLOCK_H, warp_specialize=WS):  # the hidden chunks: both weight tiles stream TMA -> shared -> MMA
            wt = wup_desc.load([h0, 0])  # [BLOCK_H, D] of w_up
            u = tl.dot(h, wt.T)  # [BLOCK_M, BLOCK_H] float32
            u = _gelu(u + tl.load(bup_ptr + h0 + tl.arange(0, BLOCK_H))[None, :])  # float32, rounded once to bfloat16 for the dot
            wd = wdn_desc.load([0, h0])  # [D, BLOCK_H] of w_down
            acc = tl.dot(u.to(tl.bfloat16), wd.T, acc)
        y = acc + tl.load(bdn_ptr + dcols)[None, :]
        y = y.to(tl.bfloat16).to(tl.float32)  # autocast's rounding of the GEMM output
        xt = x_desc.load([r0, 0]).to(tl.float32)  # (a second load: a value live from before the loop into the epilogue trips the pipeliner)
        out_desc.store([r0, 0], (xt + y).to(out_ptr.dtype.element_ty))

    def _alloc(size: int, alignment: int, stream) -> torch.Tensor:
        """Triton's workspace for the TMA descriptors a kernel builds on the device (`triton.set_allocator`)."""
        return torch.empty(size, device="cuda", dtype=torch.int8)

    triton.set_allocator(_alloc)

    _KERNELS = {
        ("plain", "ln_linear"): _ln_linear_kernel, ("plain", "linear_res"): _linear_res_kernel, ("plain", "ln_mlp"): _ln_mlp_kernel,
        ("tma", "ln_linear"): _ln_linear_tma_kernel, ("tma", "ln_mlp"): _ln_mlp_tma_kernel,
    }
    _TUNED = {
        ("plain", "ln_linear"): triton.autotune(configs("ln_linear"), key=["D", "N"], prune_configs_by={"early_config_prune": _prune})(_ln_linear_kernel),
        ("plain", "linear_res"): triton.autotune(configs("linear_res"), key=["D"], prune_configs_by={"early_config_prune": _prune})(_linear_res_kernel),
        ("plain", "ln_mlp"): triton.autotune(configs("ln_mlp"), key=["D", "HD"], prune_configs_by={"early_config_prune": _prune})(_ln_mlp_kernel),
        ("tma", "ln_linear"): triton.autotune(configs("ln_linear", "tma"), key=["D", "N"], prune_configs_by={"early_config_prune": _prune})(_ln_linear_tma_kernel),
        ("tma", "ln_mlp"): triton.autotune(configs("ln_mlp", "tma"), key=["D", "HD"], prune_configs_by={"early_config_prune": _prune})(_ln_mlp_tma_kernel),
    }
    _fixed: dict = {}

    def _kernel_at(path: str, name: str, cfg: dict):
        """The kernel of (``path``, ``name``) at the tiles ``cfg`` as a one-configuration `triton.autotune` wrapper, cached per
        configuration. Inductor reads a kernel's warps and stages from its configs and launches a bare jit function at its own
        defaults (4 warps, 2 stages, whatever the eager launch passed: `fused_attn._kernel_at`'s finding, 2026-11-07), so a
        compiled pass would otherwise run another configuration than the eager call. One configuration: it benchmarks nothing."""
        keys = TILE_KEYS[(path, name)]
        key = (path, name) + tuple(cfg[k] for k in keys) + (cfg["num_warps"], cfg["num_stages"])
        if key not in _fixed:
            _fixed[key] = triton.autotune(configs=[triton.Config({k: cfg[k] for k in keys}, num_warps=cfg["num_warps"], num_stages=cfg["num_stages"])],
                                          key=[])(_KERNELS[(path, name)])
        return _fixed[key]

    def _launch(path: str, name: str, cfg: dict, ieee: bool):
        """The kernel a launch runs: the multi-configuration autotuner under `AUTOTUNE` (never for the float32 variant), else
        the one-configuration wrapper at ``cfg``."""
        return _TUNED[(path, name)] if AUTOTUNE and not ieee else _kernel_at(path, name, cfg)

    @triton_op("sts_train::ln_linear", mutates_args={})
    def ln_linear(x: torch.Tensor, ln_w: torch.Tensor, ln_b: torch.Tensor, eps: float, w: torch.Tensor, b: torch.Tensor,
                  ieee: bool = False) -> torch.Tensor:
        """``LayerNorm(x) @ w.T + b`` -> ``[T, N]`` bfloat16 (float32 under ``ieee``): ``x [T, d]`` bfloat16 or float32,
        ``ln_w``, ``ln_b`` ``[d]`` float32, ``w [N, d]`` bfloat16 (or float32 under ``ieee``), ``b [N]`` float32 (module docs
        "Shapes and dtypes", "Numerics"). ``ln1`` + ``qkv`` at N 3d: the columns ``q | k | v``, viewed as `Block.forward_jagged` views them."""
        _check_stream("ln_linear", x)
        _check_ln("ln_linear", x, ln_w, ln_b)
        T, D = x.shape
        torch._check(w.dim() == 2 and w.shape[1] == D, lambda: f"ln_linear: w [N, d] with d {D}, not {tuple(w.shape)}")
        N = w.shape[0]
        _check_tensor("ln_linear", "w", w, (N, D), _operands(ieee), x)
        _check_tensor("ln_linear", "b", b, (N,), (torch.float32,), x)
        out = torch.empty((T, N), device=x.device, dtype=torch.float32 if ieee else torch.bfloat16)
        if T == 0:
            return out
        path, cfg = select("ln_linear", x, ieee)
        cfg["BLOCK_N"] = min(cfg["BLOCK_N"], triton.next_power_of_2(N))
        if path == "tma":
            torch._check(N % 8 == 0, lambda: f"ln_linear: N a multiple of 8 on the TMA path (the output's rows in 16-byte units), not {N}")
            grid = lambda meta: (triton.cdiv(T, meta["BLOCK_M"]),)  # noqa: E731
            wrap_triton(_launch(path, "ln_linear", cfg, ieee))[grid](x, ln_w, ln_b, w, b, out, T, N, eps, D=D)
        else:
            cfg["BLOCK_K"] = min(cfg["BLOCK_K"], D)
            grid = lambda meta: (triton.cdiv(N, meta["BLOCK_N"]) * triton.cdiv(T, meta["BLOCK_M"]),)  # noqa: E731
            wrap_triton(_launch(path, "ln_linear", cfg, ieee))[grid](x, ln_w, ln_b, w, b, out, T, N, eps, D=D, IEEE=ieee)
        return out

    @triton_op("sts_train::linear_res", mutates_args={})
    def linear_res(x: torch.Tensor, a: torch.Tensor, w: torch.Tensor, b: torch.Tensor, ieee: bool = False) -> torch.Tensor:
        """``x + (a @ w.T + b)`` in x's dtype: ``x [T, d]`` bfloat16 or float32, ``a [T, d]`` bfloat16 (the attention's
        output; float32 too under ``ieee``), ``w [d, d]`` likewise, ``b [d]`` float32 (module docs). ``proj`` + the residual; the
        GEMM output rounded to bfloat16 before the float32 add (autocast's path), not under ``ieee``."""
        _check_stream("linear_res", x)
        T, D = x.shape
        _check_tensor("linear_res", "a", a, (T, D), _operands(ieee), x)
        _check_tensor("linear_res", "w", w, (D, D), _operands(ieee), x)
        _check_tensor("linear_res", "b", b, (D,), (torch.float32,), x)
        out = torch.empty_like(x)
        if T == 0:
            return out
        path, cfg = select("linear_res", x, ieee)
        cfg["BLOCK_K"] = min(cfg["BLOCK_K"], D)
        grid = lambda meta: (triton.cdiv(T, meta["BLOCK_M"]),)  # noqa: E731
        wrap_triton(_launch(path, "linear_res", cfg, ieee))[grid](x, a, w, b, out, T, D=D, IEEE=ieee)
        return out

    @triton_op("sts_train::ln_mlp", mutates_args={})
    def ln_mlp(x: torch.Tensor, ln_w: torch.Tensor, ln_b: torch.Tensor, eps: float, w_up: torch.Tensor, b_up: torch.Tensor,
               w_down: torch.Tensor, b_down: torch.Tensor, ieee: bool = False) -> torch.Tensor:
        """``x + (gelu(LayerNorm(x) @ w_up.T + b_up) @ w_down.T + b_down)`` in x's dtype: ``x [T, d]`` bfloat16 or float32,
        ``ln_w``, ``ln_b`` ``[d]`` float32, ``w_up [Hd, d]`` and ``w_down [d, Hd]`` bfloat16 (or float32 under ``ieee``), ``b_up [Hd]`` and
        ``b_down [d]`` float32; Hd a multiple of the card's BLOCK_H (`CONFIG`; 64 today) or a power of two from 16 to it (module docs).
        ``ln2`` + the GELU MLP + the residual, the hidden activation never leaving the program; the erf GELU in float32,
        rounded once."""
        _check_stream("ln_mlp", x)
        _check_ln("ln_mlp", x, ln_w, ln_b)
        T, D = x.shape
        torch._check(w_up.dim() == 2 and w_up.shape[1] == D, lambda: f"ln_mlp: w_up [Hd, d] with d {D}, not {tuple(w_up.shape)}")
        HD = w_up.shape[0]
        _check_tensor("ln_mlp", "w_up", w_up, (HD, D), _operands(ieee), x)
        _check_tensor("ln_mlp", "b_up", b_up, (HD,), (torch.float32,), x)
        _check_tensor("ln_mlp", "w_down", w_down, (D, HD), _operands(ieee), x)
        _check_tensor("ln_mlp", "b_down", b_down, (D,), (torch.float32,), x)
        path, cfg = select("ln_mlp", x, ieee)
        BH = min(cfg["BLOCK_H"], HD)
        torch._check(HD % BH == 0 and BH >= 16 and (BH & (BH - 1)) == 0,
                     lambda: f"ln_mlp: Hd a multiple of BLOCK_H {cfg['BLOCK_H']} or a power of two from 16 to it, not {HD}")
        cfg["BLOCK_H"] = BH
        out = torch.empty_like(x)
        if T == 0:
            return out
        grid = lambda meta: (triton.cdiv(T, meta["BLOCK_M"]),)  # noqa: E731
        if path == "plain":
            cfg["BLOCK_K"] = min(cfg["BLOCK_K"], D)
            wrap_triton(_launch(path, "ln_mlp", cfg, ieee))[grid](x, ln_w, ln_b, w_up, b_up, w_down, b_down, out, T, eps, D=D, HD=HD, IEEE=ieee)
        else:  # (the TMA kernel: the bfloat16 path alone)
            wrap_triton(_launch(path, "ln_mlp", cfg, ieee))[grid](x, ln_w, ln_b, w_up, b_up, w_down, b_down, out, T, eps, D=D, HD=HD)
        return out
