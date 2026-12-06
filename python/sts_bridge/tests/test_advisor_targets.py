"""The advisor counts a card's or potion's targets as one option (`advisor.target_group`, `advisor.grouped`: the
probability summed) and marks every target of a marked one, so each gets its own win rate: run with ``python -m pytest python/sts_bridge/tests/test_advisor_targets.py``."""

from __future__ import annotations

import numpy as np
import pytest

from sts_bridge import advisor
from sts_bridge.advisor import MARK_ROWS, MARKS, Advisor, grouped, target_group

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


def test_target_group_picks_are_cards_of_their_own():
    legal = ["pick grid 0", "pick grid 1", "pick grid 2", "confirm", "pick hand 0"]
    assert target_group("pick grid 1", legal) == ["pick grid 1"]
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


CUT = {"min_p": 0.10, "max_marks": 4}  # a cutoff (the defaults before the user's 2026-12-06 "show everything")


def test_every_target_of_the_choice_is_marked(monkeypatch):
    monkeypatch.setattr(advisor, "describe", lambda x, kind, gs, eng: x)
    inputs = ["end", "play 0 t0", "play 0 t1", "play 0 t2", "play 1 tn"]
    # The network plays card 0 at monster 1, almost surely: the other two targets are far under min_p.
    rec = _recommend(_advisor([0.0, -6.0, 8.0, -5.0, 1.0], **CUT), inputs)
    marked = [inputs[a] for a in rec["mark_actions"]]
    assert marked[:3] == ["play 0 t1", "play 0 t2", "play 0 t0"]  # the choice's own, then by probability
    assert [o["input"] for o in rec["options"]] == marked  # each target is an option: winif estimates it
    assert all(m["uuid"] == "u0" for m in rec["marks"][:3])
    assert rec["shown"][1][0] == 1 and rec["shown"][2][0] == 2


def test_a_split_card_clears_min_p_on_its_sum(monkeypatch):
    """2 Lice: a card the policy splits between two targets (each under min_p, the sum over it) is marked, both targets."""
    monkeypatch.setattr(advisor, "describe", lambda x, kind, gs, eng: x)
    inputs = ["end", "play 0 t0", "play 0 t1", "play 1 tn", "play 2 t0", "play 2 t1"]
    p = np.array([0.70, 0.07, 0.07, 0.06, 0.05, 0.05])
    rec = _recommend(_advisor(list(np.log(p)), **CUT), inputs)
    assert [inputs[a] for a in rec["mark_actions"]] == ["end", "play 0 t0", "play 0 t1", "play 2 t0", "play 2 t1"]
    assert [m["p"] for m in rec["marks"][1:3]] == [0.07, 0.07]  # each target its own p: the mod sums them


def test_the_cap_counts_cards_not_targets(monkeypatch):
    monkeypatch.setattr(advisor, "describe", lambda x, kind, gs, eng: x)
    inputs = [f"play {h} t{t}" for h in range(6) for t in range(3)] + ["end"]
    rec = _recommend(_advisor([0.0] * len(inputs), max_marks=4), inputs)
    marked = [inputs[a] for a in rec["mark_actions"]]
    assert len({x.split()[1] for x in marked if x != "end"}) + ("end" in marked) == 4
    assert len(marked) == 1 + 3 * 3 or len(marked) == 4 * 3  # whole cards, every target
    rec = _recommend(_advisor([0.0] * len(inputs), min_p=0.0, max_marks=12), inputs)
    assert len(rec["mark_actions"]) == len(inputs)  # 7 options under MARKS: everything


def test_the_mod_caps(monkeypatch):
    monkeypatch.setattr(advisor, "describe", lambda x, kind, gs, eng: x)
    inputs = [f"pick grid {i}" for i in range(20)] + ["confirm"]
    logits = [10.0] + [float(-i) for i in range(1, 20)] + [9.0]
    rec = _recommend(_advisor(logits, min_p=0.0, max_marks=50), inputs)
    assert len(rec["mark_actions"]) == MARKS == 12
    assert [inputs[a] for a in rec["mark_actions"]][:2] == ["pick grid 0", "confirm"]
    p = np.ones(MARK_ROWS + 10) / (MARK_ROWS + 10)
    many = {i: f"potion 0 t{i}" for i in range(MARK_ROWS + 10)}
    assert len(grouped(0, many, p, 0.0, 12)) == MARK_ROWS  # a lone option is cut to the rows, never dropped
    two = {**many, len(many): "end"}
    assert grouped(len(many), two, np.append(p, 1.0), 0.0, 12) == [len(many)]  # a whole option or none


def test_targets_keys_retired():
    assert "targets" not in advisor.STYLE and "max_targets" not in advisor.STYLE
    assert "max_targets" not in advisor._KINDS  # `Advisor._style` skips a key not in STYLE: an old file still loads


def test_each_target_gets_its_win_rate():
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
        group = next((g for g in (target_group(x, legal) for x in legal) if len(g) >= 2 and g[0].startswith("play")), [])
        if group:
            break
        sh.step(simple_policy(sh.observation(), mask))
    assert group, "seed 3 reached no play with two targets"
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
