"""The search at play time by the trainer's own code (``launch --search full``, the full strength, and ``--search lite``, the same
search with a cheaper recipe; the user, 2026-12-02: torch may run the bridge's inference; full strength, slow runs are fine;
2026-12-30: a lite one of about an hour a run, both for both characters): `sts_train.search.Lookahead`, built from a
recipe's search settings as the evaluation builds it (`sts_train.critic_rows.search_kw_with`: the checkpoint's own
settings with the recipe's keys over them, ``critic_rows --search-kw``'s rule), run on the shadow's state one decision
at a time. Nothing of the search is ported here: the win-probability mode of the combat search, the combat search by
room, the one room close with the second W, the staged macro search and every other piece are the trainer's, the code
that measured the recipe (`sts_bridge.search` is the numpy port of the older search, and the fallback without torch).

**This module imports torch** (through `sts_train`): it is imported only when the backend is asked for, by an
interpreter that has torch (``launch --search full`` starts the agent with ``--search-python``; module docs of
`launch`). Inference only.

**One decision** (`TorchPlayer.__call__`): the shadow's episode is copied into env 0 of a one-env `VecEnv`
(``VecEnv.load_episode``, as the numpy search does; the shadow's env is only read), its observation written into the
ring's row, the reward trackers reset to the row (`Lookahead.reset`: see "Limits"), the search's determinization
streams reseeded from ``seed`` (``--search-seed``) and the decision's index (`stream_seeds`: never from the game's
seed, and the same for a run and its replay), then the trainer's call, as `sts_train.search.search_policy`'s ``act``
makes it: the policy's pass of the root, ``Lookahead.improve``, and the argmax of ``last_act_score`` (the trainer's
plain argmax: its acting rule, the staged search's greedy-unless-confirmed included). The pool is the env's own and is
cleared by the call. The decision kinds searched are the recipe's ``kinds``; the forced rows and Match and Keep are the
network's, as in the trainer.

**Which networks, which recipe** (`torch_job`): the entry of ``networks.json`` that plays (`sts_bridge.networks`, its ``search``): the
file names of its policy's and its W's torch checkpoints (in `TORCH_DIR`) and a recipe for ``full`` and for ``lite`` (in `RECIPE_DIR`).
A recipe's W is the entry's, whatever it writes there (``@W@``), so one recipe serves several networks; its ``note`` is for people.

**The device** (``device`` ``"auto"``: cuda, else mps, else cpu). The passes are float32 and eager on the CPU and on MPS:
no ``torch.compile``, no jagged layout, no tuned kernels, no bfloat16 leaves (``amp_leaf`` off, the agent's ``amp``
off), no pinned host memory off CUDA (`Lookahead`'s ``pin`` is CUDA's), TF32 off: the portable settings, the same on
the devices up to their float32 rounding. **On an NVIDIA card** the policy's passes are recorded as CUDA graphs and replayed, the
lines' in half precision (`search_graphs`; the user, 2026-12-30: 3x on an RTX 4070, for rounding of the kind the measured games
had: the 98.6% was played with bfloat16 leaves); the GTX 16 series, which has no fast half precision, keeps the float32 eager ones, and
``plain`` (``launch --search-plain``, ``--no-search-plain``) says which on any card. The W and V networks are loaded here and handed over (`eager_nets`): given
their paths, `Lookahead` compiles them on CUDA, which pays at thousands of rows a pass and needs Triton, and PyTorch's
Windows wheels have none (``TritonMissing`` at the first searched decision; reported and fixed by hewzhew, the public
repository's pull request #16). **MPS** has no float64: the featurizer's float64 fractions are float32
there (`mps_float32`); ``--search-device cpu`` is the float64-exact route on a Mac. A GPU's attention bias is computed in a faster form with
the same bits (`fast_bias`).

**A failure stops the run** (the user, 2026-12-08: "crash loudly versus a silent fallback"; before, a decision's failure
played the network's action and a player that could not be built left the run to the network, so a Windows player
whose search could not import played the whole run without it, seeing nothing): an error in a decision's search raises
`SearchFailed` (the decision, its kind, the error and its traceback), which `agent._play` turns into the run's result
(class ``search``, ``search_failure.json``); a player that cannot be built stops the run before its first decision.
``launch`` checks first, before the game starts (`check`, ``python -m sts_bridge.search_torch --check
JOB`` in the search's own interpreter): the imports, the device, the checkpoints and the recipe, the player built
as the agent will build it, and one pass through each of its networks (`TorchPlayer.dry_pass`).

**One check a turn** (the recipe's `HOLD` key, ``play_one_check``; absent: off, every decision checked): the recipe's sure
roots (``combat_sure``: a fight decision the network's own play wins from above 99% is not searched) are found by a check
that plays 16 games to the fight's end at every decision, about half of the search's time. With the key a passed check
holds to the end of the turn: the turn's later decisions are the network's own moves, unchecked, **outside boss rooms**. A
hold ends with the turn, at a move that was not this player's (a human's) and when the shadow was rebuilt or adopted from
the game or a card's cost set (`_repairs`; not at a stream's resync: the check plays sampled draws anyway). What it gives up, read off the 4,096 searched games of the 98.63% (runs/analysis/2026-12-24-search-bound,
cross-fitted, first order): 0.05 (0.01) points a game with 55% of the passed checks saved; with the bosses' too 0.18 (0.02)
and 84%. The play's rule alone: the trainer's search has none of it.

**The pre-fight bound** (the recipe's ``combat_prefight``; `sts_train.search`'s module docs of that name): a fight entered at a win
probability above it is the network's own, unsearched. The trainer's play reads W at each MAP decision as it passes it
(`Lookahead.observe_prefight`); here the shadow keeps its last MAP decision's observation (`shadow.Shadow.map_row`, whoever
played it: the network, a human, the search switched off) and `_search` reads W there at the first decision of the fight after
it. A run resumed at a fight's door never stood at that screen: it is made again from the save (`sts_bridge.before_fight`). A
fight without one is searched, as in the trainer: the first after an adoption that may have skipped a map screen, and a resumed
run's where the screen could not be made again.

**Thinking ahead** (`prepare`; the job's ``search_ahead``, on unless false): the shadow stands at the next decision as soon as
the network's action is taken, before the game has drawn it, so the agent starts that decision's search then, on a thread of
its own, and `__call__` takes the result. **It changes no action:** a decision's search is a function of its state and its
index alone (`reseed`), the state is copied on the caller's thread, and the result is taken only where the shadow still
stands exactly there (`_mark`: the observation, the RNG streams, the actions and the repairs); anything else is searched
again as if nothing had been prepared. One search runs at a time: `__call__` waits for the thread first. An error in it
stops the run where its result would have been taken, and is dropped with a result that is not. **Never after the action that
ends a fight:** the game drops what is still queued when the last death's animation ends (docs/DEVIATIONS.md section 1 class 2:
Reaper's heal), by frames, so a search that slowed the game down there could change the run itself.

**Limits, refused when the player is built:** a recipe whose lines read rewards along the root's own fight (the reward
state `Lookahead.advance` carries from step to step: reset here at each decision, which is exact for a search whose
values are win probabilities, the recipe's) is not checked for; the combat exit term's pre-fight snapshots and the
combat charges' price tables are trackers of every step of the episode and are not rebuilt here: a recipe with either
is refused (the release's recipe has ``combat_exit`` ``"w"`` and no charges).
"""

from __future__ import annotations

import hashlib
import json
import os
import threading
import time
from pathlib import Path

import numpy as np

from sts_env import splitmix64

from .search import MACRO_KINDS
from .shadow import lines_config

_MASK64 = (1 << 64) - 1

# The defaults, relative to the checkout's root: the directory of the torch checkpoints (the release's own files:
# `tools/release/anonymize_torch.py`'s, their tensors the training runs' bit for bit), the recipes' (``recipe_full.json``: every fight to
# its end, valued by W, 98.63% on 4,096 games of rd9's), and the interpreter that has torch (its own environment, never the
# checkout's main ``.venv``: ``UV_PROJECT_ENVIRONMENT=.venv-torch uv sync --group bridge-torch``). No V: a recipe that names one
# (``combat_v_net``) names it by its own path.
TORCH_DIR = "models/torch"
RECIPE_DIR = "models/torch"
NETS = ("macro_w_net", "combat_v_net", "combat_w_net")  # the settings of a `Lookahead` that name a W or V network
W_NETS = ("macro_w_net", "combat_w_net")  # those that name the entry's W
HOLD = "play_one_check"  # the recipe's key of "One check a turn" (module docs): the player's own, never a `Lookahead`'s
PYTHON = ".venv-torch/bin/python"
PYTHON_WINDOWS = ".venv-torch/Scripts/python.exe"


def torch_python() -> str:
    """The torch environment's interpreter, relative to the checkout's root: `PYTHON`, on Windows `PYTHON_WINDOWS` (a
    venv keeps it under ``Scripts``)."""
    import sys

    return PYTHON_WINDOWS if sys.platform == "win32" else PYTHON


def recipe_nets(path) -> tuple[str, ...]:
    """The settings of `NETS` a recipe file names ("none" is the key left out, as `load_recipe`'s reader has it; every one where
    the file is not there or is no JSON object: its own error comes where it is read)."""
    kw = _recipe(path)
    return NETS if kw is None else tuple(k for k in NETS if str(kw.get(k) or "none").strip().lower() != "none")


def _recipe(path) -> dict | None:
    """The recipe file's object, None where there is none to read."""
    try:
        kw = json.loads(Path(path).read_text())
    except (OSError, ValueError):
        return None
    return kw if isinstance(kw, dict) else None


def torch_job(root, net, name: str = "full", torch_dir=None, recipe=None, device: str = "auto") -> dict:
    """The job keys of ``--search full`` and ``--search lite`` (``name``; `from_job` reads them) for the entry ``net``
    (`networks.Network`, with a ``search``): the policy's checkpoint, the recipe file and the paths of the networks the recipe
    names (`recipe_nets`), from ``torch_dir`` (default `TORCH_DIR` under ``root``) and ``recipe`` (default the entry's, in
    `RECIPE_DIR`); a V by the recipe's own path, a bare name in ``torch_dir``. Raises ValueError naming whatever is missing and
    where it comes from."""
    # Absolute (`absolute`, never `resolve`): the agent runs in the game's directory, so a relative path would name another file.
    d = Path(torch_dir).absolute() if torch_dir else Path(root).absolute() / TORCH_DIR
    rec = Path(recipe).absolute() if recipe else Path(root).absolute() / RECIPE_DIR / net.search["recipes"][name]
    nets = [k for k in recipe_nets(rec) if k in W_NETS]
    files = [net.search["ckpt"], *([net.search["w"]] if nets else [])]
    missing = [f for f in files if not (d / f).exists()]
    if missing:
        raise ValueError(f"--search {name} needs {' and '.join(missing)}: download "
                         f"{'it' if len(missing) == 1 else 'them'} from the repository's Releases page into {d} (README.md, 'Playing with the search')")
    kw = _recipe(rec)
    if kw is None:
        raise ValueError(f"--search {name}: {rec} is no recipe (the search settings as a JSON object, critic_rows --search-kw's keys)")
    own = {k: d / str(kw[k]) for k in recipe_nets(rec) if k not in W_NETS}
    if gone := [f"{k} {p}" for k, p in own.items() if not p.exists()]:
        raise ValueError(f"--search {name}: the recipe {rec} names {', '.join(gone)}, which is not there")
    return {"search": name, "search_ckpt": str(d / net.search["ckpt"]), "search_recipe": str(rec), "search_device": device,
            "search_time": net.search["time"][name],
            # (the published files' sums, which `check` compares: not where the player names a directory of their own)
            **({} if torch_dir or not net.search.get("sha256") else {"search_sha256": {str(d / f): net.search["sha256"][f] for f in files}}),
            "search_nets": {**{k: str(d / net.search["w"]) for k in nets}, **{k: str(p) for k, p in own.items()}}}


def stale_refusal(why: str, ckpt, nets=()) -> str | None:
    """What the player says when the trainer's loaders refuse one of the search's checkpoints (the policy's, or the W's or
    V's the search loads as it is built) as a file of before a migration (``why``, their message, names
    `sts_train.migrate_switch`, `sts_train.migrate_intents`, `sts_train.migrate_pellets` or `sts_train.migrate_held_cost`): the
    search's files are pulled already migrated, never
    migrated in place. ``ckpt``: the policy's path, ``nets`` the others' (they sit in one directory). None for any other refusal."""
    if "sts_train.migrate_" not in why:
        return None
    return (f"{why}. The search: the checkpoints in {Path(ckpt).parent} are of before that change: get "
            f"{', '.join(sorted({Path(p).name for p in (ckpt, *nets)}))} again (move these aside: the launch then says where they come from)")


def from_job(job: dict, cfg: dict, log=None) -> "TorchPlayer":
    """The player of a job whose ``search`` is one of `networks.SEARCHES` (`torch_job`'s keys) on the shadow's env config."""
    return TorchPlayer(job["search_ckpt"], load_recipe(job["search_recipe"], job.get("search_nets")), cfg,
                       seed=int(job.get("search_seed", 0) or 0), device=job.get("search_device") or "auto", log=log,
                       trace=job.get("search_trace"), ahead=job.get("search_ahead", True) is not False, name=job["search"],
                       plain=job.get("search_plain"))


def stream_seeds(seed: int, decision: int, n: int) -> list[int]:
    """The seeds of the search's ``n`` determinization streams at a decision: a function of ``seed`` (``--search-seed``)
    and the decision's index alone (the numpy search's `sts_bridge.search.root_seeds` rule, under another salt)."""
    key = splitmix64((int(seed) ^ splitmix64(((int(decision) << 8) | 0xF7) & _MASK64)) & _MASK64)
    return [splitmix64(key ^ (i + 1)) for i in range(n)]


def unserved_card() -> str | None:
    """The NVIDIA card this build of torch has no kernels for, or None (CUDA 13's builds begin at the GTX 16 and RTX 20 series: on a GTX 10 the
    driver answers and the first kernel fails)."""
    import torch

    major, minor = torch.cuda.get_device_capability()
    made = [int(a[3:]) for a in torch.cuda.get_arch_list() if a.startswith("sm_") and a[3:].isdigit()]
    served = not made or any(a // 10 == major and a % 10 <= minor for a in made)
    return None if served else torch.cuda.get_device_name()


def pick_device(device: str = "auto", say=None) -> str:
    """``auto``: cuda when available and served by this torch (`unserved_card`: else said), else mps, else cpu; any other name as given."""
    import torch

    if device not in (None, "", "auto"):
        return str(device)
    if torch.cuda.is_available():
        if (old := unserved_card()) is None:
            return "cuda"
        if say is not None:
            say(f"the search runs on the CPU: this PyTorch no longer serves the {old} (it needs a GTX 16, an RTX or a later card)")
    if getattr(torch.backends, "mps", None) is not None and torch.backends.mps.is_available():
        return "mps"
    return "cpu"


PAUSE = 2.0  # seconds before a decision's last try on a card that ran out of memory (`TorchPlayer._search`)
CLOSE_WAIT = 0.25  # seconds `TorchPlayer.close` waits for a search still thinking ahead (not wanted; the launch waits for the result)
_MPS_SHIM = _FAST_BIAS = False


def mps_float32() -> None:
    """MPS has no float64, and the trainer's featurizer computes its HP fractions and bag probabilities in float64
    (``.double()``) before the embedding rounds them to float32: on an MPS tensor ``.double()`` gives float32 instead (the
    quotient rounded once to float32, not to float64 and then to float32: the same value but for a last-bit double
    rounding). Tensors of other devices are untouched. Installed once, by a player built on MPS."""
    global _MPS_SHIM
    if _MPS_SHIM:
        return
    import torch

    plain = torch.Tensor.double
    torch.Tensor.double = lambda self: self.float() if self.device.type == "mps" else plain(self)
    _MPS_SHIM = True


def convolved_bias(block, same, src, sib, key_bias, intent):
    """`Block.relation_bias` (five broadcast products and sums a block) as one 1x1 convolution over the relations. On an M1 Max the first
    took over half of a block's time (11.5 of 20.6 ms at 329 rows), this 0.7: a pass of 329 rows 192 -> 105 ms, its logits and values
    equal bit for bit; on an RTX 4070 1.3x, the same bits too. A masked key has -1e4 here for -inf (0 * -inf is no number): the softmax gives it 0 either way."""
    import torch

    rel = getattr(same, "_relations", None)  # (one tensor a pass, kept on `same`: every block reads the same relations)
    if rel is None:
        pad = torch.isinf(key_bias).to(same.dtype).expand(same.shape)
        rel = same._relations = torch.cat([same, src, sib, torch.zeros_like(same) if intent is None else intent, pad], 1)
    zero = torch.zeros_like(block.beta_same)
    w = torch.stack([block.beta_same, block.beta_src, zero if block.beta_sib is None else block.beta_sib, block.beta_intent,
                     torch.full_like(zero, -1e4)], 1)
    return torch.nn.functional.conv2d(rel, w[:, :, None, None])


def fast_bias() -> None:
    """`convolved_bias` in `Block.relation_bias`'s place on a GPU's tensors (MPS, CUDA); the CPU keeps the plain form. Installed once, by a
    player built on a GPU."""
    global _FAST_BIAS
    if _FAST_BIAS:
        return
    import torch

    from sts_train.encoding.model import Block

    torch.backends.cudnn.allow_tf32 = False  # (on by default: a convolution would round the betas to TF32)
    plain = Block.relation_bias
    Block.relation_bias = lambda self, same, *a: plain(self, same, *a) if same.device.type == "cpu" else convolved_bias(self, same, *a)
    _FAST_BIAS = True


def load_recipe(path, nets: dict | None = None) -> dict:
    """A recipe file's search settings (``critic_rows --search-kw``'s JSON object) with its network paths set
    (``nets``: ``combat_v_net``, ``combat_w_net``, ``macro_w_net`` to local checkpoint paths; a key the recipe lacks is
    left out). The recipe's own paths are another machine's; its ``note`` is for people."""
    kw = json.loads(Path(path).read_text())
    kw.pop("note", None)
    for key, val in (nets or {}).items():
        if key in kw and val:
            kw[key] = str(val)
    return kw


def reseed(la, seed: int, decision: int) -> None:
    """The streams of a `sts_train.search.Lookahead` (its combat roots', its macro roots', and its staged stages' two
    each) set from ``seed`` and the decision's index (`stream_seeds`), so a call's worlds depend on nothing before it."""
    stages = [x for _, x in la.staged.stages()] if la.staged is not None else []
    seeds = iter(stream_seeds(seed, decision, 2 + 2 * len(stages)))
    for x in (la, *stages):
        x.rng = np.random.default_rng(next(seeds))
        x.macro_rng = np.random.default_rng(next(seeds))


def eager_nets(kw: dict, schema, device, env) -> dict:
    """The networks ``kw`` (a `Lookahead`'s settings) names by a path, loaded eager on every device (module docs "The
    device"), once per file: laid over ``kw``, the search takes them as they are."""
    from sts_train import wnet

    return {k: wnet.cached(os.fspath(kw[k]), schema, device, env, compiled=False)
            for k in NETS if isinstance(kw.get(k), (str, os.PathLike))}


class SearchFailed(RuntimeError):
    """The search failed at a decision (`TorchPlayer.__call__`) or could not start: the run stops (module docs).
    ``decision`` and ``kind`` (None when it could not start), ``error`` (the cause's type and text), ``trace`` (its
    traceback's text)."""

    def __init__(self, why: str, decision: int | None = None, kind: str | None = None, error: str = "", trace: str = ""):
        super().__init__(why)
        self.decision, self.kind, self.error, self.trace = decision, kind, error, trace

    def record(self) -> dict:
        """The run's ``search_failure.json``."""
        return {"why": str(self), "decision": self.decision, "kind": self.kind, "error": self.error, "trace": self.trace}


class TorchPlayer:
    """The bridge's player under the trainer's search (module docs): ``player(sh) -> action``, with `search.Player`'s
    surface for the agent (``records``, ``failures``, ``last``, ``summary()``, ``close()``). ``ckpt``: the
    policy's torch checkpoint; ``recipe``: the search settings laid over the checkpoint's own (`load_recipe`); ``cfg``:
    the shadow's env config; ``seed``: ``--search-seed``; ``ahead``: whether `prepare` thinks ahead (module docs); ``name``: which
    search it is, for the messages (`networks.SEARCHES`); ``plain``: an NVIDIA card without its fast passes (module docs "The device")."""

    def __init__(self, ckpt: str, recipe: dict, cfg: dict, seed: int = 0, device: str = "auto", threads: int | None = None, log=None,
                 torch_threads: int | None = None, trace=None, ahead: bool = True, name: str = "full", plain: bool | None = None):
        import torch

        from sts_env import VecEnv
        from sts_train.critic_rows import search_kw_with
        from sts_train.eval import load_checkpoint, search_kw_refusal
        from sts_train.search import Lookahead

        self.log, self.name = log or (lambda m: None), name
        self.seed = int(seed)
        # ``trace`` (a path; None: none): one JSON line per decision as it is taken (its index, kind, seconds, whether it
        # was searched and changed): a slow run's times can be read while it plays.
        self.trace = open(trace, "a", buffering=1) if trace else None
        self.device = torch.device(pick_device(device, self.log))
        torch.backends.cuda.matmul.allow_tf32 = False
        torch.backends.cudnn.allow_tf32 = False
        torch.set_float32_matmul_precision("highest")
        if torch_threads:
            torch.set_num_threads(int(torch_threads))
        if self.device.type == "mps":
            mps_float32()
        if self.device.type != "cpu":
            fast_bias()
        kw_nets = dict(recipe)  # (the files a refusal names)
        try:
            self.agent, self.tables, _, ck = load_checkpoint(str(ckpt), self.device)
        except SystemExit as e:  # (the loaders' refusal of a file of before a migration: `stale_refusal`)
            why = stale_refusal(str(e), ckpt, [kw_nets[k] for k in NETS if kw_nets.get(k)])
            if why is None:
                raise
            raise ValueError(why) from None
        if hasattr(self.agent, "amp"):
            self.agent.amp = False
        self.agent.eval()
        self.runner = None  # (an NVIDIA card's fast passes, `search_graphs`; ``plain``: True the plain ones, False the fast ones, None by the card)
        if self.device.type == "cuda" and plain is not True:
            from .search_graphs import half, install

            dtype = half()
            if dtype is not None or plain is False:  # (a card without half precision gains a fifth at best, and loses beside a game)
                self.runner = install(self.agent, dtype, say=self.log)
        recipe = dict(recipe)
        self.hold = recipe.pop(HOLD, False)
        if not isinstance(self.hold, bool):
            raise ValueError(f"the recipe's {HOLD} is true or false, not {self.hold!r}")
        kw = search_kw_with(ck.get("args", {}), override=recipe)
        kw["amp_leaf"] = self.runner is not None and self.runner.dtype is not None  # half precision in the fast passes alone (module docs)
        if self.runner is not None:
            kw["chunk"] = self.runner.graph_batch
        # (each distinct row of a wave evaluated once: the recipe's own word, never the checkpoint's; free beside the fast passes, which
        # read the rows' hashes from the env)
        kw["dedup"] = recipe.get("dedup", 0 if self.runner is None else 2)
        why = search_kw_refusal(kw)
        if why:
            raise ValueError(f"the search settings are refused: {why}")
        self.kw = kw
        if threads is None:  # (beside the fast passes the lines' own moves are a quarter of a search's time)
            threads = 2 if self.runner is None else max(2, min(6, (os.cpu_count() or 4) // 2))
        self.env = VecEnv(1, int(threads), 0, lines_config(cfg))
        self.schema = self.env.schema()
        self.ring = self.env.alloc_ring(2)
        self.env.reset(0)
        try:  # (the search loads its W and V networks as it is built: a file of before a migration beside a migrated policy)
            nets = eager_nets(kw, self.schema, self.device, self.env)
            self.la = Lookahead(self.env, self.agent, self.tables, self.device, pin=self.device.type == "cuda", **{**kw, **nets})
        except ValueError as e:
            why = stale_refusal(str(e), ckpt, [kw_nets[k] for k in NETS if kw_nets.get(k)])
            if why is None:
                raise
            raise ValueError(why) from None
        if self.la.exit_snap is not None or self.la.charges is not None:
            raise ValueError("the combat exit term and the combat charges read trackers of every step of the episode, which "
                             "this backend does not rebuild at a decision: a recipe with combat_exit 'w' and no charges")
        self.names = list(dict.fromkeys([*self.tables, "mask"]))
        self.obs_names = [t for t in self.schema.obs_tables if t in self.ring]
        self.kind_names = list(self.schema.enums["decision_kind"])
        self.col_kind = self.schema.col("scalars", "decision_kind")
        self.kinds_spec = str(kw.get("kinds") or "all")
        if self.hold and not kw.get("combat_sure"):
            raise ValueError(f"the recipe's {HOLD} holds the sure roots' check (combat_sure), which the recipe does not make")
        self.col_turn, self.col_floor = (self.schema.col("scalars", c) for c in ("turn", "floor"))
        self.col_room = self.schema.col("scalars", "room_kind")
        self.boss = list(self.schema.enums["room_symbol"]).index("BOSS")
        self._told: dict | None = None  # (the last map row whose fight the log said the network plays)
        self._pre: tuple | None = None  # the shadow's last map row and W's win probability there ("The pre-fight bound")
        self._held: dict | None = None  # the check that holds: its turn, and where the shadow stands after the move ("One check a turn")
        self.ahead = bool(ahead)
        self._next: dict | None = None  # the decision thought ahead (`prepare`): its mark, thread and result
        self._fought = False  # whether the last decision was a fight's (`prepare` leaves the one after a fight alone)
        self.thought = {"ahead": 0, "stale": 0}  # the prepared decisions taken, and those searched again
        self.records: list[dict] = []
        self.failures: list[dict] = []
        self.last: dict | None = None
        self.procs = 0
        self.pool = None
        self._torch = torch
        if self.runner is not None:  # (in every process that plays: the fast passes that cannot run, or run wrong, give way to the plain ones)
            self.runner.given_up = self._plain_waves
            self.runner.trial({k: torch.from_numpy(self.ring[k][0]).to(self.device) for k in self.names})

    def _plain_waves(self) -> None:
        """The waves the plain passes have without a runner: whole, where the fast ones cut them to their largest shape (the plain
        passes are half as slow again a row at that size)."""
        from sts_train.search import MACRO_CHUNK_ROWS

        for la in (self.la, *(x for _, x in (self.la.staged.stages() if self.la.staged is not None else ()))):
            la.chunk, la.macro_chunk = 0, MACRO_CHUNK_ROWS

    @property
    def passes(self) -> str:
        """How the leaf passes run, for the log and the check's line."""
        r = self.runner
        return "plain float32 passes" if r is None or r.failed else f"fast passes in {str(r.dtype or self._torch.float32)[6:]}"

    # -- one decision ---------------------------------------------------------------------------------
    def root(self, episode, obs: dict, decision: int, map_row: dict | None = None) -> dict:
        """The trainer's search at ``episode``'s decision (an `EnvEpisode`, only read; ``obs`` its observation with the
        mask; ``map_row`` the run's last MAP decision's observation, `shadow.Shadow.map_row`): the action (the acting scores' argmax), the policy's own, the masked logits, the acting scores, whether
        the row was searched, and the call's diagnostics (``Lookahead.last``)."""
        self._load(episode, obs)
        return self._search(decision, map_row)

    def _load(self, episode, obs: dict) -> None:
        """The decision into the player's own env and row (``episode`` is read on the caller's thread alone: a Rust object
        of the thread that made it)."""
        ring = self.ring
        for k in self.obs_names:
            if k in obs:
                ring[k][0][0] = np.asarray(obs[k]).reshape(ring[k][0][0].shape)
        ring["mask"][0][0] = np.asarray(obs["mask"]).reshape(-1)
        self.env.load_episode(0, episode)
        for k in ("terminated", "truncated"):
            if k in ring:
                ring[k][0][0] = 0

    def _before(self, map_row: dict | None) -> float:
        """W's win probability at the map screen before the fight (module docs "The pre-fight bound"), NaN without one; read once a row."""
        if map_row is None:
            return float("nan")
        if self._pre is None or self._pre[0] is not map_row:
            tables = self.la.combat_w_net.tables
            self._pre = (map_row, float(self.la.prefight_w({k: np.asarray(map_row[k]).reshape(self.ring[k][0].shape) for k in tables})[0]))
        return self._pre[1]

    def _search(self, decision: int, map_row: dict | None = None) -> dict:
        """`root`'s search at the loaded decision. Beside the fast passes it starts again, from the same seeds, where the card ran out of
        memory (in a pass of W's or a plain one: the runner answers for its own), the recorded shapes gone, the second time on the plain
        passes; and where a pass gave no numbers (`PaddedRunner.sound`), on the plain ones. So a search that began on the fast passes never
        ends the run before the plain ones, alone on the card, have tried it. Fast passes given up for want of memory come back here
        (`PaddedRunner.again`)."""
        run, full = self.runner, 0
        if run is not None:
            run.again()
        while True:
            fast = run is not None and run.failed is None
            try:
                r = self._search_once(decision, map_row)
                if not fast or run.sound():
                    return r
            except RuntimeError as e:
                if not fast:
                    raise
                from .search_graphs import no_memory

                if not no_memory(e):
                    raise
                full += 1
            if full and run.failed is None:  # (past the handler: its traceback held the failed pass's tensors)
                run._drop()
                if full > 1:
                    run._give_up("too little free memory on the card", short=True)
                else:
                    self.log("the card is out of memory: the search drops its recorded passes and searches the decision again")
            self._clear()
            if full and run.failed is not None:  # (the last try: what filled the card may be gone in a moment)
                time.sleep(PAUSE)

    def _search_once(self, decision: int, map_row: dict | None) -> dict:
        torch = self._torch
        la, ring = self.la, self.ring
        la.reset(ring["monsters"][0])
        reseed(la, self.seed, decision)
        if la.combat_prefight is not None:
            la.w_pre[0] = self._before(map_row) if int(ring["scalars"][0][0, self.col_turn]) > 0 else np.nan
        with torch.no_grad():
            from sts_train.models import masked_logits

            t = {k: torch.from_numpy(ring[k][0]).to(self.device) for k in self.names}
            logits, v = self.agent(t)
            ml = masked_logits(logits, t["mask"])
            la.improve(ring, 0, ml, v.float())
            score = la.last_act_score
            action = int(score.argmax(-1)[0])
            pol = int(ml.argmax(-1)[0])
        # Whether the search rooted the row: its kind is searched and it is no forced row out of combat (the trainer's rules).
        kind = self.kind_names[int(ring["scalars"][0][0, self.col_kind])]
        # nor a fight's that the pre-fight bound leaves to the network (``easy``).
        easy = (la.last or {}).get("combat_prefight/skipped", 0.0) > 0
        searched = bool(la.searched(ring, 0)[0]) and not easy and not (kind in MACRO_KINDS and bool(la.forced(ring["mask"][0])[0]))
        return {"action": action, "policy_action": pol, "ml": ml[0].float().cpu().numpy(), "score": score[0].float().cpu().numpy(),
                "searched": searched, "easy": easy, "stats": dict(la.last or {})}

    def _own(self) -> dict:
        """`_search`'s record of a decision under a check that holds: the network's own move, nothing searched."""
        a = self._greedy()
        return {"action": a, "policy_action": a, "searched": False, "stats": {}, "held": True}

    def _mark(self, sh) -> dict:
        """Where the shadow stands, to tell whether it still does: the decision's index, its last action, the shadow's repairs
        from the game (a rebuilt env, an adopted state, a card's cost), the RNG streams and the observation with its mask."""
        obs = {k: np.array(v) for k, v in sh.observation().items()}
        obs["mask"] = np.array(sh.mask())
        return {"at": (len(sh.actions), sh.actions[-1] if sh.actions else None), "repairs": self._repairs(sh),
                "rng": {n: list(v) for n, v in sh.env_rng().items()}, "obs": obs, "map": getattr(sh, "map_row", None)}

    @staticmethod
    def _repairs(sh) -> tuple:
        return tuple(len(x) if isinstance(x, list) else x for x in (getattr(sh, n, 0) for n in ("rebuilds", "adoptions", "card_sets")))

    @staticmethod
    def _same(a: dict, b: dict) -> bool:
        return a["map"] is b["map"] and (a["at"], a["repairs"], a["rng"]) == (b["at"], b["repairs"], b["rng"]) and a["obs"].keys() == b["obs"].keys() \
            and all(np.array_equal(v, b["obs"][k]) for k, v in a["obs"].items())

    def _kind(self, mark: dict) -> str:
        return self.kind_names[int(mark["obs"]["scalars"].reshape(-1)[self.col_kind])]

    def _turn(self, mark: dict) -> tuple[int, int] | None:
        """The fight's turn a check may hold through, ``(floor, turn)``: None out of a fight and in a boss room."""
        sc = mark["obs"]["scalars"].reshape(-1)
        if self._kind(mark) in MACRO_KINDS or int(sc[self.col_turn]) <= 0 or int(sc[self.col_room]) == self.boss:
            return None
        return int(sc[self.col_floor]), int(sc[self.col_turn])

    def _holds(self, mark: dict) -> bool:
        """Whether a passed check of this turn holds here (module docs "One check a turn")."""
        h = self._held
        return h is not None and (h["turn"], h["at"], h["repairs"]) == (self._turn(mark), mark["at"], mark["repairs"])

    def _checked(self, mark: dict, r: dict) -> None:
        """After a decision: the hold its passed check starts, a hold carried on, or none."""
        turn = self._turn(mark) if self.hold else None
        passed = r.get("held") or r["stats"].get("combat_sure/skipped", 0.0) > 0
        self._held = {"turn": turn, "at": (mark["at"][0] + 1, r["action"]), "repairs": mark["repairs"]} if turn and passed else None

    def _think(self, mark: dict, held: bool) -> dict:
        """The decision of the loaded state: its record with ``seconds``."""
        t0 = time.perf_counter()
        r = self._own() if held else self._search(mark["at"][0], mark["map"])
        r["seconds"] = time.perf_counter() - t0
        return r

    def prepare(self, sh) -> None:
        """Starts the search of the shadow's current decision, which the game has not reached yet (module docs "Thinking
        ahead"); the agent calls it after the network's own action. Nothing where the player does not think ahead, the episode
        is over, a rule decides (`shadow.Shadow.ruled`) or the action ended a fight. Never raises for the search: its error is `__call__`'s."""
        if not self.ahead or sh.done or sh.ruled() is not None:
            return
        self._join()
        mark = self._mark(sh)
        if self._fought and self._kind(mark) in MACRO_KINDS:
            return
        held = self._holds(mark)
        try:
            self._load(sh.env, mark["obs"])
        except BaseException as e:  # noqa: BLE001 - nothing prepared: the decision's own call meets the error and stops the run on it
            from .mirror import recoverable

            if not recoverable(e):  # (as in `__call__`: a Rust panic is, an interrupt is not)
                raise
            return
        job = {"mark": mark, "r": None, "error": None}

        def run():
            try:
                job["r"] = self._think(mark, held)
            except BaseException as e:  # noqa: BLE001 - `__call__` raises it on the agent's thread
                job["error"] = e

        job["thread"] = threading.Thread(target=run, name="search-ahead", daemon=True)
        self._next = job
        job["thread"].start()

    def _join(self, timeout: float | None = None) -> dict | None:
        """Waits for the thread, if one runs; what it was asked, no longer pending."""
        job, self._next = self._next, None
        if job is not None:
            job["thread"].join(timeout)
        return job

    def __call__(self, sh) -> int:
        t0 = time.perf_counter()
        job = self._join()
        mark = self._mark(sh)
        kind, decision = self._kind(mark), mark["at"][0]
        ahead = job is not None and self._same(job["mark"], mark)
        if job is not None:
            self.thought["ahead" if ahead else "stale"] += 1
        try:
            if ahead:
                if job["error"] is not None:
                    raise job["error"]
                r = job["r"]
            else:
                if job is not None and job["error"] is not None:
                    self._clear()  # (the failed call's worlds)
                held = self._holds(mark)
                self._load(sh.env, mark["obs"])
                r = self._think(mark, held)
        except BaseException as e:  # noqa: BLE001 - the run stops on it (module docs "A failure stops the run")
            from .mirror import recoverable

            if not recoverable(e):  # (KeyboardInterrupt and the like; a Rust panic, a BaseException, is turned into the stop)
                raise
            self._clear()
            import traceback

            trace = "".join(traceback.format_exception(e))[-6000:]
            error = f"{type(e).__name__}: {e}"
            self.log("search failure:\n" + trace)
            self.failures.append({"decision": decision, "kind": kind, "error": error})
            self.records.append({"kind": kind, "searched": False, "failed": True})
            self.log(f"search failed at decision {decision} ({kind}): {error}; the run stops")
            raise SearchFailed(f"the {self.name} search failed at decision {decision} ({kind}): {error}", decision, kind, error,
                               trace) from e
        self._checked(mark, r)
        if r.get("easy") and mark["map"] is not self._told:
            self._told = mark["map"]
            self.log(f"search {self.name}: {100 * self._before(mark['map']):.1f}% to win before this fight: the network plays it alone")
        self._fought = kind not in MACRO_KINDS
        waited = time.perf_counter() - t0  # (what the game stood still for; ``seconds``: what the search took)
        self.last = r
        rec = {"kind": kind, "searched": r["searched"], "seconds": r["seconds"], "waited": waited,
               "changed": r["action"] != r["policy_action"], "leaves": 0, "held": bool(r.get("held")), "easy": bool(r.get("easy")), "ahead": ahead}
        self.records.append(rec)
        if self.trace is not None:
            sc = mark["obs"]["scalars"].reshape(-1)
            self.trace.write(json.dumps({"d": decision, "kind": kind, "floor": int(sc[self.col_floor]), "s": round(r["seconds"], 3),
                                         "wait": round(waited, 3), "searched": bool(r["searched"]), "changed": rec["changed"],
                                         "held": rec["held"], "easy": rec["easy"], "ahead": ahead, "plies": int(r["stats"].get("plies", 0)), "t": round(time.time(), 1)}) + "\n")
        return r["action"]

    def _greedy(self) -> int:
        """The network's own action at the row in the ring (the trainer's plain argmax of the masked logits)."""
        from sts_train.models import masked_logits

        with self._torch.no_grad():
            t = {k: self._torch.from_numpy(self.ring[k][0]).to(self.device) for k in self.names}
            return int(masked_logits(self.agent(t)[0], t["mask"]).argmax(-1)[0])

    def dry_pass(self) -> None:
        """One pass through the policy and each of the search's networks on the reset env's row (`check`): a network that
        loads but cannot run on this device or build of torch fails here, before the game starts. Reading the results
        waits for the device, whose errors come late."""
        torch = self._torch
        nets = {k: n for k in NETS if (n := getattr(self.la, k)) is not None}
        with torch.no_grad():
            t = {k: torch.from_numpy(self.ring[k][0]).to(self.device) for k in self.obs_names + ["mask"]}
            out = {"the policy": self.agent({k: t[k] for k in self.names})[1]}
            out.update({k: n({x: t[x] for x in (getattr(n, "tables", None) or self.names)}) for k, n in nets.items()})
        bad = [k for k, x in out.items() if not bool(torch.isfinite(x).all())]
        if bad:
            raise ValueError(f"the search's networks give no finite value on {self.device}: {', '.join(bad)}")

    def _clear(self) -> None:
        try:
            self.env.pool_clear()
        except Exception:  # noqa: BLE001
            pass

    # -- `search.Player`'s surface for the agent ------------------------------------------------------------
    def close(self) -> None:
        job = self._join(CLOSE_WAIT)
        if job is None or not job["thread"].is_alive():  # (a search still running keeps its pool: it ends with the process)
            self._clear()
        if self.trace is not None:
            self.trace.close()
            self.trace = None

    def summary(self) -> dict:
        recs = [r for r in self.records if "seconds" in r]
        by: dict[str, list[float]] = {}
        for r in recs:
            by.setdefault(r["kind"], []).append(r["seconds"])
        sec = [r["seconds"] for r in recs]
        searched = [r for r in recs if r.get("searched")]
        return {
            "backend": "torch", "device": str(self.device), "kinds": self.kinds_spec, "seed": self.seed, "procs": 0, "source": "recipe",
            "settings": {k: v for k, v in self.kw.items() if isinstance(v, (str, int, float, bool, dict, type(None)))},
            "decisions": len(self.records), "searched": len(searched), "changed": sum(bool(r.get("changed")) for r in searched),
            "refused": 0, "failures": len(self.failures), "failure_list": self.failures[:20], "pool_failure": None,
            "seconds": round(float(sum(sec)), 2), "median_s": round(float(np.median(sec)), 4) if sec else None,
            "p90_s": round(float(np.percentile(sec, 90)), 4) if sec else None, "leaves": 0,
            "waited_s": round(float(sum(r["waited"] for r in recs)), 2), "held": sum(r["held"] for r in recs),
            "easy": sum(r["easy"] for r in recs), **self.thought,
            "per_kind": {k: {"n": len(v), "median_s": round(float(np.median(v)), 4), "p90_s": round(float(np.percentile(v, 90)), 4),
                             "max_s": round(float(np.max(v)), 3), "total_s": round(float(np.sum(v)), 2)} for k, v in sorted(by.items())},
        }


def check(job_path) -> str:
    """``launch``'s check of its search before the game starts (module docs): the player built from the job the agent
    will read (``JOB``, launch's ``job.json``), on its env config, as `agent._search_player` builds it; the line to show.
    Raises on anything wrong (the launch stops with it)."""
    from . import rngfix
    from .ban import with_ban
    from .net import model_files
    from .networks import with_caps
    from .shadow import env_config

    rngfix.apply()  # (the RNG Fix mode as the agent turns it on: launch's environment for both)
    job = json.loads(Path(job_path).read_text(encoding="utf-8"))
    meta = json.loads(model_files(job["model"])[0].read_text(encoding="utf-8"))
    # (``stop``'s default the agent's own, `agent.run_shadow`'s: ``act_end``, which ``launch --act1`` leaves to it.)
    base = meta.get("env_config")
    base = with_ban(with_caps(base, job.get("caps")) if base else base, job.get("ban"))
    cfg = env_config(job["ascension"], base, job.get("stop", "act_end"), bool(job.get("final_act")), False)
    t0 = time.perf_counter()
    for path, want in (job.get("search_sha256") or {}).items():
        with open(path, "rb") as f:
            if hashlib.file_digest(f, "sha256").hexdigest() != want:  # (a download cut short, or another network's file under this name)
                raise ValueError(f"{path} is not this version's file (its sha256 is another): delete it and download it again")
    said: list[str] = []  # (what the player says of its device and its passes: part of the line)
    player = from_job(job, cfg, log=said.append)
    try:
        player.dry_pass()
        how = f", {player.passes}" if str(player.device).startswith("cuda") else ""
        return (f"search {job.get('search', 'full')}: ready on {player.device}{how} ({time.perf_counter() - t0:.1f} s to load; recipe kinds "
                f"{player.kinds_spec}){''.join('. ' + m[:1].upper() + m[1:] for m in said)}")
    finally:
        player.close()


def main(argv=None) -> int:
    import argparse
    import sys
    import traceback

    ap = argparse.ArgumentParser(prog="python -m sts_bridge.search_torch", description=check.__doc__)
    ap.add_argument("--check", required=True, metavar="JOB", help="the agent's job file (launch's job.json)")
    args = ap.parse_args(argv)
    try:
        print(check(args.check), flush=True)
    except Exception as e:  # noqa: BLE001 - the launch prints it and stops
        if isinstance(e, ModuleNotFoundError) and (e.name or "").split(".")[0] == "torch":
            print(f"no torch in {sys.executable}: `UV_PROJECT_ENVIRONMENT=.venv-torch uv sync --group bridge-torch` in this folder", file=sys.stderr, flush=True)
        else:  # (a ValueError is one of ours, a sentence; anything else with its traceback)
            print(str(e) if type(e) is ValueError else traceback.format_exc()[-6000:], file=sys.stderr, flush=True)
        return 1
    return 0


if __name__ == "__main__":
    import sys

    sys.exit(main())
