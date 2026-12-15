"""Run Apotheosis v1.5.1 Lookahead on local ARM64 weights and the Rust pool."""
import json
import time
from collections import OrderedDict
from dataclasses import dataclass
from pathlib import Path

import numpy as np

import search_cpu
from sts_bridge.estimate import obs_digest, recoverable
from sts_bridge.search_torch import TorchPlayer
from sts_bridge.take import kill_for
from sts_env import VecEnv
from sts_train.search import Lookahead, parse_staged


class SearchInterrupted(BaseException):
    """User input invalidated a pending action. Bypass the upstream failure handler."""


class BudgetReached(BaseException):
    """An unfinished comparison must never replace the last complete one."""


class ShortlistLookahead(Lookahead):
    """Limit the root only. The policy sees the full hand and every legal action."""

    def improve(self, ring, slot, ml, v_root, skip=None):
        masked = ring["mask"].copy()
        allowed = masked[slot, 0]
        ranked = np.argsort(-np.asarray(ml[0]), kind="stable")
        allowed[ranked[self.candidates:]] = 0
        shortlist = ml.masked_fill(masked[slot] == 0, search_cpu.NEG)
        return super().improve(dict(ring, mask=masked), slot, shortlist, v_root, skip)


def settings(meta):
    # The NPZ export carries training settings and some non-search metadata.
    config = dict(meta["search"])
    for key in ("searched_in_training", "free_kill_penalty", "combat_turn_cost",
                "combat_k_flip", "hp_scale", "heart"):
        config.pop(key, None)
    config.update(json.loads(Path(__file__).with_name("recipe_full.json").read_text()))
    config["macro_staged"] = parse_staged(config["macro_staged"])
    config.update(amp_leaf=False, dedup=0, combat_charges="")
    return config


class BatchNet:
    """Reuse exact network inputs across passes, never simulator states or actions."""
    stacks = "shared"

    def __init__(self, net, policy, tick):
        self.net = net
        self.policy = policy
        self.tick = tick
        self.tables = list(dict.fromkeys([*net.tables, "mask"]))
        self.w_tower = net.w_tower
        self.cache = OrderedDict()
        self.capacity = 2048 if policy else 256

    def __call__(self, obs, stack=None):
        columns = [np.asarray(obs[name]) for name in self.tables]
        size = len(columns[0])
        values = np.empty(size, dtype=np.float32)
        if self.policy:
            logits = np.empty((size, self.net.actions), dtype=np.float32)
        for i in range(size):
            key = (stack, *(col[i].tobytes() for col in columns))
            result = self.cache.get(key)
            self.tick(result is None)
            if result is None:
                row = {name: col[i:i+1] for name, col in zip(self.tables, columns)}
                result = self.net.forward(row, row["mask"][0], stack=stack if self.policy else "macro")
                if len(self.cache) >= self.capacity:
                    self.cache.popitem(last=False)
                self.cache[key] = result
            else:
                self.cache.move_to_end(key)
            if self.policy:
                logits[i] = result[0]
            values[i] = result[1]
        if self.policy:
            return search_cpu.from_numpy(logits), search_cpu.from_numpy(values)
        return search_cpu.from_numpy(values)


class MobileSearch(TorchPlayer):
    """Share the stock player's decision, reseed, failure and diagnostics logic."""

    def __init__(self, cfg, policy, wnet, vnet, log=print, progress=None, balanced=False):
        self.log = log
        self.progress = progress
        self.seed = 0
        self.device = "cpu"
        self._torch = search_cpu
        self.trace = None
        self.procs = 0
        self.pool = None
        self.records = []
        self.failures = []
        self.last = None
        self.agent = BatchNet(policy, True, self.tick)
        win = BatchNet(wnet, False, self.tick)
        value = BatchNet(vnet, False, self.tick)
        self.balanced = balanced
        self.deadline = None
        self.tables = policy.tables
        self.names = self.agent.tables
        self.kw = settings(policy.cfg)
        self.kinds_spec = self.kw["kinds"]
        self.params = dict(self.kw, macro_w_net=win, combat_w_net=win, combat_v_net=value)
        self.env = VecEnv(1, 1, 0, cfg)
        self.schema = self.env.schema()
        self.ring = self.env.alloc_ring(2)
        self.env.reset(0)
        self.levels = {}
        self.la = self.level(0)
        self.obs_names = [name for name in self.schema.obs_tables if name in self.ring]
        self.kind_names = list(self.schema.enums["decision_kind"])
        self.col_kind = self.schema.col("scalars", "decision_kind")

    def level(self, index):
        if index in self.levels:
            return self.levels[index]
        params = self.params.copy()
        factory = Lookahead
        if self.balanced:
            factory = ShortlistLookahead
            # Each pass compares all candidates in common random worlds. Put less
            # weight on very small samples than on the full recipe's estimates.
            candidates, worlds, turns, beta = self.PASSES[index]
            params.update(combat_k=worlds, macro_k=worlds, horizon_turns=turns,
                          combat_hard=f"k={worlds},turns={turns},plies=64",
                          macro_staged=None, beta=beta, macro_beta=beta)
        la = factory(self.env, self.agent, self.tables, self.device, pin=False, **params)
        if self.balanced:
            la.candidates = candidates
        self.levels[index] = la
        return la

    # Ordered by cost: candidate actions, worlds, combat turns, search score weight.
    PASSES = ((2, 1, 1, 80), (3, 3, 1, 160), (4, 4, 2, 240), (8, 12, 2, 320))

    def tick(self, computed):
        now = time.monotonic()
        if self.deadline is not None and now >= self.deadline:
            raise BudgetReached()
        self.rows += 1
        self.evaluations += int(computed)
        if self.progress and now >= self.next_report:
            self.progress(self.rows, self.evaluations)
            self.next_report = now + 0.25

    def root(self, episode, obs, decision):
        self.rows = self.evaluations = 0
        self.next_report = 0
        if not self.balanced:
            return super().root(episode, obs, decision)
        started = time.monotonic()
        self.la = self.level(0)
        scalars = obs["scalars"]
        in_fight = scalars[0, self.la.col_turn] > 0
        hard = in_fight and self.la.hard_rows(scalars)[0]
        self.budget = (1.8 if hard else 1.0) if in_fight else 2.4
        self.completed = 0
        self.timed_out = False
        legal = np.flatnonzero(obs["mask"])
        if len(legal) == 1:
            logits = np.full(self.agent.net.actions, search_cpu.NEG, dtype=np.float32)
            logits[legal[0]] = 0
        else:
            # The normal root pass below reuses this evaluation via BatchNet.
            batch = dict(obs, mask=obs["mask"].reshape(1, -1))
            logits = self.agent(batch)[0][0].numpy()
        policy = int(logits.argmax())
        best = dict(action=policy, policy_action=policy, ml=logits, score=logits,
                    searched=False, stats={})
        if len(legal) == 1:
            return best
        gap = float(logits[policy] - np.partition(logits[legal], -2)[-2])
        if gap >= 4.0 and not hard:
            return best
        self.deadline = started + self.budget
        try:
            for index in range(len(self.PASSES)):
                before = time.monotonic()
                if before >= self.deadline:
                    self.timed_out = True
                    break
                self.la = self.level(index)
                try:
                    result = super().root(episode, obs, decision)
                except BudgetReached:
                    # Discard this wave's partial pool and bookkeeping. Earlier
                    # scores are complete and independent of this Lookahead.
                    self._clear()
                    del self.levels[index]
                    self.timed_out = True
                    break
                stats = result["stats"]
                if not result["searched"] or stats.get("errors") or stats.get("undeterminized"):
                    break
                best = result
                self.completed = index + 1
                elapsed = time.monotonic() - before
                if self.deadline - time.monotonic() < 1.6 * elapsed:
                    break
            return best
        finally:
            self.deadline = None

    def summary(self):
        return dict(super().summary(), backend="numpy-android")

    def report(self, sh):
        legal = np.flatnonzero(sh.mask())
        if self.balanced:
            return dict(d=len(sh.actions), kind=sh.replica.kind, action=self.last["action"],
                        policy=self.last["policy_action"], searched=self.last["searched"],
                        passes=self.completed, timeout=self.timed_out, budget=self.budget,
                        evaluations=self.evaluations, ms=round(self.records[-1]["seconds"] * 1000, 2))
        q, _ = self.la.q_legal()
        fields = ("children", "macro/lines", "staged/sent", "staged/screen_lines",
                  "staged/confirm_lines", "staged/confirmed", "staged/stay_led",
                  "staged/stay_noled", "staged/bad", "errors", "undeterminized")
        stats = self.last["stats"]
        return dict(d=len(sh.actions), kind=sh.replica.kind, action=self.last["action"],
                    policy=self.last["policy_action"], searched=self.last["searched"],
                    legal=legal.tolist(), q=q[0].numpy()[legal].tolist(),
                    score=self.last["score"][legal].tolist(), rows=self.rows,
                    evaluations=self.evaluations, ms=round(self.records[-1]["seconds"] * 1000, 2),
                    stats={name: int(stats[name]) for name in fields if stats.get(name)})


@dataclass
class PendingSearch:
    """One uncommitted result, valid only for the submitted play's next decision."""
    played: int
    result: dict
    record: dict
    state: tuple
    token: str
    started: float
    finished: float
    received: float | None = None


def decision_state(sh):
    # A repair can leave the policy inputs identical but change the simulator.
    return (sh.env, len(sh.actions), sh.rebuilds, len(sh.adoptions), len(sh.rng_sets),
            len(sh.card_sets), len(sh.cut_sets), obs_digest(sh.observation()))


class PhonePlayer:
    """Use the advisor's three networks. Commands and results stay in the Android app."""

    def __init__(self, root, policy, track, link):
        self.control = Path(root) / "search-mode"
        self.policy = policy
        self.track = track
        self.link = link
        self.engine = None
        self.records = []

    def check_mode(self, rows, computed):
        if self.control.read_text() != self.token:
            raise SearchInterrupted()
        if time.monotonic() >= self.next_log:
            self.link.log(f"{self.mode.title()} search: {rows} rows, {computed} evaluations")
            self.next_log = time.monotonic() + 30

    def __call__(self, sh):
        from sts_bridge.search_torch import SearchFailed
        self.token = self.control.read_text()
        self.mode = self.token.partition(" ")[0]
        if self.mode == "paused":
            raise SearchInterrupted()
        if self.mode == "greedy":
            self.close()
            chosen = self.policy.greedy(sh.observation(), sh.mask())
            if self.control.read_text() != self.token:
                raise SearchInterrupted()
            return chosen
        if self.mode not in ("balanced", "full") or self.track is None or self.track.vnet is None:
            raise SearchFailed("Search requires policy, W and V", len(sh.actions),
                               sh.replica.kind, "Invalid mode or missing models", "")
        played = self._search(sh)
        self._record(sh, played)
        return played

    def _search(self, sh):
        balanced = self.mode == "balanced"
        self.link.send('@hud {"searching":true}')
        try:
            if self.engine is not None and self.engine.balanced != balanced:
                self.close()
            if self.engine is None:
                self.engine = MobileSearch(sh.cfg, self.policy, self.track.net, self.track.vnet,
                                           self.link.log, self.check_mode, balanced=balanced)
            self.next_log = time.monotonic() + 10
            chosen = self.engine(sh)
            kill = kill_for(sh.env, sh.observation(), sh.mask(), chosen,
                            lambda obs, mask: self.engine.last["ml"])
            played = chosen if kill is None else int(kill)
            self.check_mode(self.engine.rows, self.engine.evaluations)
            return played
        except SearchInterrupted:
            # An interrupted wave owns simulator slots and partially filled tables.
            self.close()
            self.link.log("Search cancelled by touch")
            raise
        finally:
            self.link.send('@hud {"searching":false}')

    def _record(self, sh, played, **timing):
        report = self.engine.report(sh)
        report.update(seed=sh.seed, played=played, **timing)
        self.link.log(self.mode.title() + " decision " + json.dumps(report, separators=(",", ":")))
        self.records.append(self.engine.records[-1])

    def _same_turn(self, sh, before):
        if self.engine is None or not self.engine.balanced or sh.done:
            return False
        scalars = sh.observation()["scalars"][0]
        engine = self.engine
        if engine.kind_names[int(scalars[engine.col_kind])] != "COMBAT_TURN":
            return False
        # Skip draws, card generation, random effects and forced follow-ups.
        player = before["player"]
        expected = {"turn": before["am"]["turn"], "floor": before["run"]["floor"],
                    "hand_size": len(player["hand"]) - 1, "draw_size": len(player["draw"])}
        if any(scalars[engine.schema.col("scalars", key)] != value for key, value in expected.items()):
            return False
        if np.count_nonzero(sh.mask()) < 2 or self.control.read_text() != self.token:
            return False
        return all(list(v) == before["rng"][k] for k, v in sh.env_rng().items())

    def prepare(self, sh, before):
        """The Java game animates independently. Only the link reader runs concurrently here."""
        try:
            if not self._same_turn(sh, before):
                return None
            state = decision_state(sh)
            previous = self.engine.last
            started = time.monotonic()
            played = self._search(sh)
            finished = time.monotonic()
            # Keep both the HUD history and the bridge's action log at the last confirmed play.
            result, self.engine.last = self.engine.last, previous
            return PendingSearch(played, result, self.engine.records.pop(), state, self.token,
                                 started, finished)
        except SearchInterrupted:
            self.link.log("Ahead discarded: control changed during calculation")
        except BaseException as exc:
            if not recoverable(exc):
                raise
            self.discard("calculation failed: " + repr(exc))
        return None

    def valid(self, sh, pending):
        return (self.control.read_text() == pending.token and sh.replica.kind == "COMBAT_TURN"
                and not sh.done and decision_state(sh) == pending.state
                and 0 <= pending.played < len(sh.mask()) and bool(sh.mask()[pending.played]))

    def commit(self, sh, pending):
        self.engine.last = pending.result
        self.engine.records.append(pending.record)
        timing = dict(ahead_ms=round(1000 * (pending.finished - pending.started), 2))
        if pending.received is not None:
            # Link stamps receipt on its reader thread, before the solver dequeues the frame.
            end = min(pending.finished, pending.received)
            timing["overlap_ms"] = round(1000 * max(0, end - pending.started), 2)
        self._record(sh, pending.played, **timing)

    def discard(self, reason):
        # Drop even memoized evaluations from a rejected branch of the time-limited search.
        self.close()
        self.link.log("Ahead discarded: " + reason)

    def hud(self):
        return self.engine.hud() if self.engine else {}

    def summary(self):
        return {"backend": "numpy-android", "decisions": len(self.records),
                "searched": sum(r["searched"] for r in self.records)}

    def close(self):
        if self.engine is not None:
            self.engine.close()
            self.engine = None
