"""The bridge takes the free kills the network passes up (the user, 2026-10-08; on by default,
``launch --no-take-free-kills`` off).

At a combat turn's decision the free-kill detector runs on a copy of the shadow's env (`detect`:
``EnvEpisode.copy().free_kill()``, the words ``scalars`` 53-59 would hold under ``sts.free_kill``;
notes/design.md "The free-kill rule"), so the env the network reads never runs it. When the
network's action would draw the training's free-kill penalty (`passed_up`: the trainer's own
``sts_train.rewards.free_kill_misses``: a card play outside a non-empty set and not exempt, or END
TURN without its exemption; potions never, nor a non-killing play the counter relics exempt: one
that advances Pen Nib, Nunchaku, Ink Bottle or Sundial), the bridge plays a kill of the set instead:
the one with the network's largest logit (as the search's take, ``--search-take-free-kills``; ties
as `Net.greedy`'s, the lowest action within `net.TIE`). Any other decision is the network's own.

A kill is public by construction: the detector leaves out a play whose win reads hidden state
before the kill (the draw order, a random target or draw), and the leak test found no difference
on determinized copies. Every kill of the set leaves HP, max HP, gold, the deck and the potions as
they are, so they differ at most in a counter relic's count (the network's preference decides).

`kill_for` is the rule at one decision of an env episode; the HUD's rollouts play it too
(`estimate`), so the odds are the bridge's play. `Taker` wraps a policy ``choose(sh) -> action``
with it; the agent gives the prediction (`shadow.simulate`) and the run each their own, so the
prediction takes the same kills. Each take is recorded
(`Taker.taken`), and checked once the env has moved on: a kill must end the fight (the next
decision out of combat, or on a later floor: A20's two Act-3 bosses meet without a decision
between). A detector error turns the taker off for the rest of the run (`off`), never the run.
"""

from __future__ import annotations

import numpy as np

from .recover import decision_index

from .estimate import TURN, recoverable
from .net import TIE

DECISION_KIND, FLOOR = 0, 3  # scalars' columns (as `hud`'s)
COMBAT_TURN = 1  # the decision kind's value at a combat turn


def detect(env) -> np.ndarray:
    """The free-kill detector's seven words at the env's current decision (the three packed PLAY
    words, the flags, the three packed exempt words: what ``scalars`` 53-59 would hold under
    ``sts.free_kill``), run on a copy of the env (`EnvEpisode.copy`, ``free_kill()``), so the env
    itself never runs it. May raise: the caller guards it."""
    return np.asarray(env.copy().free_kill()["words"], dtype=np.int64)


def free_kill(words) -> tuple[np.ndarray, np.ndarray, int]:
    """The set and the exempt plays as action masks, and the flags, from the detector's seven words
    (`detect`; `sts_env.layout.free_kill_mask`)."""
    from sts_env.layout import free_kill_mask

    w = np.asarray(words, dtype=np.int64)
    if w.shape[-1] < 7:
        z = np.zeros(256, dtype=bool)
        return z, z, 0
    return free_kill_mask(w[0:3]), free_kill_mask(w[4:7]), int(w[3])


def passed_up(action: int, words) -> bool:
    """Whether ``action`` passes up a non-empty free-kill set: the trainer's own definition
    (`sts_train.rewards.free_kill_misses`, numpy only: a card play outside the set and not exempt,
    or END TURN without its exemption; potions never), on the detector's seven words."""
    from sts_train.rewards import free_kill_misses

    w = np.asarray(words, dtype=np.int64)
    if w.shape[-1] < 7:
        return False
    return bool(free_kill_misses(w[:7], np.int64(action)))


def kill_for(env, obs: dict, mask, action: int, logits=None) -> int | None:
    """The kill to play in ``action``'s place at the env episode's decision (``obs``, ``mask``: its
    own), or None when ``action`` stands (module docs). ``logits(obs, mask)``: the network's masked
    logits, asked only when a take is due; None takes the set's first kill. May raise (the
    detector, the network): the caller guards it."""
    if int(np.asarray(obs["scalars"][0])[DECISION_KIND]) != COMBAT_TURN:
        return None
    words = detect(env)
    if not passed_up(action, words):
        return None
    fk = np.flatnonzero(free_kill(words)[0] & np.asarray(mask).astype(bool))
    if len(fk) == 0:
        return None
    if logits is None:
        return int(fk[0])
    z = np.asarray(logits(obs, mask), dtype=np.float64)[fk]
    return int(fk[np.flatnonzero(z >= z.max() - TIE)[0]])


def _at(sh) -> tuple[int, int, int]:
    """The env's decision kind, floor and turn (the env's own: `shadow.simulate` steps the env
    alone, its replica catching up only at the end)."""
    sc = np.asarray(sh.observation()["scalars"][0])
    return int(sc[DECISION_KIND]), int(sc[FLOOR]), int(sc[TURN])


class Taker:
    """``choose`` with the free kills it passes up taken (module docs; `kill_for`, whose
    ``logits(obs, mask)`` this passes on). ``log``: a line per failure and per take that did not
    end its fight."""

    def __init__(self, choose, logits=None, log=None):
        self.choose, self.logits = choose, logits
        self.log = log or (lambda m: None)
        self.taken: list[dict] = []
        self.off: str | None = None

    def __call__(self, sh) -> int:
        self._settle(sh)
        a = int(self.choose(sh))
        if self.off is not None:
            return a
        try:
            took = kill_for(sh.env, sh.observation(), sh.mask(), a, self.logits)
        except BaseException as e:  # noqa: BLE001 - a Rust panic too: the taker stops, never the run
            if not recoverable(e):
                raise
            self.off = f"{type(e).__name__}: {e}"
            self.log(f"free kills: the taker is off after an error ({self.off})")
            return a
        if took is None:
            return a
        _, floor, turn = _at(sh)
        self.taken.append({"decision": decision_index(sh), "floor": floor, "turn": turn, "chosen": a, "took": took,
                           "ended": None})
        return took

    def last(self, sh) -> dict | None:
        """The take at the shadow's current decision, if `__call__` just made one."""
        t = self.taken[-1] if self.taken else None
        return t if t is not None and t["decision"] == decision_index(sh) and t["ended"] is None else None

    def _settle(self, sh) -> None:
        """Checks the last take once the env moved past it: its kill must have ended the fight."""
        t = self.taken[-1] if self.taken else None
        if t is None or t["ended"] is not None or decision_index(sh) <= t["decision"]:
            return
        if sh.done:
            t["ended"] = True  # the run's end (the Heart's death, or the env's own end)
            return
        _, floor, turn = _at(sh)
        t["ended"] = turn == 0 or floor != t["floor"]
        if not t["ended"]:
            self.log(f"free kills: the take at decision {t['decision']} (floor {t['floor']}, turn {t['turn']}, action "
                     f"{t['took']}) did not end the fight: the detector and the env disagree")

    def finish(self, sh) -> list[dict]:
        """The takes, the last one checked (the run is over)."""
        self._settle(sh)
        return self.taken
