"""The Secret Portal by value (``StsConfig::secret_portal_by_value``): at the event's first page the network's two
win-probability readings of each option are compared, and the portal is taken only when taking wins more.

**Why not the policy.** The page is rare (Act 3's one-time event, drawn by ``getShrine`` once playtime >= 800 s,
pinned on in the env: R-PORTAL) and the policy's logit for taking it sits near -15: the network never learned the
page, so upstream declines it by rule (``secret_portal_decline``), and forcing the policy's choice instead lost runs.
Both options lead to states the values do know, an Act 3 map screen and the Act 3 boss fight's first turn, so they
can price the page without any training change.

**What each side is worth** (`sts_bridge.winif`, the advisor's "win if", unchanged): neither option reaches a state
where W or V is valid at once, so each is read at the first one it does reach, in the same determinized worlds:

- **take** (option 0, J:events/beyond/SecretPortal.java:25-29, ACCEPT ``:57-67``): the next room is the Act 3 boss,
  read by V at the fight's first turn;
- **leave** (option 1): the map opens, read by W at that map screen.

Each world is a copy of the episode with its hidden information resampled (``EnvEpisode.determinize``: the draw order,
every RNG stream, the run's unseen lists), so neither number reads the true seed or what the game will roll. The
portal is taken only when both options have a number (`winif.summarize`: half the worlds decided for both) and
``W(take) > W(leave)``; a tie, a cut or a refused world leaves, as the rule does. A heart run missing a key leaves
without valuing: taking forfeits the Heart (W read one such page as 1.000 and the run lost at the door).

    values = PortalValues(net.greedy, wnet, vnet)   # wnet: models/w_p3c10, vnet: models/v_c10
    k = values.take(env, obs, mask, a)              # before every env.step: the option to play, or None
    env.step(a if k is None else k)
"""

from __future__ import annotations

from sts_env.layout import CHOOSE_OPTION_BASE

from .winif import FLOOR, WORLDS, estimate, world_seeds

TAKE = CHOOSE_OPTION_BASE + 0  # J:events/beyond/SecretPortal.java:25-29, OPTIONS 0: take the portal
LEAVE = CHOOSE_OPTION_BASE + 1  # J:events/beyond/SecretPortal.java:25-29, OPTIONS 1: leave
KEYS = (49, 50, 51)  # scalars' ruby_key, emerald_key, sapphire_key (frozen since schema 1.16: crates/sts-env/src/schema.rs)


def holds_all_keys(obs) -> bool:
    """The three keys held: the portal skips the rest of Act 3, where a missing key is the last chance to earn, and the
    Act 3 boss leads on to Act 4 only with all three (J:ui/buttons/ProceedButton.java, the final-act key check)."""
    return all(obs["scalars"][0][k] > 0.5 for k in KEYS)


def portal_values(ep, policy, wnet, vnet, seeds: list[int], goal: str = "heart") -> dict:
    """`winif.estimate` of the portal's two options from ``ep`` (an ``EnvEpisode`` at the page, left untouched): per
    option ``{"p", "n", "cut", "sd"}``, the lines under ``"lines"``."""
    return estimate(ep, [TAKE, LEAVE], seeds, policy, wnet, vnet, goal)


def choose(values: dict) -> int:
    """TAKE when both options have a number and taking's is the higher; LEAVE otherwise (ties and cuts too)."""
    t, s = values[TAKE]["p"], values[LEAVE]["p"]
    return TAKE if t is not None and s is not None and t > s else LEAVE


class PortalValues:
    """The page's chooser, in the ``take(ep, obs, mask, action)`` convention of the bridge's hooks: None anywhere but
    the Secret Portal's first page (``EnvEpisode.at_secret_portal_choice``), the chosen option there. Every decision
    is kept in ``decisions`` (``{"floor", "take", "leave", "choice"}``, ``take``/``leave`` the two summaries)."""

    def __init__(self, policy, wnet, vnet, worlds: int = WORLDS, base: int = 0, goal: str = "heart"):
        self.policy, self.wnet, self.vnet = policy, wnet, vnet
        self.worlds, self.base, self.goal = worlds, base, goal
        self.decisions: list[dict] = []

    def take(self, ep, obs, mask, action) -> int | None:
        if not ep.at_secret_portal_choice:
            return None
        floor = int(obs["scalars"][0][FLOOR])
        if self.goal == "heart" and not holds_all_keys(obs):
            self.decisions.append({"floor": floor, "take": None, "leave": None, "choice": LEAVE, "whys": [(TAKE, "keys")]})
            return LEAVE
        seeds = world_seeds(self.base, floor, self.worlds)
        values = portal_values(ep, self.policy, self.wnet, self.vnet, seeds, self.goal)
        choice = choose(values)
        self.decisions.append({"floor": floor, "take": {k: values[TAKE][k] for k in ("p", "n", "cut", "sd")},
                               "leave": {k: values[LEAVE][k] for k in ("p", "n", "cut", "sd")}, "choice": choice,
                               "whys": sorted({(r["a"], r["why"]) for r in values["lines"]})})
        return choice
