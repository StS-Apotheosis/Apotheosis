"""Deadline-limited mobile search over the upstream simulator's Lookahead."""

import json
import time
from collections import OrderedDict
from pathlib import Path

import numpy as np

import search_cpu
from sts_bridge.mirror import obs_digest, recoverable
from sts_bridge.net import greedy_action
from sts_bridge.recover import decision_index
from sts_bridge.search_torch import reseed
from sts_bridge.shadow import lines_config
from sts_env import VecEnv
from sts_env.layout import free_kill_mask
from sts_train.rewards import free_kill_misses
from sts_train.search import COMBAT_NO_V_PLIES, COMBAT_NO_V_TURNS, Lookahead


class ControlChanged(BaseException):
    """A touch changed who plays or which mode owns the current decision."""


class BudgetReached(BaseException):
    """A partial comparison cannot replace a completed pass."""


class BatchNet:
    """Evaluate NPZ exports on the simulator's rows with bounded memoization."""

    stacks = "shared"

    def __init__(self, net, policy, checkpoint):
        self.net, self.policy, self.checkpoint = net, policy, checkpoint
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
            self.checkpoint()
            key = (stack, *(column[i].tobytes() for column in columns))
            result = self.cache.get(key)
            if result is None:
                row = {name: column[i:i + 1] for name, column in zip(self.tables, columns)}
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


class BalancedSearch:
    # Candidate actions, shared worlds, combat turns, weight of the simulation score.
    PASSES = ((2, 1, 1, 80), (3, 3, 1, 160), (4, 4, 2, 240), (8, 12, 2, 320))

    def __init__(self, cfg, policy, track):
        self.check_control = None
        self.deadline = None
        self.next_check = 0.0
        self.env = VecEnv(1, 1, 0, lines_config(cfg))
        self.schema = self.env.schema()
        self.ring = self.env.alloc_ring(2)
        self.env.reset(0)
        self.obs_names = [name for name in self.schema.obs_tables if name in self.ring]
        self.col_turn = self.schema.col("scalars", "turn")
        self.col_kind = self.schema.col("scalars", "decision_kind")
        self.combat_turn = list(self.schema.enums["decision_kind"]).index("COMBAT_TURN")
        self.policy = policy
        self.agent = BatchNet(policy, True, self.checkpoint)
        win = BatchNet(track.net, False, self.checkpoint)
        value = BatchNet(track.vnet, False, self.checkpoint) if track.vnet is not None else None
        self.settings = dict(policy.cfg["search"])
        for key in ("searched_in_training", "free_kill_penalty", "combat_turn_cost", "combat_k_flip", "hp_scale"):
            self.settings.pop(key, None)
        self.settings.update(kinds="all,-MATCH_GAME", amp_leaf=False, dedup=0, combat_exit="w",
                             combat_charges="", combat_w_net=win, combat_v_net=value, combat_rerolls=0,
                             macro_leaf="fight_end", macro_rollout_rooms="all", macro_waypoint=False,
                             macro_one_room=True, macro_one_world=True, macro_w_net=win,
                             macro_w_net_pass="call", macro_one_pass=True, macro_act_temp=1.0)
        self.levels = {}

    def level(self, index):
        if index not in self.levels:
            _, worlds, turns, beta = self.PASSES[index]
            plies, hard_plies = 400, 64
            if self.settings["combat_v_net"] is None:
                # The Silent's W is trained at map selections. Play to a fight's
                # end instead of rating an in-combat position with that network.
                turns, plies, hard_plies = COMBAT_NO_V_TURNS, COMBAT_NO_V_PLIES, COMBAT_NO_V_PLIES
            settings = dict(self.settings, combat_k=worlds, macro_k=worlds, horizon_turns=turns,
                            max_plies=plies, combat_hard=f"k={worlds},turns={turns},plies={hard_plies}",
                            beta=beta, macro_beta=beta)
            self.levels[index] = Lookahead(self.env, self.agent, self.policy.tables, "cpu", **settings)
        return self.levels[index]

    def checkpoint(self):
        now = time.monotonic()
        if self.deadline is not None and now >= self.deadline:
            raise BudgetReached()
        if now >= self.next_check:
            self.check_control()
            self.next_check = now + 0.015

    def decide(self, sh, check_control):
        started = time.monotonic()
        self.check_control = check_control
        self.next_check = 0.0
        obs, mask = sh.observation(), sh.mask()
        legal = np.flatnonzero(mask)
        if len(legal) == 1:
            return {"action": int(legal[0]), "policy": int(legal[0]), "passes": 0, "budget": 0}
        self.checkpoint()
        logits = self.policy.logits(obs, mask)
        policy = greedy_action(logits)
        ranked = legal[np.argsort(-logits[legal], kind="stable")]
        sc = obs["scalars"]
        in_fight = sc[0, self.col_turn] > 0
        hard = bool(in_fight and self.level(0).hard_rows(sc)[0])
        budget = (1.8 if hard else 1.0) if in_fight else 2.4
        result = {"action": policy, "policy": policy, "passes": 0, "budget": budget}
        if logits[ranked[0]] - logits[ranked[1]] >= 4.0 and not hard:
            return result

        self.deadline = started + budget
        index = 0
        try:
            for name in self.obs_names:
                self.ring[name][0, 0] = np.asarray(obs[name]).reshape(self.ring[name][0, 0].shape)
            self.ring["mask"][0, 0] = mask
            self.env.load_episode(0, sh.env)
            self.ring["terminated"][0, 0] = self.ring["truncated"][0, 0] = 0
            for index, (candidates, _, _, _) in enumerate(self.PASSES):
                before = time.monotonic()
                self.checkpoint()
                lookahead = self.level(index)
                lookahead.reset(self.ring["monsters"][0])
                reseed(lookahead, 0, decision_index(sh))
                shortlist = ranked[:candidates]
                self.ring["mask"][0, 0].fill(0)
                self.ring["mask"][0, 0, shortlist] = 1
                root = {name: search_cpu.from_numpy(self.ring[name][0]) for name in self.agent.tables}
                root["mask"] = search_cpu.from_numpy(mask.reshape(1, -1))
                _, value = self.agent(root)
                ml = search_cpu.masked_logits(search_cpu.from_numpy(logits[None]), self.ring["mask"][0])
                lookahead.improve(self.ring, 0, ml, value)
                self.checkpoint()
                stats = lookahead.last or {}
                q, compared = lookahead.q_legal()
                if any(stats.get(key) for key in ("errors", "undeterminized", "macro/undeterminized")):
                    break
                if not np.asarray(compared)[0, shortlist].all():
                    break
                if not np.isfinite(np.asarray(q)[0, shortlist]).all():
                    break
                action = int(np.asarray(lookahead.last_act_score)[0].argmax())
                if not mask[action] or action not in shortlist:
                    raise RuntimeError("Lookahead selected an action outside its shortlist")
                result.update(action=action, passes=index + 1)
                if self.deadline - time.monotonic() < 1.6 * (time.monotonic() - before):
                    break
        except BudgetReached:
            self.env.pool_clear()
            self.levels.pop(index, None)
            result["timeout"] = True
        finally:
            self.deadline = None
        return result

    def close(self):
        self.env.pool_clear()

    def guaranteed_kill(self, sh, action):
        obs, mask = sh.observation(), sh.mask()
        if obs["scalars"][0, self.col_kind] != self.combat_turn:
            return action
        words = np.asarray(sh.env.copy().free_kill()["words"], dtype=np.int64)
        if not free_kill_misses(words, np.int64(action)):
            return action
        legal_kills = free_kill_mask(words[:3]) & (mask != 0)
        if not legal_kills.any():
            return action
        return greedy_action(np.where(legal_kills, self.policy.logits(obs, mask), search_cpu.NEG))


def decision_state(sh):
    return (sh.env, len(sh.actions), sh.rebuilds, len(sh.adoptions), len(sh.rng_sets),
            len(sh.card_sets), len(sh.cut_sets), obs_digest(sh.observation()),
            sh.mask().tobytes(), tuple((name, tuple(state)) for name, state in sh.env_rng().items()))


class MobilePlayer:
    def __init__(self, root, policy, track, link):
        self.control = Path(root) / "search-mode"
        self.policy, self.track, self.link = policy, track, link
        self.engine = None
        self.pending = None
        self.token = None
        self.records = []
        self.kill_check = True

    def begin(self):
        self.token = self.control.read_text(encoding="ascii").strip().split()
        if len(self.token) != 2 or self.token[0] not in ("balanced", "greedy"):
            raise ControlChanged()

    def verify(self):
        if self.control.read_text(encoding="ascii").strip().split() != self.token:
            raise ControlChanged()

    def wire(self, command):
        return f"@move {self.token[1]} {command}"

    def __call__(self, sh):
        self.verify()
        mode = self.token[0]
        pending, self.pending = self.pending, None
        ahead = pending is not None and pending[0] == self.token and pending[1] == decision_state(sh)
        if pending is not None and not ahead:
            self.discard("control or state changed")
        started = time.monotonic()
        if mode == "greedy" or self.track is None:
            action = self.policy.greedy(sh.observation(), sh.mask())
            result = {"action": action, "policy": action, "passes": 0}
        else:
            result = pending[2] if ahead else self.search(sh)
        self.verify()
        action = result["action"]
        if not sh.mask()[action]:
            raise RuntimeError("Mobile player selected an illegal action")
        self.records.append(dict(result, kind=sh.replica.kind, searched=result["passes"] > 0,
                                 ahead=ahead, changed=action != result["policy"],
                                 seconds=time.monotonic() - started))
        if mode == "balanced":
            self.link.log("Balanced decision " + json.dumps(self.records[-1], separators=(",", ":")))
        return action

    def search(self, sh):
        revision = self.token[1]
        self.link.send(f'@hud {{"searching":true,"revision":"{revision}"}}')
        try:
            if self.engine is None:
                self.engine = BalancedSearch(sh.cfg, self.policy, self.track)
            started = time.monotonic()
            result = self.engine.decide(sh, self.verify)
            if self.kill_check:
                try:
                    action = self.engine.guaranteed_kill(sh, result["action"])
                    if action != result["action"]:
                        result.update(action=action, guaranteed_kill=True)
                except BaseException as exc:
                    if not recoverable(exc):
                        raise
                    self.kill_check = False
                    self.link.log(f"Guaranteed kill check disabled: {exc!r}")
            self.verify()
            return dict(result, calc_seconds=round(time.monotonic() - started, 4))
        except BaseException:
            self.close()
            raise
        finally:
            self.link.send(f'@hud {{"searching":false,"revision":"{revision}"}}')

    def prepare(self, sh, before):
        if self.token[0] != "balanced" or self.track is None or sh.done or sh.ruled() is not None:
            return
        if self.engine is None:
            return
        sc = sh.observation()["scalars"][0]
        if sc[self.engine.col_kind] != self.engine.combat_turn or np.count_nonzero(sh.mask()) < 2:
            return
        player = before["player"]
        expected = {"turn": before["am"]["turn"], "floor": before["run"]["floor"],
                    "hand_size": len(player["hand"]) - 1, "draw_size": len(player["draw"])}
        if any(sc[self.engine.schema.col("scalars", name)] != value for name, value in expected.items()):
            return
        if any(list(state) != before["rng"][name] for name, state in sh.env_rng().items()):
            return
        try:
            self.verify()
            mark = decision_state(sh)
            result = self.search(sh)
            self.pending = (self.token, mark, result)
        except ControlChanged:
            self.discard("control changed during calculation")
        except BaseException as exc:
            if not recoverable(exc):
                raise
            self.discard(f"calculation failed: {exc!r}")

    def discard(self, reason):
        self.close()
        self.link.log("Ahead discarded: " + reason)

    def summary(self):
        return {"backend": "numpy-android", "decisions": len(self.records),
                "searched": sum(row["searched"] for row in self.records),
                "ahead": sum(row["ahead"] for row in self.records)}

    def close(self):
        self.pending = None
        if self.engine is not None:
            self.engine.close()
            self.engine = None
