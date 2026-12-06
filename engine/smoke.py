"""A smoke test of an installed engine wheel (``self-sts-engine``): imports ``sts_env``, steps a small ``VecEnv`` with
the first legal action of each decision and prints what it did; exit 0 when every step went through without an engine
error. .github/workflows/wheels.yml runs it on each built wheel; run it yourself with ``python engine/smoke.py``.

``--net models/pi3c10`` (with ``python/`` on the path) also runs ``sts_bridge.net``'s check of that network, which
replays recorded games through the engine and the network in numpy, and fails unless it passes (`sts_bridge.net.passed`);
the parts that failed are named: a recorded game not reproduced, a greedy action other than torch's, the mask, the
policy logits, the values."""

from __future__ import annotations

import argparse
import platform
import sys

import numpy as np

import sts_env


def smoke(n: int = 2, T: int = 2, steps: int = 200) -> int:
    env = sts_env.VecEnv(n, num_threads=1, seed=1)
    ring = env.alloc_ring(T)
    env.reset(0)
    dones = 0
    for t in range(steps):
        si, so = t % T, (t + 1) % T
        mask = ring["mask"][si]
        if not (mask != 0).any(axis=1).all():
            print(f"smoke: step {t}: a row with no legal action", file=sys.stderr)
            return 1
        env.step(np.argmax(mask != 0, axis=1).astype(np.int32), so)
        dones += int((np.asarray(ring["terminated"][so]) | np.asarray(ring["truncated"][so])).sum())
    print(f"smoke: sts_env from {sts_env.__file__} ({platform.system()} {platform.machine()}, Python "
          f"{platform.python_version()}): {n} envs x {steps} steps, {dones} episodes ended, "
          f"{env.engine_errors} engine errors")
    return 1 if env.engine_errors else 0


def _digest(steps: int = 60) -> str:
    """One run of seed 1 played by the first legal action: a digest of everything the env showed."""
    import hashlib

    env = sts_env.VecEnv(1, num_threads=1, seed=1)
    ring = env.alloc_ring(2)
    env.reset(0)
    h = hashlib.sha256()
    for t in range(steps):
        si, so = t % 2, (t + 1) % 2
        for name in sorted(ring):
            h.update(np.ascontiguousarray(ring[name][si]).tobytes())
        env.step(np.argmax(ring["mask"][si] != 0, axis=1).astype(np.int32), so)
    return h.hexdigest()


def rng_fix(expect: bool = False) -> int:
    """The RNG Fix mod's seeding (``./play --rng-fix``; crates/sts-engine/src/rng/fix.rs) in a release wheel: compiled
    in and off when the process starts; on, a run is another run; off again, the run it was. A build without the mode
    (the development checkout's) has nothing to check, and fails under ``expect`` (``--expect-rng-fix``: the wheels
    workflow, whose wheels must have it)."""
    native = sts_env._native
    if not getattr(native, "rng_fix_compiled", lambda: False)():
        print("smoke: no RNG Fix mode in this engine (a build without the Cargo feature rng-fix)"
              + (": FAILED, a release wheel must have it" if expect else ""), file=sys.stderr if expect else sys.stdout)
        return 1 if expect else 0
    if native.rng_fix():
        print("smoke: the RNG Fix mode is ON at the process's start", file=sys.stderr)
        return 1
    plain = _digest()
    native.set_rng_fix(True)
    try:
        fixed = _digest()
    finally:
        native.set_rng_fix(False)
    ok = fixed != plain and _digest() == plain and not native.rng_fix()
    print(f"smoke: the RNG Fix mode: off at the start, another run when on, the same run when off again: "
          f"{'passed' if ok else 'FAILED'}")
    return 0 if ok else 1


def net_check(path: str) -> int:
    from sts_bridge import net

    report = net.check_parity(net.Net.load(path), f"{path}/parity.npz")
    episodes = report["episodes"]
    ok = net.passed(report)
    parts = [name for name, good in (
        ("a recorded game not reproduced", all(e["reproduced"] for e in episodes.values())),
        ("greedy actions other than torch's", not report["greedy_mismatches"]),
        ("the mask", report["off_mask_ok"]),
        ("policy logits past the tolerance", report["worst_rel"] <= 1e-4),
    ) if not good]
    print(f"smoke: sts_bridge.net {path}: {report['n']} rows, {len(episodes)} games; worst relative error: logits "
          f"{report['worst_rel']:.2e}, values {report['value_worst_rel']:.2e}: "
          + ("passed" if ok else "FAILED" + (f" ({', '.join(parts)})" if parts else " (the values or critics)")))
    return 0 if ok else 1


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--net", action="append", default=[], help="also check this network export (repeatable)")
    ap.add_argument("--expect-rng-fix", action="store_true",
                    help="fail unless the engine has the RNG Fix mode compiled in (a release wheel has)")
    args = ap.parse_args(argv)
    rc = smoke()
    rc |= rng_fix(args.expect_rng_fix)
    for path in args.net:
        rc |= net_check(path)
    return rc


if __name__ == "__main__":
    sys.exit(main())
