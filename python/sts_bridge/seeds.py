"""SeedHelper's seed strings (com/megacrit/cardcrawl/helpers/SeedHelper.java): CommunicationMod's
``start CLASS ASCENSION SEED`` takes the string; the engine takes the long the game derives from it.
"""

CHARACTERS = "0123456789ABCDEFGHIJKLMNPQRSTUVWXYZ"  # no "O": getLong reads it as "0"
_MASK = (1 << 64) - 1


def get_string(seed: int) -> str:
    """SeedHelper.getString: the seed as an unsigned base-35 string."""
    left = seed & _MASK
    out = []
    while left:
        left, r = divmod(left, len(CHARACTERS))
        out.append(CHARACTERS[r])
    return "".join(reversed(out))


def get_long(seed_str: str) -> int:
    """SeedHelper.getLong: Java long arithmetic (wrapping), returned as a signed 64-bit value."""
    total = 0
    for c in seed_str.upper().replace("O", "0"):
        r = CHARACTERS.find(c)
        if r < 0:
            raise ValueError(f"character {c!r} is not in a seed string")
        total = (total * len(CHARACTERS) + r) & _MASK
    return total - (1 << 64) if total >> 63 else total
