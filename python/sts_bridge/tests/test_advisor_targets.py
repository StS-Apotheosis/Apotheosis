"""The advisor marks every target of the network's choice (`advisor.target_group`, `Advisor._targeted`), so each gets
its own win rate: run with ``python -m pytest python/sts_bridge/tests/test_advisor_targets.py``."""

from __future__ import annotations

import numpy as np
import pytest

from sts_bridge import advisor
from sts_bridge.advisor import MARKS, Advisor, target_group

LEGAL = ["end", "play 0 t0", "play 0 t1", "play 0 t2", "play 1 tn", "play 2 t0", "play 2 t1",
         "potion 0 t0", "potion 0 t1", "potion 1 tn"]


@pytest.mark.parametrize("x, want", [
    ("play 0 t1", ["play 0 t0", "play 0 t1", "play 0 t2"]),
    ("play 2 t0", ["play 2 t0", "play 2 t1"]),
    ("potion 0 t1", ["potion 0 t0", "potion 0 t1"]),
    ("play 1 tn", ["play 1 tn"]),
    ("potion 1 tn", ["potion 1 tn"]),
    ("end", ["end"]),
])
def test_target_group_aimed(x, want):
    assert target_group(x, LEGAL) == want


def test_target_group_picks():
    legal = ["pick grid 0", "pick grid 1", "pick grid 2", "confirm", "pick hand 0"]
    assert target_group("pick grid 1", legal) == ["pick grid 0", "pick grid 1", "pick grid 2"]
    assert target_group("pick hand 0", legal) == ["pick hand 0"]
    assert target_group("opt 1", ["opt 0", "opt 1"]) == ["opt 1"]


class _Sh:
    """A shadow stand-in: the observation, the mask and the decision index `_recommend` reads."""

    def __init__(self, n: int):
        self.actions: list[int] = []
        self._mask = np.ones(n, dtype=np.uint8)

    def observation(self) -> dict:
        return {}

    def mask(self) -> np.ndarray:
        return self._mask


class _Net:
    def __init__(self, logits: list[float]):
        self.z = np.asarray(logits, dtype=np.float64)

    def logits(self, obs, mask) -> np.ndarray:
        return self.z


def _advisor(logits: list[float], **style) -> Advisor:
    adv = Advisor(None, net=_Net(logits))
    adv.style.update(style)
    return adv


def _recommend(adv: Advisor, inputs: list[str]) -> dict:
    cands = list(enumerate(inputs))
    gs = {"floor": 3, "combat_state": {"hand": [{"uuid": f"u{i}"} for i in range(3)]}}
    try:
        return adv._recommend(_Sh(len(inputs)), gs, "COMBAT_TURN", cands, lambda x: f"cmd {x}", {})
    finally:
        adv.close()


def test_every_target_of_the_choice_is_marked(monkeypatch):
    monkeypatch.setattr(advisor, "describe", lambda x, kind, gs, eng: x)
    inputs = ["end", "play 0 t0", "play 0 t1", "play 0 t2", "play 1 tn"]
    # The network plays card 0 at monster 1, almost surely: the other two targets are far under min_p.
    rec = _recommend(_advisor([0.0, -6.0, 8.0, -5.0, 1.0]), inputs)
    marked = [inputs[a] for a in rec["mark_actions"]]
    assert marked[0] == "play 0 t1"
    assert marked[1:3] == ["play 0 t2", "play 0 t0"]  # by the policy's probability
    assert [o["input"] for o in rec["options"]] == marked  # each target is an option: winif estimates it
    assert all(m["uuid"] == "u0" for m in rec["marks"][:3])
    assert rec["shown"][1][0] == 1 and rec["shown"][2][0] == 2


def test_targets_off_keeps_min_p(monkeypatch):
    monkeypatch.setattr(advisor, "describe", lambda x, kind, gs, eng: x)
    inputs = ["end", "play 0 t0", "play 0 t1", "play 0 t2", "play 1 tn"]
    rec = _recommend(_advisor([0.0, -6.0, 8.0, -5.0, 1.0], targets=False), inputs)
    assert [inputs[a] for a in rec["mark_actions"]] == ["play 0 t1"]


def test_max_targets_and_the_mod_cap(monkeypatch):
    monkeypatch.setattr(advisor, "describe", lambda x, kind, gs, eng: x)
    inputs = [f"pick grid {i}" for i in range(12)] + ["confirm"]
    logits = [10.0] + [float(-i) for i in range(1, 12)] + [9.0]
    rec = _recommend(_advisor(logits, max_targets=4), inputs)
    assert [inputs[a] for a in rec["mark_actions"]] == ["pick grid 0", "pick grid 1", "pick grid 2", "pick grid 3", "confirm"]
    rec = _recommend(_advisor(logits, max_targets=50, max_marks=4), inputs)
    assert len(rec["mark_actions"]) == MARKS
    assert [inputs[a] for a in rec["mark_actions"]][-1] == "pick grid 7"  # the choice's targets first, to the cap


def test_style_keys_checked():
    assert advisor._fits("targets", True) and not advisor._fits("targets", 1)
    assert advisor._fits("max_targets", 6) and not advisor._fits("max_targets", "6")


@pytest.mark.parametrize("verb", ["pick", "play"])
def test_each_target_gets_its_win_rate(verb):
    """On the engine (a real shadow) with `winif`'s workers and their test stand-ins: the network's choice is one of
    several targets, and every target comes back with its own win rate."""
    import time

    from sts_bridge.estimate import simple_policy
    from sts_bridge.shadow import Shadow

    sh = Shadow(3, 20)
    group: list[str] = []
    while not sh.done:
        mask = sh.mask()
        acts = [(a, x) for a, x in sh.env.engine_actions() if mask[a]]
        legal = [x for _, x in acts]
        group = next((g for g in (target_group(x, legal) for x in legal) if len(g) >= 2 and g[0].startswith(verb)), [])
        if group:
            break
        sh.step(simple_policy(sh.observation(), mask))
    assert group, f"seed 3 reached no {verb} with two targets"
    of = {x: a for a, x in acts}

    class Net:
        def logits(self, obs, mask):
            z = np.where(np.asarray(mask).astype(bool), -9.0, -1e9)
            z[of[group[-1]]] = 9.0
            return z

    adv = Advisor(None, net=Net(), win={"policy": "simple", "values": "simple", "procs": 1})
    adv.style["win_worlds"] = 2
    try:
        rec = adv.recommend(sh, {"game_state": {"floor": 1}}, "COMBAT_TURN", acts, lambda x: x)
        assert sorted(o["input"] for o in rec["options"][: len(group)]) == sorted(group)
        end = time.monotonic() + 30.0
        while time.monotonic() < end and any(o.get("win") is None for o in rec["options"]):
            time.sleep(0.1)
        targets = [o for o in rec["options"] if o["input"] in group]
        assert all(o.get("win") is not None and o["win_n"] >= 1 for o in targets), rec["options"]
        assert all(m.get("win") for m in rec["marks"][: len(group)])
    finally:
        adv.close()
