"""`sts_bridge.winif`: two options that lead to the same state read the same number (`state_key`, `World`'s ``seen``)."""

import numpy as np
import pytest

from sts_bridge.estimate import simple_policy
from sts_bridge.winif import SimpleValues, World, estimate, state_key, world_seeds

HAND = 1  # the cards table's location column value of a card in hand


class Counting(SimpleValues):
    """SimpleValues' map screens; a value that is another at every call, so two lines read one number only if
    the second never asked."""

    def __init__(self):
        super().__init__()
        self.calls = 0

    def forward(self, obs, mask=None, stack=None):
        self.calls += 1
        return None, float(self.calls)


@pytest.fixture(scope="module")
def root():
    """A20's first combat turn whose hand holds two copies of a card: playing either is the same play."""
    from sts_env._native import EnvEpisode
    from sts_bridge.shadow import env_config

    for seed in range(1000, 1050):
        ep = EnvEpisode(env_config(20, stop="none", final_act=True), seed)
        while not ep.done:
            obs = ep.observation()
            if int(obs["scalars"][0][0]) == 1:
                break
            ep.step(simple_policy(obs, obs["mask"][0]))
        if not ep.done and same_play(ep) is not None:
            return ep
    pytest.skip("no seed with a repeated card in the first hand")


def same_play(ep, det_seed: int = 1):
    """Two options that reach one `state_key` at their next decision, or None."""
    world = World(ep, det_seed)
    by = {}
    for a in np.flatnonzero(ep.observation()["mask"][0]):
        e = world.base.copy()
        e.step(int(a))
        by.setdefault(state_key(e.observation()), []).append(int(a))
    return next((g[:2] for g in by.values() if len(g) > 1), None)


def test_state_key_ignores_hand_order_only(root):
    obs = {k: np.array(v) for k, v in root.observation().items()}
    hand = np.flatnonzero(obs["cards"][0][:, 1] == HAND)
    i, j = hand[0], hand[-1]
    swapped = {k: v.copy() for k, v in obs.items()}
    for t in ("cards", "cards_b"):
        swapped[t][0][[i, j]] = swapped[t][0][[j, i]]
    swapped["cards"][0][[i, j], 2] = obs["cards"][0][[i, j], 2]
    assert state_key(swapped) == state_key(obs)
    hurt = {k: v.copy() for k, v in obs.items()}
    hurt["scalars"][0][4] -= 1
    assert state_key(hurt) != state_key(obs)


def test_transposed_options_read_one_number(root):
    a, b = same_play(root)
    seeds = world_seeds(0, 7, 2)
    v = Counting()
    est = estimate(root, [a, b], seeds, simple_policy, SimpleValues(), v, "heart")
    assert est[a]["p"] is not None and est[a]["p"] == est[b]["p"]
    for k in range(len(seeds)):
        pa, pb = ({r["a"]: r["p"] for r in est["lines"] if r["k"] == k}[x] for x in (a, b))
        assert pa == pb


def test_a_cut_line_shares_nothing(root):
    a, b = same_play(root)
    world = World(root, world_seeds(0, 7, 1)[0])
    v = Counting()
    cut = world.line(a, simple_policy, SimpleValues(), v, "heart", max_plies=0)
    assert cut["p"] is None and not world.seen
    assert world.line(b, simple_policy, SimpleValues(), v, "heart")["p"] is not None
