"""At the shop the advisor marks every item, whatever the policy's probability, so each gets its win rate
(`STYLE`'s ``shop_all``): run with ``python -m pytest python/sts_bridge/tests/test_advisor_shop.py``."""

from __future__ import annotations

import numpy as np

from sts_bridge import advisor
from sts_bridge.advisor import SHOP_MARKS, Advisor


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


def test_shop_marks_every_item(monkeypatch):
    monkeypatch.setattr(advisor, "describe", lambda x, kind, gs, eng: x)
    assert _marked("SHOP", 9) == list(range(9))


def test_shop_capped_at_the_mods_marks(monkeypatch):
    monkeypatch.setattr(advisor, "describe", lambda x, kind, gs, eng: x)
    assert _marked("SHOP", 15) == list(range(SHOP_MARKS))


def test_other_screens_keep_min_p(monkeypatch):
    monkeypatch.setattr(advisor, "describe", lambda x, kind, gs, eng: x)
    assert _marked("EVENT", 9) == [0]
    assert _marked("SHOP", 9, shop_all=False) == [0]


def test_shop_all_checked():
    assert advisor._fits("shop_all", False) and not advisor._fits("shop_all", 1)
