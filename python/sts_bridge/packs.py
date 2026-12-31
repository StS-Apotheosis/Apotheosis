"""The card rewards the network leaves unopened, opened for the viewers before it goes (the user, 2026-12-31).

The network reads a reward's cards in its observation without opening it (the env's design, kept: a look is free in the
game), so where it wants none of them it leaves the reward screen and nobody watching sees what was offered: about five
times a run, at any delay (a player's report: "the card reward is skipped"). Under autoplay the agent now opens each such
reward in the game, holds it for the delay out of fights, closes it, and only then leaves (`agent._play`'s
``show_packs``; ``launch --show-packs``, on by default).

**Display only.** The decision is made before and stays; neither the env nor the replica is told. Whether a look is free is
asked of the engine each time (`plan`): on copies of the replica, leaving at once and leaving after every look must end
in the same state, hash for hash. A look does set the screen the game goes back to (``previousScreen``,
J:rewards/RewardItem.java:327, J:dungeons/AbstractDungeon.java:2566-2575), which leaving sets anew in every case met
(fights, events, chests, Orrery's five at a merchant's: tests/test_packs.py); where it should not, nothing is shown. The
game's messages are compared with the copies at every step. Where one differs (a click in the open reward, a view opened, a
game that does not follow) that screen's looks end with the game and the shadow in step again: back at the rewards, or the
player's card taken over by the shadow (`agent._play`'s ``show_packs``); at the third such screen they end for the run."""

from __future__ import annotations

import json


def unopened(eng: dict, moves: list[tuple[int, str, bool, bool]]) -> list[str]:
    """The inputs that open the card rewards still unseen on the reward screen of the state ``eng``, in the screen's order.
    ``moves``: `advisor.moves` there (one the network opened and skipped is masked: the env's rule)."""
    rewards = (eng["ui"].get("combat_reward") or {}).get("rewards") or []
    free = {x for _, x, masked, override in moves if not masked and not override}
    return [x for i, r in enumerate(rewards) if r.get("type") == "CARD" and (x := f"opt {i}") in free]


def plan(replica, leave: str, packs: list[str]) -> list[tuple] | None:
    """The looks at ``packs`` before the input ``leave``, as ``(input, the replica's copy before it, the copy after it)``: an
    opening and a closing each. None where ``leave`` does not leave the screen, or where the looks would change what
    follows (module docs). ``replica`` itself is not touched."""
    try:
        direct = replica.copy()
        direct.act(leave)
        if direct.kind in ("COMBAT_REWARD", "CARD_REWARD"):
            return None
        at, looks = replica.copy(), []
        for pack in packs:
            for x, kind in ((pack, "CARD_REWARD"), ("skip", "COMBAT_REWARD")):
                if x not in at.legal:
                    return None
                before = at.copy()
                at.act(x)
                if at.kind != kind:
                    return None
                looks.append((x, before, at.copy()))
        at.act(leave)
        return looks if at.hash == direct.hash else None
    except BaseException as e:  # noqa: BLE001 - (a Rust panic on a copy is a BaseException: no look, never the run's end)
        if isinstance(e, (KeyboardInterrupt, SystemExit)):
            raise
        return None


def state(replica) -> dict:
    return json.loads(replica.state_json())
