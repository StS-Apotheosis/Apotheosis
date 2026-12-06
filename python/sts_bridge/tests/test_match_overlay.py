"""Match and Keep's win rates on the overlay's cards: the solver's trace (``EnvEpisode.match_game_trace``) lines up with
the env's inputs and holds its pick's maximum, `flip_wins` turns it into the marks' numbers, the translator names each
card's ``choose``, and the advisor sends them on a payload autoplay does not hide."""

from sts_bridge.advisor import Advisor
from sts_bridge.match_values import flip_wins
from sts_bridge.translate import Translator, _match_position
from sts_bridge.winif import SimpleValues

from .test_match_solver import MK_SEED, play


def test_the_trace_names_each_flip_input_and_its_pick_holds_the_maximum():
    sh = play(MK_SEED, SimpleValues())
    trace = sh.env.match_game_trace()
    inputs = sh.env.inputs()
    assert trace, "the seed's run reaches Match and Keep with the solver on"
    for at, pick, values in trace:
        assert inputs[at] == f"opt {pick}"
        known = [v for v in values if v is not None]
        assert values[pick] is not None and values[pick] == max(known)
    assert sh.match.w0 is not None and 0.0 <= sh.match.w0 <= 1.0


def test_off_records_no_trace():
    assert play(MK_SEED, None).env.match_game_trace() == []


def test_flip_wins_puts_the_pick_first_and_adds_w0():
    trace = [(7, 2, [0.01, None, 0.05, -0.02])]
    choices = {0: 3, 2: 0, 3: 1}
    assert flip_wins(trace, 7, "opt 2", choices, 0.5) == [(0, 0.55), (3, 0.51), (1, 0.48)]
    assert flip_wins(trace, 7, "opt 0", choices, 0.5) is None  # not the solver's pick
    assert flip_wins(trace, 8, "opt 2", choices, 0.5) is None  # no flip at that input
    assert flip_wins([(7, 2, [0.9, None, 0.95, None])], 7, "opt 2", {0: 0, 2: 1}, 0.5) == [(1, 1.0), (0, 1.0)]


def test_match_choices_ranks_face_down_cards_by_board_position():
    eng = {"room": {"event": {"f": {"cards": list(range(12))}}}}
    tr = Translator()
    every = tr.match_choices(eng, [f"opt {k}" for k in range(12)])
    assert every == {k: _match_position(k) for k in range(12)}
    assert tr.match_choices(eng, ["opt 0", "opt 1", "opt 2", "potion 0 tn"]) == {0: 0, 1: 1, 2: 2}
    assert tr.board is None  # (the translator's memory is `command`'s alone)


def test_the_advisor_sends_match_marks_and_the_next_mode_clears_them():
    adv = Advisor(None)
    try:
        gs = {"screen_type": "EVENT", "floor": 6}
        adv.mode(True)
        adv.match_marks(gs, [{"cmd": "choose 4", "win": "31.2%"}, {"cmd": "choose 0", "win": "30.0%"}], True)
        body = adv.last["adv"]
        assert body["match"] is True and body["auto"] is True and body["screen"] == "EVENT" and body["floor"] == 6
        assert [m["cmd"] for m in body["marks"]] == ["choose 4", "choose 0"]
        adv.mode(True)
        assert "match" not in adv.last["adv"] and adv.last["adv"]["marks"] == []
    finally:
        adv.close()
