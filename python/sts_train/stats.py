"""Small statistics for evaluation (numpy and the standard library only; runs on the Mac).

- ``wilson(k, n)``: the Wilson score interval of a binomial proportion (win rates);
- ``mcnemar(b, c)``: McNemar's test on paired outcomes (two policies on the same seeds): ``b``
  seeds only the first policy won, ``c`` only the second. Exact (two-sided binomial) up to
  ``b + c = 50``, the continuity-corrected chi-square above;
- ``mcnemar_paired(x, y)``: the same from two boolean arrays aligned by seed.
"""

from __future__ import annotations

import math

import numpy as np

Z95 = 1.959963984540054  # the 97.5% normal quantile


def wilson(k: int, n: int, z: float = Z95) -> tuple[float, float]:
    """Wilson score interval for ``k`` successes in ``n`` trials (``(0, 1)`` when ``n == 0``)."""
    if n <= 0:
        return (0.0, 1.0)
    if not 0 <= k <= n:
        raise ValueError(f"need 0 <= k <= n (k={k}, n={n})")
    p = k / n
    z2 = z * z
    denom = 1.0 + z2 / n
    centre = (p + z2 / (2 * n)) / denom
    half = z * math.sqrt(p * (1 - p) / n + z2 / (4 * n * n)) / denom
    return (max(0.0, centre - half), min(1.0, centre + half))


def mcnemar(b: int, c: int, exact_below: int = 50) -> float:
    """Two-sided p-value of McNemar's test for ``b`` and ``c`` discordant pairs."""
    if b < 0 or c < 0:
        raise ValueError("counts must be non-negative")
    n = b + c
    if n == 0:
        return 1.0
    if n <= exact_below:
        k = min(b, c)
        tail = sum(math.comb(n, i) for i in range(k + 1)) / 2.0**n
        return min(1.0, 2.0 * tail)
    chi2 = (abs(b - c) - 1.0) ** 2 / n
    return math.erfc(math.sqrt(chi2 / 2.0))


def mcnemar_paired(x: np.ndarray, y: np.ndarray, exact_below: int = 50) -> tuple[int, int, float]:
    """``(b, c, p)`` for paired boolean outcomes ``x`` and ``y`` (the same seeds, same order)."""
    x = np.asarray(x, dtype=bool)
    y = np.asarray(y, dtype=bool)
    if x.shape != y.shape:
        raise ValueError("x and y must be aligned")
    b = int((x & ~y).sum())
    c = int((~x & y).sum())
    return b, c, mcnemar(b, c, exact_below)


def intervals_disjoint(a: tuple[float, float], b: tuple[float, float]) -> bool:
    """Whether two intervals do not overlap (M1 SRV acceptance: non-overlapping Wilson 95%)."""
    return a[1] < b[0] or b[1] < a[0]
