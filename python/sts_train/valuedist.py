"""The HL-Gauss value head (``ppo.py --value-dist hlgauss``; the user's decision, 2026-10-18; the design
docs/research/2026-10-18-hl-gauss-design.md; Farebrother et al. 2024, "Stop Regressing: Training Value Functions via
Classification for Scalable Deep RL", §3.1 and its Appendix A's reference code).

A critic outputs ``M`` logits per head (per decision kind under ``value_heads="kind"``: ``K x M``) over the bins of a
range ``[LO, HI]``: width ``w = (HI - LO) / M``, edges ``LO + k w`` (``k = 0..M``, the paper's ``linspace(LO, HI, M + 1)``)
and centres ``LO + (i - 1/2) w``. Its **value** is the expectation ``sum_i softmax(l)_i z_i`` (`expectation`): every
consumer of a value reads that scalar, unchanged. Its **target** for a scalar return ``y`` is the histogram of
``N(clamp(y, LO, HI), sigma^2)`` over the edges (`target`): the normal CDF's differences between neighbouring edges, **the
tails folded into the end bins** (the first bin takes everything below its upper edge, the last everything above its lower
edge, so the histogram sums to 1 exactly; the paper's code renormalises the in-range mass instead, which differs only by
the tail mass beyond the range, nil more than 3 sigma inside it), ``sigma = r w`` with ``r`` the smoothing ratio (0.75,
the paper's recommendation: about 6 bins carry the mass). The **loss** is the cross-entropy between that histogram and
``softmax(l)`` (`cross_entropy`, `critic_ce`).

Two critics, two supports (`ValueDist`): ``combat`` is the critic ``v`` (the combat chain's V under ``--chains semi``; the
one critic of ``--stacks one``), ``macro`` the critic ``w`` (W). Row 0 and row 1 of the tensors `ValueDist.edges`,
`centres` and `sigmas` (`TransformerAgent` keeps them as non-persistent buffers ``value_edges``, ``value_centres``,
``value_sigma``, rebuilt from the run's arguments). A row's support in the loss is its routed critic's: V's where
``scalars.turn > 0``, W's elsewhere and at the x0 rows' W pass.

**The default ranges** (`default_ranges`; the design's "Flags"; MARGIN at both ends, so a target at a derived bound sits a
few bins inside the support, where a histogram's mean can reach it): the run reward's HP term is ``(HP healed - HP lost) /
80`` (`HP_SCALE`) and an episode or a fight moves it by at most `HP_SPAN` (160 HP: A20's Ironclad starts at 75 max HP);
the free-kill penalty P and the turn cost eps (one miss and a turn cap's worth of turns, `TURN_CAP`) can push a fight
below a death's return; the macro reward pays ``B`` (``--win-bonus``) at the Heart, ``p / 17`` per floor (a heart run's
floors pay about ``3.35 p``, bounded by `RUN_FLOOR_ACTS` ``p``) and ``b`` (``--act-bonus``) at up to `RUN_CROSSINGS`
crossings; the exit term ``C + W(y') - W(y°)`` sits near ``C``, its difference bounded by `EXIT_DIFF`. Under the floor
refund (``--floor-refund 1``, act and run rewards; `rewards`' module docs) a lost episode's end pays back ``p / 17`` per
floor of the run's absolute floor, so a return still to come reaches ``-p_floor * floor`` (about ``-1.0`` at the Heart):
the lower bounds of the critics whose chain pays it move down by `RUN_FLOOR_ACTS` ``p``: W's always, V's under one chain
and under ``--chains semi`` with the exit ``w`` (``c_w`` times it there, ``c_w`` above 1), never under ``const_diff``
(`rewards.combat_refund`: the combat chain pays no refund there).

**Per critic** (``--value-dist-critics``, 2026-10-27; docs/research/2026-10-27-hl-v-refit-build-brief.md): ``both`` (the
default: the head above on ``v`` and ``w``, bit for bit), ``v`` (``v`` alone has M logits per output; ``w`` stays the scalar
critic, one number per output, the squared-error loss) or ``w`` (the reverse). `ValueDist.critics` and `ValueDist.has`
say which; the supports keep both rows whatever the setting (a scalar critic's row is unread). The model gives M outputs,
the zero start and the expectation to the HL critics alone (`TransformerAgent._critic`); inside `value_logits` a scalar
critic returns its one number at every one of the M columns, so every routed pass carries one width and a loss reads
column 0 at that critic's rows. `check_init` matches the critics as it matches the bins and ranges, and `last_layers`
names the HL critics' last layers alone (the ones a scalar checkpoint cannot fill). ``ppo.py`` refuses anything but
``both`` (its learner's routed pass carries one width; the per-critic learner is the online arm's build, if the offline
test earns it): the setting is ``distill_train``'s, whose ``--refit 1`` swaps a scalar checkpoint's critic readout for a
fresh HL one (its module docs "Refitting a checkpoint's critic").
"""

from __future__ import annotations

import argparse
import math
from dataclasses import dataclass

try:  # the tensor functions need torch (the training boxes); the settings' parts are plain Python (the Mac too)
    import torch
except ImportError:  # pragma: no cover
    torch = None

VALUE_DISTS = ("scalar", "hlgauss")
DEFAULT_BINS = 101  # the paper's synthetic experiment (App. B.5); its §5.1.2 sweep (21-201 bins) finds the ratio, not M, matters
DEFAULT_SIGMA_RATIO = 0.75  # sigma / bin width (§3.1 "How should we tune sigma in practice?"; App. B.1)
HP_SCALE = 80.0  # the run (act, combat) reward's HP term: (HP healed - HP lost) / 80
HP_SPAN = 2.0  # the most HP an episode or a fight moves a return by: 160 HP at 1/80
MARGIN = 1.0  # room beyond each derived bound
EXIT_DIFF = 1.0  # |W(y') - W(y°)|'s bound in the exit term C + W(y') - W(y°)
TURN_CAP = 30  # a run episode's combat turn cap (sts_env::sts::RUN_TURN_CAP): the turn cost's most per fight
# (TURN_CAP is the Ironclad's. The run turn cap is per character since 2026-12-15, `sts_env.run_turn_cap`, the Silent's
# higher: her lineage trains scalar critics (the kit's lines; `--value-dist scalar` sizes no support), so nothing here reads
# her cap. An HL-Gauss run of a character with a higher cap would need `default_ranges` to take the config's cap: at the
# kit's turn costs, 0.001-0.0025 a turn, each 10 turns above 30 lower a fight's worst return by 0.01-0.025, inside MARGIN
# for any cap in sight, so the supports of before would still hold her returns.)
RUN_FLOOR_ACTS = 4  # a run's floor credit is at most 4 acts' worth (a heart run's 57 floors pay 57/17 p)
RUN_CROSSINGS = 3  # the act crossings that can pay --act-bonus in a run
CRITICS = ("combat", "macro")  # the support rows: the critic v, the critic w
CRITIC_SETS = ("both", "v", "w")  # ``--value-dist-critics``: the critics with the HL-Gauss head (module docs "Per critic")
# The argparse names of the knobs (``--value-bins`` ...): refused under ``--value-dist scalar``.
KNOBS = ("value_bins", "value_sigma_ratio", "value_range_combat", "value_range_macro", "value_dist_critics")


@dataclass(frozen=True)
class ValueDist:
    """An HL-Gauss head's settings: ``bins`` (M), ``sigma_ratio`` (r) and the two critics' ranges ``combat`` (the critic
    ``v``) and ``macro`` (``w``), each ``(LO, HI)``; ``critics``, which critics have the head (`CRITIC_SETS`: ``both``,
    ``v`` or ``w``; the other one stays scalar: module docs "Per critic")."""

    bins: int
    sigma_ratio: float
    combat: tuple[float, float]
    macro: tuple[float, float]
    critics: str = "both"

    def __post_init__(self) -> None:
        if int(self.bins) != self.bins or self.bins < 2:
            raise ValueError(f"--value-bins is the count of bins M: need an integer >= 2, not {self.bins}")
        if not (math.isfinite(self.sigma_ratio) and self.sigma_ratio > 0):
            raise ValueError(f"--value-sigma-ratio is sigma over the bin width: need it > 0, not {self.sigma_ratio}")
        for name, (lo, hi) in zip(CRITICS, (self.combat, self.macro)):
            if not (math.isfinite(lo) and math.isfinite(hi) and lo < hi):
                raise ValueError(f"--value-range-{name} is LO,HI with LO < HI, both finite: not {lo},{hi}")
        if self.critics not in CRITIC_SETS:
            raise ValueError(f"--value-dist-critics is one of {', '.join(CRITIC_SETS)}, not {self.critics!r}")

    def has(self, critic: str) -> bool:
        """Whether the critic ``"v"`` or ``"w"`` has the HL-Gauss head (M logits per output); False: it is scalar."""
        if critic not in ("v", "w"):
            raise ValueError(f"a critic is 'v' or 'w', not {critic!r}")
        return self.critics in ("both", critic)

    def ranges(self) -> tuple[tuple[float, float], tuple[float, float]]:
        return (tuple(self.combat), tuple(self.macro))

    def width(self, i: int) -> float:
        """Critic ``i``'s bin width (0 the combat critic ``v``, 1 the macro critic ``w``)."""
        lo, hi = self.ranges()[i]
        return (hi - lo) / self.bins

    def edges(self):
        """``[2, M + 1]`` float32: each critic's bin edges (the paper's ``linspace(LO, HI, M + 1)``)."""
        return torch.stack([torch.linspace(lo, hi, self.bins + 1, dtype=torch.float32) for lo, hi in self.ranges()])

    def centres(self):
        """``[2, M]`` float32: each critic's bin centres (the edges' midpoints)."""
        e = self.edges()
        return (e[:, :-1] + e[:, 1:]) / 2

    def sigmas(self):
        """``[2]`` float32: each critic's sigma, ``r`` times its bin width."""
        return torch.tensor([self.sigma_ratio * self.width(i) for i in range(2)], dtype=torch.float32)

    def describe(self) -> str:
        parts = [f"{name} [{lo:g}, {hi:g}] (bin {self.width(i):.4g}, sigma {self.sigma_ratio * self.width(i):.4g})"
                 for i, (name, (lo, hi)) in enumerate(zip(CRITICS, self.ranges()))]
        # (``both``: the line of before, word for word; a per-critic head names the critic and the scalar one)
        who = "" if self.critics == "both" else f" on the critic {self.critics} alone ({'w' if self.critics == 'v' else 'v'} scalar)"
        return f"HL-Gauss{who}, {self.bins} bins, sigma {self.sigma_ratio:g} x the bin width; {'; '.join(parts)}"


def target(y, edges, sigma):
    """The HL-Gauss histograms ``[B, M]`` of the returns ``y [B]`` (module docs): ``edges [B, M + 1]`` (or ``[M + 1]``,
    every row's) and ``sigma [B]`` (or a scalar) per row; ``y`` clamped into each row's range first; the tails folded into
    the end bins, so each row sums to 1. In the edges' dtype (float32 in the trainer)."""
    y = y.to(edges.dtype)
    if edges.dim() == 1:
        edges = edges.expand(y.shape[0], -1)
    sigma = torch.as_tensor(sigma, dtype=edges.dtype, device=y.device)
    if sigma.dim() == 0:
        sigma = sigma.expand(y.shape[0])
    y = torch.minimum(torch.maximum(y, edges[:, 0]), edges[:, -1])
    inner = edges[:, 1:-1]  # the M - 1 edges between bins; the outer two take the tails
    cdf = 0.5 * (1.0 + torch.erf((inner - y[:, None]) / (sigma[:, None] * math.sqrt(2.0))))
    zero = cdf.new_zeros(cdf.shape[0], 1)
    return torch.diff(torch.cat([zero, cdf, zero + 1.0], 1), dim=1)


def expectation(logits, centres):
    """``sum_i softmax(logits)_i centres_i`` over the last dimension: the value of ``logits [..., M]`` (``centres [M]``, or
    broadcastable). In the logits' dtype (the heads run in float32 under ``amp`` too)."""
    return (torch.softmax(logits, -1) * centres.to(logits.dtype)).sum(-1)


def cross_entropy(logits, probs):
    """``-sum_i probs_i log softmax(logits)_i`` per row ``[B]``: the HL-Gauss loss of ``logits [B, M]`` against the
    target histograms ``probs [B, M]``."""
    return -(probs.to(logits.dtype) * torch.log_softmax(logits, -1)).sum(-1)


def critic_ce(logits, y, on_w, edges, sigmas):
    """The per-row loss ``[B]`` of a critic's ``logits [B, M]`` against the returns ``y [B]``, each row on its critic's
    support: ``on_w`` ``[B]`` bool (True: the macro critic W's, row 1 of ``edges [2, M + 1]`` and ``sigmas [2]``; False:
    V's), a bool for every row alike, or None (V's at every row: ``--stacks one``)."""
    if on_w is None or isinstance(on_w, bool):
        i = int(bool(on_w))
        return cross_entropy(logits, target(y, edges[i], sigmas[i]))
    idx = on_w.long()
    return cross_entropy(logits, target(y, edges.index_select(0, idx), sigmas.index_select(0, idx)))


def clamp_fracs(y, on_w, edges) -> tuple[float, float]:
    """The shares of the returns ``y [B]`` below and above their critic's range (``on_w`` as `critic_ce`): the targets
    the loss clamps (TensorBoard ``value/clamp_lo_frac``, ``value/clamp_hi_frac``). One host sync."""
    if y.numel() == 0:
        return float("nan"), float("nan")
    idx = torch.zeros_like(y, dtype=torch.long) if on_w is None else on_w.long()
    lo, hi = edges[idx, 0], edges[idx, -1]
    out = torch.stack([(y < lo).float().mean(), (y > hi).float().mean()]).tolist()
    return out[0], out[1]


def parse_range(text, flag: str) -> tuple[float, float]:
    """``"LO,HI"`` (or a recorded ``[LO, HI]``) -> ``(LO, HI)``; raises ValueError naming ``flag``."""
    if isinstance(text, (list, tuple)):
        parts = list(text)
    else:
        parts = [p for p in str(text).split(",") if p.strip()]
    try:
        lo, hi = (float(p) for p in parts)
    except ValueError:
        raise ValueError(f"{flag} is LO,HI (two numbers), not {text!r}") from None
    if not (math.isfinite(lo) and math.isfinite(hi) and lo < hi):
        raise ValueError(f"{flag} is LO,HI with LO < HI, both finite: not {text!r}")
    return lo, hi


def default_ranges(args) -> tuple[tuple[float, float], tuple[float, float]] | None:
    """The two critics' default ranges ``(combat, macro)`` from a run's reward settings (module docs; the design's
    "Flags"), or None where there is none (``--reward events``: give both). ``args`` is the trainer's resolved namespace
    (or a dict of it)."""
    a = vars(args) if isinstance(args, argparse.Namespace) else args
    reward = a.get("reward", "combat")
    if reward not in ("combat", "act", "run"):
        return None
    B, p = float(a["win_bonus"]), float(a.get("progress", 0.3))
    pen = float(a.get("free_kill_penalty") or 0.0) + TURN_CAP * float(a.get("combat_turn_cost") or 0.0)
    low = -(HP_SPAN + pen) - MARGIN  # a death from full HP, one missed free kill, a turn cap's worth of turns
    if reward == "combat":  # a win: net HP / 80 + B; a death: -HP / 80 + p x the damage share (<= p <= B)
        full = (low, B + MARGIN)
        return full, full
    floors = p * RUN_FLOOR_ACTS + float(a.get("act_bonus") or 0.0) * RUN_CROSSINGS if reward == "run" else p
    top = B + floors  # the macro reward's most: the Heart's B, every floor's credit, every crossing's bonus
    # The floor refund (module docs): a loss's return reaches -p_floor x the run's floor (an act episode may start in a later
    # act, so the run's bound) in the chains that pay it: W's always; V's under one chain, and under semi with the exit w
    # (c_w x W(y'), W's refunded level; a death in a fight pays it there), not under const_diff (floor-free: V's bound stays).
    # A checkpoint's arguments from before the flag have none.
    refund = p * RUN_FLOOR_ACTS if a.get("floor_refund") else 0.0
    # The forfeit penalty (the trainer's --forfeit-penalty; rewards' module docs "The key forfeit and its penalty"): a FORFEIT
    # end pays -HP / 80 (at most HP_SPAN) or -C in the chain that pays it (W's under semi, the one chain's under step), on top
    # of the refund. A checkpoint's arguments from before the flag have none.
    from .rewards import parse_forfeit_penalty

    fp = parse_forfeit_penalty(a.get("forfeit_penalty"))
    refund += 0.0 if fp is None else (HP_SPAN if fp == "hp" else float(fp))
    if a.get("chains", "step") != "semi":  # one chain: both critics predict the run (act) reward's return, HP term and all
        full = (low - refund, top + HP_SPAN + MARGIN)
        return full, full
    if a.get("combat_exit", "w") not in ("const_diff", "const"):  # (const, the constant alone: floor-free too)
        low -= refund * max(1.0, float(a.get("c_w", 1.0)))
    s = float(a.get("macro_hp_scale") or 0.0)
    h = HP_SPAN * HP_SCALE / s if s > 0 else 0.0  # the macro reward's HP shaping term's span (--macro-hp-scale S)
    macro = (-h - refund - MARGIN, top + h + MARGIN)
    if a.get("combat_exit", "w") == "const_diff":
        exit_top = float(a.get("combat_exit_const", 3.0)) + EXIT_DIFF
    elif a.get("combat_exit", "w") == "const":  # the exit pays C alone
        exit_top = float(a.get("combat_exit_const", 3.0))
    else:  # the exit pays c_W x W(y')
        exit_top = float(a.get("c_w", 1.0)) * (top + h)
    return (low, max(B, exit_top) + MARGIN), macro


def resolve(args: argparse.Namespace) -> None:
    """``--value-dist``'s checks and defaults (the trainer's `resolve_defaults`, after the reward's): under ``scalar``
    every knob (`KNOBS`) must be left unset (they would act on nothing); under ``hlgauss`` the transformer alone, not the
    CCR mode, ``--value-bins`` and ``--value-sigma-ratio`` at their defaults unless given, each range given or derived
    (`default_ranges`; ``--reward events`` needs both), and the result recorded in the arguments as numbers (the ranges
    as ``[LO, HI]``). Raises SystemExit."""
    if args.value_dist == "scalar":
        given = [k for k in KNOBS if getattr(args, k) is not None]
        if given:
            raise SystemExit(f"{', '.join('--' + k.replace('_', '-') for k in given)} set the HL-Gauss value head: they need "
                             "--value-dist hlgauss")
        return
    if args.model != "transformer":
        raise SystemExit("--value-dist hlgauss is the transformer's value head (its critics v and w): the MLP keeps the scalar head")
    if getattr(args, "driver_ckpt", None) is not None:
        raise SystemExit("--value-dist hlgauss: the CCR mode's drafter (--driver-ckpt) trains on its card chain, which is not "
                         "wired to the HL-Gauss loss (a driver checkpoint of either head plays as it is)")
    args.value_bins = DEFAULT_BINS if args.value_bins is None else args.value_bins
    args.value_sigma_ratio = DEFAULT_SIGMA_RATIO if args.value_sigma_ratio is None else float(args.value_sigma_ratio)
    args.value_dist_critics = getattr(args, "value_dist_critics", None) or "both"  # (module docs "Per critic")
    derived = default_ranges(args)
    out = []
    for i, name in enumerate(CRITICS):
        flag = f"--value-range-{name}"
        given = getattr(args, f"value_range_{name}")
        if given is None and derived is None:
            raise SystemExit(f"--value-dist hlgauss under --reward {args.reward}: no default range; give {flag} LO,HI "
                             "(and the other critic's)")
        try:
            out.append(list(parse_range(given, flag)) if given is not None else list(derived[i]))
        except ValueError as e:
            raise SystemExit(str(e)) from None
    args.value_range_combat, args.value_range_macro = out
    try:
        from_args(vars(args))
    except ValueError as e:
        raise SystemExit(str(e)) from None


def from_args(args: dict) -> ValueDist | None:
    """The `ValueDist` a run's (or a checkpoint's) arguments name; None for the scalar head (and for a checkpoint from
    before the flag). Raises ValueError on settings that make no head."""
    if (args.get("value_dist") or "scalar") == "scalar":
        return None
    if args.get("value_dist") != "hlgauss":
        raise ValueError(f"value_dist must be one of {', '.join(VALUE_DISTS)}, not {args.get('value_dist')!r}")
    return ValueDist(int(args["value_bins"]), float(args["value_sigma_ratio"]),
                     parse_range(args["value_range_combat"], "--value-range-combat"),
                     parse_range(args["value_range_macro"], "--value-range-macro"),
                     args.get("value_dist_critics") or "both")  # (a checkpoint from before the flag: both)


def check_init(theirs: dict, ours: dict, path: str) -> bool:
    """``--init-ckpt``'s value-head rule (the design's "Checkpoints"): returns True when the HL critics' last layers must
    start fresh (a scalar checkpoint into an HL-Gauss run, which needs ``--critic-warmup-updates N >= 1``; `last_layers`
    names them), False when the checkpoint's load as they are (both scalar; both HL-Gauss with the same bins, ranges and
    critics). Raises SystemExit otherwise: an HL-Gauss checkpoint into a scalar run, other bins, other ranges, other
    critics (the message names the checkpoint's)."""
    mine, old = from_args(ours), from_args(theirs)
    if mine is None and old is None:
        return False
    if mine is None:
        raise SystemExit(f"--init-ckpt {path} has an HL-Gauss value head ({old.describe()}); this run's is scalar: pass "
                         "--value-dist hlgauss with its settings (a scalar head cannot be read from its logits)")
    if old is None:
        if not int(ours.get("critic_warmup_updates") or 0):
            which = "the critics'" if mine.critics == "both" else f"the critic {mine.critics}'s"
            raise SystemExit(f"--init-ckpt {path} has a scalar value head and this run an HL-Gauss one: {which} last layers "
                             "start fresh (their value the range's middle everywhere), so the run needs --critic-warmup-updates "
                             "N >= 1 to fit them before the policy and the search read them")
        return True
    if old.critics != "both" and mine.critics == "both":  # (ppo.py takes both alone: no flags would make this run match)
        raise SystemExit(f"--init-ckpt {path}: its HL-Gauss head is per-critic ({old.describe()}), and ppo.py has no per-critic "
                         "learner yet (docs/research/2026-10-27-hl-v-refit-build-brief.md: the head is distill_train's offline "
                         "refit's; its online arm is a later build, if the offline test earns it): the checkpoint plays through "
                         "eval, critic_rows and the search, and trains on through distill_train --refit 1")
    if (old.bins, old.ranges(), old.critics) != (mine.bins, mine.ranges(), mine.critics):
        raise SystemExit(f"--init-ckpt {path}: its HL-Gauss head ({old.describe()}) differs from this run's ({mine.describe()}) "
                         f"in its bins, ranges or critics, which give its logits their meaning: pass {range_flags(old)} (exact: the "
                         "check compares the numbers as recorded)")
    return False


def range_flags(vd: ValueDist) -> str:
    """The flags that give a run ``vd``'s bins, ranges and (when not ``both``) critics, the bounds as ``repr`` (round-trip
    exact: a derived bound such as -3.5300000000000002 pastes back to the same float that `check_init` compares), with
    ``=`` for a negative LO."""
    return (f"--value-bins {vd.bins} --value-range-combat={vd.combat[0]!r},{vd.combat[1]!r} "
            f"--value-range-macro={vd.macro[0]!r},{vd.macro[1]!r}"
            + ("" if vd.critics == "both" else f" --value-dist-critics {vd.critics}"))


def last_layers(agent) -> list[str]:
    """The state-dict names of the HL-Gauss critics' last layers (``v.<i>.weight``, ``.bias``, and ``w``'s when it has one
    and the head): the tensors a scalar checkpoint cannot fill in an HL-Gauss model (`check_init`). On an agent without
    ``value_dist`` every critic's (the names alone)."""
    vd = getattr(agent, "value_dist", None)
    out = []
    for name in ("v", "w"):
        head = getattr(agent, name, None)
        if isinstance(head, torch.nn.Sequential) and (vd is None or vd.has(name)):  # the transformer's critics (the MLP's `v` is one Linear: no HL-Gauss head)
            out += [f"{name}.{len(head) - 1}.weight", f"{name}.{len(head) - 1}.bias"]
    return out


def summary(args) -> dict:
    """The settings a run's ``summary.json`` records under ``--value-dist hlgauss`` (empty under ``scalar``)."""
    a = vars(args) if isinstance(args, argparse.Namespace) else args
    if (a.get("value_dist") or "scalar") == "scalar":
        return {}
    return {k: a[k] for k in ("value_dist", *KNOBS)}


__all__ = ["CRITICS", "CRITIC_SETS", "DEFAULT_BINS", "DEFAULT_SIGMA_RATIO", "KNOBS", "VALUE_DISTS", "ValueDist", "check_init", "clamp_fracs",
           "critic_ce", "cross_entropy", "default_ranges", "expectation", "from_args", "last_layers", "parse_range", "resolve",
           "summary", "target"]
