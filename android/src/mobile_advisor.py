"""Phone-only adapters for the original greedy policy and win-probability display."""
import queue
import threading
import time
from functools import lru_cache

import numpy as np

from sts_bridge import advisor, mirror, net, recover, winif, wtrack


class EstimateCancelled(Exception):
    pass


class EmbeddingRows:
    """Keep small tables dense and expand long number ranges only when used."""

    BLOCK = 16

    def __init__(self, spec, arrays, width):
        ple = {key: arrays["encoder.tables.ple_" + key] for key in spec["ple"]}
        codes = {key: ple[key] @ arrays[name] for key, name in spec["code_param"].items()}
        parts = [np.zeros((1, width), dtype=np.float32)]
        self.lookup = np.zeros(spec["rows"], dtype=np.int32)
        blocks = {}
        offset = dense = 1
        for segment in spec["segments"]:
            param = arrays[segment["param"]]
            if segment["kind"] == "num":
                key = segment["cls"]
                left, right = (codes[key], param.T) if key in codes else (ple[key], param)
                size = len(left)
                if size >= 256:
                    for i in range(0, size, self.BLOCK):
                        start = offset + i
                        block = left[i:i + self.BLOCK]
                        blocks[start] = block, right
                        self.lookup[start:start + len(block)] = -start
                    offset += size
                    continue
                rows = left @ right
            elif segment["kind"] == "cat":
                rows = param
            elif segment["kind"] == "flag":
                rows = param[None]
            else:
                raise ValueError(segment["kind"])
            parts.append(rows)
            self.lookup[offset:offset + len(rows)] = np.arange(dense, dense + len(rows))
            offset += len(rows)
            dense += len(rows)
        if offset != spec["rows"]:
            raise ValueError("Embedding table size mismatch")
        self.table = np.concatenate(parts)

        # Keep matrix multiplication in blocks even for a single requested row.
        # The vector path has different float rounding near a policy tie.
        @lru_cache(maxsize=192)
        def expand(start):
            left, right = blocks[start]
            return left @ right

        self.expand = expand

    def __getitem__(self, indices):
        rows = np.asarray(indices)
        mapped = self.lookup[rows]
        sparse = mapped < 0
        if not sparse.any():
            return self.table[mapped]
        output = self.table[np.maximum(mapped, 0)]
        for key in np.unique(mapped[sparse]):
            start = -int(key)
            mask = mapped == key
            output[mask] = self.expand(start)[rows[mask] - start]
        return output


class WinWorker:
    """Reuse the three loaded networks. Only the worker owns its Rust episode."""

    def __init__(self, owner, shadow, track):
        self.owner = owner
        self.track = track
        self.goal = mirror.goal_of(shadow.stop, shadow.final_act)
        self.jobs = queue.Queue()
        self.generation = 0
        self.thread = threading.Thread(target=self.run, args=(shadow.cfg, shadow.seed_u64),
                                       name="win-if", daemon=True)
        self.thread.start()

    def submit(self, snapshot, actions, seeds):
        self.generation += 1
        self.jobs.put((self.generation, snapshot, actions, seeds))
        return self.generation

    def close(self):
        self.generation += 1
        self.jobs.put(None)
        self.thread.join(timeout=2)

    def current(self, generation):
        if self.generation != generation or self.owner.rec is None or self.owner.auto:
            return False
        try:
            return self.owner.control.read_text(encoding="ascii").startswith("paused-")
        except OSError:
            return False

    def run(self, cfg, seed):
        replay = None
        while True:
            job = self.jobs.get()
            if job is None:
                return
            generation, snapshot, actions, seeds = job
            try:
                if not self.current(generation):
                    continue
                if replay is None:
                    replay = mirror.Mirror(cfg, seed)
                replay.sync(snapshot)
                self.evaluate(replay.ep, generation, actions, seeds)
            except EstimateCancelled:
                continue
            except BaseException as exc:
                if not mirror.recoverable(exc):
                    raise
                replay = None
                self.owner.log(f"win-if: {type(exc).__name__}: {exc}")

    def evaluate(self, episode, generation, actions, seeds):
        # Compare all actions in the same worlds. Publish matching sets progressively
        # so a slow device can show the first estimates before finishing all eight.
        started = time.monotonic()
        rows = []

        def policy(obs, mask):
            if not self.current(generation):
                raise EstimateCancelled()
            return self.owner.net.greedy(obs, mask)

        for index, seed in enumerate(seeds):
            if not self.current(generation):
                return
            world = winif.World(episode, seed)
            for action in actions:
                if not self.current(generation):
                    return
                result = world.line(action, policy, self.track.net, self.track.vnet, self.goal)
                rows.append({"k": index, "a": action, **result})
            count = index + 1
            if count in (1, 2, 4, len(seeds)) and self.current(generation):
                self.owner._wins(generation, {
                    "wins": winif.summarize(actions, rows, count),
                    "seconds": round(time.monotonic() - started, 2),
                })


class PhoneAdvisor(advisor.Advisor):
    track = None
    control = None

    def _win_start(self, sh, rec):
        if self.win is None or self.win_off or self.track is None or not rec["options"] or not self.style["win"]:
            return
        if self.win_client is None:
            self.win_client = WinWorker(self, sh, self.track)
        super()._win_start(sh, rec)

    def _lines(self, rec):
        lines = super()._lines(rec)
        for option, line in zip(rec["options"], lines):
            # The same card can attack several enemies with identical names.
            parts = option["input"].split()
            if len(parts) == 3 and parts[0] in ("play", "potion") and parts[2][1:].isdigit():
                line[1][0] += f" #{int(parts[2][1:]) + 1}"
            if line[0][0] == "or ":
                line[0][0] = "或 "
            if len(line) > 2 and line[2][1] == "dim":
                line[2][1] = "adv"
            if line[-1][1] == "win":
                line[-1][0] = line[-1][0].replace("win ", "胜率 ")
        return lines


class PhoneRequests(recover.Requests):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, **kwargs)
        # The game remembers the last answered sequence even after a worker restart.
        self.seq = time.monotonic_ns() // 1000


def install(sender=None):
    if sender is not None:
        advisor.Sender = sender
    net.assemble_weight = EmbeddingRows
    advisor.STYLE.update(deck_title="牌组", log_title="房间日志", log_on_screens=True, log_lines=6)
    advisor.Advisor = PhoneAdvisor
    recover.Requests = PhoneRequests
    wtrack.LABEL = "胜率"
