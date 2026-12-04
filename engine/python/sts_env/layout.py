"""The fixed flat action layout (DESIGN §7.2), mirrored from Rust and checked against the native
``action_layout()`` by the tests.

======  ==============  =====================================  =============
Index   Verb            src (table, row)                       tgt_row
======  ==============  =====================================  =============
0       END_TURN        -                                      -
1..70   PLAY            cards, hand row h: ``1 + 7h + (t+1)``  none or 0..5
71..105 USE_POTION      potions, slot s: ``71 + 7s + (t+1)``   none or 0..5
106..110 DISCARD_POTION potions, slot 0..4                     -
111..206 SELECT_CARD    cards, row 0..95                       -
207..238 CHOOSE_OPTION  options, row 0..31                     -
239     CONFIRM         -                                      -
240     SKIP            -                                      -
241..255 reserved
======  ==============  =====================================  =============
"""

from __future__ import annotations

import numpy as np

ACTION_COUNT = 256
LAYOUT_VERSION = 1
MAX_HAND = 10
MAX_MONSTERS = 6
MAX_POTIONS = 5
CARD_ROWS = 96
OPTION_ROWS = 32
TARGETS_PER_SOURCE = 1 + MAX_MONSTERS

END_TURN = 0
PLAY_BASE = 1
USE_POTION_BASE = 71
DISCARD_POTION_BASE = 106
SELECT_CARD_BASE = 111
CHOOSE_OPTION_BASE = 207
CONFIRM = 239
SKIP = 240
RESERVED_BASE = 241

VERBS = (
    "END_TURN",
    "PLAY",
    "USE_POTION",
    "DISCARD_POTION",
    "SELECT_CARD",
    "CHOOSE_OPTION",
    "CONFIRM",
    "SKIP",
    "RESERVED",
)
SRC_TABLES = ("", "cards", "potions", "options")


def _t(target: int | None) -> int:
    if target is None:
        return 0
    if not 0 <= target < MAX_MONSTERS:
        raise ValueError(f"target row {target} out of range")
    return target + 1


def play(hand: int, target: int | None = None) -> int:
    if not 0 <= hand < MAX_HAND:
        raise ValueError(f"hand row {hand} out of range")
    return PLAY_BASE + TARGETS_PER_SOURCE * hand + _t(target)


def use_potion(slot: int, target: int | None = None) -> int:
    if not 0 <= slot < MAX_POTIONS:
        raise ValueError(f"potion slot {slot} out of range")
    return USE_POTION_BASE + TARGETS_PER_SOURCE * slot + _t(target)


def discard_potion(slot: int) -> int:
    if not 0 <= slot < MAX_POTIONS:
        raise ValueError(f"potion slot {slot} out of range")
    return DISCARD_POTION_BASE + slot


def select_card(row: int) -> int:
    if not 0 <= row < CARD_ROWS:
        raise ValueError(f"card row {row} out of range")
    return SELECT_CARD_BASE + row


def choose_option(row: int) -> int:
    if not 0 <= row < OPTION_ROWS:
        raise ValueError(f"option row {row} out of range")
    return CHOOSE_OPTION_BASE + row


def build_layout() -> dict[str, np.ndarray]:
    """The layout metadata computed in Python (must equal the native ``action_layout()``)."""
    verb = np.full(ACTION_COUNT, VERBS.index("RESERVED"), dtype=np.uint8)
    src_table = np.zeros(ACTION_COUNT, dtype=np.uint8)
    src_row = np.full(ACTION_COUNT, -1, dtype=np.int16)
    tgt_row = np.full(ACTION_COUNT, -1, dtype=np.int16)

    def put(a: int, v: str, table: str = "", row: int = -1, tgt: int = -1) -> None:
        verb[a] = VERBS.index(v)
        src_table[a] = SRC_TABLES.index(table)
        src_row[a] = row
        tgt_row[a] = tgt

    put(END_TURN, "END_TURN")
    for h in range(MAX_HAND):
        put(play(h), "PLAY", "cards", h)
        for t in range(MAX_MONSTERS):
            put(play(h, t), "PLAY", "cards", h, t)
    for s in range(MAX_POTIONS):
        put(use_potion(s), "USE_POTION", "potions", s)
        for t in range(MAX_MONSTERS):
            put(use_potion(s, t), "USE_POTION", "potions", s, t)
        put(discard_potion(s), "DISCARD_POTION", "potions", s)
    for r in range(CARD_ROWS):
        put(select_card(r), "SELECT_CARD", "cards", r)
    for r in range(OPTION_ROWS):
        put(choose_option(r), "CHOOSE_OPTION", "options", r)
    put(CONFIRM, "CONFIRM")
    put(SKIP, "SKIP")
    return {"verb": verb, "src_table": src_table, "src_row": src_row, "tgt_row": tgt_row}


CANDIDATE_DTYPE = np.dtype(
    [("index", np.int16), ("verb", np.uint8), ("src_table", np.uint8), ("src_row", np.int16), ("tgt_row", np.int16)]
)


def candidates(mask: np.ndarray, layout: dict[str, np.ndarray]) -> np.ndarray:
    """The typed candidate list of one mask (``[256]``): ``mask.nonzero()`` joined with the static
    per-slot metadata, as a structured array with ``CANDIDATE_DTYPE``."""
    idx = np.flatnonzero(mask)
    out = np.empty(len(idx), dtype=CANDIDATE_DTYPE)
    out["index"] = idx
    for k in ("verb", "src_table", "src_row", "tgt_row"):
        out[k] = layout[k][idx]
    return out


# The free-kill export (schema 1.17, ``sts.free_kill``; notes/design.md "The free-kill rule"):
# ``scalars`` 53-55 pack the set over the PLAY slots, 56 holds the flags.
FREE_KILL_WORD_BITS = 28
FREE_KILL_END_TURN_EXEMPT = 1  # free_kill_flags bit 0
FREE_KILL_RULE_OFF = 2  # free_kill_flags bit 1


def free_kill_mask(plays: np.ndarray) -> np.ndarray:
    """The free-kill set as a boolean mask over the action slots, ``(..., ACTION_COUNT)``, from the
    packed words ``plays`` (``(..., 3)``: ``scalars[..., 53:56]``, ``free_kill_plays_0..2``). PLAY
    slot ``s`` is bit ``(s - 1) % 28`` of word ``(s - 1) // 28``; every other slot is False."""
    plays = np.asarray(plays, dtype=np.int64)
    k = np.arange(USE_POTION_BASE - PLAY_BASE)
    bits = (plays[..., k // FREE_KILL_WORD_BITS] >> (k % FREE_KILL_WORD_BITS)) & 1
    out = np.zeros(plays.shape[:-1] + (ACTION_COUNT,), dtype=bool)
    out[..., PLAY_BASE:USE_POTION_BASE] = bits.astype(bool)
    return out


# The search's free-kill probe (track FK-3b; ``VecEnv.pool_free_kill``): its flags word (bit 1 is
# ``FREE_KILL_RULE_OFF`` as above; bit 0 is never set).
PROBE_AT_TURN = 4  # the decision is a COMBAT_TURN
PROBE_RAN = 8  # the prefilter let the detector run: the words are the set
PROBE_FIRST_FREE = 16  # the policy's own play is free: the words hold it alone
PROBE_AUDIT = 32  # audit: the words are the full detector's set whatever the prefilter said
PROBE_MISMATCH = 64  # audit: the probe disagreed with the full detector (a check: never)
