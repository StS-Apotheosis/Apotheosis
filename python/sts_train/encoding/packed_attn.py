"""Optional attention, projection and second layer norm for the Phase 2 search.

The aligned FlexAttention path uses 16-key tiles, eight 32-channel heads and the INTENT term.
All seven full blocks consult the same relations. Cache four bits per query/key pair and let
each head replace those codes with its own learned biases. Each thread block can then share
the eight attention results, apply the ordinary dense projection and produce its bfloat16
output and the normalized MLP input without writing the attention output to global memory.

The switches live on the model. There is no switch in the kernel cache and no cache of model
data. The compiled pass reads the current projection weights and writes new relation codes
on every execution, including CUDA graph replay. See packed_attn_cuda for the CUDA source.
"""

import functools

import torch
from torch import Tensor

from . import spec_data

# This limits the workspace, never the number of keys. Longer spans compute the rest in the
# attention loop. The largest flat offset is in QKV with 16 * 3 * 256 / 2 words per tile.
_CACHE_TILES = 12
_MAX_TILES = (2**31 - 1) // 6144


@functools.lru_cache(None)
def _compile(device: torch.device, name: str, fp32: bool = False, pair_end: bool = False):
    from .packed_attn_cuda import SOURCE

    if (device.type != "cuda" or torch.version.hip is not None or torch.cuda.get_device_capability(device)[0] < 8
            or not hasattr(torch.cuda, "_compile_kernel")):
        raise RuntimeError("packed attention requires CUDA SM80 or newer and the pinned torch build with NVRTC")
    options = ["--std=c++17", f"-DCAP={_CACHE_TILES}", f"-DGATE_SRC={spec_data.INTENT_SRC}u",
               f"-DFLOAT_INPUT={int(fp32)}", f"-DPAIR_END={int(pair_end)}"]
    with torch.cuda.device(device):
        return torch.cuda._compile_kernel(SOURCE, name, nvcc_options=options)


def warm(device: torch.device) -> None:
    """Compile on this device before any graph captures. The first residual pair uses FP32."""
    _compile(device, "cache_relations")
    for fp32 in (False, True):
        for pair_end in (False, True):
            _compile(device, "attention_projection", fp32, pair_end)


def _check(x: Tensor, like: Tensor, dtype, shape, alignment: int = 16) -> None:
    if (not x.is_cuda or x.device != like.device or x.dtype != dtype or x.shape != shape
            or not x.is_contiguous() or x.data_ptr() % alignment):
        raise ValueError(f"packed attention expects contiguous {dtype} {shape} on {like.device} "
                         f"with {alignment}-byte alignment, got {x.dtype} {tuple(x.shape)} on {x.device}")


def _metadata(attr, doc, lo, hi, n):
    if not 1 <= n <= _MAX_TILES:
        raise ValueError(f"packed attention needs 1 to {_MAX_TILES} whole tiles")
    for t in (attr, doc):
        _check(t, attr, torch.int32, (n * 16,), 4)
    for t in (lo, hi):
        _check(t, attr, torch.int32, (n,), 4)


@torch.library.custom_op("sts_train::pack_relations", mutates_args=())
def pack_relations(attr: Tensor, doc: Tensor, lo: Tensor, hi: Tensor) -> Tensor:
    """Cache relation codes in the layout of the 16 x 16 score tile."""
    n = lo.numel()
    _metadata(attr, doc, lo, hi, n)
    flags = attr.new_empty((n, _CACHE_TILES, 32))
    with torch.cuda.device(attr.device):
        _compile(attr.device, "cache_relations")((n, 1, 1), (32 * _CACHE_TILES, 1, 1), [attr, doc, lo, hi, flags])
    return flags


@pack_relations.register_fake
def _relations_fake(attr, doc, lo, hi):
    return attr.new_empty((lo.numel(), _CACHE_TILES, 32))


def pack_matrix(weight: Tensor) -> Tensor:
    """Permute the 256 x 256 projection into the B fragments of m16n8k16.

    A warp handles 32 outputs. For each 16-wide step in K, split the four 8-column
    fragments into pairs. The two lane indices then select an output and a pair in K.
    Each of the 32 lanes loads eight bfloat16 weights at a time.
    """
    return weight.view(8, 2, 2, 8, 16, 2, 4, 2).permute(0, 4, 1, 3, 6, 2, 5, 7).contiguous().to(torch.bfloat16)


@torch.library.custom_op("sts_train::attention_projection", mutates_args=())
def project(qkv: Tensor, attr: Tensor, doc: Tensor, lo: Tensor, hi: Tensor,
            same: Tensor, src: Tensor, sib: Tensor, intent: Tensor, flags: Tensor, weight: Tensor, bias: Tensor,
            base: Tensor, prev: Tensor | None, down: Tensor | None, gamma: Tensor, shift: Tensor) -> tuple[Tensor, Tensor]:
    """Return the projection and the bfloat16 input of the next linear layer.

    The first block of a pair adds its projection to base. The second sees the original
    base, the preceding projected attention and the preceding MLP output, in that order.
    The residual sums used in the norm stay in float32.
    """
    n = lo.numel()
    _metadata(attr, doc, lo, hi, n)
    _check(qkv, attr, torch.bfloat16, (n * 16, 768))
    for t in (same, src, sib, intent):
        _check(t, attr, torch.float32, (8,), 4)
    _check(flags, attr, torch.int32, (n, _CACHE_TILES, 32), 4)
    _check(weight, attr, torch.bfloat16, (8, 16, 2, 8, 4, 2, 2, 2))
    _check(bias, attr, torch.bfloat16, (256,), 4)
    fp32 = base.dtype == torch.float32
    _check(base, attr, torch.float32 if fp32 else torch.bfloat16, (n * 16, 256))
    pair_end = prev is not None
    if pair_end != (down is not None):
        raise ValueError("the two preceding residual terms must be present together")
    if pair_end:
        for t in (prev, down):
            _check(t, attr, torch.bfloat16, (n * 16, 256))
    else:
        prev = down = base  # Unused pointer arguments in this specialization.
    for t in (gamma, shift):
        _check(t, attr, torch.float32, (256,))
    projection = qkv.new_empty((n * 16, 256))
    normalized = torch.empty_like(projection)
    with torch.cuda.device(attr.device):
        fn = _compile(attr.device, "attention_projection", fp32, pair_end)
        fn((n, 1, 1), (256, 1, 1), [
            qkv, attr, doc, lo, hi, same, src, sib, intent, flags, weight, bias, base, prev, down,
            gamma, shift, projection, normalized,
        ])
    return projection, normalized


@project.register_fake
def _project_fake(qkv, attr, doc, lo, hi, same, src, sib, intent, flags, weight, bias, base, prev, down, gamma, shift):
    return qkv.new_empty((qkv.shape[0], 256)), qkv.new_empty((qkv.shape[0], 256))


def enabled(trunk) -> bool:
    """Extra restrictions beyond model.kernels_in_use for this specialization.

    The residual rounding here is specific to the compiled pass. Keep eager execution
    and precision cast emulation on the original path. Dropout can change after use_kernels.
    """
    return (getattr(trunk, "packed_attn", False) and torch.compiler.is_compiling()
            and not torch._inductor.config.emulate_precision_casts
            and not any(b.drop and b.training for b in trunk.blocks))


@torch.library.custom_op("sts_train::mlp_next_norm", mutates_args=())
def mlp_next_norm(x: Tensor, up: Tensor, b: Tensor, down_t: Tensor, c: Tensor,
                  base: Tensor, prev: Tensor | None, down: Tensor | None, projection: Tensor,
                  gamma: Tensor, shift: Tensor) -> tuple[Tensor, Tensor]:
    """GELU MLP and the normalization feeding the next QKV. The weight arguments are live on each pass."""
    from . import feed_projection
    return feed_projection.launch(x, up, b, down_t, c, base, prev, down, projection, gamma, shift)


@mlp_next_norm.register_fake
def _mlp_next_norm_fake(x, up, b, down_t, c, base, prev, down, projection, gamma, shift):
    return torch.empty_like(x), torch.empty_like(x)


def prefix(trunk, x, attr, doc, lo, hi):
    """Seven full blocks. Leave the final block and its selected queries to the ordinary path.

    In the compiled leaf pass a pair of blocks shares a residual. Keep the input to
    the first pair in float32. A pair's final sum feeds the next ln1 and is also
    stored in bfloat16 for subsequent residual additions. Express both consumers so
    the compiler can share that reduction and the residual store as in attn_flex.
    """
    doc = doc.to(torch.int32).contiguous()
    flags = pack_relations(attr, doc, lo, hi)
    prev = down = norm = None
    base = x
    feed = trunk.packed_feed
    for i, block in enumerate(trunk.blocks):
        if i == 7:
            break
        if i % 2 == 0:
            base, prev, down = x, None, None
        qkv = block.qkv(block.ln1(x) if norm is None else norm).contiguous()
        attn, h = project(qkv, attr, doc, lo, hi, block.beta_same, block.beta_src, block.beta_sib, block.beta_intent,
                          flags, pack_matrix(block.proj.weight), block.proj.bias.to(torch.bfloat16), base, prev, down,
                          block.ln2.weight, block.ln2.bias)
        # Blocks 0, 2 and 4 pass the sum's terms to the next attention.
        # Blocks 1, 3 and 5 save a bfloat16 residual and the normalized
        # value of the unrounded sum. Block 6 feeds the final readout.
        if feed and i < 6:
            up, out, ln = block.mlp[0], block.mlp[2], trunk.blocks[i + 1].ln1
            dt = torch.bfloat16
            saved, norm = mlp_next_norm(
                h, up.weight.to(dt), up.bias.to(dt), out.weight.t().contiguous().to(dt), out.bias.to(dt),
                base, prev, down, attn, ln.weight, ln.bias,
            )
            if i % 2:
                x = saved
            else:
                prev, down = attn, saved
            continue
        prev = attn
        down = block._mlp(h, True)
        x = x + prev + down
        if i % 2:
            x = x.to(torch.bfloat16)
    return x
