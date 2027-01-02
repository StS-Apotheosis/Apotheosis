"""The combat numbers: 96 quantities a player works out before a move, computed from the visible observation for every card
play and for END TURN, and added to that move's ACTION token before the first attention layer.

The arithmetic is the loss lab's (docs/research/silent-lineage-log.md, 2027-01-01: its ``battle_math`` mode 6, whose values it
gives bit for bit), ported so that its networks play and search in our code and
our fits (``distill_train``, ``pi.fit``) train one further; ``ppo.py`` has no argument for it and refuses such a checkpoint. ``VERSION`` names the set and the arithmetic: **a network is trained on one version and reads no other**,
so a change of any number is a new version beside this one, never an edit of it.

**Where they enter.** For each number ``x``: ``clip(x/12)``, ``clip(x/2)`` (both to [-1, 1]: the coarse and the fine
reading), ``x > 0`` and ``x == 0`` (`encode`, 4 x 96 = 384 values); a small network of the agent's own (384 -> 128 -> d,
its last layer born at zero) turns them into a vector that is added to the action's token after the type's mixer
(`encoding.model.CombatNumbers`, `sts_bridge.net`). Potions, every other decision and padding get nothing added. The
observation, the schema, the token count and the recorded training rows are as before.

**Why not in the observation.** Every number is a function of the public tables the row already holds (`TABLES`): it adds
no information, old rows need no new games, and the set can change with the network that reads it.

**What they are not.** Estimates, not the engine: one displayed value per hit, no draws, no order of plays, and the
block or damage "still affordable" is the best sum of independent cards within the energy left (`_affordable`: exact for costs
up to four energy). The card facts (`FACTS`: how often a card hits, what poisons or weakens) are lists of the Silent's
cards: another character's cards read as plain attacks, skills and powers.

**One source for both players.** `numbers` is written once over a few array operations (`NumpyOps`, `TorchOps`), so the
trainer's tensors and the bridge's numpy run the same lines. Nothing here imports torch unless `TorchOps` is used.
"""
from __future__ import annotations

import numpy as np

VERSION = "silent96"
TABLES = ("scalars", "cards", "cards_b", "hand_dmg", "monsters", "powers", "relics")
WIDTH = 128  # the small network's hidden layer
HAND, TARGETS = 10, 7  # the combat actions: 0 END TURN, then 1 + 7 h + (0 no target, 1 + t monster row t) for hand row h
LAST = HAND * TARGETS

# The 96 numbers in order: the hand and the enemies (48), then the phases and the finer margins (48).
NAMES = (
    "live", "live_after", "live_defend", "live_before", "block_after", "block_defend", "guard_edge", "first_hp",
    "target_hp", "target_cap", "any_hp", "all_hp", "all_cap", "hit_limit", "weak_gain", "poison_gain",
    "threat", "burst_gap", "burst_hp", "retaliation", "angry", "rage", "passive", "cost",
    "left", "shield", "extra_shield", "immediate", "cap", "extra_damage", "hits", "target_kill",
    "remaining_enemies", "cost_guard", "guard_loss", "offense_loss", "in_danger", "next_hp", "safe_before", "held_hits",
    "artifacts", "tempo", "fan", "end", "skills", "spare_cards", "draw_size", "played",
    "instant_hp", "deficit_now", "deficit_hand", "alive_on_damage", "removed_hits", "retaliate", "toxic_hp", "raw_armor_gap",
    "phase_hp", "phase_through", "phase_hand", "phase_after", "shift_hp", "shift_now", "shift_hand", "shift_cross",
    "clock", "clock_next", "cap_ceiling", "largest_hit", "after_hand", "after_draw", "defend_next", "alive_next",
    "guard_paid", "guard_before", "forgone_guard", "forgone_hit", "close_hit", "close_defend", "full_after", "delta_after",
    "excess", "hand_hits", "hold_damage", "next_block", "attack_any", "attack_max", "afford", "free_power",
    "split_poison", "split_risk", "shift_poison", "shift_risk", "remaining_poison", "immediate_weakest", "min_threat", "energy_kill",
)
ENCODED = 4 * len(NAMES)

POWERS = ("Poison", "Artifact", "After Image", "Plated Armor", "BeatOfDeath", "Anger", "Angry", "Weakened", "Vulnerable", "Strength",
          "IntangiblePlayer", "Invincible", "CorpseExplosionPower", "Accuracy", "Thorns", "Flight", "Buffer", "Choked", "Mode Shift",
          "Split", "Sharp Hide", "Time Warp", "Next Turn Block")
RELICS = ("Orichalcum", "Ornamental Fan", "TungstenRod", "Paper Crane", "TheAbacus", "WristBlade")
MONSTERS = ("TimeEater", "Champ", "SlimeBoss")
_P = {name: i for i, name in enumerate(POWERS)}
_R = {name: i for i, name in enumerate(RELICS)}

# What a card does beyond its displayed damage and block (the columns of ``card_facts``).
HITS = {"Eviscerate": 3, "Riddle With Holes": 5, "Dagger Spray": 2, "Glass Knife": 2, "Twin Strike": 2}
FACTS = {
    "shivs": ("Blade Dance", "Cloak And Dagger"),
    "poisons": ("Corpse Explosion", "Deadly Poison", "Crippling Poison", "Poisoned Stab"),
    "weakens": ("Neutralize", "Sucker Punch", "Leg Sweep", "Crippling Poison", "Blind", "Malaise"),
    "draws": None,  # (`tables`: DRAWS, by the count)
    "finisher": ("Finisher",), "flechettes": ("Flechettes",), "bane": ("Bane",), "skewer": ("Skewer",),
    "piercing_wail": ("PiercingWail",), "catalyst": ("Catalyst",), "corpse_explosion": ("Corpse Explosion",),
    "adrenaline": ("Adrenaline",), "sneaky_strike": ("Underhanded Strike",), "flask": ("Bouncing Flask",),
}
DRAWS = ("Acrobatics", "Dagger Throw", "Quick Slash", "Prepared", "Backflip", "Calculated Gamble", "Adrenaline", "Expertise",
         "Escape Plan", "Heel Hook", "Deep Breath", "Finesse", "Flash of Steel", "Skim", "Master of Strategy", "Impatience")
CARD_FACTS = ("skill", "attack", "hits", *(k for k in FACTS))

# The columns read, by table (offsets are the reader's schema's: `tables`).
COLUMNS = {
    "scalars": ("decision_kind", "hp", "block", "energy", "cards_played_this_turn", "attacks_played_this_turn", "hand_size", "draw_size",
                "discarded_this_turn", "incoming_exp", "incoming_next_exp"),
    "cards": ("card_id", "loc", "upgrades", "cost_for_turn", "base_damage", "base_block", "block", "magic"),
    "cards_b": ("playable_now", "free_to_play_once"),
    "monsters": ("monster_id", "hp", "max_hp", "block", "intent_dmg", "intent_hits", "dying"),
    "powers": ("owner", "power_id", "amount"),
    "relics": ("relic_id", "counter", "used_up"),
}
COMBAT_TURN, IN_HAND = 1, 1  # (the enums' codes: `tables` checks them)


def tables(vocab: dict, cards: dict, col: dict, enums: dict) -> dict:
    """What `numbers` reads beside the observation: ``arrays`` (the card facts by card id, the powers' and relics' places
    in `POWERS` / `RELICS` plus one, by id) and ``ints`` (the monsters' ids and the columns' offsets, ``<table>.<column>``).
    ``vocab``: `sts_env.vocab_names()`; ``cards``: `encoding.card_defs.card_defs()` (the card types); ``col``: table ->
    column -> offset; ``enums``: the schema's. An observation id is a vocabulary index + 1; 0 is none."""
    if enums["decision_kind"].index("COMBAT_TURN") != COMBAT_TURN or enums["loc"].index("HAND") != IN_HAND:
        raise ValueError("combat numbers: the schema's codes of COMBAT_TURN and HAND moved")
    names = list(vocab["card"])
    listed = {n for v in FACTS.values() if v for n in v} | set(DRAWS) | set(HITS)
    if unknown := sorted(listed - set(names)):
        raise ValueError(f"combat numbers: no such cards: {unknown}")
    facts = np.zeros((len(names) + 2, len(CARD_FACTS)), np.float32)
    facts[:, CARD_FACTS.index("hits")] = 1
    for i, name in enumerate(names, 1):
        kind = cards.get(name, {}).get("card_type", "")
        facts[i, 0], facts[i, 1], facts[i, 2] = kind == "Skill", kind == "Attack", HITS.get(name, 1)
        for j, fact in enumerate(FACTS, 3):
            facts[i, j] = name in (FACTS[fact] or DRAWS)

    def places(kind: str, want: tuple) -> np.ndarray:
        have = list(vocab[kind])
        out = np.zeros(len(have) + 2, np.int64)
        for j, name in enumerate(want, 1):
            out[have.index(name) + 1] = j
        return out

    monsters = list(vocab["monster"])
    ints = {f"monster.{m}": monsters.index(m) + 1 for m in MONSTERS}
    ints.update({f"{t}.{c}": int(col[t][c]) for t, cs in COLUMNS.items() for c in cs})
    return {"arrays": {"card_facts": facts, "power_places": places("power", POWERS), "relic_places": places("relic", RELICS)}, "ints": ints}


class NumpyOps:
    """The array operations of `numbers` in numpy (float32, int64)."""

    where, minimum, maximum, floor = np.where, np.minimum, np.maximum, np.floor

    @staticmethod
    def f(x):
        return np.asarray(x).astype(np.float32)

    @staticmethod
    def i(x):
        return np.asarray(x).astype(np.int64)

    @staticmethod
    def low(x, v):  # at least v
        return np.maximum(x, np.float32(v)) if x.dtype == np.float32 else np.maximum(x, v)

    @staticmethod
    def clip(x, lo, hi):
        return np.clip(x, lo, hi)

    @staticmethod
    def pick(c, a, b):  # where over two numbers
        return np.where(c, np.float32(a), np.float32(b))

    @staticmethod
    def most(x, axis=1):
        return x.max(axis)

    @staticmethod
    def stack(xs, axis):
        return np.stack(xs, axis)

    @staticmethod
    def cat(xs, axis):
        return np.concatenate(xs, axis)

    @staticmethod
    def masked(x, m, v):  # v where m
        return np.where(m, np.float32(v), x)

    @staticmethod
    def add_at(n, width, ix, v):  # [n, width]: v added at each row's ix
        out = np.zeros((n, width), np.float32)
        np.add.at(out, (np.arange(n)[:, None], ix), v)
        return out

    @staticmethod
    def largest(x, k):  # the k largest along axis 1, in falling order
        return -np.sort(-x, axis=1)[:, :k]

    @staticmethod
    def arange(n, like):
        return np.arange(n)


class TorchOps:
    """The same in torch, on the observation's device."""

    def __init__(self):
        import torch

        self.t = torch
        self.where, self.minimum, self.maximum, self.floor = torch.where, torch.minimum, torch.maximum, torch.floor

    def f(self, x):
        return x.float()

    def i(self, x):
        return x.long()

    def low(self, x, v):
        return x.clamp_min(v)

    def clip(self, x, lo, hi):
        return x.clamp(lo, hi)

    def pick(self, c, a, b):
        return self.t.where(c, a, b)

    def most(self, x, axis=1):
        return x.amax(axis)

    def stack(self, xs, axis):
        return self.t.stack(xs, axis)

    def cat(self, xs, axis):
        return self.t.cat(xs, axis)

    def masked(self, x, m, v):
        return x.masked_fill(m, v)

    def add_at(self, n, width, ix, v):
        return self.t.zeros((n, width), device=v.device).scatter_add_(1, ix, v)

    def largest(self, x, k):
        return self.t.topk(x, k, dim=1, sorted=True).values

    def arange(self, n, like):
        return self.t.arange(n, device=like.device)


def _affordable(K, values, cost, row, h, play, left, energy):
    """The most of each column of ``values`` (``[B, 10, C]``, a hand card's block or damage) that ``energy`` (at most four
    counted) can buy, whole cards at their costs, before the play and after it (``[B, C]``, ``[A, C]``): free cards all, then
    the best set within the energy, each column by itself. Taking card ``h`` out of the sum of the k largest lowers it by what
    it stands above the next one."""
    free = (values * (cost == 0.0)[:, :, None]).sum(1)

    def ranked(fee, k):
        v = values * (cost == fee)[:, :, None]
        best = K.largest(v, k + 1)
        mine, kept = v[row, h] * play[:, None], best[row]
        return best[:, :k], kept[:, :k] - (K.low(mine[:, None] - kept[:, 1:], 0.0) - K.low(mine[:, None] - kept[:, :k], 0.0))

    one, a = ranked(1.0, 4)
    two, b = ranked(2.0, 2)
    three, c = ranked(3.0, 1)
    four, d = ranked(4.0, 1)

    def budget(e, o, t, v, w):
        s1 = o[:, 0]
        s2 = s1 + o[:, 1]
        s3 = s2 + o[:, 2]
        s4 = s3 + o[:, 3]
        b2 = K.maximum(s2, t[:, 0])
        b3 = K.maximum(K.maximum(s3, s1 + t[:, 0]), v[:, 0])
        b4 = K.maximum(K.maximum(s4, s2 + t[:, 0]), K.maximum(K.maximum(t[:, 0] + t[:, 1], s1 + v[:, 0]), w[:, 0]))
        e = e.reshape(-1, 1)
        return K.where(e >= 4.0, b4, K.where(e == 3.0, b3, K.where(e == 2.0, b2, s1 * (e == 1.0))))

    full = free + budget(energy, one, two, three, four)
    zero = (cost[row, h] == 0.0) & play
    rest = (free[row] - values[row, h] * zero[:, None] + budget(left, a, b, c, d)) * play[:, None]
    return full, rest


def numbers(K, t: dict, obs: dict, b, slot):
    """``([A, 96], [A])``: the numbers of the moves ``slot`` (an action index) of the samples ``b``, and which of them have
    any (a card play or END TURN at a combat turn; the others read zeros). ``t``: `tables`, its arrays in ``K``'s kind;
    ``obs``: the observation's tables, batched."""
    at, arr = t["ints"], t["arrays"]
    power_places, relic_places = arr["power_places"], arr["relic_places"]
    s = K.f(obs["scalars"])
    n = s.shape[0]
    monsters, raw_cards, flags = K.f(obs["monsters"]), obs["cards"][:, :HAND], obs["cards_b"][:, :HAND]
    hand = K.f(raw_cards)

    def sc(name):
        return s[:, at["scalars." + name]]

    def cd(name):
        return hand[:, :, at["cards." + name]]

    def mo(name):
        return monsters[:, :, at["monsters." + name]]

    # -- the moves ------------------------------------------------------------------------------------------------------
    b, col = K.i(b), K.i(slot)
    row = K.clip(b, 0, n - 1)
    active = (sc("decision_kind")[row] == COMBAT_TURN) & (col >= 0) & (col <= LAST) & (b >= 0) & (b < n)
    play = active & (col > 0)
    h = K.clip(col - 1, 0, LAST - 1) // TARGETS
    target = (col - 1) % TARGETS - 1

    def take(x):  # a hand table's row of the card played
        return x[row, h]

    # -- the hand -------------------------------------------------------------------------------------------------------
    in_hand = cd("loc") == IN_HAND
    ready = in_hand & (flags[:, :, at["cards_b.playable_now"]] != 0)
    energy = K.clip(sc("energy"), 0.0, 99.0)[:, None]
    cost = K.where(cd("cost_for_turn") == -1.0, energy, K.low(cd("cost_for_turn"), 0.0))
    cost = cost * ((flags[:, :, at["cards_b.free_to_play_once"]] == 0) & ready)
    facts = arr["card_facts"]
    fact = facts[K.clip(K.i(raw_cards[:, :, at["cards.card_id"]]), 0, facts.shape[0] - 1)]
    fx = {name: fact[:, :, j] for j, name in enumerate(CARD_FACTS)}
    skill, attack = fx["skill"], fx["attack"]
    upgraded = (take(cd("upgrades")) > 0.0)
    hits = fx["hits"] + (sc("attacks_played_this_turn")[:, None] - 1.0) * fx["finisher"]
    hits = hits + ((skill * in_hand).sum(1)[:, None] - 1.0) * fx["flechettes"] + (energy - 1.0) * fx["skewer"]
    magic = K.clip(cd("magic"), 0.0, 99.0)
    block = K.low(cd("block"), 0.0) * ((cd("base_block") >= 0) & ready)

    # -- the enemies, their powers and the player's ----------------------------------------------------------------------
    hp = K.low(mo("hp"), 0.0)
    present = (mo("monster_id") != 0) & (hp > 0.0) & (mo("dying") == 0)
    incoming = K.low(mo("intent_dmg"), 0.0) * K.low(mo("intent_hits"), 0.0) * present
    p = K.i(obs["powers"])
    places = len(POWERS) + 1
    place = power_places[K.clip(p[:, :, at["powers.power_id"]], 0, power_places.shape[0] - 1)]
    owner = K.clip(p[:, :, at["powers.owner"]], 0, 6)
    pw = K.add_at(n, places * 7, place + places * owner, K.f(p[:, :, at["powers.amount"]])).reshape(n, 7, places)[:, :, 1:]
    mine, theirs = pw[:, 0], pw[:, 1:]  # by `POWERS`; the player's, the monsters' [B, 6, .]
    poison = K.low(theirs[:, :, _P["Poison"]], 0.0)
    bare = theirs[:, :, _P["Artifact"]] <= 0
    beat = K.low(theirs[:, :, _P["BeatOfDeath"]], 0.0).sum(1)
    gear = K.i(obs["relics"])
    rel = relic_places[K.clip(gear[:, :, at["relics.relic_id"]], 0, relic_places.shape[0] - 1)]
    held = K.add_at(n, len(RELICS) + 1, rel, K.f(gear[:, :, at["relics.used_up"]] == 0))[:, 1:]
    fan_next = ((rel == _R["Ornamental Fan"] + 1) & (gear[:, :, at["relics.counter"]] == 2)).any(1)

    # -- what the hand can do: displayed damage per target (Strength, Weak and Vulnerable are in it), the Shivs it makes ---
    swings = K.low(hits[:, :, None] + fx["bane"][:, :, None] * (poison[:, None] > 0.0), 0.0)
    damage = K.low(K.f(obs["hand_dmg"]), 0.0) * swings * ((ready & (cd("base_damage") >= 0))[:, :, None])
    shivs = K.minimum(magic, K.low(11.0 - sc("hand_size")[:, None], 0.0)) * fx["shivs"] * ready
    shiv = K.low(4.0 + mine[:, _P["Strength"]] + mine[:, _P["Accuracy"]] + 4.0 * held[:, _R["WristBlade"]], 0.0)
    shiv = shiv * K.pick(mine[:, _P["Weakened"]] > 0.0, 0.75, 1.0)
    shiv = K.floor(shiv[:, None] * K.pick(theirs[:, :, _P["Vulnerable"]] > 0.0, 1.5, 1.0))
    worth = K.cat([block[:, :, None], damage + shivs[:, :, None] * shiv[:, None]], 2)  # [B, 10, 1 + 6]: block, damage by target
    fee = take(cost) * play
    gained = (take(fx["adrenaline"]) * (1.0 + K.f(upgraded)) + 2.0 * take(fx["sneaky_strike"]) * (sc("discarded_this_turn")[row] > 0.0)) * play
    left = K.low(sc("energy")[row] - fee + gained, 0.0) * play
    before, after = _affordable(K, worth, cost, row, h, play, left, energy)

    # -- the move itself ------------------------------------------------------------------------------------------------
    enemies = K.arange(6, s)
    live = present[row]
    choose = ((target[:, None] < 0) | (enemies[None] == target[:, None])) & live & play[:, None]
    single = (target >= 0) & play
    count = take(swings)
    act = take(damage) * choose
    strength = K.low(theirs[row][:, :, _P["Anger"]], 0.0) * (take(skill) * play)[:, None]
    armor, enemy, max_hp = K.low(mo("block")[row], 0.0), hp[row], mo("max_hp")[row]
    toxin, open_ = poison[row], bare[row]
    inflict = take(fx["poisons"])[:, None] * take(magic)[:, None] + toxin * take(fx["catalyst"])[:, None] * (1.0 + K.f(upgraded))[:, None]
    inflict = inflict * choose * open_
    # Bouncing Flask at a lone enemy: every bounce lands on it, less what Artifact takes.
    artifact = K.most(K.low(theirs[:, :, _P["Artifact"]], 0.0))[:, None]
    lone = (present.sum(1) == 1)[:, None]
    dose = K.low(fx["flask"] * ready * magic - artifact, 0.0) * 3.0 * lone
    inflict = inflict + (take(dose) * play)[:, None] * choose
    poison_hand = dose + fx["poisons"] * magic * ready * lone * (K.most(theirs[:, :, _P["Artifact"]])[:, None] <= 0)
    paid = poison_hand[row] * (cost[row] <= left[:, None]) * (cost[row] > 0.0)
    others = K.arange(HAND, s)[None] != h[:, None]
    more_poison = play * ((poison_hand * (cost == 0.0)).sum(1)[row] - take(poison_hand) * (fee == 0.0) + K.most(paid * others))
    now = K.low(act - armor, 0.0)
    remain = enemy - (now + toxin + inflict)
    # A corpse explodes for its maximum HP.
    boom = (K.low(theirs[row][:, :, _P["CorpseExplosionPower"]], 0.0) + choose * open_ * take(fx["corpse_explosion"])[:, None]) * max_hp
    dies = (remain <= 0.0) & live
    splash = (boom * dies).sum(1)[:, None] - boom * dies
    remain = remain - K.low(splash - K.low(armor - act, 0.0), 0.0)
    gone = (remain <= 0.0) & live
    usable = after[:, 1:] + take(shivs)[:, None] * play[:, None] * shiv[row]
    potential = enemy - toxin - inflict - K.low(act + usable - armor, 0.0)

    # -- what comes back: the attacks after this move ---------------------------------------------------------------------
    grows = theirs[row][:, :, _P["Angry"]]
    angry = K.low(grows, 0.0) * count * (now > 0.0) * ((grows > 0.0) & live)
    swings_in = K.low(mo("intent_hits")[row], 0.0)
    weak = choose * open_ * (theirs[row][:, :, _P["Weakened"]] <= 0.0) * take(fx["weakens"])[:, None]
    wail = choose * open_ * take(fx["piercing_wail"])[:, None] * take(magic)[:, None]
    keeps = K.pick(held[row][:, _R["Paper Crane"]][:, None] > 0.0, 0.60, 0.75)
    other = K.low(incoming[row] + (angry + strength - wail) * swings_in, 0.0)
    modified = K.floor(other / K.low(swings_in, 1.0) * (1.0 - weak * (1.0 - keeps))) * swings_in
    visible = K.low(sc("incoming_exp")[row], 0.0)
    threat = K.low(visible + (modified * (live & ~gone)).sum(1) - incoming[row].sum(1), 0.0)

    # -- the player after it -----------------------------------------------------------------------------------------------
    guard = take(block) * play
    after_image, plated = mine[:, _P["After Image"]][row], mine[:, _P["Plated Armor"]][row]
    fan = 4.0 * K.f(fan_next[row] & play & (take(attack) > 0.0))
    my_hp, my_block = sc("hp")[row], sc("block")[row]
    current = my_hp + my_block
    copper = 6.0 * K.f((my_block + guard == 0.0) & (held[row][:, _R["Orichalcum"]] > 0.0))
    passive = plated + fan + copper
    hp_now = current + K.f(play) * (after_image - beat[row])
    balance = hp_now + guard + passive - threat
    defended = balance + after[:, 0] - copper * (after[:, 0] > 0.0)
    hp_before = current + plated - visible
    next_in = K.low(sc("incoming_next_exp")[row], 0.0)

    def top(v, mask, floor=-999.0):  # the most over the masked enemies, 0 without one
        return K.where(mask.any(1), K.most(K.masked(v, ~mask, floor)), K.f(mask.any(1)) * 0.0)

    cap, total = top(usable + act, choose), top(before[row][:, 1:], choose)
    bomb = take(fx["corpse_explosion"]) * single
    largest_body = K.most(max_hp * choose)
    draws = take(fx["draws"])
    first = [
        hp_before, balance, defended, hp_before + before[row][:, 0], balance - my_hp, defended - my_hp, defended - hp_before, hp_now,
        top(remain, choose), top(potential, choose), -top(-remain, live), top(remain, live), top(potential, live),
        top(act - armor - enemy, choose), ((other - modified) * live).sum(1), inflict.sum(1),
        visible - threat, (largest_body - top(enemy + armor, live & ~choose)) * bomb, largest_body * bomb, (beat[row] - after_image) * play,
        angry.sum(1), (strength * swings_in * live).sum(1), passive, fee,
        left, guard, after[:, 0], K.minimum(now, enemy).sum(1), cap, cap - top(act, choose), top(count, choose & (act > 0.0)),
        K.f((gone & choose).sum(1)),
        K.f((live & ~gone).sum(1)), (cost * (block > 0.0)).sum(1)[row], before[row][:, 0] - guard - after[:, 0], total - cap,
        K.f(hp_before <= 0.0), balance - next_in, hp_before + before[row][:, 0] - my_hp, take(shivs) * play,
        (theirs[row][:, :, _P["Artifact"]] * choose).sum(1), draws * play, fan, K.f(col == 0), (skill * in_hand).sum(1)[row],
        sc("hand_size")[row], sc("draw_size")[row], sc("cards_played_this_turn")[row],
    ]

    # -- the phases (the Champ's and the Time Eater's half, the Slime Boss's and the slimes' split, the Guardian's shift) --------
    def most_of(v, mask):
        return top(v, mask, -9999.0)

    kind = mo("monster_id")[row]
    shift = K.low(theirs[row][:, :, _P["Mode Shift"]], 0.0)
    splits = (theirs[row][:, :, _P["Split"]] != 0.0) | (kind == at["monster.SlimeBoss"])
    half = K.floor(max_hp * 0.5)
    phase = (splits | (kind == at["monster.Champ"]) | (kind == at["monster.TimeEater"])) & live & (enemy > half)
    shifted = (shift > 0.0) & live
    cut = enemy - half
    net = now + toxin + inflict
    hit_add = usable - after[:, 1:]
    future = K.low(act + after[:, 1:] + hit_add - armor, 0.0) + toxin + inflict
    aimed = choose & (act > 0.0)
    penalty = (K.low(theirs[row][:, :, _P["Thorns"]], 0.0) * count * aimed).sum(1) + (K.low(theirs[row][:, :, _P["Sharp Hide"]], 0.0) * aimed).sum(1)
    onscreen = hp_now - penalty
    safe = onscreen + guard + passive - threat
    defend = safe + after[:, 0] - copper * (after[:, 0] > 0.0)
    removed = (modified * live * (~gone) * ((shifted & (net >= shift)) | (splits & phase & (net >= cut)))).sum(1)
    lethal = (future >= enemy) & live
    silence = lethal | ((future >= shift) & shifted) | (splits & phase & (future >= cut))
    saved = (modified * silence * ~gone).sum(1)
    clock = (kind == at["monster.TimeEater"]) & live
    turns = most_of(12.0 - theirs[row][:, :, _P["Time Warp"]], clock)
    reach = after[:, 1:] + hit_add + act
    alive_next = onscreen + guard + passive - next_in
    adjusted = net + more_poison[:, None]
    spared = (modified * ~((adjusted >= enemy) & live) * ~gone).sum(1)
    second = [
        onscreen, -(threat + penalty - hp_now - passive - guard), defend, safe + saved,
        removed, penalty, most_of(enemy - toxin - inflict, choose), most_of(act - armor - enemy, choose),
        most_of(cut, phase), most_of(cut - net, phase), most_of(cut - future, phase), most_of(K.f(net >= cut), phase),
        most_of(shift, shifted), most_of(shift - net, shifted), most_of(shift - future, shifted), most_of(K.f(net >= shift), shifted),
        turns, turns - K.f(play & clock.any(1)), most_of(theirs[row][:, :, _P["Invincible"]], live), K.most(act / K.low(count, 1.0)),
        K.low(sc("hand_size")[row] - K.f(play), 0.0), draws * play, alive_next + after[:, 0], alive_next,
        guard + after[:, 0], before[row][:, 0], before[row][:, 0] - guard - after[:, 0], most_of(before[row][:, 1:] - reach, choose),
        most_of(future - enemy, live), defend + removed, K.f((~live | lethal).all(1)), most_of(future - net, live),
        most_of(K.low(K.low(max_hp, 0.0) - enemy, 0.0), live), (aimed * count).sum(1), most_of(before[row][:, 1:] - armor - enemy, live),
        K.low(mine[:, _P["Next Turn Block"]][row], 0.0),
        K.f((act > 0.0).any(1)), most_of(reach, live), K.f((ready[row] & (cost[row] <= left[:, None])).sum(1)),
        K.f((ready[row] & (block[row] > 0.0) & (cost[row] == 0.0)).sum(1)),
        most_of(cut - adjusted, phase), most_of(K.f(adjusted >= cut), phase), most_of(shift - adjusted, shifted), most_of(K.f(adjusted >= shift), shifted),
        more_poison, most_of(net - enemy, live), spared, most_of(adjusted - enemy, live),
    ]
    return K.stack([K.f(x) for x in first + second], 1) * active[:, None], active


def encode(K, z, active):
    """``[A, 384]``: what the small network reads of the numbers ``z`` (module docs "Where they enter")."""
    return K.cat((K.clip(z / 12.0, -1.0, 1.0), K.clip(z / 2.0, -1.0, 1.0), K.f(z > 0.0), K.f(z == 0.0)), 1) * active[:, None]
