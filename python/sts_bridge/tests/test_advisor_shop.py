"""The advisor marks every option, whatever the policy's probability, so each gets its win rate (`STYLE`'s ``min_p``
0 and ``max_marks`` 12): run with ``python -m pytest python/sts_bridge/tests/test_advisor_shop.py``."""

from __future__ import annotations

import numpy as np
import pytest

from sts_bridge import advisor
from sts_bridge.advisor import Advisor


class _Sh:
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


def _marked(kind: str, n: int, **style) -> list[int]:
    logits = [12.0] + [-float(i) for i in range(1, n)]  # the first option takes almost all the probability
    adv = Advisor(None, net=_Net(logits))
    adv.style.update(style)
    try:
        rec = adv._recommend(_Sh(n), {"floor": 3}, kind, list(enumerate(f"opt {i}" for i in range(n))),
                             lambda x: f"cmd {x}", {})
    finally:
        adv.close()
    return rec["mark_actions"]


@pytest.mark.parametrize("kind", ["SHOP", "COMBAT_TURN", "EVENT"])
def test_every_option_marked(monkeypatch, kind):
    monkeypatch.setattr(advisor, "describe", lambda x, kind, gs, eng: x)
    assert _marked(kind, 9) == list(range(9))


def test_capped_at_the_mods_marks(monkeypatch):
    monkeypatch.setattr(advisor, "describe", lambda x, kind, gs, eng: x)
    assert _marked("SHOP", 15) == list(range(12))


def test_style_min_p_still_filters(monkeypatch):
    monkeypatch.setattr(advisor, "describe", lambda x, kind, gs, eng: x)
    assert _marked("SHOP", 9, min_p=0.1) == [0]
