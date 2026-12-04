"""The deck evaluator f of the deck gauntlet (the user's idea, 2026-10-11; `gauntlet_README.md`).

h(D, R, E) is the distribution of the HP a deck D with relics R loses against one encounter E, fought from full max
HP with no potions by a fixed strong combat agent. Horizon k extends it to the deck the run holds later. The
horizons are absolute (the coordinator's decision, 2026-10-11): k = 0 now, 1 the Act 1 boss door, 2 the Act 2 boss
door, 3 the Act 3 boss door, 4 Act 4 (the Shield and Spear, the Heart) (`HORIZONS`). A door already behind a state
(boss1 for an Act 2 state) has no target: training masks it, and `features()` zeroes it (`live_horizons`); "the next
boss door" is the live boss horizon of the state's act. `GauntletNet` maps the
current deck, relics and four scalars to the tableau ``[B, H, E, S]`` of those distributions' statistics, with
H = 5 horizons, E = 68 encounters (the engine's `EncounterId`) and S = 6 statistics (`STATS`): the 5th, 15th, 30th
and 50th percentiles of the HP lost and its mean (in HP), and the probability of dying.

Inputs (`DeckBatch`, in `forward`'s argument order; ``net(*batch)``):

- ``cards`` LongTensor ``[B, Nc]``: engine card ids (`CardId` discriminants, crates/sts-generated/src/ids.rs; the
  observation's ``card_id`` column minus 1), one entry per card of the master deck (a group of n copies is n entries);
- ``upgrades`` LongTensor ``[B, Nc]``: times upgraded (clamped to 0..`UPG_MAX`);
- ``card_mask`` BoolTensor ``[B, Nc]``: True for a real card (padding may hold any id);
- ``relics`` LongTensor ``[B, Nr]`` and ``relic_mask`` BoolTensor ``[B, Nr]``: engine relic ids (`RelicId`);
- ``scalars`` FloatTensor ``[B, 4]``: max HP, act, floor and gold divided by `SCALAR_DIV` (`scalars_of`).

**Subsets** (`GauntletConfig.scalars`, `GauntletConfig.horizons`): a net may read fewer scalars and predict fewer
horizons; ``scalars`` is then ``[B, S]`` in the config's order and the tableau ``[B, H', E, S]`` over the config's
horizons (`GauntletNet.horizon_index` maps an absolute horizon to its tableau index). The input builders, `features`,
`set_cover` and the trainer follow the config; the defaults are the full sets (the v1/v2 checkpoints load unchanged).
``gauntlet_v3`` (docs/research/2026-10-16-option-xattn-design.md 2.2) reads (max HP, act) and predicts ``now`` only:
the scalars that vary across a search's worlds and plies (floor, gold) would split identical decks.

The net is a set transformer (d 128, 3 layers, 4 heads, pre-norm, no positional terms): one GLOBAL token (the
scalars' projection) and one token per card (``E_card[id] + E_upg[min(u, 15)] + [u > 0] E_card_up[id]``) and per
relic (``E_relic[id]``); the pooled vector (GLOBAL's output, the cards' and the relics' masked means) feeds one MLP
head per horizon, which writes the 68 x 6 raw outputs of its slice. The quantiles are a cumulative parameterization
(``q05 = r0``, ``q_k = q_{k-1} + softplus(r_k)``), so they come out monotone by construction.

Two input builders produce the same `DeckBatch` from a deck row (`batch_from_decks`: card ids with upgrades, relic
ids, the scalars) and from the trainer's observation tables (`batch_from_obs`: the CARD rows with ``loc`` DECK, each
group expanded by its ``count``, the relics table and the scalars), so one f runs on scenario rows and on live
observations. The env writes the DECK rows only outside combat (crates/sts-env/src/sts/encode.rs, "the master deck as
groups"); at a combat decision `batch_from_obs` rebuilds the deck from the combat's piles (`batch_from_obs`).

Losses (`fight_loss`): the targets are raw fight samples ``(row, horizon, encounter, HP lost, died)``: a pinball loss
per quantile against each sample, MSE for the mean, BCE for the death flag; a cell with no sample adds nothing.

Torch and numpy only: nothing else of the trainer is imported, so a frozen instance loads standalone
(``GauntletNet.load(path)``).
"""

from __future__ import annotations

import dataclasses
from dataclasses import dataclass
from typing import Any, Iterable, Mapping, NamedTuple

import numpy as np
import torch
import torch.nn.functional as F
from torch import nn

# The engine's id spaces (crates/sts-generated/src/ids.rs: `CardId::COUNT`, `RelicId::COUNT`, `EncounterId::COUNT`).
N_CARDS, N_RELICS, N_ENCOUNTERS = 133, 151, 68
HORIZONS = ("now", "boss1", "boss2", "boss3", "act4")  # now, the Act 1/2/3 boss doors, Act 4: absolute
STATS = ("q05", "q15", "q30", "q50", "mean", "p_death")
QUANTILES = (0.05, 0.15, 0.30, 0.50)
N_RAW = len(STATS)
# The scalars, in order, and their divisors (`scalars_of`).
SCALARS = ("max_hp", "act", "floor", "gold")
SCALAR_DIV = (100.0, 4.0, 50.0, 500.0)
ACT_COL = SCALARS.index("act")
N_ACTS = 5  # act index 0 (unknown) and acts 1-4: the rows of `GauntletNet.cover`
UPG_MAX = 15  # Searing Blow's upgrades beyond 15 read as 15
HP_UNIT = 10.0  # the heads' raw outputs are in units of 10 HP
FEATURE_HP_SCALE = 0.01  # `features()`: the HP statistics in units of 100 HP
FORMAT = "gauntlet_net/1"

# The observation's columns when no schema is given (crates/sts-env/src/schema.rs, schema 1.20): id columns hold
# ordinal + 1 (0 = none), `loc` is an `E_LOC` code. `obs_columns(schema)` reads them from a schema instead.
DEFAULT_OBS_COLUMNS = {
    "cards": {"card_id": 0, "loc": 1, "count": 3, "upgrades": 4, "cost": 5, "cost_for_turn": 6},
    "relics": {"relic_id": 0},
    "scalars": {"act": 2, "floor": 3, "max_hp": 5, "gold": 32, "deck_size": 33},
    "loc_deck": 8,
    "loc_hand": 1,
    "loc_piles": (1, 2, 3, 4, 5, 6, 7),  # HAND, DRAW, DISCARD, EXHAUST, LIMBO, SET_ASIDE, SELECTED: a combat's cards
}
COMBAT_PILES = ("HAND", "DRAW", "DISCARD", "EXHAUST", "LIMBO", "SET_ASIDE", "SELECTED")
# The status cards (`CardId`: Burn, Dazed, Slimed, Void, Wound): never in a master deck, so a deck rebuilt from the
# combat's piles leaves them out (Mark of Pain's Wounds among them).
STATUS_IDS = (16, 29, 113, 127, 131)


@dataclass
class GauntletConfig:
    """The net's shape. ``scalars``: the scalar inputs it reads, a subset of `SCALARS` in its chosen order (each divided
    by its `SCALAR_DIV`); ``horizons``: the horizons it predicts, a subset of `HORIZONS` (tableau index k is horizon
    ``horizons[k]``). The defaults are every scalar and every horizon (the v1/v2 checkpoints, whose saved configs name
    neither and load unchanged). ``n_scalars`` and ``n_horizons`` follow them (kept as fields: the saved configs carry
    them); a value that disagrees is refused. ``gauntlet_v3`` (docs/research/2026-10-16-option-xattn-design.md 2.2):
    ``scalars=("max_hp", "act")``, ``horizons=("now",)``."""

    d_model: int = 128
    layers: int = 3
    heads: int = 4
    ff: int = 512
    trunk: int = 256
    head_hidden: int = 256
    n_cards: int = N_CARDS
    n_relics: int = N_RELICS
    n_encounters: int = N_ENCOUNTERS
    n_horizons: int | None = None
    n_scalars: int | None = None
    upg_max: int = UPG_MAX
    dropout: float = 0.0  # in the encoder, after the pool's and the heads' hidden layers (training only)
    scalars: tuple[str, ...] = SCALARS
    horizons: tuple[str, ...] = HORIZONS

    def __post_init__(self):
        self.scalars, self.horizons = tuple(self.scalars), tuple(self.horizons)
        for what, names, known in (("scalars", self.scalars, SCALARS), ("horizons", self.horizons, HORIZONS)):
            bad = [n for n in names if n not in known]
            if bad or not names or len(set(names)) != len(names):
                raise ValueError(f"GauntletConfig.{what} {names!r}: a non-empty subset of {known} without repeats")
        for field_, names in (("n_scalars", self.scalars), ("n_horizons", self.horizons)):
            n = getattr(self, field_)
            if n is None:
                setattr(self, field_, len(names))
            elif n != len(names):
                raise ValueError(f"GauntletConfig.{field_} {n} disagrees with its {len(names)} names {names!r}")

    @property
    def scalar_div(self) -> tuple[float, ...]:
        """The divisors of `scalars`, in their order."""
        return tuple(SCALAR_DIV[SCALARS.index(n)] for n in self.scalars)

    @property
    def horizon_ids(self) -> tuple[int, ...]:
        """The absolute horizon index (`HORIZONS`) of each tableau horizon."""
        return tuple(HORIZONS.index(h) for h in self.horizons)

    @property
    def act_col(self) -> int | None:
        """The ``act`` scalar's column (None: the net does not read the act; `features` then takes every input as
        act 0, unknown)."""
        return self.scalars.index("act") if "act" in self.scalars else None


class DeckBatch(NamedTuple):
    """`GauntletNet`'s inputs, in `forward`'s order (module docs)."""

    cards: torch.Tensor
    upgrades: torch.Tensor
    card_mask: torch.Tensor
    relics: torch.Tensor
    relic_mask: torch.Tensor
    scalars: torch.Tensor

    def to(self, device: torch.device | str) -> "DeckBatch":
        return DeckBatch(*(t.to(device, non_blocking=True) for t in self))


class GauntletNet(nn.Module):
    """f: deck, relics and scalars -> the tableau ``[B, H, E, S]`` (module docs)."""

    def __init__(self, cfg: GauntletConfig | None = None):
        super().__init__()
        self.cfg = c = cfg or GauntletConfig()
        d = c.d_model
        self.card = nn.Embedding(c.n_cards, d)
        self.card_up = nn.Embedding(c.n_cards, d)  # each card's upgraded difference
        self.upg = nn.Embedding(c.upg_max + 1, d)
        self.relic = nn.Embedding(c.n_relics, d)
        self.kind = nn.Embedding(3, d)  # GLOBAL, CARD, RELIC
        self.scal = nn.Linear(c.n_scalars, d)
        for e in (self.card, self.card_up, self.upg, self.relic, self.kind):
            nn.init.normal_(e.weight, std=0.02)
        layer = nn.TransformerEncoderLayer(d, c.heads, c.ff, dropout=c.dropout, activation="gelu", batch_first=True, norm_first=True)
        self.encoder = nn.TransformerEncoder(layer, c.layers, enable_nested_tensor=False)
        self.out_norm = nn.LayerNorm(d)
        self.pool = nn.Sequential(nn.Linear(3 * d, c.trunk), nn.GELU(), nn.Linear(c.trunk, c.trunk), nn.GELU(), nn.Dropout(c.dropout))
        self.heads = nn.ModuleList(
            nn.Sequential(nn.Linear(c.trunk, c.head_hidden), nn.GELU(), nn.Dropout(c.dropout), nn.Linear(c.head_hidden, c.n_encounters * N_RAW))
            for _ in range(c.n_horizons)
        )
        # The cells (act of the input, horizon, encounter) the training data covered: `features()`'s aggregates read
        # only these and its flattened tableau zeroes the rest. All True until a trainer sets it (`set_cover`).
        self.register_buffer("cover", torch.ones(N_ACTS, c.n_horizons, c.n_encounters, dtype=torch.bool))
        # Each absolute horizon's tableau index (-1: not predicted; `horizon_index`); not persistent (the state dict
        # is the one of before), rebuilt from the config.
        hslot = torch.full((len(HORIZONS),), -1, dtype=torch.long)
        hslot[list(c.horizon_ids)] = torch.arange(c.n_horizons)
        self.register_buffer("hslot", hslot, persistent=False)
        self.register_buffer("hids", torch.tensor(c.horizon_ids, dtype=torch.long), persistent=False)

    # ---- the trunk and the heads ---------------------------------------------------------------
    def encode(self, cards, upgrades, card_mask, relics, relic_mask, scalars) -> torch.Tensor:
        """The pooled deck vector ``[B, trunk]``."""
        c = self.cfg
        B, nc = cards.shape
        cid = cards.long().clamp(0, c.n_cards - 1)
        up = upgrades.long().clamp(0, c.upg_max)
        xc = self.card(cid) + self.upg(up) + self.card_up(cid) * (up > 0).unsqueeze(-1).to(self.card_up.weight.dtype)
        xc = xc + self.kind.weight[1]
        xr = self.relic(relics.long().clamp(0, c.n_relics - 1)) + self.kind.weight[2]
        xg = (self.scal(scalars.to(self.scal.weight.dtype)) + self.kind.weight[0]).unsqueeze(1)
        x = torch.cat([xg, xc, xr], 1)
        pad = torch.cat([torch.zeros(B, 1, dtype=torch.bool, device=cards.device), ~card_mask.bool(), ~relic_mask.bool()], 1)
        h = self.out_norm(self.encoder(x, src_key_padding_mask=pad))
        mc = card_mask.unsqueeze(-1).to(h.dtype)
        mr = relic_mask.unsqueeze(-1).to(h.dtype)
        cm = (h[:, 1 : 1 + nc] * mc).sum(1) / mc.sum(1).clamp(min=1.0)
        rm = (h[:, 1 + nc :] * mr).sum(1) / mr.sum(1).clamp(min=1.0)
        return self.pool(torch.cat([h[:, 0], cm, rm], -1))

    def raw(self, z: torch.Tensor) -> torch.Tensor:
        """The heads' raw outputs ``[B, H, E, 6]`` (float32)."""
        B = z.shape[0]
        c = self.cfg
        return torch.stack([hd(z) for hd in self.heads], 1).float().view(B, c.n_horizons, c.n_encounters, N_RAW)

    def horizon_index(self, h: torch.Tensor) -> torch.Tensor:
        """The tableau index of absolute horizons ``h`` (`HORIZONS` indices), -1 where the net does not predict it."""
        return self.hslot.to(h.device)[h.long()]

    @staticmethod
    def parts_of(raw: torch.Tensor) -> tuple[torch.Tensor, torch.Tensor, torch.Tensor]:
        """``(q [.., 4] in HP, monotone; mean [..] in HP; death logit [..])`` from raw outputs."""
        nq = len(QUANTILES)
        q = torch.cumsum(torch.cat([raw[..., :1], F.softplus(raw[..., 1:nq])], -1), -1) * HP_UNIT
        return q, raw[..., nq] * HP_UNIT, raw[..., nq + 1]

    def forward_parts(self, cards, upgrades, card_mask, relics, relic_mask, scalars):
        """The training forward: `parts_of` the raw outputs, each ``[B, H, E, ...]``."""
        return self.parts_of(self.raw(self.encode(cards, upgrades, card_mask, relics, relic_mask, scalars)))

    def forward(self, cards, upgrades, card_mask, relics, relic_mask, scalars) -> torch.Tensor:
        """The tableau ``[B, H, E, 6]``: q05, q15, q30, q50 and the mean of the HP lost (HP), and P(death)."""
        q, mean, logit = self.forward_parts(cards, upgrades, card_mask, relics, relic_mask, scalars)
        return torch.cat([q, mean.unsqueeze(-1), torch.sigmoid(logit).unsqueeze(-1)], -1)

    # ---- the features for the drafting policy ----------------------------------------------------
    @property
    def feature_dim(self) -> int:
        c = self.cfg
        return c.n_horizons * c.n_encounters * N_RAW + c.n_horizons * (N_RAW + 2)

    def features(self, cards, upgrades, card_mask, relics, relic_mask, scalars, tableau: torch.Tensor | None = None) -> torch.Tensor:
        """A ``[B, feature_dim]`` vector: the tableau flattened (``[H, E, S]`` row-major, the HP statistics times
        `FEATURE_HP_SCALE`, the cells the training data never covered for the input's act zeroed), then per horizon
        the aggregates over its covered encounters: the mean of each of the six statistics, the largest mean HP lost
        and the largest P(death) (0 for a horizon with no covered cell). A horizon behind the input's act
        (`live_horizons`) is zeroed throughout. The horizons are the config's (`GauntletConfig.horizons`); the act
        is read from the ``act`` scalar (0, unknown, when the config has none)."""
        t = self(cards, upgrades, card_mask, relics, relic_mask, scalars) if tableau is None else tableau
        scale = torch.ones(N_RAW, dtype=t.dtype, device=t.device)
        scale[: N_RAW - 1] = FEATURE_HP_SCALE
        t = t * scale
        ac = self.cfg.act_col
        if ac is None:
            act = torch.zeros(scalars.shape[0], dtype=torch.long, device=scalars.device)
        else:
            act = (scalars[:, ac].float() * SCALAR_DIV[ACT_COL]).round().long().clamp(0, N_ACTS - 1)
        live = live_horizons(act)
        if self.cfg.horizons != HORIZONS:
            live = live.index_select(1, self.hids)
        m = self.cover[act] & live.unsqueeze(-1)  # [B, H, E]
        w = m.to(t.dtype)
        flat = (t * w.unsqueeze(-1)).flatten(1)
        n = w.sum(-1, keepdim=True)
        mean_s = (t * w.unsqueeze(-1)).sum(2) / n.clamp(min=1.0)
        neg = torch.finfo(t.dtype).min
        mx = t[..., N_RAW - 2 :].masked_fill(~m.unsqueeze(-1), neg).amax(2)
        mx = torch.where(n > 0, mx, torch.zeros_like(mx))
        return torch.cat([flat, torch.cat([mean_s, mx], -1).flatten(1)], 1)

    @torch.no_grad()
    def set_cover(self, act: np.ndarray | torch.Tensor, horizon: np.ndarray | torch.Tensor, encounter: np.ndarray | torch.Tensor) -> None:
        """Sets `cover` to the cells ``(act, horizon, encounter)`` given (one entry per training sample or cell;
        ``horizon`` absolute, `HORIZONS` indices: a horizon the net does not predict is skipped)."""
        cov = torch.zeros_like(self.cover)
        a = torch.as_tensor(np.asarray(act), dtype=torch.long).clamp(0, N_ACTS - 1)
        k = self.horizon_index(torch.as_tensor(np.asarray(horizon), dtype=torch.long).to(cov.device))
        e = torch.as_tensor(np.asarray(encounter), dtype=torch.long)
        on = (k >= 0).cpu()
        cov[a[on], k.cpu()[on], e[on]] = True
        self.cover.copy_(cov)

    # ---- checkpoints -------------------------------------------------------------------------------
    def save(self, path: str, **extra: Any) -> None:
        torch.save({"format": FORMAT, "config": dataclasses.asdict(self.cfg), "state_dict": self.state_dict(), **extra}, path)

    @classmethod
    def load(cls, path: str, map_location: str | torch.device = "cpu", frozen: bool = True) -> "GauntletNet":
        """A saved net; ``frozen``: in eval mode with every parameter's ``requires_grad`` off."""
        ck = torch.load(path, map_location=map_location, weights_only=False)
        if ck.get("format") != FORMAT:
            raise ValueError(f"{path}: not a {FORMAT} checkpoint (format {ck.get('format')!r})")
        net = cls(GauntletConfig(**ck["config"]))
        net.load_state_dict(ck["state_dict"])
        net.to(map_location)
        if frozen:
            net.eval()
            net.requires_grad_(False)
        return net


# ---- the losses -----------------------------------------------------------------------------------------
def fight_loss(
    q: torch.Tensor,
    mean: torch.Tensor,
    logit: torch.Tensor,
    b: torch.Tensor,
    h: torch.Tensor,
    e: torch.Tensor,
    loss_hp: torch.Tensor,
    death: torch.Tensor,
    jitter: torch.Tensor | None = None,
    w_mean: float = 0.1,
    w_death: float = 1.0,
    weight: torch.Tensor | None = None,
) -> tuple[torch.Tensor, dict[str, torch.Tensor]]:
    """The loss over raw fight samples: sample i is input row ``b[i]``'s fight at horizon ``h[i]`` against encounter
    ``e[i]``, losing ``loss_hp[i]`` HP, ``death[i]`` 1 if it died. Per sample: the pinball loss of each quantile output
    against ``loss_hp + jitter`` (``jitter`` the dithering of integer targets, U(-0.5, 0.5) in training; None for
    none), the squared error of the mean against ``loss_hp`` and the BCE of the death logit, all in units of
    `HP_UNIT`; averaged over the samples (a cell with more samples weighs more), weighted by ``weight`` when given
    (e.g. 1 / copies for a fight copied to several sources). Returns the total and its parts (the pinball losses and
    the MSE back in HP and HP^2)."""
    tau = torch.tensor(QUANTILES, dtype=torch.float32, device=q.device)
    y = loss_hp.float() / HP_UNIT
    yq = y if jitter is None else y + jitter.float() / HP_UNIT
    d = yq.unsqueeze(-1) - q[b, h, e] / HP_UNIT
    w = torch.ones_like(y) if weight is None else weight.float()
    w = w / w.sum().clamp(min=1e-12)
    pin = (torch.maximum(tau * d, (tau - 1.0) * d) * w.unsqueeze(-1)).sum(0)
    mse = ((mean[b, h, e] / HP_UNIT - y).square() * w).sum()
    bce = (F.binary_cross_entropy_with_logits(logit[b, h, e], death.float(), reduction="none") * w).sum()
    total = pin.sum() + w_mean * mse + w_death * bce
    return total, {"pinball": pin.detach() * HP_UNIT, "mse": mse.detach() * HP_UNIT**2, "bce": bce.detach()}


# ---- the input builders ---------------------------------------------------------------------------------
def scalars_of(max_hp, act, floor=0, gold=0, cfg: GauntletConfig | None = None) -> np.ndarray:
    """The ``scalars`` input ``[..., S]`` (float32) from raw values (scalars or arrays of one shape): the config's
    scalars in its order (`GauntletConfig.scalars`; default all four, ``S`` = 4), each divided by its divisor."""
    names = SCALARS if cfg is None else cfg.scalars
    val = dict(zip(SCALARS, (max_hp, act, floor, gold)))
    raw = np.stack(np.broadcast_arrays(*[np.asarray(val[n], dtype=np.float64) for n in names]), -1)
    return (raw / np.asarray([SCALAR_DIV[SCALARS.index(n)] for n in names])).astype(np.float32)


def pad_jagged(ptr: np.ndarray, values: np.ndarray, rows: np.ndarray | None = None, width: int | None = None) -> tuple[np.ndarray, np.ndarray]:
    """Rows ``rows`` (default all) of a jagged array (row i is ``values[ptr[i]:ptr[i+1]]``) as a padded ``[n, width]``
    array (0 in the padding) and its mask; ``width`` defaults to the longest row (at least 1)."""
    ptr = np.asarray(ptr, dtype=np.int64)
    rows = np.arange(len(ptr) - 1) if rows is None else np.asarray(rows, dtype=np.int64)
    start, n = ptr[rows], ptr[rows + 1] - ptr[rows]
    w = max(int(n.max()) if len(n) else 0, 1) if width is None else width
    col = np.arange(w)
    mask = col[None, :] < n[:, None]
    idx = np.where(mask, start[:, None] + col[None, :], 0)
    out = np.where(mask, np.asarray(values)[idx] if len(values) else 0, 0)
    return out, mask


def batch_from_decks(decks: Iterable[Mapping[str, Any]], device: torch.device | str | None = None,
                     cfg: GauntletConfig | None = None) -> DeckBatch:
    """A `DeckBatch` from deck rows: each a mapping with ``cards`` (``[[card id, upgrades], ...]``, or bare ids for
    unupgraded cards), ``relics`` (``[relic id, ...]``) and the scalars the config reads (``cfg``; default all four:
    ``max_hp``, ``act``, ``floor``, ``gold``); ids are the engine's (module docs)."""
    names = SCALARS if cfg is None else cfg.scalars
    decks = list(decks)
    cards = [[(c, 0) if np.isscalar(c) else (c[0], c[1]) for c in d["cards"]] for d in decks]
    nc = max([len(c) for c in cards] + [1])
    nr = max([len(d["relics"]) for d in decks] + [1])
    B = len(decks)
    cid = np.zeros((B, nc), np.int64)
    upg = np.zeros((B, nc), np.int64)
    cm = np.zeros((B, nc), bool)
    rid = np.zeros((B, nr), np.int64)
    rm = np.zeros((B, nr), bool)
    for i, (cs, d) in enumerate(zip(cards, decks)):
        if cs:
            a = np.asarray(cs, dtype=np.int64)
            cid[i, : len(a)], upg[i, : len(a)], cm[i, : len(a)] = a[:, 0], a[:, 1], True
        r = np.asarray(d["relics"], dtype=np.int64)
        rid[i, : len(r)], rm[i, : len(r)] = r, True
    raw = np.asarray([[d[k] for k in names] for d in decks], dtype=np.float64).reshape(B, len(names))
    sc = (raw / np.asarray([SCALAR_DIV[SCALARS.index(n)] for n in names])).astype(np.float32)
    t = lambda a: torch.as_tensor(a, device=device)  # noqa: E731
    return DeckBatch(t(cid), t(upg), t(cm), t(rid), t(rm), t(sc))


def obs_columns(schema: Any = None) -> dict:
    """The observation columns `batch_from_obs` reads: from an `sts_env.schema.Schema` (``.col(table, name)`` and
    ``.enums["loc"]``), or `DEFAULT_OBS_COLUMNS` for None."""
    if schema is None:
        return DEFAULT_OBS_COLUMNS
    out = {t: {k: schema.col(t, k) for k in DEFAULT_OBS_COLUMNS[t]} for t in ("cards", "relics", "scalars")}
    loc = list(schema.enums["loc"])
    out.update(loc_deck=loc.index("DECK"), loc_hand=loc.index("HAND"), loc_piles=tuple(loc.index(x) for x in COMBAT_PILES))
    return out


def live_horizons(act: torch.Tensor) -> torch.Tensor:
    """``[B, H]``: the horizons not yet behind a state of act ``act`` (``[B]``, 1-4; 0 unknown: all live): now and
    Act 4 always, the Act k boss door while act <= k."""
    act = act.long()
    k = torch.arange(len(HORIZONS), device=act.device)
    door = (k >= 1) & (k <= 3)
    return ~door | (act.unsqueeze(-1) <= k) | (act.unsqueeze(-1) == 0)


def batch_from_obs(obs: Mapping[str, Any], schema: Any = None, cfg: GauntletConfig | None = None) -> DeckBatch:
    """A `DeckBatch` from observation tables ``[B, ...]`` (torch tensors or numpy arrays: ``cards``, ``relics``,
    ``scalars``, as a ring slot holds them), on the tables' device.

    The deck: outside combat, the CARD rows whose ``loc`` is DECK, each group expanded into ``count`` entries in row
    order. In combat (a sample with no DECK row) it is rebuilt from the combat's piles (`COMBAT_PILES`: every CARD row
    of the hand, draw, discard and exhaust piles, limbo, set-aside and selected), less the status cards
    (`STATUS_IDS`: Mark of Pain's Wounds) and less the cards the fight's start made: when the piles still hold more
    cards than the ``deck_size`` scalar (the master deck's size), the surplus is dropped from the hand, the cards
    whose cost this turn is below their cost first (Enchiridion's power), then the hand's first rows (the cards a
    relic puts there before the draw). At a fight's first decision that is the master deck (the fork tool's rule,
    analysis/gauntlet-forks `forks.py` `deck_fight`, without its out-of-combat snapshot); later in the fight the cards
    the fight made outside the hand (Anger's copies, a Dual Wield in the discard) stay in, and upgrades made in the
    fight show. The relics in row order, and the scalars the config reads (``cfg``; default all four)."""
    col = obs_columns(schema)
    cards = torch.as_tensor(obs["cards"]).long()
    relics = torch.as_tensor(obs["relics"]).long()
    sc = torch.as_tensor(obs["scalars"])
    dev = cards.device
    B, R = cards.shape[:2]
    cc = col["cards"]
    cid = cards[..., cc["card_id"]]
    loc = cards[..., cc["loc"]]
    deck = (loc == col["loc_deck"]) & (cid > 0)
    has_deck = deck.any(1, keepdim=True)
    piles = torch.isin(loc, torch.tensor(col["loc_piles"], device=dev)) & (cid > 0) & ~has_deck
    piles &= ~torch.isin(cid - 1, torch.tensor(STATUS_IDS, device=dev))
    use = deck | piles
    cnt = torch.where(use, cards[..., cc["count"]].clamp(min=0), torch.zeros_like(cid))
    # The surplus over the master deck's size, from the hand: by priority (cost-for-turn-modified first, then row order).
    surplus = torch.where(has_deck.squeeze(1), 0, cnt.sum(1) - sc[:, col["scalars"]["deck_size"]].long()).clamp(min=0)
    hand = piles & (loc == col["loc_hand"])
    cost, cft = cards[..., cc["cost"]], cards[..., cc["cost_for_turn"]]
    r = torch.arange(R, device=dev, dtype=torch.float32)
    score = torch.where(hand, 2.0 * ((cft < cost) & (cost >= 0)).float() + (R - r) / (R + 1), torch.full_like(r, -1.0))
    rank = torch.empty_like(cid)
    rank.scatter_(1, torch.argsort(score, dim=1, descending=True, stable=True), torch.arange(R, device=dev).expand(B, R))
    cnt = torch.where(hand & (rank < surplus.unsqueeze(1)), torch.zeros_like(cnt), cnt)
    n = cnt.sum(1)
    nc = max(int(n.max()) if B else 0, 1)
    src = torch.repeat_interleave(torch.arange(B * R, device=dev), cnt.flatten())
    row = src // R
    pos = torch.arange(src.numel(), device=dev) - (torch.cumsum(n, 0) - n)[row]
    out_c = torch.zeros(B, nc, dtype=torch.long, device=dev)
    out_u = torch.zeros(B, nc, dtype=torch.long, device=dev)
    out_m = torch.zeros(B, nc, dtype=torch.bool, device=dev)
    out_c[row, pos] = cid.flatten()[src] - 1
    out_u[row, pos] = cards[..., cc["upgrades"]].flatten()[src]
    out_m[row, pos] = True
    rid = relics[..., col["relics"]["relic_id"]]
    rmask = rid > 0
    order = torch.argsort((~rmask).long(), dim=1, stable=True)  # the relics to the front, in row order
    nr = max(int(rmask.sum(1).max()) if B else 0, 1)
    rid = torch.gather(rid, 1, order)[:, :nr]
    rmask = torch.gather(rmask, 1, order)[:, :nr]
    s = col["scalars"]
    names = SCALARS if cfg is None else cfg.scalars
    raw = torch.stack([sc[:, s[k]].double() for k in names], -1)
    scalars = (raw / torch.tensor([SCALAR_DIV[SCALARS.index(n)] for n in names], dtype=torch.float64, device=dev)).float()
    return DeckBatch(out_c, out_u, out_m, torch.where(rmask, rid - 1, torch.zeros_like(rid)), rmask, scalars)
