"""The Match and Keep value table (`sts_bridge.match_values`): built from W alone, keyed by the run's public pools."""

import numpy as np
import pytest

from sts_bridge.match_values import MatchValues, match_values, win_probability
from sts_bridge.shadow import env_config
from sts_bridge.winif import SimpleValues
from sts_env._native import EnvEpisode


def at_map(seed: int):
    ep = EnvEpisode(env_config(20), seed)
    w = SimpleValues()
    for _ in range(200):
        obs = ep.observation()
        if w.map_screen(obs, obs["mask"]):
            return ep, w
        ep.step(int(np.flatnonzero(obs["mask"].reshape(-1))[0]))
    pytest.fail("no map screen within 200 decisions")


def test_table_is_the_w_delta_of_each_pool_card():
    ep, w = at_map(7)
    table = match_values(ep, w)
    pools = ep.match_game_pools()
    assert set(table) == {j for pool in pools.values() for j in pool}
    assert {"Curse", "Bash", "Rare", "Uncommon", "Common"} <= set(pools)
    w0 = win_probability(w, ep)
    for j in ("Bash", next(iter(pools["Curse"])), next(iter(pools["Rare"]))):
        c = ep.copy()
        c.add_card(j, 0)
        assert table[j] == pytest.approx(win_probability(w, c) - w0)
    assert len({round(v, 12) for v in table.values()}) > 1


def test_table_holds_no_board_identity():
    # The keys are the run's pools, a public fact: two runs of one class and ascension price the same cards,
    # whatever either board deals.
    a, w = at_map(7)
    b, _ = at_map(8)
    assert set(match_values(a, w)) == set(match_values(b, w))


def test_w_is_read_at_map_screens_only():
    ep, w = at_map(7)
    obs = ep.observation()
    ep.step(int(np.flatnonzero(obs["mask"].reshape(-1))[0]))
    with pytest.raises(ValueError, match="map selection screen"):
        win_probability(w, ep)


def test_tracker_refuses_match_and_keep_before_a_map_screen():
    class Env:
        in_match_and_keep = True
        floor = 3

    w = SimpleValues()
    ep, _ = at_map(7)
    ep.step(int(np.flatnonzero(ep.observation()["mask"].reshape(-1))[0]))
    obs = ep.observation()
    with pytest.raises(RuntimeError, match="before any map screen"):
        MatchValues(w).before_step(Env(), obs, obs["mask"])


def test_back_to_back_events_each_get_their_floors_table():
    # Match and Keep on floor 19, then again on floor 20 with the single-path map move between them auto-applied:
    # the tracker sees no map screen, yet the floor-20 board needs a table stamped for floor 20.
    class Env:
        in_match_and_keep = True

        def __init__(self):
            self.floor = 19
            self.stamped = []

        def set_match_values(self, table):
            self.stamped.append(self.floor)

    ep, w = at_map(7)
    tracker = MatchValues(w)
    obs = ep.observation()
    tracker.before_step(ep, obs, obs["mask"])
    ep.step(int(np.flatnonzero(obs["mask"].reshape(-1))[0]))
    obs = ep.observation()
    env = Env()
    for floor in (19, 19, 20, 20):
        env.floor = floor
        tracker.before_step(env, obs, obs["mask"])
    assert env.stamped == [19, 20]
    assert len(tracker.tables) == 2


def test_floor_counts_the_room_a_map_move_enters():
    ep, _ = at_map(7)
    before = ep.floor
    obs = ep.observation()
    ep.step(int(np.flatnonzero(obs["mask"].reshape(-1))[0]))
    assert ep.floor == before + 1
