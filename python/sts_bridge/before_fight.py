"""The map screen before a fight, made again for a run resumed at the fight's door (the user, 2026-12-30: "constructing a
'fictitious' map selection node of what was the case immediately before we entered the combat"). The pre-fight bound of
``--search lite`` (`sts_bridge.search_torch` "The pre-fight bound") reads W at the last map screen before a fight; a run that a
save loaded into the fight never stood at one, and the bot searched that whole fight, an easy one too.

**What it stands on.** The game writes a room's save before the room does anything (J:dungeons/AbstractDungeon.java
``nextRoomTransition``: ``floorNum++``, ``saveIfAppropriate(ENTER_ROOM)``, then the relics' ``onEnterRoom``, a ``?`` room's roll
and the fight), so the save holds the player as they stood at the map: HP, max HP, gold, potions, the relics' counters, the
odds of the ``?`` rooms. The rest of that screen (the deck, the map, the way taken, the act's bosses, the keys) is in the
state the shadow adopted. `state_before` takes that state (canonical_state.md) back over the one step into the room: the
fight gone, the floor and the way one shorter, the room before it done, the map up, the save's player in it. A second shadow
of the run adopts it through the engine's state reader, which checks it as any state, and its MAP observation is the row
(`map_row`). The live shadow, its env and every stream stay as they are: they are only read.

**Public.** The row is an observation, and the state it is of holds the door's hidden parts (the streams, the lists of what
is still to come), which no observation shows. One of them would have shown: the last fight stays at the head of its list
until its room is left, so without it there the reader takes the list's new head, the fight about to come, for one the player
has met. The save names the last fight (``metric_damage_taken``), and it goes back.

**How true** (docs/research/2026-12-30-silent-resume/before_fight.py on recorded real games and their own saves): most rows
are the true ones bit for bit. What a row can lack: the event of the room before (``event_id``, ``event_screen``: the save names
it by a title alone; none is what the env says of a run without one; Neow's is known), and Art of War's own cell (whether an
attack was played in the last fight's last turn). What the reader cannot tell of a state it reads stays so here as in the
resumed run's own decisions (`canonical/load.rs`: the rare cards' counter after Neow's three potions, Cauldron, Calling Bell).

**None**, and the fight is searched whole as before: where no map screen came just before (the second Act 3 boss of A20), for a
save that is not a room's entry, once the fight is over, and on any failure: a row is never worth a resume (`give`).
"""

from __future__ import annotations

import copy
import hashlib
import json
from pathlib import Path

from . import saves
from .mirror import recoverable
from .recover import bits_of_f32, dumps
from .shadow import FLOOR, TURN, Shadow

# The save's map symbols (``metric_path_per_floor``: each room as it turned out) and the rooms they stand for; None after a
# boss's chest.
ROOMS = {"M": "MonsterRoom", "E": "MonsterRoomElite", "B": "MonsterRoomBoss", "$": "ShopRoom", "T": "TreasureRoom",
         "R": "RestRoom", "?": "EventRoom"}
# The event the env still names on the run's first map (``scalars.event_id``, ``event_screen``): Neow's, on its last page.
NEOW = {"event_id": 31, "event_screen": 99}


def state_before(door: dict, save: dict) -> dict | None:
    """The canonical state of the map screen before the fight whose state is ``door``, from the save the game wrote at the
    room's entry (``save``); None where there was no such screen or the two do not fit (module docs)."""
    path = door["run"]["path"]
    if save.get("post_combat") or not door["monsters"] or not path or save["floor_num"] != door["run"]["floor"]:
        return None
    symbols = save.get("metric_path_per_floor") or []
    last = symbols[-1] if symbols else None
    if last == "B":
        return None  # (the second boss follows the first with no map screen between)
    s = copy.deepcopy(door)
    run, p = s["run"], s["player"]
    deck, relics = p["master_deck"], p["relics"]
    if deck != list(range(len(deck))) or [r["id"] for r in relics] != save["relics"]:
        return None
    back = path[:-1]
    fights = save.get("metric_damage_taken") or []
    room = ROOMS[last] if back else "EmptyRoom"
    fought = room.startswith("MonsterRoom")
    if fought:
        # (Module docs "Public": the game drops the last fight from its list on the way out of its room.)
        if not fights or int(fights[-1]["floor"]) != run["floor"] - 1:
            return None
        key = "elite_monster_list" if room == "MonsterRoomElite" else "monster_list"
        run[key] = [fights[-1]["enemies"], *run[key]]
    if s["room"]["class"].endswith("MonsterRoomBoss"):
        run["boss_list"] = [save["boss"], *run["boss_list"]]  # (it leaves its list as its room is entered)
    run.update(floor=run["floor"] - 1, path=back, curr_map_node=back[-1] if back else [0, -1], first_room_chosen=bool(back))
    run["event_chances"] = {k: bits_of_f32(v) for k, v in zip(("elite", "monster", "shop", "treasure"), save["event_chances"])}
    s["room"] = {**{k: False for k, v in s["room"].items() if isinstance(v, bool)}, "class": f"rooms.{room}", "phase": "COMPLETE",
                 "reward_allowed": True, "rewards": []}
    if not back and run["act"] == 1:
        s["room"]["class"] = "neow.NeowRoom"
    elif not back and run["act"] == 3:  # (as the engine's own run stands there: the Act 2 boss's chest behind it)
        s["room"]["class"], run["curr_map_node"] = "rooms.TreasureRoomBoss", [-1, 15]
    s["monsters"], s["orphans"], s["cards"] = [], [], s["cards"][: len(deck)]
    p.update({pile: [] for pile in ("hand", "draw", "discard", "exhaust", "limbo", "powers")})
    p.update(block=0, card_in_use=None, hp=save["current_health"], max_hp=save["max_health"], gold=save["gold"],
             energy_master=save["red"] + save["green"] + save["blue"],  # (Slaver's Collar adds one for an elite's or a boss's fight)
             cards_played_this_turn=0, is_bloodied=2 * save["current_health"] <= save["max_health"])
    p["potions"] = [None if i in ("Potion Slot", "") else {"id": i} for i in save["potions"]]
    for r, n in zip(relics, save["relic_counters"], strict=True):
        r["counter"] = n
        if r["id"] == "NeowsBlessing":  # (Neow's Lament: a fight's start takes one of its three, the last uses it up)
            r["used_up"] = r["grayscale"] = n == -2
        elif r["id"] in ("Anchor", "FossilizedHelix"):  # (gray from a fight's start until the next room)
            r["grayscale"] = fought
        elif r["id"] == "Centennial Puzzle":  # (gray once a fight has cost HP, until the next room)
            r["grayscale"] = fought and fights[-1]["damage"] > 0
        elif r["id"] == "Art of War":
            r["f"] = {**r["f"], "gainEnergyNext": False}
    am = s["am"]
    am.update({k: [] for k, v in am.items() if isinstance(v, list)})
    am.update(current=None, last_card=None, previous=None, phase="WAITING_ON_USER", turn_has_ended=False, using_card=False)
    if not back:
        am.update(turn=0, has_control=True)
    s["effects"] = {k: [] for k in s["effects"]}
    s["ui"] = {"calling_bell_check": s["ui"]["calling_bell_check"], "end_turn_enabled": False, "is_screen_up": True,
               "map": {"at_boss": False, "dismissable": bool(back)}, "previous_screen": "COMBAT_REWARD" if fought else None,
               "screen": "MAP"}
    return s


def extras_before(door: dict, save: dict, extras: dict) -> dict:
    """The side values beside `state_before`'s state, from the door's (``extras``): the last fight's name, and the node entered
    the map's again (a ``?`` that turned out a fight)."""
    x = copy.deepcopy(extras)
    fights = save.get("metric_damage_taken") or []
    x.update(campfire_hide_timer=None, last_combat_metric_key=fights[-1]["enemies"] if fights else None)
    column, row = door["run"]["curr_map_node"]
    if door["room"].get("combat_event") and column >= 0 and 0 <= row < len(x["map_rooms"]):
        x["map_rooms"][row][column] = "rooms.EventRoom"
    return x


def _columns(cfg: dict) -> dict[str, int]:
    from sts_env import VecEnv

    scalars = VecEnv(num_envs=1, num_threads=1, seed=0, config=cfg).schema().tables["scalars"]
    return {c.name: i for i, c in enumerate(scalars.columns)}


def in_a_fight(sh) -> bool:
    return int(sh.observation()["scalars"][0][TURN]) > 0


def map_row(sh, save: dict) -> dict | None:
    """The MAP observation before the fight the shadow ``sh`` stands in (`Shadow.map_row`'s form), or None (module docs)."""
    door = sh.replica_state()
    state = state_before(door, save)
    if state is None:
        return None
    two = Shadow(sh.seed, sh.ascension, sh.cfg, sh.stop, sh.final_act)
    if two.cfg != sh.cfg:
        return None
    two.map_row = None
    two.adopt(dumps(state), dumps(extras_before(door, save, json.loads(sh.replica.extras_json()))), hints=False)
    row = two.map_row
    if row is None or int(row["scalars"][0][FLOOR]) != door["run"]["floor"] - 1:
        return None
    if door["run"]["floor"] == 1:
        columns = _columns(sh.cfg)
        for name, value in NEOW.items():
            row["scalars"][0][columns[name]] = value
    return row


def give(sh, job: dict, log) -> bool:
    """A resumed run's shadow ``sh``, joined inside a fight, given the map screen before it (``sh.map_row``) from its save
    (the job's ``resume``: the file launch read, told by its sha256). Whether it was. A failure is said once and never raised:
    the search then plays the whole fight, as it does without the row."""
    try:
        if sh.map_row is not None or not in_a_fight(sh):
            return False
        raw, save = saves.read(Path(job["resume"]["file"]))
        if hashlib.sha256(raw).hexdigest() != job["resume"]["sha256"]:
            raise ValueError("the save's file has changed since the launch")
        row, why = map_row(sh, save), "no map screen came just before it"
    except BaseException as e:  # never the resume's problem (module docs), an engine's panic included
        if not recoverable(e):
            raise
        row, why = None, f"{type(e).__name__}: {str(e)[:160]}"
    if row is None:
        log(f"attach: the map screen before this fight could not be made again ({why}): the search plays the whole fight")
        return False
    sh.map_row = row
    log("attach: the map screen before this fight made again from the save: the search reads the run's odds there")
    return True
