"""The shadow env in a worker process: what the search's workers (`sts_bridge.search`) and the advisor's "win if" workers
(`sts_bridge.winif`) use to stand where the bridge's shadow stands and play copies from there.

The agent's main loop takes a `snapshot` of the shadow (the env's actions, the bridge's RNG resyncs, soul-race repairs and
tail cuts with the action count each came after, the Courier's unseeded overrides, the env's streams). Each worker keeps a
`Mirror`, its own `EnvEpisode` at the bridge's seed and config with the overrides set from its start, stepped along the
snapshots' actions with the resyncs, repairs and cuts applied where they happened, and checks the mirror's streams, its
Courier draws and its observation against the snapshot's before every job; a job's root is a copy of the mirror. The replica
and the play env are never touched, and what a copy must not know is resampled by the env's determinizer
(`EnvEpisode.determinize`: CLAUDE.md "Hidden information") in the modules that play it.

**After an adoption** (the bridge's recovery: `shadow.Shadow.adopt`) the shadow's episode starts at the adopted
state: the snapshot's ``base`` names it (``{"id"}``, the adoption's number) and carries its three texts (``state``,
``extras``, ``hints``: 30-60 KB) to each worker once (`for_worker`: the clients' writes), and its ``actions`` and
recorded sets are those since it. A mirror at another base loads the new one and replays from there; one never sent
that base's texts fails the job (its client then sends them again).

(To 2026-12-17 this was ``estimate.py``, beside the HUD's win odds by rollouts, which were removed with the HUD.)
"""

from __future__ import annotations

# The scalars columns the workers read (frozen: crates/sts-env/src/schema.rs): the act, and the combat turn (above 0 exactly
# while the room is in combat).
ACT, TURN = 2, 9

_MASK64 = (1 << 64) - 1


def recoverable(e: BaseException) -> bool:
    """Whether a failure is one to report and live on: any Exception, and a Rust panic, which PyO3
    raises as ``pyo3_runtime.PanicException``, a BaseException (`EnvEpisode.determinize` and
    ``copy`` run engine code outside the env's own panic guard). KeyboardInterrupt, SystemExit and
    the like are not."""
    return isinstance(e, Exception) or type(e).__name__ == "PanicException"


def obs_digest(obs: dict) -> str:
    """A digest of one observation (every table, by name): the mirror's check beside the streams."""
    import hashlib

    import numpy as np

    h = hashlib.blake2b(digest_size=16)
    for k in sorted(obs):
        a = np.ascontiguousarray(obs[k])
        h.update(k.encode())
        h.update(str(a.dtype).encode())
        h.update(a.tobytes())
    return h.hexdigest()


def goal_of(stop: str, final_act: bool) -> str:
    """The run's goal by the bridge's mode (the shadow's ``stop`` and ``final_act``): ``"heart"``, a heart run's win, the
    Heart's death; ``"act3"`` (``--act3-only``), Act 3's VICTORY; ``"act1"`` (``--act1``), the act's end."""
    if stop == "act_end":
        return "act1"
    return "heart" if final_act else "act3"


def snapshot(sh, resyncs: list[list]) -> dict:
    """What a worker needs to mirror the shadow ``sh`` at its current decision: the env's actions,
    the bridge's RNG resyncs (``[at, stream, s0, s1, counter]``: applied after ``at`` actions) and
    soul-race repairs (``card_sets``: `Shadow.card_sets`, ``[at, pile, index, cost, cost_for_turn,
    is_cost_modified, is_cost_modified_for_turn]``), the fight ends' tail cuts (``cut_sets``:
    `Shadow.cut_sets`, ``[at, updates]``: armed after ``at`` actions), the Courier's unseeded overrides (``[n, k]``,
    `Shadow.unseeded_overrides`: set from the episode's start), and for the mirror's check the env's streams, its count of unseeded draws
    (``unseeded``) and a digest of its observation (`obs_digest`); and the steps taken as a human's move (``human``:
    ``[index in actions, unmasked, the input in place of the action's own or None]``, `Shadow.unmasked`, the advisor's).
    After an adoption (module docs) ``base`` is ``{"id": the adoptions so far, "state", "extras", "hints"}`` (the texts
    `Shadow.base` holds; `for_worker` sends them to a worker once) and everything else counts from it; before, None.
    Cheap: lists of ints and one hash (the base's texts are the shadow's own strings, not copied)."""
    base = getattr(sh, "base", None)
    return {
        "base": None if base is None else {"id": len(sh.adoptions), "state": base[0], "extras": base[1], "hints": base[2]},
        "actions": list(sh.actions),
        "human": [[j, bool(u), x] for j, (u, x) in sorted(getattr(sh, "unmasked", {}).items())],
        "resyncs": [list(r) for r in resyncs],
        "card_sets": [list(c) for c in getattr(sh, "card_sets", [])],
        "cut_sets": [list(c) for c in getattr(sh, "cut_sets", [])],
        "overrides": [list(o) for o in sh.unseeded_overrides],
        "unseeded": sh.env.unseeded()["count"],
        "rng": {k: list(v) for k, v in sh.env_rng().items()},
        "obs": obs_digest(sh.observation()),
    }


def for_worker(job: dict, sent: dict, key) -> dict:
    """``job`` (a worker's job: `snapshot`'s fields and the job's own) as it is written to worker ``key``: the base's
    three texts only in the first job of that base the worker gets, later ones naming the base alone (``{"id"}``).
    ``sent`` (worker -> the base id it was last sent the texts of) remembers; a client forgets a worker there when the
    worker fails a job, so the next one carries the texts again."""
    base = job.get("base")
    if not base or "state" not in base:
        return job
    if sent.get(key) == base["id"]:
        return {**job, "base": {"id": base["id"]}}
    sent[key] = base["id"]
    return job


def simple_policy(obs, mask) -> int:
    """A deterministic stand-in for the network (tests): a legal action picked by the observation's
    scalars."""
    import numpy as np

    legal = np.flatnonzero(mask)
    return int(legal[int(np.asarray(obs["scalars"], dtype=np.int64).sum()) % len(legal)])


class Mirror:
    """The worker's own env at the bridge's seed and config (the free-kill detector off: it changes
    no play), at the shadow's adopted state when there is one (the snapshot's ``base``, kept for a replay),
    with the Courier's unseeded overrides set from its start, stepped along the
    snapshots' actions with the bridge's resyncs, soul-race repairs and tail cuts where they happened."""

    def __init__(self, cfg: dict, seed: int):
        import copy

        self.cfg = copy.deepcopy(cfg)
        self.cfg.setdefault("sts", {})["free_kill"] = False
        self.seed = seed & _MASK64
        self.overrides: list[list[int]] = []
        self.base_id = None  # the snapshot base the mirror stands on (None: Neow), and its three texts
        self.base: tuple[str, str, str] | None = None
        self.reset()

    def reset(self) -> None:
        from sts_env._native import EnvEpisode

        self.ep = EnvEpisode(self.cfg, self.seed)
        if self.base is not None:
            self.ep.adopt(*self.base)  # the episode starts at the adopted state (`Shadow.rebuild_env`)
        # From the start, as the shadow's rebuilt env (`Shadow.rebuild_env`): a draw already made is
        # not redone, so new overrides mean a replay from the start (`sync`).
        self.ep.set_unseeded_overrides([(int(n), int(k)) for n, k in self.overrides])
        self.actions: list[int] = []
        self.resyncs: list[list] = []
        self.card_sets: list[list] = []
        self.cut_sets: list[list] = []

    def _resync(self, upto: list[list], cards: list[list], cuts: list[list] = ()) -> None:
        """The one place the shadow's RNG resyncs from the real game, its soul-race repairs
        (``cards``) and its fight ends' tail cuts (``cuts``: armed for the next action) are replayed,
        each after the action count it came at (the RNG ones first, then the cards', then the cuts',
        as `Shadow.sets`; the Courier's unseeded overrides apply from the start: `reset`)."""
        for r in upto[len(self.resyncs):]:
            if r[0] != len(self.actions):
                break
            self.ep.set_rng(r[1], int(r[2]), int(r[3]), int(r[4]))
            self.resyncs.append(r)
        for c in cards[len(self.card_sets):]:
            if c[0] != len(self.actions):
                break
            self.ep.set_card_cost(c[1], int(c[2]), int(c[3]), int(c[4]), bool(c[5]), bool(c[6]))
            self.card_sets.append(c)
        for c in cuts[len(self.cut_sets):]:
            if c[0] != len(self.actions):
                break
            self.ep.set_tail_cut(int(c[1]))
            self.cut_sets.append(c)

    def sync(self, snap: dict) -> None:
        """Brings the mirror to the snapshot's decision (another base: loaded, `snapshot`'s ``base``;
        new Courier overrides, or a resync, repair or
        tail cut that came at an action count the mirror is past: from the start);
        raises RuntimeError when a tail cut stays armed past its action, when the snapshot names a base
        whose texts the mirror was never sent, or when its streams, its
        Courier draws (count and overrides) or its
        observation then differ from the snapshot's (never expected: the mirror is the shadow's env
        replayed), after which the next job replays from the start."""
        base = snap.get("base")
        bid = None if not base else base.get("id")
        if bid != self.base_id:
            if base and "state" not in base:
                self.actions = [-1]
                raise RuntimeError(f"the mirror was never sent the texts of base {bid}")
            self.base_id, self.base = bid, None if not base else (base["state"], base["extras"], base["hints"])
            self.actions = [-1]  # from the new base's start
        actions, resyncs = snap["actions"], [list(r) for r in snap["resyncs"]]
        cards = [list(c) for c in snap.get("card_sets") or []]
        cuts = [list(c) for c in snap.get("cut_sets") or []]
        overrides = [list(o) for o in snap.get("overrides") or []]
        n = len(self.actions)
        if actions[:n] != self.actions or resyncs[: len(self.resyncs)] != self.resyncs or \
                any(r[0] < n for r in resyncs[len(self.resyncs):]) or overrides != self.overrides or \
                cards[: len(self.card_sets)] != self.card_sets or any(c[0] < n for c in cards[len(self.card_sets):]) or \
                cuts[: len(self.cut_sets)] != self.cut_sets or any(c[0] < n for c in cuts[len(self.cut_sets):]):
            self.overrides = overrides
            self.reset()
        self._resync(resyncs, cards, cuts)
        human = {int(j): (bool(u), x) for j, u, x in snap.get("human") or []}
        for a in actions[len(self.actions):]:
            if len(self.actions) in human:  # a human's move (`Shadow.step`): unmasked, or another copy's input
                self.ep.step(int(a), *human[len(self.actions)])
            else:
                self.ep.step(int(a))
            self.actions.append(int(a))
            if self.ep.tail_cut()["left"] is not None:
                # Never expected (`Shadow.rebuild_env` checks the same): a cut still armed would cut
                # the next fight end of every copy.
                self.actions = [-1]
                raise RuntimeError("the mirror's tail cut was not spent by its action")
            self._resync(resyncs, cards, cuts)
        got = {k: list(v) for k, v in self.ep.rng().items()}
        if got != {k: list(v) for k, v in snap["rng"].items()}:
            self.actions = [-1]  # replay from the start next time
            raise RuntimeError("the mirror's RNG streams differ from the shadow's")
        u = self.ep.unseeded()
        if "unseeded" in snap and (u["count"], [list(o) for o in u["overrides"]]) != (snap["unseeded"], overrides):
            self.actions = [-1]
            raise RuntimeError("the mirror's Courier draws differ from the shadow's")
        if "obs" in snap and obs_digest(self.ep.observation()) != snap["obs"]:
            self.actions = [-1]
            raise RuntimeError("the mirror's observation differs from the shadow's")
