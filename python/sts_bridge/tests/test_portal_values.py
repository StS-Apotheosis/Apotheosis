"""The Secret Portal by value (`sts_bridge.portal_values`): takes the portal only when taking's win probability is the
higher, and off by default the env is the rule's env."""

import numpy as np
import pytest

from sts_bridge import portal_values as pv
from sts_bridge.estimate import simple_policy
from sts_bridge.portal_values import LEAVE, TAKE, PortalValues, choose
from sts_bridge.shadow import env_config
from sts_bridge.winif import SimpleValues
from sts_env._native import EnvEpisode


def summary(p_take, p_leave):
    return {TAKE: {"p": p_take, "n": 8, "cut": 0, "sd": 0.0}, LEAVE: {"p": p_leave, "n": 8, "cut": 0, "sd": 0.0},
            "lines": []}


@pytest.mark.parametrize("p_take, p_leave, want", [
    (0.40, 0.30, TAKE),
    (0.30, 0.40, LEAVE),
    (0.35, 0.35, LEAVE),  # a tie leaves, as the rule does
    (None, 0.30, LEAVE),  # an option without a number leaves
    (0.40, None, LEAVE),
])
def test_choose_takes_only_when_taking_wins_more(p_take, p_leave, want):
    assert choose(summary(p_take, p_leave)) == want


class Page:
    """An env at (or away from) the portal's first page: `PortalValues.take` reads only this flag of it."""

    def __init__(self, at):
        self.at_secret_portal_choice = at


def obs_at(floor, keys=(1, 1, 1)):
    sc = np.zeros((1, 64), dtype=np.float32)
    sc[0, pv.FLOOR] = floor
    sc[0, list(pv.KEYS)] = keys
    return {"scalars": sc}


@pytest.mark.parametrize("p_take, p_leave, want", [(0.6, 0.2, TAKE), (0.2, 0.6, LEAVE)])
def test_the_hook_plays_the_higher_value(monkeypatch, p_take, p_leave, want):
    seen = []

    def fake(ep, policy, wnet, vnet, seeds, goal):
        seen.append((list(seeds), goal))
        return summary(p_take, p_leave)

    monkeypatch.setattr(pv, "portal_values", fake)
    values = PortalValues(simple_policy, None, None, worlds=4, base=11)
    assert values.take(Page(True), obs_at(40), None, LEAVE) == want
    assert values.decisions[0]["choice"] == want and values.decisions[0]["floor"] == 40
    assert values.decisions[0]["take"]["p"] == p_take and values.decisions[0]["leave"]["p"] == p_leave
    # the worlds are the floor's (`winif.world_seeds`), never the game's seed
    assert seen == [(pv.world_seeds(11, 40, 4), "heart")]


@pytest.mark.parametrize("keys", [(0, 1, 1), (1, 0, 1), (1, 1, 0), (0, 0, 0)])
def test_a_heart_run_missing_a_key_leaves_unvalued(monkeypatch, keys):
    monkeypatch.setattr(pv, "portal_values", lambda *a, **k: pytest.fail("valued without the keys"))
    values = PortalValues(simple_policy, None, None)
    assert values.take(Page(True), obs_at(40, keys), None, LEAVE) == LEAVE
    assert values.decisions[0]["whys"] == [(TAKE, "keys")]


def test_an_act3_run_values_without_keys(monkeypatch):
    monkeypatch.setattr(pv, "portal_values", lambda *a, **k: summary(0.6, 0.2))
    values = PortalValues(simple_policy, None, None, goal="act3")
    assert values.take(Page(True), obs_at(40, (0, 0, 0)), None, LEAVE) == TAKE


def test_the_hook_is_silent_off_the_page(monkeypatch):
    monkeypatch.setattr(pv, "portal_values", lambda *a, **k: pytest.fail("valued off the page"))
    values = PortalValues(simple_policy, None, None)
    assert values.take(Page(False), obs_at(40), None, 7) is None
    assert values.decisions == []


def trace(cfg, seed, n=300):
    ep = EnvEpisode(cfg, seed)
    out = []
    while not ep.done and len(out) < n:
        obs = ep.observation()
        assert not ep.at_secret_portal_choice
        a = simple_policy(obs, obs["mask"][0])
        out.append(a)
        ep.step(a)
    return out, ep.inputs()


@pytest.mark.parametrize("seed", [3, 7])
def test_default_off_plays_the_same_game(seed):
    base = env_config(20, None, "none", True)
    off = {**base, "sts": {**base["sts"], "secret_portal_by_value": False}}
    on = {**base, "sts": {**base["sts"], "secret_portal_by_value": True}}
    want = trace(base, seed)
    assert trace(off, seed) == want
    assert trace(on, seed) == want  # no portal on the way: the key changes nothing else
