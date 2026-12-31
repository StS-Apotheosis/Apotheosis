"""The search's leaf passes on an NVIDIA card as CUDA graphs, without torch.compile and without Triton (a player's Windows has
neither).

**What was slow** (2026-12-30, an RTX 4070, the Silent's Heart fight): the eager pass is some 5,600 torch calls and 30 waits for the
card, 13-16 ms before its first row, and its float32 blocks spend as long on the relation bias as on their matrix products. The trainer's
runner (`sts_train.encoding.graphs.StaticRunner`) has neither cost: it pads the passes to a few shapes, captures each once as a CUDA
graph and replays it, and reads a batch's sizes from the env's own tables, so no pass waits. But its blocks are compiled
(FlexAttention, Triton). Here the same runner replays the plain pass, with one thing in its place: the blocks run in the padded
layout by PyTorch's own attention (`padded_trunk`), with the bias as one convolution (`search_torch.convolved_bias`).

**Half precision** (``dtype``): the leaf passes' blocks run whole in it (weights, residual stream, norms' inputs, bias), as a copy;
the token encoder and the heads stay float32, and so do the roots' own passes. bfloat16, float16 or neither, by the card (`half`).
The outputs are the eager float32 pass's up to that rounding: near ties fall otherwise now and then, as they do between two cards.

**Memory** (`PaddedRunner._room`): the card also carries the game and perhaps a stream's encoder. The graphs and their buffers stay
under `BUDGET`, or half of what is free at the start where that is less, and leave `SPARE` free whatever took it: when a new shape
would pass either, every recorded one is dropped and recorded again as it comes back, but only once the recorded ones have paid for
themselves (`PAYS`): until then the new shape's passes run plain. Where those are most passes for long (`SHORT`; another program holds
the card's memory), the fast passes are given up. (Before both rules such a card recorded at every pass, three times slower than plain.)
**They come back** (`PaddedRunner.again`): given up for want of memory alone (torch's or the driver's own), they are tried again at a
decision's start once the card has room for their budget and what they leave free; both are then set anew, never lower. `RETRY` seconds on
at the earliest, twice as long after every time, at most `RETRY_MOST` (2026-12-31, a 5090 another job had filled for some minutes: 1,300
moves in 70 minutes, the same game on the free card 10 minutes in all).

**Wrong numbers never play** (`PaddedRunner._checked`): the first pass of each recorded shape is compared with the plain one, and the first
after every drop; every player starts with one of the most rows (`trial`). A card that is further off than
`NEAR` (`NEAR_VALUE`) plays plain from there on. Whether every pass gave numbers at all is read once a decision (`sound`), which is then searched again.

**A failure never ends the run:** whatever a graph's recording or replay raises (a driver without them, no memory), the shapes are
dropped and the pass tried once more; the second time the search goes on with the plain passes, to the end of the run but where memory
was all it lacked, and the log says so (`PaddedRunner.from_host`)."""

from __future__ import annotations

import copy
import time

import torch
from torch.overrides import TorchFunctionMode

from sts_train.encoding import graphs, jagged
from sts_train.encoding.model import Tokens, relations

# The shapes a pass is padded to: a graph each (a capture, ~60 ms, and some MB of the card's memory), so few of them.
ROWS = (16, 32, 64, 96, 128, 192, 256, 384, 512)
LENGTHS = (32, 48, 64, 80, 96, 112, 128, 160, 192, 256, 320, 448, 640)  # the padded blocks' sequences
QUOTA = {**graphs.INDEXED_QUOTA, "ORB": 6, "OPTION": 4, "MAPNODE": 4}  # a row's token slots by type
LEVELS = (0.5, 1.0, 1.5, 2.0, 3.0, 4.0, 6.0, 8.0, 12.0, 16.0, 32.0, 64.0)  # of every type's quota at once: the lowest that holds the batch
BUDGET, SPARE = 4 << 30, 1 << 30  # bytes (module docs "Memory")
NEAR = 0.5  # the most a logit may be off the plain pass's (`PaddedRunner._checked`; half precision's rounding: 0.18 on 28,188 rows)
# The most the policy's value may be: its rounding has reached 0.46 on those rows, and our recipes read W's network, never it (noise of
# 3 on it moved no score of 50 decisions).
NEAR_VALUE = 5.0


def graph_batch(budget: int) -> int:
    """The largest pass under ``budget`` bytes: a graph's memory grows with it (a wave above it goes in chunks)."""
    return 512 if budget >= 3 << 30 else 256 if budget >= 3 << 29 else 128


PAYS = 10  # replays a recorded shape: about what its recording takes against the time they save
RETRY, RETRY_MOST = 120.0, 600.0  # seconds: the first and the longest wait before fast passes given up for want of memory are tried again
SHORT = 200  # passes run plain for want of room, once they outnumber the replays since the last drop: the card has none to spare


def no_memory(e: BaseException) -> bool:
    """Whether ``e`` says that the card is out of memory: torch's own error, the driver's (a graph's nodes; an `AcceleratorError`), or a
    convolution's, which finds no workspace for any of its algorithms (the attention bias is one)."""
    return isinstance(e, torch.OutOfMemoryError) or (isinstance(e, RuntimeError) and any(m in str(e) for m in ("out of memory", "valid cuDNN algorithm")))


class NoShape(Exception):
    """A pass none of the shapes holds (more rows than `graph_batch`, a sample past `LENGTHS`, no room for another shape yet), or one
    outside a recording (gradients): it runs plain, that pass alone."""


def half() -> torch.dtype | None:
    """The leaf passes' half precision on the card in use: bfloat16 where it is native (RTX 30 and later), float16 on the other cards
    with tensor cores (RTX 20: a Heart decision 10.5 s on an RTX 2060, against 24.7 in float32 and 33.3 in emulated bfloat16), else None
    (float32: a GTX 1660 Super took 151.8 s in float16 against 44.3). Timed 2026-12-30."""
    if torch.cuda.is_bf16_supported(including_emulation=False):
        return torch.bfloat16
    return torch.float16 if "RTX" in torch.cuda.get_device_name() else None


def padded_trunk(mod, runner, x, doc, creature, src, act, kv_num, kv_idx, attn_in=None, readout=None):
    """``mod.forward_jagged`` (a trunk's or a tower's) through ``mod.forward``: the sequence's tokens at their samples' rows of a
    ``[rows, L]`` batch (`PaddedRunner.shape`), the padded blocks, and back."""
    if runner.shape is None:  # (the runner's exact passes come here too, and the last recording's shape is not theirs)
        raise NoShape
    rows, L = runner.shape
    ar = torch.arange(x.shape[0], device=x.device)
    head = torch.cat([ar.new_ones(1, dtype=torch.bool), doc[1:] != doc[:-1]])
    # (a padding token of the sequence, its own sample past the rows: a spare cell)
    cell = torch.where(doc < rows, doc * L + ar - torch.cummax(torch.where(head, ar, 0), 0).values, rows * L)

    def pad(v, fill):
        return v.new_full((rows * L + 1, *v.shape[1:]), fill).index_copy_(0, cell, v)[:-1].view(rows, L, *v.shape[1:])

    amp = torch.is_autocast_enabled(x.device.type) and runner.dtype is not None
    with torch.autocast(x.device.type, enabled=False):
        t = Tokens(pad(x.to(runner.dtype) if amp else x, 0), pad(torch.ones_like(doc), -1), pad(creature, 0), pad(src, 0), pad(act.long() - 1, -1))
        y = (runner.halves[id(mod)] if amp else mod)(t.x, *relations(t)).float()
    return y.reshape(rows * L, -1).index_select(0, cell.clamp(max=rows * L - 1))


class _FusedMlp(torch.nn.Module):
    """A block's MLP with GELU inside the first matrix product (cuBLAS's, the tanh form: within ~1e-3 of the plain one, as the trainer's
    leaf passes have it): the activation over ``[rows, L, 4 d]`` on its own took a tenth of a pass."""

    def __init__(self, mlp):
        super().__init__()
        self.up, self.down = mlp[0], mlp[2]

    def forward(self, h):
        u = torch._addmm_activation(self.up.bias, h.reshape(-1, h.shape[-1]), self.up.weight.t(), use_gelu=True)
        return self.down(u).view(h.shape)


class _Constants(TorchFunctionMode):
    """The pass's constants kept on the card: a list used as an index, or `torch.tensor` of one, is a host tensor copied over at each
    call, which a graph's capture refuses. Made at the warm-up pass before the capture, found by it."""

    def __init__(self):
        super().__init__()
        self.kept: dict = {}

    def _made(self, key, make):
        if key not in self.kept:
            self.kept[key] = make()
        return self.kept[key]

    def __torch_function__(self, func, types, args=(), kwargs=None):
        kwargs = kwargs or {}
        if func is torch.Tensor.__getitem__ and args[0].is_cuda:
            index = args[1] if isinstance(args[1], tuple) else (args[1],)
            if any(isinstance(i, list) for i in index):
                dev = args[0].device
                index = tuple(self._made(("index", tuple(i), dev), lambda i=i: torch.tensor(i, device=dev)) if isinstance(i, list) else i for i in index)
                return func(args[0], index)
        if func in (torch.tensor, torch.as_tensor) and not isinstance(args[0], torch.Tensor):
            return self._made((func.__name__, repr(args), repr(sorted(kwargs.items(), key=str))), lambda: func(*args, **kwargs))
        return func(*args, **kwargs)


class PaddedRunner(graphs.StaticRunner):
    """`graphs.StaticRunner` over an uncompiled agent (module docs)."""

    def __init__(self, agent, dtype: torch.dtype | None, max_graphs: int = 512, say=None):
        free = torch.cuda.mem_get_info()[0]
        self.budget, self.spare = min(BUDGET, free // 2), min(SPARE, free // 8)
        super().__init__(agent, graph_batch=graph_batch(self.budget), max_graphs=max_graphs, key_mode="fine", sizes="env")
        self.compile_setup = False
        self.constants = _Constants()
        self.shape: tuple[int, int] | None = None  # the padded blocks' rows and length, while a shape is recorded
        self._next, self._key = (0, 0), None  # the pass's at hand, and its key
        self._longest = 0  # its longest sample
        self.say = say or (lambda m: None)
        self.given_up = lambda: None  # called once when the plain passes take over for good (the search's waves are theirs again)
        self.failed: str | None = None  # why the passes are the plain ones (module docs "A failure"; for want of memory until `again`)
        self._back = float("inf")  # when they may be tried again (`again`); inf: never, or they run
        self._wait, self._came = RETRY, time.monotonic()  # the wait after the next time they are given up; since when they have run
        self.outside: list[int] = []  # what each recording took outside torch's allocator (the driver's nodes; in lumps)
        self.drops = 0
        self._since = self._short = 0  # the replays before the last drop; the passes since then that found no room for their shape
        self._look = True  # whether the pass at hand is compared with the plain one (module docs "Wrong numbers never play")
        self._ran: set = set()  # the keys the pass at hand replayed (one a stack)
        self._met: set = set()  # the keys compared
        self._bad: torch.Tensor | None = None  # on the card: whether a pass since the last `sound` gave something that is no number
        self.dtype = dtype
        self.halves: dict = {}  # each trunk's and tower's copy in ``dtype``
        for mod in (agent.trunk, agent.trunk_m, agent.w_tower, agent.v_tower):
            if mod is not None:
                if dtype is not None:
                    self.halves[id(mod)] = twin = copy.deepcopy(mod).to(dtype).eval()
                    for blk in twin.blocks:
                        if isinstance(blk.mlp, torch.nn.Sequential):
                            blk.mlp = _FusedMlp(blk.mlp)
                object.__setattr__(mod, "forward_jagged", lambda *a, _mod=mod, **k: padded_trunk(_mod, self, *a, **k))

    def _env_setup(self, host, rows, routed, dev):
        out = super()._env_setup(host, rows, routed, dev)
        self._longest = int(out[0][2].max())
        return out

    def _read_sizes(self, parts, lengths, *a):
        out = super()._read_sizes(parts, lengths, *a)
        self._longest = int(lengths.max())
        return out

    def _graph_key(self, obs, rows, total, totals, which):
        L = next((n for n in LENGTHS if n >= self._longest), None)
        need = max(v / (rows * QUOTA.get(n, 1)) for n, v in totals.items())
        level = next((m for m in LEVELS if m >= need), None)
        if L is None or level is None:
            raise NoShape
        caps = {n: 0 if v == 0 and n in graphs.NONE_STAYS_NONE else max(int(rows * QUOTA.get(n, 1) * level), 2) for n, v in totals.items()}
        total = jagged.round_total(rows * L)
        self._next, self._key = (rows, L), (rows, total, bool(self.agent.amp), tuple(caps.values()), obs["mask"].device, which)
        return self._key, caps, total

    def _replay(self, *a, **k):
        out = super()._replay(*a, **k)
        self._ran.add(self._key)
        return out

    def padded_rows(self, n):
        return next(r for r in ROWS if r >= n)

    def _room(self) -> None:
        """Drops the recorded shapes where one more could pass the budget, `NoShape` where they have not paid yet (module docs "Memory")."""
        if not self.graphs:
            return
        # (the first recording's is mostly the driver's own start)
        each = sum(self.outside[1:]) / len(self.outside[1:]) if len(self.outside) > 8 else 8 << 20
        if torch.cuda.memory_reserved() + len(self.graphs) * each > self.budget or torch.cuda.mem_get_info()[0] < self.spare:
            replays = self.replays - self._since
            if replays < PAYS * len(self.graphs):
                self._short += 1
                if self._short >= SHORT and self._short > replays:
                    self._drop()
                    self._give_up("too little free memory on the card", short=True)
                raise NoShape
            self._drop()

    def _drop(self) -> None:
        self.drops += 1
        self._look = True
        self._since, self._short = self.replays, 0
        torch.cuda.synchronize()  # (a graph dropped here may still be running: the pass's other half was launched a moment ago)
        self.drop_graphs()  # (the input buffers stay: the pass at hand has filled one)
        torch.cuda.empty_cache()

    def _capture(self, *a, **k):
        self._room()
        before = torch.cuda.mem_get_info()[0] + torch.cuda.memory_reserved()
        self.shape = self._next
        try:
            with self.constants:
                g = super()._capture(*a, **k)
        finally:
            self.shape = None
        self.outside.append(before - torch.cuda.mem_get_info()[0] - torch.cuda.memory_reserved())
        return g

    def _tried(self, run, plain):
        if self.failed is None:
            for again in (False, True):
                self._ran.clear()
                try:
                    out = run()
                    bad = ~(torch.isfinite(out[0]).all() & torch.isfinite(out[1]).all())
                    self._bad = bad if self._bad is None else self._bad | bad
                    return out
                except NoShape:
                    self._ran.clear()  # (the plain pass answers for the other stack's rows too)
                    break
                except RuntimeError as e:  # (torch's own errors: no memory, a driver's refusal)
                    self._drop()
                    if again:
                        self._give_up(f"{type(e).__name__}: {str(e).strip().splitlines()[0][:300]}", no_memory(e))
        return plain()

    def _give_up(self, why: str, short: bool = False) -> None:
        """The plain passes from here on. ``short``: for want of memory, where the search's waves stay cut to `graph_batch` and the fast
        passes may come back (`again`)."""
        self.failed, now = why, time.monotonic()
        if short:
            if now - self._came > RETRY_MOST:  # (they ran for long: a new shortage, not the last one's edge)
                self._wait = RETRY
            self._back, self._wait = now + self._wait, min(2 * self._wait, RETRY_MOST)
            self.say(f"the search's fast passes failed ({why}): slower ones play until the card has room again")
        else:
            self._back = float("inf")
            self.given_up()
            self.say(f"the search's fast passes failed ({why}): the plain ones from here on, several times slower")

    def again(self) -> bool:
        """At a decision's start: the fast passes given up for want of memory run again where the card has the room for them (module docs
        "Memory"): for what they may take and what they leave free, the memory torch holds without use counted as free. Whether they came
        back. Every shape is compared with the plain pass anew."""
        if time.monotonic() < self._back:
            return False
        free = torch.cuda.mem_get_info()[0] + torch.cuda.memory_reserved() - torch.cuda.memory_allocated()
        if free < self.budget + self.spare:
            self._back = time.monotonic() + RETRY  # (a look costs nothing: the wait grows with the tries alone)
            return False
        self._drop()  # (what the plain passes held goes back to the card)
        free = torch.cuda.mem_get_info()[0]  # (a run that started on a full card had a small budget; its waves' size stays)
        self.budget, self.spare = max(self.budget, min(BUDGET, free // 2)), max(self.spare, min(SPARE, free // 8))
        self._met.clear()
        self._bad = None  # (a try's that ended before `sound` read it)
        self.outside.clear()  # (readings from when the other program came and went)
        self.failed, self._back, self._came = None, float("inf"), time.monotonic()
        self.say("the card has room again: the search's fast passes are back")
        return True

    def trial(self, row) -> None:
        """Before a run: a leaf pass of the largest size, ``row`` over and over (`_checked`)."""
        agent, amp = self.agent, self.agent.amp
        agent.amp = self.dtype is not None
        try:
            with torch.no_grad():
                agent({k: v.expand(self.graph_batch, *v.shape[1:]).contiguous() for k, v in row.items()})
        except RuntimeError as e:  # (the plain pass beside the recorded one, or alone where the fast ones have been given up)
            if not no_memory(e):
                raise
            if self.failed is None:
                self._drop()
                self._give_up("too little free memory on the card", short=True)
        finally:
            agent.amp = amp

    def sound(self) -> bool:
        """Whether the passes since the last call gave numbers; the fast ones are given up where they did not. Waits for the card."""
        bad, self._bad = self._bad, None
        if bad is None or self.failed is not None or not bool(bad):
            return True
        self._drop()
        self._give_up("this card's passes gave no numbers")
        return False

    def _checked(self, run, plain, fights=None):
        """A pass, compared with the plain one where it replayed a shape for the first time or the shapes were dropped (module docs "Wrong
        numbers never play"). ``fights``: the rows in a fight, of a wave whose other rows may be left out (``skip_macro``)."""
        out = self._tried(run, plain)
        if self.failed is not None or not self._ran or not (self._look or self._ran - self._met):
            return out
        want, near = plain(), []
        left_out = fights is not None and all(key[-1] == "combat" for key in self._ran)  # (else the other rows were computed too)
        for x, y, off in zip(out[:2], want[:2], (NEAR, NEAR_VALUE)):
            near.append(torch.allclose(*((x[fights], y[fights]) if left_out else (x, y)), atol=off, rtol=0))
        if all(near):
            self._met |= self._ran
            self._look = False
            return out
        self._drop()
        self._give_up("this card's numbers are not the plain passes'")
        return want

    def from_host(self, host, rows=None, stack=None, *, skip_macro=False, **k):
        dev = next(self.agent.parameters()).device

        def plain():
            obs = {n: host[n].to(dev) for n in self.names}
            return (*self._plain(obs, stack), obs["mask"])

        def run():
            return super(PaddedRunner, self).from_host(host, rows, stack, skip_macro=skip_macro, **k)

        if any(k.values()):  # (``defer_w``: the compiled passes' alone, `can_defer_w`)
            raise ValueError("the bridge's fast passes defer no W")
        return self._checked(run, plain, (host["scalars"][:, self.agent.col_turn] > 0).to(dev) if skip_macro else None)

    def __call__(self, obs, stack=None, **k):
        return self._checked(lambda: super(PaddedRunner, self).__call__(obs, stack, **k), lambda: self._plain(obs, stack))

    def _plain(self, obs, stack):
        """The padded float32 pass, as without the graphs."""
        agent = self.agent
        amp, agent.amp = agent.amp, False
        object.__setattr__(agent, "layout", "padded")
        try:
            return agent(obs) if stack is None else agent(obs, stack=stack)
        finally:
            agent.amp = amp
            object.__setattr__(agent, "layout", "jagged")


def install(agent, dtype: torch.dtype | None = None, **kw) -> PaddedRunner:
    """``agent``'s passes without gradients through a `PaddedRunner` from here on; its leaf passes in ``dtype`` (None: float32)."""
    object.__setattr__(agent, "layout", "jagged")
    # ("compiled" tells the runner that its passes may be captured; the pass itself is the plain one, uncompiled)
    object.__setattr__(agent, "compiled", True)
    object.__setattr__(agent, "_jagged_compiled", lambda obs, w, caps, total, dedup, trunk, which, featurize, gunits, gfeat, xin, xfn, max_docs, w_tiles:
                       agent._jagged(obs, w, caps, total, dedup, None, which, None, gunits, gfeat, xin, None, max_docs, w_tiles))
    runner = PaddedRunner(agent, dtype, **kw)
    object.__setattr__(agent, "static", runner)
    return runner
