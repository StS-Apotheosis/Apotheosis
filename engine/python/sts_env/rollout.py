"""Rollout helpers over the ring and the final pool (numpy only).

Same-step autoreset (DESIGN §7.7, §8): after ``env.step(a, out_slot=t+1)``,

- ``obs[t+1]`` is the next agent decision; if ``terminated[t+1] | truncated[t+1]`` it already
  belongs to a *new* episode;
- ``events[t+1]`` holds the deltas of the transition taken from ``obs[t]`` (also at done steps);
- for a truncated step, ``final_ref[t+1]`` names the env's final-pool slot holding the
  pre-reset observation, for bootstrapping ``V(s_T)``.
"""

from __future__ import annotations

from dataclasses import dataclass

import numpy as np

from .schema import Schema

# ep_stats column holding the final-pool generation (checked against the schema by the tests).
EP_FINAL_GEN = 13


@dataclass
class FinalBatch:
    """Final observations referenced from a range of ring slots."""

    t: np.ndarray  # [M] ring slot of the done step (index into the ``slots`` range given)
    env: np.ndarray  # [M] env index
    slot: np.ndarray  # [M] final-pool slot
    valid: np.ndarray  # [M] bool: the pool slot still holds this step's final observation
    obs: dict[str, np.ndarray]  # obs table -> [M, ...] rows (garbage where not valid)
    # Truncated steps in the range with no final observation at all (``final_ref == -1``): no
    # pool was bound, or an ENGINE_ERROR had no previous ring slot to copy (T = 1).
    missing: int = 0

    def __len__(self) -> int:
        return len(self.t)


def gather_final(
    ring: dict[str, np.ndarray],
    final: dict[str, np.ndarray],
    schema: Schema | None = None,
    slots: slice | None = None,
) -> FinalBatch:
    """Gathers every final observation referenced by ``ring["final_ref"][slots]``.

    An entry is ``valid`` iff its pool slot still carries the generation recorded in
    ``ep_stats[..., final_gen]``; an env that truncated more than ``Kf`` times since the pool was
    last released overwrote its oldest slots (``events.final_overflow`` marks that step). Treat an
    invalid entry, and each of the ``missing`` truncations, as terminated (no bootstrap) and log
    both (DESIGN §7.7).
    """
    sl = slots if slots is not None else slice(None)
    fr = ring["final_ref"][sl]
    t, env = np.nonzero(fr >= 0)
    k = fr[t, env].astype(np.int64)
    col = schema.col("ep_stats", "final_gen") if schema is not None else EP_FINAL_GEN
    gen_ring = ring["ep_stats"][sl][t, env, col]
    valid = final["final_gen"][env, k] == gen_ring
    names = schema.obs_tables if schema is not None else [n for n in final if n != "final_gen"]
    obs = {name: final[name][env, k] for name in names}
    missing = int(((ring["truncated"][sl] != 0) & (fr < 0)).sum())
    return FinalBatch(t=t, env=env, slot=k, valid=valid, obs=obs, missing=missing)


def random_legal_actions(mask: np.ndarray, rng: np.random.Generator) -> np.ndarray:
    """Uniformly random legal actions for a batch of masks ``[N, 256]`` (int32 ``[N]``)."""
    scores = rng.random(mask.shape, dtype=np.float32)
    scores[mask == 0] = -1.0
    return scores.argmax(axis=1).astype(np.int32)


def done(ring: dict[str, np.ndarray]) -> np.ndarray:
    """``terminated | truncated`` as bool, same leading shape as the ring."""
    return (ring["terminated"] | ring["truncated"]).astype(bool)


def episode_seeds(ep_stats: np.ndarray, schema: Schema) -> np.ndarray:
    """uint64 seeds from ``ep_stats[..., seed_lo/seed_hi]``."""
    lo = ep_stats[..., schema.col("ep_stats", "seed_lo")].astype(np.uint32).astype(np.uint64)
    hi = ep_stats[..., schema.col("ep_stats", "seed_hi")].astype(np.uint32).astype(np.uint64)
    return lo | (hi << np.uint64(32))
