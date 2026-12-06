"""The two numbers' key and the win rate's tie mark (`winif._ties`, `advisor.LEGEND`): run with
``python -m pytest python/sts_bridge/tests/test_advisor_legend.py``."""

from __future__ import annotations

from sts_bridge import advisor, winif
from sts_bridge.advisor import Advisor


def _res(table: dict) -> list[dict]:
    return [{"k": k, "a": a, "p": p} for a, ps in table.items() for k, p in enumerate(ps)]


def test_a_gap_inside_the_noise_ties():
    out = winif.summarize([0, 1], _res({0: [1, 0, 1, 0, 1, 0, 1, 1], 1: [1, 1, 0, 0, 1, 0, 1, 0]}), 8)
    assert out[0]["p"] > out[1]["p"] and out[0]["tie"] and out[1]["tie"]


def test_a_gap_every_world_agrees_on_does_not_tie():
    out = winif.summarize([0, 1, 2], _res({0: [0.9] * 8, 1: [0.5] * 8, 2: [0.9] * 8}), 8)
    assert out[1]["tie"] is False and out[0]["tie"] and out[2]["tie"]  # (0 and 2 equal in every world)


def test_a_lone_best_does_not_tie():
    out = winif.summarize([0, 1], _res({0: [0.9, 0.8] * 4, 1: [0.2, 0.1] * 4}), 8)
    assert out[0]["tie"] is False and out[1]["tie"] is False


def test_tied_rates_read_with_a_tilde():
    assert advisor.win_text({"win": 0.951, "win_tie": True}) == "~95.1%"
    assert advisor.win_text({"win": 0.951, "win_tie": False}) == "95.1%"


def _lines(**style) -> list:
    adv = Advisor(None)
    adv.style.update(style)
    try:
        rec = {"options": [{"label": "Iron Wave", "win": 0.951, "win_tie": True}], "shown": [(0, "4%")]}
        return adv._lines(rec)
    finally:
        adv.close()


def test_the_panel_carries_the_key():
    lines = _lines()
    assert lines[-len(advisor.LEGEND):] == advisor.LEGEND and ["   win ~95.1%", "win"] in lines[0]


def test_the_key_can_be_turned_off():
    assert len(_lines(legend=False)) == 1
