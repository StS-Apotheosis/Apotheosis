//! Observation schema (DESIGN §7.4, §8): every table's per-env shape and dtype, a typed column
//! list, vocabulary sizes, enum codes, the byte budget, and the JSON description that
//! `env.schema()` returns.
//!
//! Conventions:
//! - Every entity table uses id `0` (or `loc = 0`, `kind = 0`) for an empty row; rows past
//!   the live ones are zeroed every step. So an id column holds the dense `ids.lock` index
//!   **plus one** (`sts_engine::generated::ids`), and the static per-id tables are indexed the
//!   same way (row 0 is "none").
//! - Enum columns hold Java's ordinal **plus one**, so `0` means "none/absent".
//! - Columns are only ever appended. A column not named here, or declared [`Kind::Reserved`],
//!   is reserved and always zero; a later version may give it a name. (Schema 2.0, the one major
//!   change so far, widened `scalars` and inserted the table `orbs` before the derived tables:
//!   every column kept its table, its index and its meaning, and every table but `counts` and
//!   `hashes` its place in the order; [`SCHEMA_VERSION`]. Schema 2.2 is the second widening of a
//!   table with no reserved column: `relics` grew from 6 to 9 columns by appending, every older
//!   column at its index.)
//! - The freeze is split (DESIGN §7, M1 plan Decision 19); `python/sts_env/tests/test_freeze.py`
//!   pins each frozen part, which then only grows, where its reference had a reserved column.
//!   **Part v1.0 (the M1 exit, schema 1.0) is frozen:** decision kinds 0–1, layout slots 0–70,
//!   the tables `cards`, `cards_b`, `hand_dmg`, `monsters`, `powers`, `relics`, `mask`,
//!   `ep_stats`, the done codes and the final pool, `scalars` 0–17 and 28–31, and the 13 `events`
//!   columns M1 exercises (0–3, 5–7, 20–25), against `golden/schema_v1.0.json`. **Part v1.1 (the
//!   M2 exit, schema 1.4) is frozen:** kinds 2–4, the potion and select slots (71–206), CONFIRM
//!   and SKIP, the select block (`scalars` 18–27), the meta `scalars` combat writes (32–34, 36),
//!   `potions` and `potion_meta`, the `events` columns M2's content writes (`max_hp_delta`,
//!   `elite_won`, `boss_won`, `potions_used`, `escaped`) and the outcome ESCAPED, against
//!   `golden/schema_v1.4.json`, plus what the frozen tables show since 1.1 (the card rows' order,
//!   the known draw-pile rows, the whitelisted values). **Part v1.2 (the M3 exit, schema 1.11)
//!   is frozen:** kinds 5–15, the CHOOSE_OPTION slots (207–238), `options` and `map`, every
//!   `scalars` and `events` column, the outcomes STALLED and ACT_END, `event_option_meta` and
//!   `neow_meta`, the meta vocabularies, against `golden/schema_v1.11.json` and
//!   `golden/vocab_v1.2.json`, plus what the options and map tables show
//!   (`test_v1_2_observation_pins`). The whole interface is now frozen: it grows only where a
//!   reference had a reserved column, under a minor version bump and the pytest goldens. **Part
//!   v1.3 (the M5 exit, schema 1.15) is frozen:** what M5 named in that room (`ep_stats` 23–28,
//!   `powers` 6–7, `loc`'s OFFER_GRID), against `golden/schema_v1.15.json` and v1.2's vocabulary
//!   golden, plus the whitelisted values (the Act-2 bosses' and TheBeyond's `monsters.aux0`/
//!   `aux1`, StasisPower's card in `powers.card_id`/`card_upgrades`) and what run episodes show
//!   (`test_v1_3_observation_pins`).

use crate::layout::{ACTION_COUNT, CARD_ROWS, MAX_HAND, MAX_MONSTERS, MAX_POTIONS, OPTION_ROWS};
use serde_json::{Value, json};

/// `(major, minor)`. Also written to `scalars[SCHEMA_VERSION]` as `major * 256 + minor`.
///
/// History: 0.1 first draft. 0.2: `act_boss_id` is an encounter id (a boss key such as
/// "Donu and Deca" names an encounter, not one monster); `frozen_eye` and `runic_dome`, which
/// change what the combat tables mean, move into the combat subset (16, 17) and swap places
/// with `deck_size` and `potion_slots` (now 33, 34). 0.3 (M0 phase B, the real engine behind
/// the env): `ep_stats` column 5 `frames` becomes `passes` (the time-free engine has no
/// frames); the intent of a monster whose intent the UI does not draw (dying, dead or
/// escaping, or any monster under Runic Dome) is masked as `UNKNOWN` (`HIDDEN` from 1.4) with
/// `intent_dmg = intent_hits = 0` (DESIGN §7.4); ids in entity tables are the `ids.lock` index plus one.
/// 0.4 (M1, the last pre-freeze version; M1 plan TE-1): `ep_stats` grows to 32 columns (16
/// `encounter_id`, 17 `start_hp`, 18 `start_max_hp`, 19 `sampler_id`); `powers` to 8 columns
/// (5 `power_type`, the power object's own BUFF/DEBUFF: negative Strength is a DEBUFF);
/// `potions` to 8 columns; `monsters` names 19 `aux0` and 20 `aux1` (whitelisted AI history,
/// M1 plan Decision 11); `spawn` is the dense rank of the monster's spawn handle among the list
/// members (Exordium Wildlife burns handles on discarded candidates); static columns with no
/// jar-derived source are `reserved` (`monster_meta` type/act/hp_min/hp_max, `power_meta`
/// type/stacks, `move_meta` intent/base_damage, `potion_meta` usable_out_of_combat); the schema
/// carries `static_digest`, a digest of the static tables; the enum `sampler` is new.
/// 1.0 (the M1 exit, plan E9): 0.4 unchanged, renumbered; its combat subset is frozen (module
/// docs).
/// 1.1 (M2, T3-env; the tables' shapes and columns are 1.0's): the in-combat selects reach the
/// env. Decision kinds 2 (HAND_SELECT) and 3 (GRID_SELECT); SELECT_CARD, CONFIRM and SKIP in the
/// mask; the select block (`scalars` 18–27) filled at those decisions ([`sc`]); card rows with
/// `loc` SELECTED, SET_ASIDE and GRID, `eligible` = the row's SELECT_CARD is legal, `selected`,
/// and `group` = a GRID row's source pile ([`cc`], [`cb`]). `hand_dmg` stays COMBAT_TURN only.
/// 1.2 (M2, W3E): the potions reach the env. USE_POTION (71–105) and DISCARD_POTION (106–110)
/// in the mask (USE_POTION at COMBAT_TURN only, DISCARD_POTION at every decision; DESIGN §7.2);
/// the `potions` table filled ([`po`]: `can_use_now` and `can_discard` from the mask, `potency`
/// the instance's `getPotency()`); `events.potions_used`; the select block names a potion's own
/// select (Elixir, Liquid Memories). A combat the player escapes (Smoke Bomb) ends with the new
/// outcome `ESCAPED` (terminated, not a win: `combat_won` 0, `ep_stats.win` 0) and the new
/// `events.escaped` (26). The public draw-pile knowledge (DESIGN §7.4): a draw-pile card whose
/// position the player saw (Warcry, Headbutt, Pride put it on top; every card under Frozen Eye)
/// is its own card row (`loc` DRAW, `pos` its offset from the top, `pos_known`), after LIMBO and
/// before the grouped piles, until a draw takes it or the pile moves it to an unknown position;
/// the draw pile's groups hold the rest.
/// 1.3 (M2, W3E's last env track): decision kind 4, CARD_CHOICE (the card reward screen in
/// combat: Nilry's Codex, the Attack, Skill and Power potions): its reward cards are card rows
/// 10.. (`loc` OFFER_CHOICE, `pos` = screen index), a pick is their SELECT_CARD, SKIP the skip
/// button while it is shown (`skip_meaning` SKIP, `select_can_cancel`), DISCARD_POTION legal
/// and USE_POTION not; the select block names the opener (RELIC Nilry's Codex, POTION Attack,
/// Skill or Power Potion), purpose CHOOSE, `select_min` = `select_max` = 1. Whitelisted values
/// that are public or derivable from the public history: `powers.amount2` = Combust's `hpLoss`; `monsters.aux0` = Hexaghost's
/// lit orbs, The Guardian's mode (`isOpen`) with `aux1` its mode-shift threshold;
/// `relics.aux0` = Art of War's `gainEnergyNext`, Necronomicon's `activated`. (The env's relic
/// dealing, `relics_extra`, applies what `onEquip` would: config, not schema.)
/// 1.4 (M2 exit X9, the user's freeze decisions; the last change before part v1.1 froze):
/// `events.elite_won` and `boss_won` are written at a won combat in an elite or boss room; a
/// slime's split (its SuicideAction) is neither a kill nor damage dealt, and its children's HP is
/// no damage either; the intent the UI does not draw (a dying, dead or escaping monster, the
/// player dead, Runic Dome) is the new `HIDDEN` (18) instead of `UNKNOWN`, which now means only a
/// monster's own UNKNOWN intent (e.g. a large slime's or Slime Boss's split and Slime Boss's
/// Preparing, J:monsters/exordium/SlimeBoss.java:143, Hexaghost's Activate, Hexaghost.java:220,
/// Gremlin Wizard's charge, GremlinWizard.java:69); `select_source_kind` widens to 16 codes
/// (the values unchanged); `ep_stats` 20 is `max_hp`, the max HP at the end; `scalars` 35
/// (`content_mask_id`) is reserved: the content mode is config, not game state, and it moved
/// whenever a class was ported (`ep_stats.content_mask_id` keeps it).
/// 1.5 (post-M2, the user's ascension decision of 2026-10-01): `scalars` 41 `ascension` (in the
/// unfrozen meta range: the episode's ascension level, public, written at every decision) and
/// `ep_stats` 21 `ascension` (in a column v1.0 reserved). Nothing frozen moves; at A0 every
/// observation equals 1.4's apart from `schema_version`.
/// 1.6 (post-M2, the scenario sampler of 2026-10-02): the sampler `FILE` (code 4, appended to
/// `E_SAMPLER`: `sts.sampler = "file"`, each episode one row of a scenario file) and `ep_stats` 22
/// `scenario` (in a column v1.0 reserved: the file row the episode played plus one, 0 under the
/// other samplers), so evaluation can pair results per scenario. Nothing frozen moves; every
/// observation equals 1.5's apart from `schema_version`.
/// 1.7 (post-M2, the user's no-forward-progress rule of 2026-10-02; `EnvConfig::stall_turns`, 0 =
/// off): the outcome `STALLED` (10, appended to `E_OUTCOME`: the combat's progress signature did
/// not change for `stall_turns` player turns, so the env ended it as a loss: terminated,
/// `combat_won` 0, `ep_stats.win` 0), `events.stalled` (27, 1 at that step) and `scalars` 42
/// `no_progress_turns` (in the unfrozen meta range: the player turns since the signature last
/// changed, 0 while the rule is off). With the rule off every observation equals 1.6's apart from
/// `schema_version`.
/// 1.8 (M3, track G2: the env's act episodes, `StsConfig::episode = act`; DESIGN §6, §7.1-7.4;
/// notes/archive/m3.review.md items 1, 3, 12): the out-of-combat decision kinds 5-15 reach the env, each
/// one agent step: CHOOSE_OPTION row `i` is the decision's `opt i` (the i-th row of the `options`
/// table: a map node, a reward item, a campfire option, a boss relic, the chest, the Singing
/// Bowl, an event's or Neow's dialog buttons, Match and Keep's board cards, the shop's relic,
/// potion and purge slots and, in the shop room, the merchant: the new `E_OPTION_KIND` value
/// SHOP (13); the shop's card slots are OFFER_SHOP card rows with `price`, bought by their
/// SELECT_CARD, which the oracle's `opt i` over the card slots maps to), CONFIRM its
/// Proceed or confirm button, SKIP its skip or cancel button (`skip_meaning`: SKIP at CARD_REWARD
/// and BOSS_RELIC, CANCEL at a deck grid and a labelled reward screen); a deck grid (DECK_SELECT,
/// the oracle's GRID_SELECT out of combat) is picked by GRID rows with `group` DECK and a card
/// reward (CARD_REWARD) by OFFER_REWARD rows (`pos` = screen index), each `pick grid i` / `pick
/// choice i`. Written at every decision of an act episode (and zero in a combat episode, whose
/// observation is 1.7's apart from `schema_version`): the `options` table (`kind`, `content_id`,
/// `p0..p6` per kind as `OptionPublic` documents, `enabled` = the row's mask bit, `ref_row` = a
/// MAP row's `map` table row), the `map` table (106 rows: the node's symbol, its edge bits to
/// (x−1, x, x+1) of the next row, the `dyn` bits visited/current/reachable; row 105 the boss),
/// the meta scalars `act_boss_id` (the act's boss, an encounter), `event_id` (the room's event +
/// 1, Neow's included) and `event_screen` (its page), `purge_cost`; out of combat the card table
/// holds the master deck as
/// DECK groups (after the grid or offer rows) and no pile, hand or monster rows, the combat-only
/// scalars (block, energy, turn, the pile sizes, the per-combat counters) are 0, `hand_dmg` is −1,
/// `turn` is 0 (the turn cap and the stall rule are per combat); the reward screen's card items
/// show their cards as OFFER_REWARD rows (`group` = the item's index: public by decision, DESIGN
/// §7.4); `select_source_kind` gains EVENT (4), CAMPFIRE (5), SHOP (6) and NEOW (7) for the deck
/// grids they open (`select_source_id`: a campfire option's class ordinal + 1, an event id + 1).
/// The `events` columns `floor_delta`, `act_delta`, `gold_delta`, `cards_added`,
/// `cards_removed`, `cards_upgraded`, `relics_added` and `potions_gained` are the step's deltas
/// of the public run state (a count's rise or fall; a transform is one card removed and one
/// added); `combat_won`, `elite_won`, `boss_won` and `escaped` are written at the step a combat
/// ends inside an act (the room leaves COMBAT with the player alive); `victory` is 1 at the act's
/// end, the new outcome `ACT_END` (11, appended to `E_OUTCOME`: terminated, `ep_stats.win` 1,
/// the point where the act transition would start, after the boss relic screen). `ep_stats`
/// keeps its columns (`floor` and `act` are the run's at the end).
/// 1.9 (notes/archive/m3.review.md item 21, the user's decision): `select_purpose` gains TO_DRAW_BOTTOM
/// (12, appended within the enum's 16), Forethought's (hand cards to the bottom of the draw pile),
/// which 1.8 labelled TO_DRAW_TOP. Every other observation equals 1.8's apart from
/// `schema_version`.
/// 1.10 (the Fable review's observation findings C1-C7, docs/research/2026-10-04-fable-review-
/// findings.md area C: public information the rows dropped): an EVENT row's `p4..p6` name the
/// entity its text names (the new enum `E_OPTION_ENTITY`, appended to [`ENUMS`]: `p4` its kind,
/// CARD, POTION, RELIC or ENCOUNTER, `p5` its id + 1, `p6` a card's upgrades; We Meet Again's
/// potion and card, Dead Adventurer's elite on the buttons that lead to the fight); a NEOW row's
/// `p2`, `p3` the label's numbers (the drawback's, the reward's); a MATCH_SLOT row's `p1` the seen
/// card's upgrades; a SHOP_PURGE row's `p1` whether the purge is still on offer;
/// `powers.amount2` also Panache's and The Bomb's damage; a deck grid a relic opened (Astrolabe,
/// Empty Cage, the Bottled relics, Dolly's Mirror) names the relic (`select_source_kind` RELIC,
/// `select_source_id` its id + 1, in any room) and the purpose its message gives (TRANSFORM,
/// REMOVE, BOTTLE, DUPLICATE). Nothing frozen moves (the meta part is unfrozen; the v1.1
/// whitelist lets a later class join `amount2`). A combat episode's observation equals 1.9's
/// apart from `schema_version` and the two powers' `amount2`.
/// 1.11 (the user's decision of 2026-10-05, notes/archive/m3.review.md items 25 and 27;
/// docs/research/2026-10-04-stage3-design.md §1.9): the run's history-determined counters join
/// the meta scalars, `scalars` 43-47: the `?` room's running monster, shop and treasure chances
/// as integer per mille of the f32 (`event_chance_monster`, `event_chance_shop`,
/// `event_chance_treasure`; rounded to nearest), `card_blizz_randomizer` and
/// `blizzard_potion_mod`. Each is a deterministic function of what the player saw (the `?`
/// outcomes, the reward cards' rarities, the potion drops), so it is public information the
/// observation lacked; the engine already held them (canonical format 2's `run.event_chances`,
/// `run.card_blizz_randomizer`, `run.blizzard_potion_mod`): no engine or oracle change. Written at
/// every decision of act and combat episodes alike (a combat scenario shows its row's two pity
/// counters and an act's start chances). One exception (M5, the user's convention of
/// 2026-10-06): Colosseum's first fight rolls a potion whose result is never shown
/// (`rewardAllowed` false), so `blizzard_potion_mod` shows the last public value, the mod less
/// that roll's ±10 (`g.know.potion_roll`), until the next act's start zeroes it. The same
/// convention since 2026-12-10 (GitHub issue StS-Apotheosis/Apotheosis #11, Yu-feng-Li's
/// report): Neow's THREE_SMALL_POTIONS, Cauldron's purchase and Calling Bell draw a card reward
/// the player never sees, so `card_blizz_randomizer` shows the counter before it moved by the COMMONs
/// shown since (`g.know.card_roll`), until a RARE resets it (no schema bump: the column's
/// meaning, the public counter, is unchanged).
/// Nothing frozen moves (the meta part is unfrozen); every other column equals 1.10's, so a
/// declared determinism change: the vecenv suites' hashes move through `schema_version` and the
/// five columns.
/// 1.12 (the Act-2 exam, 2026-10-06; `sts.exam`, notes/design.md "The Act-2 exam"): `ep_stats`
/// 23-25 `exam_encounter_id`, `exam_hp`, `exam_max_hp` (columns 1.11 reserved; 0 without the
/// exam). Nothing frozen moves and nothing is featurized: without the exam every observation and
/// every other `ep_stats` column equals 1.11's, a declared determinism change through
/// `schema_version` only. With the exam an act episode's `ACT_END` is not terminal: the step
/// that crosses it lands at the exam's first decision (act 2, floor 18) and the exam's end ends
/// the episode (`COMBAT_WON` with `victory` 1 and `win` 1, or `DEATH`).
/// 1.13 (M5 track R, the run episodes, 2026-10-06; `sts.episode = "run"`): `powers` 6-7
/// `card_id`, `card_upgrades` (columns 1.0 reserved: the card a power holds, which its tooltip
/// names; StasisPower's, the Bronze Orb's stolen card; 0 for every other power); the Act-2
/// bosses' public AI state in `monsters.aux0`/`aux1` (Champ, Bronze Automaton, Bronze Orb, The
/// Collector: `view::monster_aux`; dead until their port); `ep_stats` 26-28
/// `start_act`, `start_floor` (where the episode started: the spec's act and floor after the node
/// rule, act 1 and floor 0 for a Neow start) and `last_encounter_id` (the encounter of the
/// episode's last combat, Java's `lastCombatMetricKey`; 0 before any), written at every done
/// step of every episode kind (columns 1.12 reserved). A run episode (`stop = none`) crosses the
/// act ends (the step that leaves the boss chest builds the next act: `act_delta` 1, the heal in
/// `hp_healed`) and ends at the outcome `VICTORY` (1, schema 1.0's: terminated, `ep_stats.win` 1,
/// `events.victory` 1) or `DEATH`; it is observed as an act episode (the map, options and meta
/// tables at every decision), and `scalars.act` (written since 1.0) moves with it. Nothing frozen
/// moves: with no Act-2 boss ported yet every observation equals 1.12's apart from
/// `schema_version`, a declared determinism change through `schema_version` and the three
/// `ep_stats` columns.
/// 1.14 (M5 track EC, The Library): `loc` gains OFFER_GRID (14, appended within the enum's 16),
/// the `group` of the GRID rows of an out-of-combat grid over new card objects (The Library's
/// twenty cards to pick one from; the engine's `GridSelectScreen::arena_target` with picks). Its
/// select block is DECK_SELECT's (purpose CHOOSE, source the event). Nothing else moves: every
/// other observation equals 1.13's apart from `schema_version`, a declared determinism change.
/// 1.15 (M5 follow-ups, 2026-10-07): TheBeyond's public AI state in `monsters.aux0`
/// (`view::monster_aux`): Giant Head's `count` (the countdown it shouts, 4 down to -6), Awakened
/// One's `form1` (its phase), Time Eater's `usedHaste`, Writhing Mass's `usedMegaDebuff`; and
/// `scalars.event_screen` reads the class's own `screenNum` for every event class that
/// redeclares it (the ten M5 classes, Addict to N'loth, showed the base field's 0 on every page;
/// `view::event_screen`). Nothing frozen moves (the columns' meanings are per class); Act 1's
/// observations equal 1.14's apart from `schema_version`, a declared determinism change.
///
/// 1.16 (track A4-E, 2026-10-07: the final act behind `sts.final_act`, Neow starts only;
/// docs/research/2026-10-07-act4-plan.md decision 3): `scalars` 48-52 (meta columns 1.15
/// reserved): `final_act` (`Settings.isFinalActAvailable`: the top panel draws the key slots),
/// `ruby_key`, `emerald_key`, `sapphire_key` (the keys held, drawn in those slots), `facing_left`
/// (while the player has Surrounded, Act 4's Shield and Spear: `flipHorizontal`, the way the
/// player faces, which decides which monster is behind and gets Back Attack); `ep_stats` 29
/// `heart_killed` (VICTORY in Act 4's TrueVictoryRoom, against Act 3's VictoryRoom; a column 1.15
/// reserved); the room symbol EMERALD (8, in the enum since 0.1 and never written before) on the
/// burning elite's node of `map` and of a MAP option's `p2` (`MapRoomNode.hasEmeraldKey`, drawn in
/// flames); a REWARD option's `p3`, the row of its key-pair partner plus one (a chest's RELIC item
/// and its SAPPHIRE_KEY item: claiming one forgoes the other, `relicLink`); the Corrupt Heart's
/// `buffCount` in `monsters.aux0`; TheEnding's 5x7 map in the `map` table's rows (its boss row
/// reachable from row 2, the elite's edge into the boss node not drawn as a node edge, as a row-14
/// node's boss edge is not). The CAMPFIRE option RECALL (6) and the REWARD types EMERALD_KEY (6)
/// and SAPPHIRE_KEY (7) were coded since 1.8. Nothing frozen moves: with the final act off (the
/// default) every Act 1-3 observation equals 1.15's apart from `schema_version`, a declared
/// determinism change; an Act-4 fight (a combat episode over Shield and Spear or The Heart, never
/// in training) shows `facing_left` and the Heart's `aux0` with the flag off too.
///
/// 1.17 (track FK-1, 2026-10-07: the free-kill rule's stage 1 behind `sts.free_kill`, off by
/// default; notes/design.md "The free-kill rule"): `scalars` 53-56 (meta columns 1.16 reserved):
/// `free_kill_plays_0..2`, the free-kill set (after the rule-off conditions) as packed bits over
/// the PLAY slots (slot `s` is bit `(s - 1) % 28` of column `53 + (s - 1) / 28`), and
/// `free_kill_flags` (bit 0 END TURN's exemption, bit 1 a rule-off condition holds), written at
/// COMBAT_TURN decisions with the flag on. Nothing frozen moves and nothing is featurized: with
/// the flag off (the default) every observation equals 1.16's apart from `schema_version`, a
/// declared determinism change.
///
/// 1.18 (the free-kill rule's counter relics, the user's decision of 2026-10-07 late evening):
/// `scalars` 57-59 (meta columns 1.17 reserved): `free_kill_exempt_0..2`, the plays exempt from
/// the penalty, packed as 53-55. With `free_kill` off every observation equals 1.17's apart from
/// `schema_version`, a declared determinism change.
///
/// 1.19 (the map paths and next-room bags, the user's design of 2026-10-11;
/// docs/research/2026-10-11-map-paths-spec.md §2): two new observation tables, appended after
/// `mask`, written at every decision of an act or run episode (combat decisions included, as
/// `map` is) and zero in combat episodes. `paths [8, 20] u8` ([`pa`]): row 0 the current map node
/// (zero at Neow and at an act's start before its first MAP choice; the boss node during the
/// boss fight and after it until the next act), row `1 + i` the destination of `options` row `i`
/// when that row is a MAP option, each with what the paths from it to the boss hold (per room
/// type the fewest and most nodes, the monsters and elites before the next rest, the green key's
/// state). `bags [48, 3] i16` ([`bg`]): the public distributions of the encounter the next
/// MONSTER and ELITE room would start, the next `?` room's outcome and the event an EVENT outcome
/// would start (`(bag, id, p)` rows, `p` in 1/10000). Both are functions of the public state and
/// history alone. The ring's budget grows from 8,192 to 8,704 B (8,428 B per step). A static
/// table `encounter_meta [128, 8, 2] i16` ([`em`], beside `monster_meta`; the spec's §2.2b): each
/// encounter's expected monsters as `(monster_id, count × 100)` pairs, so the bags' encounters
/// can be read through the monsters (`static_digest` moves). Nothing frozen moves: every other
/// column equals 1.18's apart from `schema_version`, a declared determinism change.
///
/// 1.20 (Wing Boots in the map paths, the user's decision of 2026-10-11; the spec's §2.1b):
/// `paths` becomes `[8, 22] u8`. `green_key` counts Wing Boots' charges: a node's burning elite
/// is reachable when the fewest flights on a path to it (a drawn edge costs none, a move to any
/// other node of the next row one) are at most the charges left (row 0: the relic's charges now;
/// a MAP option's destination: the charges after that move). Column 20 `needs_wing` (rows 1+i):
/// the move to that option's destination spends a charge. Column 21 `flights_to_burning`: those
/// fewest flights (255 when none reach it or the act has no burning elite; 0 with the key held or
/// the final act off). The room-type counts stay over drawn edges. The ring's step grows to
/// 8,444 B. Without Wing Boots every 1.19 column holds its value; a declared determinism change
/// (`schema_version`, the table's shape).
///
/// 1.21 (the draw odds and the next turn's sampled hands, the user's design of 2026-10-14;
/// notes/design.md "Draw-odds features"; [`crate::sts::draw`]): two new observation tables,
/// appended after `bags`, written at every combat decision (the room in COMBAT) and zero out of
/// combat. `cards_draw [96, 3] i16` ([`cd`]): the rows of `cards`, as `cards_b` is; on a draw-pile
/// row (`loc` DRAW, a known position or a group) the probability that a copy of the row's card is
/// among the next D, D + 3 and 2D cards drawn from the draw pile alone, in 1/10000 (D =
/// `next_hand.next_draw`, `gameHandSize` as it stands at the decision: the next turn's draw): exact
/// hypergeometric over the cards at no public position,
/// 0 or 10000 for a card at a public one; 0 on every other row. `next_hand [16] i16` ([`nh`]):
/// `next_draw` (`player.gameHandSize` as it stands) and the min and max over ten sampled next-turn hands (a
/// fixed-seed sampler over the public multiset in a canonical order: what the hand would hold if
/// the turn ended now) of four card-value totals: all the block, all the attack, and the best
/// block and attack playable within `energy_master`. Both are functions of the public state
/// alone. The ring's step grows to 9,052 B against a budget raised to 9,216 B. The columns live in
/// new tables because the freeze keeps every frozen table's shape (`cards` since v1.0, `scalars`
/// whole since v1.2, whose four reserved columns would not hold nine). Nothing frozen moves: every
/// other column equals 1.20's apart from `schema_version`, a declared determinism change.
///
/// 1.22 (the act-deck table, track T1 of docs/research/2026-10-16-option-xattn-design.md §2.1,
/// with the coordinator's amendments of 2026-10-16: atomic rows, and v1's scope;
/// [`crate::sts::act_deck`]): one new observation table, appended after `next_hand`. `act_deck
/// [64, 8] i16` ([`ad`]): per legal SELECT_CARD or CHOOSE_OPTION action, one row per atomic
/// effect on the master deck, the relics or the max HP (a card added, removed, upgraded or
/// duplicated, a relic obtained, a max HP change, a random effect, a deck grid that follows),
/// rows sorted by slot, one slot's rows in the order the game applies them, zero rows after the
/// last. v1 writes it at the CARD_REWARD, SHOP, DECK_SELECT and BOSS_RELIC decisions of act and
/// run episodes and leaves it zero at every other decision (the events, Neow, the campfire, the
/// reward screen, chests, the map, combat, TERMINAL, combat episodes); the FIGHT and UPGRADE_ALL
/// kinds and the `enc_id` and `p_permille` columns are the layout's for the event tables to come,
/// unused in v1. A function of the public state alone: a random or hidden effect is RANDOM, never
/// a roll. The ring's step grows to 10,076 B against a budget raised to 10,240 B. Nothing frozen
/// moves: every other column equals 1.21's apart from `schema_version`, a declared determinism
/// change.
///
/// 1.23 (the row's derived tables; the env writes what the trainer's jagged runner computed on
/// the device before every leaf pass: docs/research/2026-10-17-graph-keys.md §4,
/// [`crate::derive`]): two observation tables appended after `act_deck`, both functions of the
/// row's other tables as written (no game state, no hidden information: a derived row reads
/// the public tables alone, after the mask). `counts [32] i16` ([`cn`]): per variable token
/// type of the encoding spec the rows that make a token (`monster`, `card`, `power`, `relic`,
/// `potion`, `option`, `room`, `mapnode`, `mapnode_map`, `action`: the featurizer's `exists`
/// rules), and the per-option cross-attention block's per-row upper bounds (`xrows`, `xopt`,
/// `xbase`, `xunit`, `xy`, `xtok`, `xwcard`, `xwrelic`, `xfight`: what `xattn.counts` reports
/// at most, for any kinds list, class rule or statistics; the host tightens by kind and scales
/// the Y tokens). `hashes [24, 2] i32` ([`hs`]): per observation table before `counts`, in
/// canonical order (row `i` is `OBS_TABLES[i]`'s, [`HASHED_TABLES`] of them; the rows past
/// them reserved for tables to come), one 64-bit hash of the row's bytes as written
/// ([`crate::derive::table_hash`]: four multiply-xorshift lanes over the little-endian 8-byte
/// words, seeded per table, the tail zero-padded, a splitmix finalizer), its low and high
/// 32-bit halves as two `i32` columns. The ring's step grows to 10,332 B against a budget raised
/// to 10,752 B. Nothing frozen moves: every other column equals 1.22's apart from
/// `schema_version`, a declared determinism change.
///
/// 1.24 (the thieves' escrow and the fight's permanent gold, behind `sts.gold_escrow`, off by
/// default; reward fix II, docs/research/2026-10-19-persistent-charges-design.md "D's items" and
/// "The observation"): `monsters` 21-22 (columns 1.0 reserved) `stolen_gold` (a Looter's or
/// Mugger's `stolenGold`, its escrow) and `gold_at_risk` (the escrow while the thief's next move
/// is its escape), written at every decision of every episode kind with the flag on
/// ([`mc`]); `events` 28-31 (columns 1.0 reserved) `escrow_lost`, `room_gold_lost`,
/// `room_gold_x100` and `combat_gold_gained`, the step's permanent gold change in parts the
/// trainer can price (the escrow lost to escapes, the room's gold reward forfeited with its
/// expected value, the gold gained in combat), written in act and run episodes with the flag on
/// ([`ev`]); the engine's `Tally` counts the gold gained in combat. No byte is added (the step
/// stays 10,332 B). Nothing frozen moves (named where v1.0's reference had reserved columns):
/// with the flag off every observation and every event equals 1.23's apart from
/// `schema_version` (and the `hashes` rows of the tables that hold it), a declared determinism
/// change; with it on, only the six new columns and the `hashes` rows of `monsters` differ.
///
/// 1.25 (the key forfeit, behind `sts.key_forfeit`, off by default; training only, the user's
/// decision of 2026-10-20; [`crate::sts::forfeit`]): the outcome FORFEIT (12, appended to
/// `E_OUTCOME`: terminated, a loss) ends a final-act run episode at the step after which the three
/// keys can no longer all be held before the Act-3 boss, and `ep_stats` 30 (a column v1.0
/// reserved) `forfeit_keys` names the keys that step made unobtainable (bits 1 ruby, 2 emerald, 4
/// sapphire). No byte is added. Nothing frozen moves: with the flag off every observation, event
/// and outcome equals 1.24's apart from `schema_version` (and the `hashes` rows of the tables that
/// hold it), a declared determinism change; with it on, only the episodes that forfeit differ, from
/// their forfeit step on (its outcome and `ep_stats`; the episode ends there).
///
/// 1.26 (the map's route features and the root, the user's decisions of 2026-11-11;
/// docs/research/2026-11-11-map-route-spec.md §2; [`crate::sts::paths`]): `paths` becomes
/// `[8, 48] u8` ([`pa`]). Columns 22-47, per node: how soon a room of a type comes
/// (`next_<t>_min`, the fewest moves to one; `next_<t>_max`, the most moves when every path meets
/// one), the fights before the first shop and the first campfire, the elites and rests before and
/// after the treasure row, what one path can combine (the most rests and the fewest monsters on a
/// path with at least 1, 2 or 3 elites) and the most elites one path fights right after a rest.
/// **The root:** at every decision with a map before the act's first map click (Neow's decisions
/// and each act's first map screen; until 1.25 a zero row) row 0 is the record of a virtual node
/// below the first row, joined to every node of it: `exists` 1, `symbol` 0, **`row` 0** (a node's
/// is 1-16), `to_boss` one more than a first-row node's. **Wing Boots:** every count column, the
/// 15 of 1.19 (4-18) and the 26 new ones, is now over the paths the player can take with the
/// relic's charges left (a drawn edge is free, a move to any other node of the next row spends
/// one; row 0 the charges now, a MAP option's row the charges after its move): until 1.25 the
/// counts were over drawn edges alone. Without a charged Wing Boots every 1.25 column of every
/// row that is not the root holds its value. The ring's step grows to 10,540 B (the budget
/// stays). A declared determinism change (`schema_version`, the table's shape, the root's rows,
/// the counts under a charged Wing Boots).
///
/// **2.0 (the switch: the observation for four characters, the user's go of 2026-11-23;
/// docs/research/2026-11-22-multichar/switch/README.md §1.2).** The one major version: the
/// Silent, the Defect and the Watcher play beside the Ironclad, and the observation carries what
/// their screens show. What moved in the interface:
/// - `scalars` is `[80] i32` (64 until 1.26): columns 60-65 are named ([`sc`]), 66-79 reserved.
///   `character` (60, the new enum `player_class`: the class the episode plays, written at
///   **every** decision, never 0), and five columns written at combat decisions (a decision for
///   which the env writes the monster and hand rows: a turn, and a select or a choice opened
///   during a fight) and 0 elsewhere: `stance` (61, the new enum `stance`, in the schema's own
///   order, written from the stance's id by name), `last_card_type` (62, the `card_type` of the
///   last card played this combat, 0 before the first), `mantra_gained` (63), `frost_channeled`
///   (64) and `lightning_channeled` (65), the counters the cards' texts read.
/// - One new observation table, `orbs [10, 3] i16` ([`ob`]), **inserted at index 16 of
///   [`OBS_TABLES`]**, after `act_deck` and before the derived tables: row `r` is the player's
///   orb slot `r` (row 0 the orb evoked next), `orb_id` in the new vocabulary `orb` (the
///   generated `OrbId` index + 1: DARK 1, EMPTY 2, FROST 3, LIGHTNING 4, PLASMA 5; an empty slot
///   is an id of its own, 0 is "no slot in this row"), `passive` and `evoke` the two numbers
///   drawn on the orb (after Focus). Written at combat decisions, all zero elsewhere. `counts`
///   and `hashes` move to indices 17 and 18; [`HASHED_TABLES`] is 17, `hashes` row 16 is the
///   table's hash and `counts` names `orb` (20: the rows with an `orb_id`).
/// - Enum values: `select_source_kind` POWER (8; `select_source_id` the power id + 1: every
///   select a power's hook opens), `select_purpose` PLAY (13; Omniscience's grid) and SCRY (14;
///   the Scry grid, whose GRID rows are one per shown card with `pos` its offset from the top
///   of the draw pile and `pos_known`); the new enums `player_class` and `stance` after
///   `deck_change`.
/// - `static_digest` covers every row of every static table again (the port's temporary
///   frozen-row rule is gone).
/// - Whitelisted values in columns that exist (no shape change): `powers.amount2` shows Deva
///   Form's `energyGainAmount` and Echo Form's `cardsDoubledThisTurn`, `powers.card_id` and
///   `card_upgrades` Nightmare's card, `relics.aux0` Emotion Chip's `pulse` at combat decisions
///   (`sts::view::power_amount2`, `power_card`, `relic_public_aux`).
/// - **The refreshed card values** (the user's decision of 2026-11-23, "correct in place": a bug
///   fix, no new column): at every combat decision (a turn and a select alike) the `cards` rows
///   of the hand (HAND) hold the `base_damage`, `damage`, `base_block`, `block` and `magic` the
///   card's own `applyPowers` gives now, not the fields Java cached at the card's last refresh
///   (Thunder Strike's `magic` excepted: the face shows its `baseMagicNumber`); `hand_dmg` is
///   `calculateCardDamage` on that refreshed card, as the game's hover is (`sts::refresh`). The
///   cards in play (LIMBO) keep their fields: their play's values against its target, what the
///   screen shows while the card is played. The engine's state keeps the jar's cached fields.
///   The piles (`mc/pile-values`): on the draw, discard and exhaust piles' rows the field that a
///   state writer's `applyPowers` writes (Body Slam, Mind Blast and Blizzard `base_damage`; Stack,
///   Spirit Shield and Genetic Algorithm `base_block`; Halt `magic`) is the refresh's, every other
///   column and card the cache (a GRID row keeps the fields: the mask resolves its pick by them).
///
/// The ring's step grows to 10,664 B (the budget stays). An Ironclad's episode keeps every 1.26
/// column's value but the refreshed card values (on the rare states where the cache lags:
/// a held Body Slam after a block change, a retained hand after a turn start that draws
/// nothing): its new columns hold `character` 1, the NEUTRAL stance, no orb, zero counters, and
/// `last_card_type`, the one new column that moves in an Ironclad's fight. A declared
/// determinism change (`schema_version`, the wider `scalars`, `character`, `last_card_type`, the
/// new table and its `hashes` row, the refreshed card values).
///
/// 2.1 (the monsters' intents as distributions, stage 3 of the Runic Dome chapter; the user's
/// design of 2026-12-11, docs/research/2026-12-11-runic-dome/intents-table-spec.md §1;
/// [`crate::sts::intents`]): one new observation table and four scalars, written at every combat
/// decision (the room in COMBAT) and zero at every other.
/// - `intents [60, 23] i16` ([`ic`]), **inserted at index 17 of [`OBS_TABLES`]**, after `orbs`
///   and before the derived tables (the raw tables are a prefix: `counts` and `hashes` move to
///   18 and 19, [`HASHED_TABLES`] is 18, `hashes` row 17 is the table's hash): per monster row
///   whose intent the game draws, or would draw but for Runic Dome, the distribution of the
///   move it holds as the player knows it (NOW: one row at `p` 10000 where the intent is on
///   screen, the player's belief under Dome) and of the move after it (NEXT: the script's
///   odds), at most [`INTENT_CAP`] rows each with their true probabilities; a row names the
///   move, its intent icon, the damage it would display now, its hits and
///   `sts_engine::monsters::move_effects`' twelve numbers and four flags. The new enum
///   `intent_when` after `stance`.
/// - `scalars` 66-69 (columns 2.0 reserved): `incoming_exp`, `incoming_max`,
///   `incoming_next_exp`, `incoming_next_max`: the expected and the largest total damage of
///   this turn's moves and of the next turn's, over the uncapped distributions.
/// - `counts` 21 `intent` (a column 2.0 reserved): the `intents` rows with a `move_id`.
/// - A rolled base damage the player has not seen yet (a Louse's bite, a Darkling's Nip) shows
///   as the midpoint of its range in the table and the sums until an intent's number or a hit
///   tells it (`sts_engine::monsters::MonsterKnow::rolled_seen`: not under the player's
///   Intangible, nor a hit that Buffer, Torii or Tungsten Rod flatten); `monsters.intent_dmg`
///   is unaffected.
/// - **Under Runic Dome `monsters.aux0` / `aux1` show what the player can know** (a fix with
///   the table, no new column; the stage 2 review's finding): a whitelisted field that the
///   hidden roll writes on the path of one move (Champ's `forgeTimes`, Bronze Orb's
///   `usedStasis`) told the hidden move; the column is now the field as of the monster's
///   last executed move: Champ's count without the Defensive Stance it holds, Bronze Orb's
///   flag clear while it holds its Stasis ([`crate::sts::view::PublicView::public_aux`]).
///   Without Dome, and for every other field, the columns are as they were.
///
/// Functions of the public state alone (the non-interference tests,
/// `tests/it/sts_intents.rs`). The ring's step grows to 13,424 B against a budget raised to
/// 13,824 B. Every other column equals 2.0's apart from `schema_version` (and the `hashes` row
/// of `scalars`) and, under Runic Dome, those two `aux` fields; a declared determinism change.
///
/// 2.2 (Orange Pellets' three flags; the user's design of 2026-12-08, the switch's design
/// docs/research/2026-12-15-pellets-switch/README.md §1): three BOOL columns **appended** to
/// `relics`, which goes from `[48, 6]` to `[48, 9]`: `need_attack` (6), `need_skill` (7),
/// `need_power` (8), in the game's card-type order.
/// - **The rule.** In the row of an Orange Pellets, at a combat decision (the room in COMBAT),
///   `need_X` is 1 while the relic's flag for that card type is clear: a card of that type is
///   still to be used this turn before the relic removes the player's debuffs
///   (J:relics/OrangePellets.java:11-13, 25-47; the engine's `RelicStatics`). 0 in every other
///   relic's row and at every decision out of combat ([`crate::sts::view::relic_need`]). The
///   bits are the engine's flags as they stand, also at a decision between END TURN and the next
///   turn's start (Well-Laid Plans' retain select, Nilry's Codex's choice: no card use with the
///   hook can come before the reset, so they say nothing of the future there).
/// - **What a decision shows:** 1, 1, 1 at a fight's first decision and after each turn's start
///   (the reset precedes any card); after an Attack and a Skill 0, 0, 1; at a select a card's own
///   action opens, the flags after that card's own use (`onUseCard` runs in `UseCardAction`'s
///   constructor, before any of the card's actions); at a select opened by the card that
///   completes the triple 1, 1, 1 already, while the debuffs are still in `powers` (the removal
///   waits at the bottom of the queue); later in that turn the legs owed toward a second
///   trigger. Two copies (a spec can deal them; no run can) share the flags: both rows show the
///   same bits.
/// - **Public:** a function of the relic held and of the types of the cards used since the
///   turn's start, each of which the player watched (copies and autoplays included). The game
///   draws nothing for them (the relic shows no counter): public as Necronomicon's `activated`
///   is. The out-of-combat zero hides the one value that is not this fight's (the statics keep
///   the last fight's flags until the next battle start).
/// - **Not read by the preview** ([`crate::preview`]): its RELIC event compares the five columns
///   it compared at 2.1, so a play that moves these bits alone emits no event and the S tokens
///   of a network of before are what they were.
///
/// No other column, table, enum or vocabulary changes, and no play. The ring's step grows by
/// 288 B to 13,712 B (the budget stays). `relics` had no reserved column, so this is the second
/// change of a frozen table's shape after 2.0's wider `scalars`
/// (`python/sts_env/tests/test_freeze.py`, `WIDENED`): columns 0-5 keep their index, name and
/// kind. Every other value of the observation equals 2.1's apart from `schema_version` (and the
/// `hashes` rows of `scalars` and `relics`); a declared determinism change.
///
/// 2.3 (the held card's cost; the user, 2026-12-16: "at bare minimum we should include the
/// (possibly changed) energy cost of the card being cloned"): two columns **appended** to
/// `powers`, which goes from `[64, 8]` to `[64, 10]`: `card_cost` (8, INT) and
/// `card_free_to_play_once` (9, BOOL), the held card's raw `cost` and `freeToPlayOnce`, the two
/// fields the `cards` table carries for a card row (`cards.cost`, `cards_b.free_to_play_once`)
/// with the same values: the cost as the card object holds it (X-cost -1, unplayable -2, a
/// changed cost as changed), the flag 1 while the card is free once.
/// - **The rows:** filled where `card_id` is (the held card of a Night Terror power, Nightmare's
///   copy, J:powers/NightmarePower.java:24-25, `makeStatEquivalentCopy` then `resetAttributes`,
///   J:cards/AbstractCard.java:839-864, 2522-2532: the copy keeps the chosen card's `cost` and
///   `freeToPlayOnce`, so Setup or Forethought before Nightmare make three free copies, Madness,
///   Enlightenment's upgrade and Snecko Eye's draws a copy of the changed cost; and of a Stasis
///   power, the Bronze Orb's stolen card, J:powers/StasisPower.java:15-21, the card object
///   itself); 0, 0 on every other power row ([`crate::sts::view::power_card`]). A held cost of
///   0 is told from "no card" by `card_id`, as on an empty `cards` row.
/// - **Public:** Nightmare's card is chosen from the hand, whose rows show both fields; the
///   copy's are the chosen card's at that moment and nothing changes them while the power holds
///   it. The Bronze Orb takes its card out of the draw pile, whose multiset (each card with
///   both fields) is public, before and after.
///   (docs/research/2026-12-11-runic-dome/hidden-information.md section 8.)
/// - **Not read by the preview** ([`crate::preview`]): its POWER events compare the columns
///   they compared at 2.2.
///
/// No other column, table, enum or vocabulary changes, and no play. The ring's step grows by
/// 256 B to 13,968 B, past 2.2's budget of 13,824 B: the budget is raised to 14,336 B (a
/// compile-time cap: what a step costs is [`bytes_per_step`]). `powers` had no reserved
/// column, so this is the third change of a frozen table's shape (after 2.0's `scalars` and
/// 2.2's `relics`; `python/sts_env/tests/test_freeze.py`, `WIDENED`): columns 0-7 keep their
/// index, name and kind. Every other value of the observation equals 2.2's apart from
/// `schema_version` (and the `hashes` rows of `scalars` and `powers`); a declared determinism
/// change.
///
/// The interface's freeze parts (v1.0 combat, v1.1 selects and potions, v1.2 meta, v1.3 M5's
/// appends; DESIGN §7) are not schema minors: part v1.1 froze at 1.4 (the M2 exit),
/// unrenumbered; the meta part (1.8 on) froze as v1.2 at 1.11 (the M3 exit), unrenumbered;
/// 1.12-1.15 froze as v1.3 at 1.15 (the M5 exit), unrenumbered. 1.16-2.3 are not frozen yet.
pub const SCHEMA_VERSION: (u16, u16) = (2, 3);
pub const SCHEMA_VERSION_I32: i32 = SCHEMA_VERSION.0 as i32 * 256 + SCHEMA_VERSION.1 as i32;
/// Per-step budget of the ring (§8, §11): 8,192 B until schema 1.18 (7,980 B used), 8,704 B
/// from 1.19, whose `paths` and `bags` add 448 B (8,428 B used; 8,444 B from 1.20's wider
/// `paths`), 9,216 B from 1.21, whose `cards_draw` and `next_hand` add 608 B (9,052 B used),
/// 10,240 B from 1.22, whose `act_deck` adds 1,024 B (10,076 B used), 10,752 B from 1.23, whose
/// `counts` and `hashes` add 256 B (10,332 B used; 10,540 B from 1.26, whose wider `paths` adds
/// 208 B; 10,664 B from 2.0, whose wider `scalars` adds 64 B and whose `orbs` adds 60 B),
/// 13,824 B from 2.1, whose `intents` adds 2,760 B (13,424 B used; 13,712 B from 2.2, whose
/// wider `relics` adds 288 B), 14,336 B from 2.3, whose wider `powers` adds 256 B (13,968 B
/// used). The budget is a cap checked at compile time; nothing is allocated by it.
pub const BUDGET_BYTES: usize = 14336;

// ---------------------------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dtype {
    I32,
    I16,
    U8,
}

impl Dtype {
    pub const fn size(self) -> usize {
        match self {
            Dtype::I32 => 4,
            Dtype::I16 => 2,
            Dtype::U8 => 1,
        }
    }
    /// numpy dtype string (little-endian).
    pub const fn numpy(self) -> &'static str {
        match self {
            Dtype::I32 => "<i4",
            Dtype::I16 => "<i2",
            Dtype::U8 => "|u1",
        }
    }
}

/// An id vocabulary. Sizes are the allocated sizes of DESIGN §7.4 (jar count + ≥25% headroom);
/// `xtask gen-data` will lock them in `ids.lock` at M0/M1.
#[derive(Debug)]
pub struct Vocab {
    pub name: &'static str,
    pub size: u32,
}

/// A small enum: `values[k]` names code `k`; `n` is the allocated size (≥ `values.len()`).
#[derive(Debug)]
pub struct EnumSpec {
    pub name: &'static str,
    pub n: u32,
    pub values: &'static [&'static str],
}

#[derive(Clone, Copy, Debug)]
pub enum Kind {
    Id(&'static Vocab),
    Int,
    Bool,
    Enum(&'static EnumSpec),
    /// A bit set; the column's doc says which bits.
    Bits,
    /// No value yet: always zero. A later schema version may name it (DESIGN §7.4: columns are
    /// only ever appended, and a reserved column is where a new name may appear).
    Reserved,
}

#[derive(Debug)]
pub struct Column {
    pub name: &'static str,
    pub kind: Kind,
}

/// Where a per-env buffer lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// An observation table: in the ring and in the final pool.
    Obs,
    /// Ring only (events, ep_stats, done flags, final_ref).
    Ring,
    /// Final pool only (`final_gen`).
    Final,
    /// Sent once by `static_tables()`; shape is the whole table, not per env.
    Static,
}

#[derive(Debug)]
pub struct TableSpec {
    pub name: &'static str,
    /// Per-env shape (the whole shape for static tables). Empty = one value per env.
    pub shape: &'static [usize],
    pub dtype: Dtype,
    /// Names the last axis; entries past `columns.len()` are reserved. Empty for `mask`
    /// (described by the action layout) and the scalar buffers.
    pub columns: &'static [Column],
    pub role: Role,
}

impl TableSpec {
    pub const fn elems(&self) -> usize {
        let mut n = 1;
        let mut i = 0;
        while i < self.shape.len() {
            n *= self.shape[i];
            i += 1;
        }
        n
    }
    pub const fn bytes(&self) -> usize {
        self.elems() * self.dtype.size()
    }
}

// ---------------------------------------------------------------------------------------------
// Vocabularies (§7.4)
// ---------------------------------------------------------------------------------------------

pub static V_CARD: Vocab = Vocab {
    name: "card",
    size: 512,
};
pub static V_RELIC: Vocab = Vocab {
    name: "relic",
    size: 256,
};
pub static V_POTION: Vocab = Vocab {
    name: "potion",
    size: 64,
};
pub static V_POWER: Vocab = Vocab {
    name: "power",
    size: 256,
};
pub static V_MONSTER: Vocab = Vocab {
    name: "monster",
    size: 128,
};
pub static V_ENCOUNTER: Vocab = Vocab {
    name: "encounter",
    size: 128,
};
pub static V_MOVE: Vocab = Vocab {
    name: "move",
    size: 1024,
};
pub static V_EVENT: Vocab = Vocab {
    name: "event",
    size: 128,
};
pub static V_EVENT_LABEL: Vocab = Vocab {
    name: "event_label",
    size: 24,
};
pub static V_NEOW_TYPE: Vocab = Vocab {
    name: "neow_type",
    size: 24,
};
pub static V_NEOW_DRAWBACK: Vocab = Vocab {
    name: "neow_drawback",
    size: 8,
};
/// Orb ids (schema 2.0; `orbs.orb_id`): the generated `OrbId` index + 1, the empty slot
/// (`EmptyOrbSlot`) an id of its own; sized by `generated::schema_sizes::ORBS`.
pub static V_ORB: Vocab = Vocab {
    name: "orb",
    size: 8,
};

pub static VOCABS: &[&Vocab] = &[
    &V_CARD,
    &V_RELIC,
    &V_POTION,
    &V_POWER,
    &V_MONSTER,
    &V_ENCOUNTER,
    &V_MOVE,
    &V_EVENT,
    &V_EVENT_LABEL,
    &V_NEOW_TYPE,
    &V_NEOW_DRAWBACK,
    &V_ORB,
];

// ---------------------------------------------------------------------------------------------
// Codes
// ---------------------------------------------------------------------------------------------

/// Decision kinds (§7.1), append-only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum DecisionKind {
    Terminal = 0,
    CombatTurn = 1,
    HandSelect = 2,
    GridSelect = 3,
    CardChoice = 4,
    Neow = 5,
    Map = 6,
    Event = 7,
    MatchGame = 8,
    CombatReward = 9,
    CardReward = 10,
    BossRelic = 11,
    Shop = 12,
    Campfire = 13,
    DeckSelect = 14,
    Chest = 15,
}
pub const DECISION_KIND_COUNT: usize = 16;
pub static E_DECISION_KIND: EnumSpec = EnumSpec {
    name: "decision_kind",
    n: 32,
    values: &[
        "TERMINAL",
        "COMBAT_TURN",
        "HAND_SELECT",
        "GRID_SELECT",
        "CARD_CHOICE",
        "NEOW",
        "MAP",
        "EVENT",
        "MATCH_GAME",
        "COMBAT_REWARD",
        "CARD_REWARD",
        "BOSS_RELIC",
        "SHOP",
        "CAMPFIRE",
        "DECK_SELECT",
        "CHEST",
    ],
};

/// Episode outcome (`outcome u8[N]`, §7.7). Non-zero only at done steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Outcome {
    None = 0,
    /// Run won (the Act 3 boss killed, or Act 4 behind its flag).
    Victory = 1,
    Death = 2,
    /// Combat curriculum ended with the player alive (`stop_after_combat`, terminal).
    CombatWon = 3,
    /// A StopAt goal was reached.
    StopAt = 4,
    DecisionCap = 5,
    TurnCap = 6,
    Unimplemented = 7,
    EngineError = 8,
    /// The player escaped the combat (Smoke Bomb): the combat is over with the player alive,
    /// which the protocol calls COMBAT_WON, but the room gives no reward and nothing was won
    /// (schema 1.2).
    Escaped = 9,
    /// The env's no-forward-progress rule ended the combat as a loss (schema 1.7;
    /// `EnvConfig::stall_turns`): terminated, not a win. The game did not end it: no death was
    /// played out, so nothing that reacts to a death ran (Fairy in a Bottle, Lizard Tail).
    Stalled = 10,
    /// An act episode's act is over with the player alive (schema 1.8; `StsConfig::episode =
    /// act`, the engine's `ACT_END`: where the act transition would start, after the boss
    /// relic screen; notes/archive/m3.review.md item 3): terminated, and the env scores it as the win
    /// (`ep_stats.win` 1, `events.victory` 1).
    ActEnd = 11,
    /// The key forfeit (schema 1.25; `StsConfig::key_forfeit`, training only, off by default): a
    /// final-act run episode in Act 3 ended at the step after which the three keys can no longer
    /// all be held before the Act-3 boss (`sts::forfeit`), so the Heart is out of reach and the
    /// run is lost whatever follows: terminated, a loss (`ep_stats.win` 0, `events.victory` and
    /// `death` 0); `ep_stats.forfeit_keys` names the keys. The game did not end it: the player is
    /// alive, and nothing that reacts to an end ran.
    Forfeit = 12,
}
pub static E_OUTCOME: EnumSpec = EnumSpec {
    name: "outcome",
    n: 16,
    values: &[
        "NONE",
        "VICTORY",
        "DEATH",
        "COMBAT_WON",
        "STOP_AT",
        "DECISION_CAP",
        "TURN_CAP",
        "UNIMPLEMENTED",
        "ENGINE_ERROR",
        "ESCAPED",
        "STALLED",
        "ACT_END",
        "FORFEIT",
    ],
};

/// Per-env, per-step error (`error_code u8[N]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum ErrorCode {
    None = 0,
    /// The action was masked out (or out of range): state unchanged, same observation rewritten,
    /// episode not ended.
    IllegalAction = 1,
    /// The engine panicked (or broke a progress guard): episode truncated and autoreset.
    EngineError = 2,
}
pub static E_ERROR_CODE: EnumSpec = EnumSpec {
    name: "error_code",
    n: 8,
    values: &["NONE", "ILLEGAL_ACTION", "ENGINE_ERROR"],
};

/// `cards.loc` (§7.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Loc {
    None = 0,
    Hand = 1,
    Draw = 2,
    Discard = 3,
    Exhaust = 4,
    Limbo = 5,
    SetAside = 6,
    Selected = 7,
    Deck = 8,
    OfferReward = 9,
    OfferShop = 10,
    OfferChoice = 11,
    Grid = 12,
    Match = 13,
    /// The `group` of a GRID row out of combat whose grid shows new card objects no pile holds
    /// (The Library's twenty: an offer to pick from; schema 1.14).
    OfferGrid = 14,
}
pub static E_LOC: EnumSpec = EnumSpec {
    name: "loc",
    n: 16,
    values: &[
        "NONE",
        "HAND",
        "DRAW",
        "DISCARD",
        "EXHAUST",
        "LIMBO",
        "SET_ASIDE",
        "SELECTED",
        "DECK",
        "OFFER_REWARD",
        "OFFER_SHOP",
        "OFFER_CHOICE",
        "GRID",
        "MATCH",
        "OFFER_GRID",
    ],
};

/// `AbstractMonster.Intent` ordinal + 1 (J:monsters/AbstractMonster.java:1353), then the env's
/// own `HIDDEN` ([`INTENT_HIDDEN`]).
pub static E_INTENT: EnumSpec = EnumSpec {
    name: "intent",
    n: 24,
    values: &[
        "NONE_ROW",
        "ATTACK",
        "ATTACK_BUFF",
        "ATTACK_DEBUFF",
        "ATTACK_DEFEND",
        "BUFF",
        "DEBUFF",
        "STRONG_DEBUFF",
        "DEBUG",
        "DEFEND",
        "DEFEND_DEBUFF",
        "DEFEND_BUFF",
        "ESCAPE",
        "MAGIC",
        "NONE",
        "SLEEP",
        "STUN",
        "UNKNOWN",
        "HIDDEN",
    ],
};

/// `monsters.intent` where the UI draws no intent (schema 1.4): a dying, dead or escaping
/// monster, the player dead, or Runic Dome. Not a Java intent: appended after the ordinals.
pub const INTENT_HIDDEN: i16 = 18;

pub static E_SKIP_MEANING: EnumSpec = EnumSpec {
    name: "skip_meaning",
    n: 8,
    values: &["NONE", "SKIP", "PROCEED", "LEAVE", "CANCEL"],
};

pub static E_SELECT_SOURCE: EnumSpec = EnumSpec {
    name: "select_source_kind",
    n: 16,
    values: &[
        "NONE", "CARD", "RELIC", "POTION", "EVENT", "CAMPFIRE", "SHOP", "NEOW", "POWER",
    ],
};

/// `scalars.select_source_kind` (§7.4 select block): what opened the select. Out of combat
/// (schema 1.8) a deck grid's opener is the room's: an event's (`select_source_id` the event id
/// plus one), a rest site's option (the campfire option's class ordinal plus one: REST 1, SMITH
/// 2, LIFT 3, TOKE 4, DIG 5, RECALL 6), the shop's purge, Neow's; since schema 1.10 a relic's
/// own grid (Astrolabe, Empty Cage, the Bottled relics, Dolly's Mirror) is RELIC with the
/// relic id plus one, in any room. Since schema 2.0 a select a power's hook opens is POWER with
/// the power id plus one (Retain Cards' retain, Tools of the Trade's discard, Foresight's scry:
/// the three powers of the jar that open one; `sts::view::select_origin`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum SelectSourceKind {
    None = 0,
    Card = 1,
    Relic = 2,
    Potion = 3,
    Event = 4,
    Campfire = 5,
    Shop = 6,
    Neow = 7,
    /// A power the player holds, whose hook queued the select's action (schema 2.0).
    Power = 8,
}

/// `scalars.select_purpose` (§7.4 select block): what the picked cards are for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum SelectPurpose {
    None = 0,
    Discard = 1,
    Exhaust = 2,
    Upgrade = 3,
    Remove = 4,
    Transform = 5,
    ToHand = 6,
    ToDrawTop = 7,
    Retain = 8,
    Duplicate = 9,
    Bottle = 10,
    Choose = 11,
    /// Hand cards to the bottom of the draw pile (Forethought; schema 1.9).
    ToDrawBottom = 12,
    /// The picked card is played (Omniscience's grid over the draw pile; schema 2.0).
    Play = 13,
    /// The Scry grid (schema 2.0): the picked cards are discarded, the others stay on top of the
    /// draw pile in their order (J:actions/utility/ScryAction.java:55-66).
    Scry = 14,
}

pub static E_SELECT_PURPOSE: EnumSpec = EnumSpec {
    name: "select_purpose",
    n: 16,
    values: &[
        "NONE",
        "DISCARD",
        "EXHAUST",
        "UPGRADE",
        "REMOVE",
        "TRANSFORM",
        "TO_HAND",
        "TO_DRAW_TOP",
        "RETAIN",
        "DUPLICATE",
        "BOTTLE",
        "CHOOSE",
        "TO_DRAW_BOTTOM",
        "PLAY",
        "SCRY",
    ],
};

pub static E_POWER_OWNER: EnumSpec = EnumSpec {
    name: "power_owner",
    n: 8,
    values: &["PLAYER", "MON0", "MON1", "MON2", "MON3", "MON4", "MON5"],
};

pub static E_OPTION_KIND: EnumSpec = EnumSpec {
    name: "option_kind",
    n: 16,
    values: &[
        "NONE",
        "MAP",
        "EVENT",
        "NEOW",
        "REWARD",
        "SHOP_RELIC",
        "SHOP_POTION",
        "SHOP_PURGE",
        "CAMPFIRE",
        "BOSS_RELIC",
        "CHEST",
        "SINGING_BOWL",
        "MATCH_SLOT",
        "SHOP",
    ],
};

/// The kind of the entity an EVENT option row names (`options.p4`, schema 1.10; its id + 1 is
/// `p5`, in the vocabulary of that kind; `sts::view::named_entity`).
pub static E_OPTION_ENTITY: EnumSpec = EnumSpec {
    name: "option_entity",
    n: 8,
    values: &["NONE", "CARD", "POTION", "RELIC", "ENCOUNTER"],
};

pub static E_ROOM_SYMBOL: EnumSpec = EnumSpec {
    name: "room_symbol",
    n: 16,
    values: &[
        "NONE", "MONSTER", "ELITE", "REST", "SHOP", "TREASURE", "EVENT", "BOSS", "EMERALD",
    ],
};

pub static E_CARD_TYPE: EnumSpec = EnumSpec {
    name: "card_type",
    n: 8,
    values: &["NONE", "ATTACK", "SKILL", "POWER", "STATUS", "CURSE"],
};
pub static E_CARD_RARITY: EnumSpec = EnumSpec {
    name: "card_rarity",
    n: 8,
    values: &[
        "NONE", "BASIC", "SPECIAL", "COMMON", "UNCOMMON", "RARE", "CURSE",
    ],
};
pub static E_CARD_COLOR: EnumSpec = EnumSpec {
    name: "card_color",
    n: 8,
    values: &[
        "NONE",
        "RED",
        "GREEN",
        "BLUE",
        "PURPLE",
        "COLORLESS",
        "CURSE",
    ],
};
pub static E_CARD_TARGET: EnumSpec = EnumSpec {
    name: "card_target",
    n: 8,
    values: &[
        "NONE_ROW",
        "ENEMY",
        "ALL_ENEMY",
        "SELF",
        "NONE",
        "SELF_AND_ENEMY",
        "ALL",
    ],
};
pub static E_RELIC_TIER: EnumSpec = EnumSpec {
    name: "relic_tier",
    n: 16,
    values: &[
        "NONE",
        "DEPRECATED",
        "STARTER",
        "COMMON",
        "UNCOMMON",
        "RARE",
        "SPECIAL",
        "BOSS",
        "SHOP",
    ],
};
pub static E_POTION_RARITY: EnumSpec = EnumSpec {
    name: "potion_rarity",
    n: 8,
    values: &["NONE", "PLACEHOLDER", "COMMON", "UNCOMMON", "RARE"],
};
pub static E_POWER_TYPE: EnumSpec = EnumSpec {
    name: "power_type",
    n: 4,
    values: &["NONE", "BUFF", "DEBUFF"],
};
pub static E_MONSTER_TYPE: EnumSpec = EnumSpec {
    name: "monster_type",
    n: 4,
    values: &["NONE", "NORMAL", "ELITE", "BOSS"],
};

/// The episode sampler of the real game (`ep_stats.sampler_id`, `sts::Sampler`); `NONE` for a
/// game without samplers (the toy fixture).
pub static E_SAMPLER: EnumSpec = EnumSpec {
    name: "sampler",
    n: 16,
    values: &[
        "NONE",
        "UNIFORM",
        "ACT1_STARTER_WEAK",
        "ACT1_STARTER_STRONG",
        "FILE",
    ],
};

/// `act_deck.change` (schema 1.22, [`crate::sts::act_deck`]): one atomic effect of a legal
/// SELECT_CARD or CHOOSE_OPTION action on the master deck, the relics or the max HP, in the
/// coordinator's order (2026-10-16, the three named deferred kinds appended the same day). NONE is
/// never written (an action that changes none of them has no row). A relic given up has no kind (v1: Black Blood's ADD_RELIC row stands for the
/// starter swap, Burning Blood leaving).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum DeckChange {
    None = 0,
    /// The row's `card_id` with `upgrades` joins the deck (an offered card, a relic's `onEquip`
    /// curse).
    AddCard = 1,
    /// The row's card (`card_id`, `upgrades`) leaves the deck.
    RemoveCard = 2,
    /// The row's card is upgraded to `upgrades` (one copy).
    UpgradeCard = 3,
    /// Every card that `canUpgrade()` (not a CURSE or STATUS, not upgraded; Searing Blow always)
    /// gains one upgrade; no payload. Unused in v1.
    UpgradeAll = 4,
    /// A copy of the row's card (its upgrades after the obtain) joins the deck.
    DuplicateCard = 5,
    /// The row's `relic_id` is obtained (its `onEquip`'s effects are the rows that follow).
    AddRelic = 6,
    /// The max HP changes by `max_hp_delta`.
    MaxHp = 7,
    /// The action starts a fight against `enc_id`: `p_permille` is the probability of that
    /// encounter given the action, so an action's FIGHT rows sum to at most 1000 and the rest is
    /// no fight. Unused in v1.
    Fight = 8,
    /// A random or hidden effect (a random card or relic, a transform, a reward screen's random
    /// relics or cards); no payload. The action's other rows are what happens whatever the roll.
    Random = 9,
    /// A later choice the action opens carries the rest of the change: a deck grid of more than
    /// one pick (Empty Cage's two removals; the count is the opener's), or a choice of no kind
    /// below; no payload. The three named deferred kinds below mean exactly one pick.
    Deferred = 10,
    /// A one-pick REMOVE deck grid the action opens carries the rest of the change (the shop's
    /// purge); no payload.
    DeferredRemove = 11,
    /// A one-pick UPGRADE deck grid follows (the campfire's Smith, when campfires enter); no
    /// payload. Unused in v1.
    DeferredUpgrade = 12,
    /// A one-pick DUPLICATE deck grid follows (Dolly's Mirror); no payload.
    DeferredDuplicate = 13,
}
pub static E_DECK_CHANGE: EnumSpec = EnumSpec {
    name: "deck_change",
    n: 16,
    values: &[
        "NONE",
        "ADD_CARD",
        "REMOVE_CARD",
        "UPGRADE_CARD",
        "UPGRADE_ALL",
        "DUPLICATE_CARD",
        "ADD_RELIC",
        "MAX_HP",
        "FIGHT",
        "RANDOM",
        "DEFERRED",
        "DEFERRED_REMOVE",
        "DEFERRED_UPGRADE",
        "DEFERRED_DUPLICATE",
    ],
};

/// `scalars.character` (schema 2.0): the class the episode plays, `AbstractPlayer.PlayerClass`'s
/// ordinal + 1 (J:characters/AbstractPlayer.java, the generated `PlayerClass`). Never 0 in an
/// observation of the real game (NONE is the toy fixture's).
pub static E_PLAYER_CLASS: EnumSpec = EnumSpec {
    name: "player_class",
    n: 8,
    values: &["NONE", "IRONCLAD", "THE_SILENT", "DEFECT", "WATCHER"],
};

/// `scalars.stance` codes (schema 2.0), in the schema's own order: 0 is the Neutral stance
/// (every character's but the Watcher's, and hers at a fight's start), so a zero column is a
/// true value. Written from the stance's id by name ([`stance_code`]): neither the generated
/// `StanceId`'s order (sorted by id: Calm, Divinity, Neutral, Wrath) nor the engine's byte
/// (`PlayerStance`, the id's index xor Neutral's) is this order.
pub const STANCE_NEUTRAL: i32 = 0;
pub const STANCE_CALM: i32 = 1;
pub const STANCE_WRATH: i32 = 2;
pub const STANCE_DIVINITY: i32 = 3;
pub static E_STANCE: EnumSpec = EnumSpec {
    name: "stance",
    n: 8,
    values: &["NEUTRAL", "CALM", "WRATH", "DIVINITY"],
};

/// `intents.when` codes (schema 2.1): which of a monster's moves a row describes.
pub const INTENT_WHEN_NOW: i16 = 1;
pub const INTENT_WHEN_NEXT: i16 = 2;
pub static E_INTENT_WHEN: EnumSpec = EnumSpec {
    name: "intent_when",
    n: 4,
    values: &["NONE", "NOW", "NEXT"],
};

/// The `scalars.stance` code of a stance, by name.
pub const fn stance_code(id: sts_engine::generated::ids::StanceId) -> i32 {
    use sts_engine::generated::ids::StanceId;
    match id {
        StanceId::Neutral => STANCE_NEUTRAL,
        StanceId::Calm => STANCE_CALM,
        StanceId::Wrath => STANCE_WRATH,
        StanceId::Divinity => STANCE_DIVINITY,
    }
}

/// The `scalars.character` code of a class: its ordinal + 1.
pub const fn player_class_code(class: sts_engine::generated::enums::PlayerClass) -> i32 {
    class as i32 + 1
}

pub static E_VERB: EnumSpec = EnumSpec {
    name: "verb",
    n: crate::layout::Verb::COUNT as u32,
    values: &crate::layout::Verb::NAMES,
};

pub static ENUMS: &[&EnumSpec] = &[
    &E_DECISION_KIND,
    &E_OUTCOME,
    &E_ERROR_CODE,
    &E_LOC,
    &E_INTENT,
    &E_SKIP_MEANING,
    &E_SELECT_SOURCE,
    &E_SELECT_PURPOSE,
    &E_POWER_OWNER,
    &E_OPTION_KIND,
    &E_ROOM_SYMBOL,
    &E_CARD_TYPE,
    &E_CARD_RARITY,
    &E_CARD_COLOR,
    &E_CARD_TARGET,
    &E_RELIC_TIER,
    &E_POTION_RARITY,
    &E_POWER_TYPE,
    &E_MONSTER_TYPE,
    &E_VERB,
    &E_SAMPLER,
    &E_OPTION_ENTITY,
    &E_DECK_CHANGE,
    &E_PLAYER_CLASS,
    &E_STANCE,
    &E_INTENT_WHEN,
];

// ---------------------------------------------------------------------------------------------
// Columns
// ---------------------------------------------------------------------------------------------

const INT: Kind = Kind::Int;
const BOOL: Kind = Kind::Bool;
const BITS: Kind = Kind::Bits;
const RESERVED: Kind = Kind::Reserved;

/// Declares a column list and a module of index constants from one table; the indices are
/// checked at compile time against the positions.
macro_rules! columns {
    ($(#[$m:meta])* mod $modname:ident; static $arr:ident; $($idx:literal $cname:ident = $name:literal : $kind:expr;)*) => {
        $(#[$m])*
        pub mod $modname {
            $(pub const $cname: usize = $idx;)*
            /// Number of declared columns (named, or declared reserved).
            pub const NAMED: usize = [$($idx),*].len();
        }
        pub static $arr: &[Column] = &[$(Column { name: $name, kind: $kind }),*];
        const _: () = {
            let idx: &[usize] = &[$($idx),*];
            let mut i = 0;
            while i < idx.len() {
                assert!(idx[i] == i, "column index out of order");
                i += 1;
            }
        };
    };
}

columns! {
    /// `scalars [80] i32` (64 until schema 1.26). Columns 0..32 are the combat subset (frozen at
    /// M1, the select block 18..28 at M2), 32..64 the meta subset (frozen at M3, except the
    /// columns combat writes, 32..35 and 36, frozen at M2), 64..80 schema 2.0's (60-65 named;
    /// 66-69 named by 2.1; 70-79 reserved). `select_source_id` is an untyped int: its
    /// vocabulary is the source kind's (DESIGN §7.4).
    mod sc; static SCALAR_COLUMNS;
    0 DECISION_KIND = "decision_kind": Kind::Enum(&E_DECISION_KIND);
    1 SCHEMA_VERSION = "schema_version": INT;
    2 ACT = "act": INT;
    3 FLOOR = "floor": INT;
    4 HP = "hp": INT;
    5 MAX_HP = "max_hp": INT;
    6 BLOCK = "block": INT;
    7 ENERGY = "energy": INT;
    8 ENERGY_MASTER = "energy_master": INT;
    9 TURN = "turn": INT;
    10 CARDS_PLAYED = "cards_played_this_turn": INT;
    11 ATTACKS_PLAYED = "attacks_played_this_turn": INT;
    12 HAND_SIZE = "hand_size": INT;
    13 DRAW_SIZE = "draw_size": INT;
    14 DISCARD_SIZE = "discard_size": INT;
    15 EXHAUST_SIZE = "exhaust_size": INT;
    16 FROZEN_EYE = "frozen_eye": BOOL;
    17 RUNIC_DOME = "runic_dome": BOOL;
    // The select block (18–27; v1.1): zero except at HAND_SELECT, GRID_SELECT and CARD_CHOICE.
    // Source: the card being played (CARD, `card_id` + 1), or the relic (RELIC, `relic_id` + 1)
    // or potion (POTION, `potion_id` + 1) whose own action opened the screen (Gambling Chip,
    // Gambler's Brew, Elixir, Liquid Memories, Nilry's Codex, the Attack, Skill and Power
    // potions); NONE (0) if neither. At CARD_CHOICE: purpose CHOOSE, `select_min` =
    // `select_max` = 1, and SKIP (`select_can_cancel`, `skip_meaning` SKIP) while the screen's
    // skip button is shown. Purpose: what the opening action does with the picks (NONE
    // for an action the env does not name). `select_max` is Java's count (`numCardsToSelect`,
    // `numCards`: 99 for "any number"), `select_min` the fewest picks after which the screen's
    // confirm is enabled (a plain grid closes itself at `select_max`), `select_picked` the
    // picks so far. `select_can_pick_zero`: CONFIRM with no pick (`select_min` = 0).
    // `select_can_cancel` and `skip_meaning` (CANCEL at a hand or grid select, SKIP at a card
    // choice): SKIP is legal. The mask is the authority on what is legal.
    18 SEL_SOURCE_KIND = "select_source_kind": Kind::Enum(&E_SELECT_SOURCE);
    19 SEL_SOURCE_ID = "select_source_id": INT;
    20 SEL_PURPOSE = "select_purpose": Kind::Enum(&E_SELECT_PURPOSE);
    21 SEL_MIN = "select_min": INT;
    22 SEL_MAX = "select_max": INT;
    23 SEL_PICKED = "select_picked": INT;
    24 SEL_ANY_NUMBER = "select_any_number": BOOL;
    25 SEL_CAN_CANCEL = "select_can_cancel": BOOL;
    26 SEL_CAN_PICK_ZERO = "select_can_pick_zero": BOOL;
    27 SKIP_MEANING = "skip_meaning": Kind::Enum(&E_SKIP_MEANING);
    28 DAMAGE_TAKEN_COMBAT = "damage_taken_this_combat": INT;
    29 HP_LOST_COMBAT = "hp_lost_this_combat": INT;
    30 DISCARDED_THIS_TURN = "discarded_this_turn": INT;
    31 OBS_OVERFLOW = "obs_overflow": INT;
    32 GOLD = "gold": INT;
    33 DECK_SIZE = "deck_size": INT;
    34 POTION_SLOTS = "potion_slots": INT;
    // 35: `content_mask_id` until 1.3; reserved from 1.4 (`ep_stats.content_mask_id` keeps it).
    35 RESERVED35 = "": RESERVED;
    36 ROOM_KIND = "room_kind": Kind::Enum(&E_ROOM_SYMBOL);
    37 ACT_BOSS_ID = "act_boss_id": Kind::Id(&V_ENCOUNTER);
    38 EVENT_ID = "event_id": Kind::Id(&V_EVENT);
    39 EVENT_SCREEN = "event_screen": INT;
    40 PURGE_COST = "purge_cost": INT;
    // 41 (schema 1.5): `AbstractDungeon.ascensionLevel`, the episode's level (0-20; the top panel
    // shows it). Written at every decision.
    41 ASCENSION = "ascension": INT;
    // 42 (schema 1.7): the no-forward-progress rule's count (`EnvConfig::stall_turns`): the player
    // turns of this combat since its progress signature last changed, read at the start of each
    // turn (0 at turn 1, and always 0 while the rule is off). Public: the signature is made of
    // values the observation shows. The env writes it at every decision.
    42 NO_PROGRESS_TURNS = "no_progress_turns": INT;
    // 43-47 (schema 1.11): the run's history-determined counters, written at every decision of
    // act and combat episodes alike (a combat scenario shows its row's two pity counters, which
    // are `CombatSpec` fields, and an act's start chances: the spec carries no `?` chances).
    // Public as functions of what the player saw (notes/archive/m3.review.md items 25, 27). 43-45: the `?` room's
    // running chances (`EventHelper.MONSTER_CHANCE`, `SHOP_CHANCE`, `TREASURE_CHANCE`, f32;
    // J:helpers/EventHelper.java:92-194), each as the integer per mille of the float, rounded to
    // nearest (`view::per_mille`: 100, 30 and 20 at an act's start; +100, +30, +20 per `?` roll
    // with another outcome, back to the start value on its own). The elite chance is left out:
    // no roll reads it outside the DeadlyEvents mod. 46: `cardBlizzRandomizer` (5 at a run's
    // start, −1 per COMMON reward card down to −40, 5 on a RARE; J:dungeons/AbstractDungeon.java:
    // 1529-1596; also 5 on a RARE of `getColorlessRewardCards`, :1503, Act 3's Sensory Stone, not
    // ported). 47: `blizzardPotionMod` (0 at an act's start, +10 per potion roll without a drop,
    // −10 per drop; J:rooms/AbstractRoom.java:669-700).
    43 EVENT_CHANCE_MONSTER = "event_chance_monster": INT;
    44 EVENT_CHANCE_SHOP = "event_chance_shop": INT;
    45 EVENT_CHANCE_TREASURE = "event_chance_treasure": INT;
    46 CARD_BLIZZ_RANDOMIZER = "card_blizz_randomizer": INT;
    47 BLIZZARD_POTION_MOD = "blizzard_potion_mod": INT;
    // 48-52 (schema 1.16, the final act; written at every decision of every episode kind, 0 with
    // the final act off but for `facing_left` in an Act-4 fight). 48: `Settings.isFinalActAvailable`
    // (the run's `final_act` setting: the top panel draws the three key slots, J:ui/panels/
    // TopPanel.java:1214-1290). 49-51: `Settings.hasRubyKey`, `hasEmeraldKey`, `hasSapphireKey`
    // (each drawn in its slot once obtained: the campfire's Recall, the burning elite's
    // EMERALD_KEY reward, a chest's SAPPHIRE_KEY reward taken instead of its relic). 52: while the
    // player has Surrounded (Act 4's Shield and Spear), whether the player faces left
    // (`flipHorizontal`, drawn as the sprite's direction): a monster on the side the player faces
    // away from gets Back Attack (J:monsters/AbstractMonster.java:1207-1213; the player turns to a
    // targeted card's monster); 0 without Surrounded.
    48 FINAL_ACT = "final_act": BOOL;
    49 RUBY_KEY = "ruby_key": BOOL;
    50 EMERALD_KEY = "emerald_key": BOOL;
    51 SAPPHIRE_KEY = "sapphire_key": BOOL;
    52 FACING_LEFT = "facing_left": BOOL;
    // 53-56 (schema 1.17, the free-kill rule's export behind `sts.free_kill`, off by default;
    // notes/design.md "The free-kill rule"; `sts_engine::free_kill`): written at COMBAT_TURN
    // decisions with the flag on, 0 otherwise. 53-55: the free-kill set (after the rule-off
    // conditions) as a mask over the PLAY slots, packed: PLAY slot `s` (1..=70) is bit
    // `(s - 1) % 28` of column `53 + (s - 1) / 28` (hand rows 0-3, 4-7, 8-9; a hand row's seven
    // slots are seven consecutive bits, no target first). 56: bit 0 END TURN's exemption (END
    // TURN itself wins at the turn's end: Stone Calendar at 7, a The Bomb at 1, poison at or above
    // every remaining enemy's HP), bit 1 a rule-off condition holds (the set is then empty).
    // Public: a function of the public state (the leak test, `sts_engine::free_kill`).
    53 FREE_KILL_PLAYS_0 = "free_kill_plays_0": BITS;
    54 FREE_KILL_PLAYS_1 = "free_kill_plays_1": BITS;
    55 FREE_KILL_PLAYS_2 = "free_kill_plays_2": BITS;
    56 FREE_KILL_FLAGS = "free_kill_flags": BITS;
    // 57-59 (schema 1.18, the counter relics: the user, 2026-10-07 late evening): the plays exempt
    // from the free-kill penalty, packed as 53-55 (PLAY slot `s` is bit `(s - 1) % 28` of column
    // `57 + (s - 1) / 28`): while Pen Nib, Nunchaku, Ink Bottle or Sundial is held, the plays that
    // advance its counter (attacks; any card under Ink Bottle or Sundial) and do not kill for sure.
    // Written with 53-56 (COMBAT_TURN, the flag on, the rule on), 0 otherwise.
    57 FREE_KILL_EXEMPT_0 = "free_kill_exempt_0": BITS;
    58 FREE_KILL_EXEMPT_1 = "free_kill_exempt_1": BITS;
    59 FREE_KILL_EXEMPT_2 = "free_kill_exempt_2": BITS;
    // 60-65 (schema 2.0, the switch; docs/research/2026-11-22-multichar/switch/README.md §1.2).
    // 60: the class the episode plays (`player_class`: the player's sprite), written at every
    // decision of every episode kind, never 0. 61-65 are written at **combat decisions** (a
    // decision for which the env writes the monster and hand rows: a turn, and a select or a
    // choice opened during a fight) and are 0 at every other decision, the reward screen after
    // the fight included (Java keeps the stance and the counters on their objects until the next
    // room, J:dungeons/AbstractDungeon.java:1779-1781; the observation does not). 61: the
    // player's stance (`stance`: NEUTRAL 0; the stance's particles and its tooltip on the
    // player). 62: the type of the last card played this combat (`card_type`;
    // `cardsPlayedThisCombat`'s last entry, J:actions/GameActionManager.java; 0 before the
    // fight's first card; the player played it, and Follow-Up, Crush Joints, Sash Whip and
    // Sanctity glow when it holds). 63: the Mantra gained this combat
    // (`GameActionManager.mantraGained`: Brilliance's text prints it). 64, 65: the Frost and
    // the Lightning orbs channelled this combat (`orbsChanneledThisCombat` by class: Blizzard's
    // and Thunder Strike's texts print them).
    60 CHARACTER = "character": Kind::Enum(&E_PLAYER_CLASS);
    61 STANCE = "stance": Kind::Enum(&E_STANCE);
    62 LAST_CARD_TYPE = "last_card_type": Kind::Enum(&E_CARD_TYPE);
    63 MANTRA_GAINED = "mantra_gained": INT;
    64 FROST_CHANNELED = "frost_channeled": INT;
    65 LIGHTNING_CHANNELED = "lightning_channeled": INT;
    // 66-69 (schema 2.1; columns 2.0 reserved; [`crate::sts::intents`]): the damage the monsters'
    // moves would deal the player before block, summed over the monsters that write `intents`
    // rows (that table's doc: an unaudited class and a monster whose current move this game did
    // not see set under Runic Dome write none and add nothing), **from the uncapped
    // distributions**, each term a move's `dmg x hits` as its row holds them (`intents.dmg`,
    // `intents.hits`: the number displayed now, the midpoint for a rolled amount the player has
    // not seen). Written at combat decisions, 0 at every other. 66: the expected total of this
    // turn's moves (NOW): the sum over monsters and outcomes of `p x dmg x hits` with the exact
    // probabilities, rounded to nearest (half away from zero). 67: the largest total: the sum
    // over monsters of the largest `dmg x hits` among the outcomes with `p > 0`. Where every
    // intent is on screen (no Runic Dome) both are the sum of `monsters.intent_dmg x
    // intent_hits` over those monsters. 68, 69: the same for the moves after them (NEXT); a
    // current move with no successor (an escape, a split, an explosion) counts as no damage.
    66 INCOMING_EXP = "incoming_exp": INT;
    67 INCOMING_MAX = "incoming_max": INT;
    68 INCOMING_NEXT_EXP = "incoming_next_exp": INT;
    69 INCOMING_NEXT_MAX = "incoming_next_max": INT;
}

columns! {
    /// `cards [96, 15] i16`. Rows 0..10 are hand positions; see §7.4 for the row priority. Rows
    /// 10.. are, in this order: the GRID rows of a GRID_SELECT (the grid's cards grouped by key, a
    /// picked and an unpicked copy in different groups; `group` = the `loc` code of the pile the
    /// grid shows); at a CARD_CHOICE the reward cards (OFFER_CHOICE, one row each, `pos` = their
    /// index on the screen); at a HAND_SELECT the picked hand cards (SELECTED, `pos` = pick order);
    /// the cards the select's action holds out of their pile while the screen is up (SET_ASIDE:
    /// Armaments' and Dual Wield's ineligible hand cards, Exhume's Exhumes); the cards in play
    /// (LIMBO); the draw-pile cards whose position is public (DRAW, `pos` = offset from the top, 0
    /// = the next card drawn, `pos_known` = 1), top first; the grouped draw (its other cards),
    /// discard and exhaust piles. `count` is 1 for an ungrouped row. `pos` is −1 where no position
    /// is public (every group). `base_damage` .. `magic` are the card's fields, except on the
    /// HAND rows at a combat decision, which hold them as the card's own `applyPowers` gives them
    /// now (schema 2.0, `sts::refresh`; Thunder Strike's `magic` the field), and the DRAW, DISCARD
    /// and EXHAUST rows of the seven state writers, whose written field is the refresh's
    /// (`sts::refresh::pile_field`; the piles' groups are the shown rows'). GRID and LIMBO rows
    /// keep the fields.
    mod cc; static CARD_COLUMNS;
    0 CARD_ID = "card_id": Kind::Id(&V_CARD);
    1 LOC = "loc": Kind::Enum(&E_LOC);
    2 POS = "pos": INT;
    3 COUNT = "count": INT;
    4 UPGRADES = "upgrades": INT;
    5 COST = "cost": INT;
    6 COST_FOR_TURN = "cost_for_turn": INT;
    7 BASE_DAMAGE = "base_damage": INT;
    8 DAMAGE = "damage": INT;
    9 BASE_BLOCK = "base_block": INT;
    10 BLOCK = "block": INT;
    11 MAGIC = "magic": INT;
    12 MISC = "misc": INT;
    13 PRICE = "price": INT;
    14 GROUP = "group": INT;
}

columns! {
    /// `cards_b [96, 12] u8`: the booleans of the same rows. `eligible`: at COMBAT_TURN a hand
    /// row with a legal PLAY (= `playable_now`); at a select, a row whose SELECT_CARD is legal.
    /// `pos_known`: a draw-pile card at a public position (`pos` its offset from the top).
    /// `selected`: a SELECTED row, or a GRID group of picked copies.
    mod cb; static CARD_B_COLUMNS;
    0 ELIGIBLE = "eligible": BOOL;
    1 PLAYABLE_NOW = "playable_now": BOOL;
    2 COST_MODIFIED = "cost_modified": BOOL;
    3 COST_MODIFIED_FOR_TURN = "cost_modified_for_turn": BOOL;
    4 FREE_TO_PLAY_ONCE = "free_to_play_once": BOOL;
    5 ETHEREAL = "ethereal": BOOL;
    6 EXHAUST = "exhaust": BOOL;
    7 RETAIN = "retain": BOOL;
    8 INNATE = "innate": BOOL;
    9 POS_KNOWN = "pos_known": BOOL;
    10 BOTTLED = "bottled": BOOL;
    11 SELECTED = "selected": BOOL;
}

columns! {
    /// `hand_dmg [10, 6] i16`: `calculateCardDamage` per hand attack × card-targetable monster
    /// row, on the card as its own `applyPowers` leaves it (the game's hover; schema 2.0,
    /// `sts::refresh`), at COMBAT_TURN only; −1 otherwise (§7.5), HAND_SELECT and GRID_SELECT
    /// included (no card can be played there).
    mod hd; static HAND_DMG_COLUMNS;
    0 T0 = "tgt0": INT;
    1 T1 = "tgt1": INT;
    2 T2 = "tgt2": INT;
    3 T3 = "tgt3": INT;
    4 T4 = "tgt4": INT;
    5 T5 = "tgt5": INT;
}

columns! {
    /// `monsters [6, 24] i16`: the non-gone monsters (not dead, not escaped) in Java list order;
    /// row `r` is the PLAY/USE_POTION target row `r`.
    ///
    /// The intent columns show what the UI draws (J:monsters/AbstractMonster.java:782-792,
    /// 824-846): `intent` is the displayed intent (Java ordinal + 1); `intent_dmg` the number on
    /// an attack intent (per hit) and `intent_hits` its multiplier (1 for a single hit), both 0
    /// for any other intent. Where the UI draws no intent (a dying, dead or escaping monster, the
    /// player dead, or Runic Dome, unless the research-only `sts.dome_intents_shown` draws them
    /// as without it) the three are masked as (`HIDDEN`, 0, 0): a dying monster's
    /// `intentDmg` depends on death timing (DESIGN §7.4). `UNKNOWN` is a drawn intent of its own
    /// (the "?", e.g. of a slime about to split, Hexaghost's Activate or Gremlin Wizard's charge). `last_move_*` are the moves the monster
    /// executed (move id + 1, most recent first; 0 = none), `turns_taken` its turns so far.
    ///
    /// `spawn` is the dense rank of the monster's spawn handle among the members of the monster
    /// list (0 for the earliest built), not the handle itself: Exordium Wildlife burns handles on
    /// the candidates it discards (M1 plan Decision 4). `aux0`/`aux1` hold whitelisted public AI
    /// history, per class (M1 plan Decision 11): SlaverRed `aux0` = `usedEntangle` (it has used
    /// its net, which can fall outside the three `last_move_*`); since schema 1.3 Hexaghost
    /// `aux0` = `orbActiveCount` (its lit orbs) and The Guardian `aux0` = `isOpen` (offensive
    /// mode), `aux1` = `dmgThreshold` (ModeShift's next starting amount: derivable from the
    /// public history, 30 + 10 × the shifts seen); 0 for every other class. Under Runic Dome
    /// (schema 2.1) a field the hidden roll writes on one move's path (Champ's `forgeTimes`,
    /// Bronze Orb's `usedStasis`) shows its value as of the monster's last executed move
    /// (`view::PublicView::public_aux`).
    ///
    /// The thieves' escrow (schema 1.24, written only with `sts.gold_escrow`, else 0; the reward
    /// fix II design, docs/research/2026-10-19-persistent-charges-design.md "The observation"):
    /// `stolen_gold` is a Looter's or Mugger's `stolenGold` (J:monsters/exordium/Looter.java:48,
    /// 99, 134; J:monsters/city/Mugger.java:46, 97, 136), the gold it holds: each hit adds
    /// `min(goldAmt, gold)` (15 a hit, 20 from A17) before its DamageAction takes it, a death
    /// returns it as the room's STOLEN_GOLD reward (Looter.java:177-179, Mugger.java:168-170), an
    /// escape keeps it; 0 for every other class. Public: the sum of the gold the player saw that
    /// thief take. `gold_at_risk` is `stolen_gold` while the thief's next move is its escape
    /// (intent ESCAPE, which only its Smoke Bomb's SetMoveAction sets: Looter.java:118,
    /// Mugger.java:120) and it is neither dying nor escaping, else 0; written under Runic Dome
    /// too, where the intent shows HIDDEN: an executed SMOKE_BOMB (`last_move_1`) is always
    /// followed by ESCAPE ([`crate::sts::view::monster_escrow`]).
    mod mc; static MONSTER_COLUMNS;
    0 MONSTER_ID = "monster_id": Kind::Id(&V_MONSTER);
    1 SPAWN = "spawn": INT;
    2 LIST_POS = "list_pos": INT;
    3 HP = "hp": INT;
    4 MAX_HP = "max_hp": INT;
    5 BLOCK = "block": INT;
    6 INTENT = "intent": Kind::Enum(&E_INTENT);
    7 INTENT_DMG = "intent_dmg": INT;
    8 INTENT_HITS = "intent_hits": INT;
    9 HALF_DEAD = "half_dead": BOOL;
    10 DYING = "dying": BOOL;
    11 ESCAPING = "escaping": BOOL;
    12 MINION = "minion": BOOL;
    13 CARD_TARGETABLE = "card_targetable": BOOL;
    14 POTION_TARGETABLE = "potion_targetable": BOOL;
    15 MOVE1 = "last_move_1": Kind::Id(&V_MOVE);
    16 MOVE2 = "last_move_2": Kind::Id(&V_MOVE);
    17 MOVE3 = "last_move_3": Kind::Id(&V_MOVE);
    18 TURNS_TAKEN = "turns_taken": INT;
    19 AUX0 = "aux0": INT;
    20 AUX1 = "aux1": INT;
    21 STOLEN_GOLD = "stolen_gold": INT;
    22 GOLD_AT_RISK = "gold_at_risk": INT;
}

columns! {
    /// `powers [64, 8] i16`, in list order per owner (the player first, then the monster rows).
    /// `just_applied` is public for Vulnerable, Weak and Frail (it decides whether the power ticks
    /// down at the next end of round) and 0 for every other power. `amount2` is the tooltip's
    /// second number where the env whitelists one (schema 1.3: Combust's `hpLoss`; 1.10:
    /// Panache's and The Bomb's `damage`; 2.0: Deva Form's `energyGainAmount` and Echo Form's
    /// `cardsDoubledThisTurn`), else 0.
    /// `power_type` is the power object's own `type` (Java ordinal + 1: BUFF 1, DEBUFF 2), which
    /// is per instance: negative Strength is a DEBUFF. `card_id`, `card_upgrades` (1.13): the
    /// card a power holds, which its tooltip names (StasisPower's: the Bronze Orb's stolen card;
    /// 2.0: Nightmare's, the card it adds next turn), its id + 1 and upgrades; 0 for every other
    /// power. `card_cost`, `card_free_to_play_once` (2.3, appended): that card's raw `cost` and
    /// `freeToPlayOnce`, as `cards.cost` and `cards_b.free_to_play_once` show a card (X-cost -1,
    /// unplayable -2; Nightmare's copy keeps the chosen card's changed cost and free flag); 0 for
    /// every other power (`sts::view::power_card`).
    mod pc; static POWER_COLUMNS;
    0 OWNER = "owner": Kind::Enum(&E_POWER_OWNER);
    1 POWER_ID = "power_id": Kind::Id(&V_POWER);
    2 AMOUNT = "amount": INT;
    3 AMOUNT2 = "amount2": INT;
    4 JUST_APPLIED = "just_applied": BOOL;
    5 POWER_TYPE = "power_type": Kind::Enum(&E_POWER_TYPE);
    6 CARD_ID = "card_id": Kind::Id(&V_CARD);
    7 CARD_UPGRADES = "card_upgrades": INT;
    8 CARD_COST = "card_cost": INT;
    9 CARD_FREE_TO_PLAY_ONCE = "card_free_to_play_once": BOOL;
}

columns! {
    /// `potions [5, 8] i16`, one row per slot (`slot_exists` for the player's slots, 3 for the
    /// Ironclad). `can_use_now`: some USE_POTION of the slot is legal (COMBAT_TURN only);
    /// `can_discard`: its DISCARD_POTION is legal; `potency` the instance's `getPotency()` (the
    /// A0 value, doubled under Sacred Bark). Frozen in v1.1 (the M2 exit).
    mod po; static POTION_COLUMNS;
    0 SLOT_EXISTS = "slot_exists": BOOL;
    1 POTION_ID = "potion_id": Kind::Id(&V_POTION);
    2 CAN_USE_NOW = "can_use_now": BOOL;
    3 TARGET_REQUIRED = "target_required": BOOL;
    4 CAN_DISCARD = "can_discard": BOOL;
    5 POTENCY = "potency": INT;
}

columns! {
    /// `options [32, 12] i16`. `content_id`'s vocabulary depends on `kind` (§7.4), and so do
    /// `p0..p6` (`sts::view::OptionPublic` documents them per kind; an EVENT row's `p5` is an id
    /// in the vocabulary its `p4`, an `E_OPTION_ENTITY` code, names).
    mod oc; static OPTION_COLUMNS;
    0 KIND = "kind": Kind::Enum(&E_OPTION_KIND);
    1 CONTENT_ID = "content_id": INT;
    2 P0 = "p0": INT;
    3 P1 = "p1": INT;
    4 P2 = "p2": INT;
    5 P3 = "p3": INT;
    6 P4 = "p4": INT;
    7 P5 = "p5": INT;
    8 P6 = "p6": INT;
    9 ENABLED = "enabled": BOOL;
    10 REF_ROW = "ref_row": INT;
}

columns! {
    /// `relics [48, 9] i16` (6 columns until schema 2.1), written every step, in acquisition
    /// order. `aux0`/`aux1` hold whitelisted relic fields that are public or derivable from the
    /// public history (schema 1.3): Art of War `aux0` = `gainEnergyNext`, Necronomicon `aux0` =
    /// `activated`; schema 2.0: Emotion Chip `aux0` = `pulse` (HP was lost since the last turn
    /// start: the relic pulses), at combat decisions; 0 for every other relic. `need_attack`,
    /// `need_skill`, `need_power` (schema 2.2, appended): in an Orange Pellets' row at a combat
    /// decision, 1 while a card of that type is still to be used this turn for the relic to
    /// trigger (its flag clear); 0 in every other row and out of combat
    /// (`sts::view::relic_need`).
    mod rc; static RELIC_COLUMNS;
    0 RELIC_ID = "relic_id": Kind::Id(&V_RELIC);
    1 COUNTER = "counter": INT;
    2 USED_UP = "used_up": BOOL;
    3 GRAYSCALE = "grayscale": BOOL;
    4 AUX0 = "aux0": INT;
    5 AUX1 = "aux1": INT;
    6 NEED_ATTACK = "need_attack": BOOL;
    7 NEED_SKILL = "need_skill": BOOL;
    8 NEED_POWER = "need_power": BOOL;
}

columns! {
    /// `map [106, 3] u8`: row `y*7 + x` on the fixed 7×15 grid, row 105 = boss.
    /// `edges` bits 0/1/2 = edge to (x−1, x, x+1) in row y+1; `dyn` bits 0/1/2 =
    /// visited / current / reachable_next. `symbol` EMERALD (1.16) is the burning elite's node
    /// (an ELITE node with the emerald key, under the final act). TheEnding (Act 4, 1.16) uses
    /// rows 0-4 of the grid, its rest, shop and elite in column 3; its boss (row 105) is
    /// reachable from row 2, and the elite's edge into the grid's boss node is not drawn (as a
    /// row-14 node's boss edge is not).
    mod mp; static MAP_COLUMNS;
    0 SYMBOL = "symbol": Kind::Enum(&E_ROOM_SYMBOL);
    1 EDGES = "edges": BITS;
    2 DYN = "dyn": BITS;
}

columns! {
    /// `paths [8, 48] u8` (schema 1.19: 20 columns; 1.20: 22; 1.26: 48; `sts::paths`): map nodes
    /// and what the paths from each to the act's boss hold, written at every decision of an act
    /// or run episode (combat included), zero in combat episodes. Row 0 is the current node
    /// (`map`'s `dyn` current bit; the boss node during the boss fight and after it until the
    /// next act); before the act's first map click (Neow's decisions, every act's first map
    /// screen) it is **the root** (1.26; a zero row until 1.25): a virtual node below the act's
    /// first row whose successors are that row's nodes, no room itself: `exists` 1, `symbol` 0,
    /// `row` 0 (so `exists` with `row` 0 is the root and nothing else), `to_boss` one more than a
    /// first-row node's (16; TheEnding 4), every count by the rule of a node with those
    /// successors and no room of its own, `green_key` and `flights_to_burning` over its
    /// successors (the first row's click is no flight), `needs_wing` 0. A zero row where there
    /// is neither (no map). Row `1 + i` (i < 7) is the destination node of `options` row `i`
    /// when that row is a MAP option (its `ref_row`), else zero; MAP options past row 6 are
    /// counted in `scalars.obs_overflow`.
    ///
    /// A **path** from a node follows the map's drawn edges (`map.edges`) row by row to the boss
    /// and includes the node; every node of the act's last row enters the boss (row 14 in Acts
    /// 1-3; TheEnding's elite, whose edge into the boss the map does not draw). **Wing Boots**
    /// (1.26; until 1.25 the counts were the drawn paths' whatever the relic): with charges left
    /// a path may also move to any other node of the next row (one with a room and edges), each
    /// such move spending a charge (the boss's click and the first row's are never flights), so
    /// every count column (4-18 and 22-47) is over the paths with at most as many flights as the
    /// row's charges: for row 0 the relic's charges now (its counter while above 0; at most 3),
    /// for a MAP option's row the charges after that move (one fewer when `needs_wing`). Without
    /// charges they are the drawn paths. The map is layered (every edge goes to the next row),
    /// so `to_boss` is the same on every path. A node's type is its map symbol as the `map`
    /// table shows it (EMERALD counts as ELITE; an unvisited `?` is EVENT whatever it will
    /// resolve to; the current node, once entered, shows the room it resolved to, as `map`
    /// does). A **fight** is a MONSTER or an ELITE node. **After** a node means strictly after
    /// it. Counts saturate at 255 (none reaches 16); "none" is written 0, and each such column
    /// names the column that tells a true 0 from none.
    ///
    /// - `exists`: 1 when the row describes a node (or the root).
    /// - `symbol`: the node's map symbol (`E_ROOM_SYMBOL`; EMERALD for the burning elite, BOSS for
    ///   the boss node, EVENT for `?`; 0 at the root).
    /// - `row`: the node's row in the act, 1-based (the first row 1); the boss 16 in every act,
    ///   TheEnding's included (Java's boss node `(-1, 15)`, as a boss MAP option's `p1` reads it;
    ///   TheEnding's nodes are rows 1-3); 0 at the root.
    /// - `to_boss`: the edges from the node to the boss (0 at the boss).
    /// - `end_<t>_min`, `end_<t>_max` for t in MONSTER, ELITE, REST, SHOP, EVENT: over every path
    ///   from the node to the boss, the fewest and most path nodes of type t, the node itself
    ///   included (the boss is none of the five).
    /// - `rest_monster_min`, `rest_monster_max`, `rest_elite_min`, `rest_elite_max`: over every
    ///   path from the node to the first REST strictly after it (the node is not that rest even if
    ///   it is one; a path that reaches the boss without a rest does not count), the fewest and
    ///   most MONSTER (resp. ELITE, EMERALD included) nodes on it, the node itself included when
    ///   it is one, the rest excluded.
    /// - `rest_none`: 1 when no such path exists (row 14, the boss, TheEnding), 14-17 then 0.
    /// - `green_key`: 0 when the final act is off; 3 when the emerald key is held; else 1 when the
    ///   burning elite's node is reachable from this node (itself included) with Wing Boots'
    ///   charges (1.20: `flights_to_burning` at most the charges left: the relic's counter while
    ///   above 0, else none; for row 0 the charges now, for a MAP option's destination the charges
    ///   after the move, one fewer when `needs_wing`), 2 when it is not (also when the act's map
    ///   has no burning elite).
    /// - `needs_wing` (1.20; rows 1+i, row 0 holds 0): 1 when moving to that MAP option's
    ///   destination spends a Wing Boots charge (the current node has no drawn edge to it), else 0.
    /// - `flights_to_burning` (1.20): the fewest Wing Boots flights on a path from the node to
    ///   the burning elite's node (a drawn edge costs 0, a move to any other node of the next row
    ///   1; 0 at the burning elite itself); 255 when no path reaches it or the act's map has none;
    ///   0 when the final act is off or the key is held (no meaning there).
    ///
    /// Schema 1.26's columns (docs/research/2026-11-11-map-route-spec.md §2.1), each over the
    /// paths of the row's charges:
    /// - `next_<t>_min` for t in SHOP, REST, ELITE, EVENT: the fewest moves from the node to a
    ///   node of type t after it (1: a successor is one); 0 when no path meets one.
    /// - `next_<t>_max` for t in ELITE, REST, SHOP: when every path from the node meets a t after
    ///   it, the most moves a path takes to its first one (a t within that many moves whatever
    ///   the player chooses); 0 when some path meets none (or none does: `next_<t>_min` is then 0
    ///   too).
    /// - `shop_fights_min`, `_max`: over the paths that meet a SHOP after the node, the fewest and
    ///   most fights on the path from the node (included when it is one) to its first shop; 0 also
    ///   when no path meets one (`next_shop_min` 0).
    /// - `campfire_fights_min`, `_max`: the same to the first REST after the node (the path set of
    ///   `rest_monster_*` and `rest_elite_*`, the two types summed on one path); 0 also when no
    ///   path meets one (`rest_none` 1).
    /// - `early_elite_min`, `_max`, `early_rest_min`, `_max`: over every path, the fewest and most
    ///   ELITE (REST) nodes on it in rows 1-8 (before the treasure row, row 9: by the row's
    ///   number, as the generator assigns it), the node included; 0 from row 9 on and in
    ///   TheEnding.
    /// - `late_elite_min`, `_max`, `late_rest_min`, `_max`: the same in rows 10-15 (after the
    ///   treasure row); in TheEnding every row counts, so these equal `end_elite_*`, `end_rest_*`.
    /// - `elite<k>_rest_max`, k = 1, 2, 3: over the paths with at least k ELITE nodes (the node
    ///   included), the most REST nodes on one; 0 also when there is no such path
    ///   (`end_elite_max` < k).
    /// - `elite<k>_monster_min`, k = 1, 2, 3: over the same paths, the fewest MONSTER nodes on one;
    ///   0 also when there is no such path (`end_elite_max` < k).
    /// - `rested_elite_max`: over every path, the most ELITE nodes on it whose predecessor on the
    ///   path is a REST (an elite at the node itself never counts: its predecessor is not the
    ///   node's to know).
    mod pa; static PATH_COLUMNS;
    0 EXISTS = "exists": BOOL;
    1 SYMBOL = "symbol": Kind::Enum(&E_ROOM_SYMBOL);
    2 ROW = "row": INT;
    3 TO_BOSS = "to_boss": INT;
    4 END_MONSTER_MIN = "end_monster_min": INT;
    5 END_MONSTER_MAX = "end_monster_max": INT;
    6 END_ELITE_MIN = "end_elite_min": INT;
    7 END_ELITE_MAX = "end_elite_max": INT;
    8 END_REST_MIN = "end_rest_min": INT;
    9 END_REST_MAX = "end_rest_max": INT;
    10 END_SHOP_MIN = "end_shop_min": INT;
    11 END_SHOP_MAX = "end_shop_max": INT;
    12 END_EVENT_MIN = "end_event_min": INT;
    13 END_EVENT_MAX = "end_event_max": INT;
    14 REST_MONSTER_MIN = "rest_monster_min": INT;
    15 REST_MONSTER_MAX = "rest_monster_max": INT;
    16 REST_ELITE_MIN = "rest_elite_min": INT;
    17 REST_ELITE_MAX = "rest_elite_max": INT;
    18 REST_NONE = "rest_none": BOOL;
    19 GREEN_KEY = "green_key": INT;
    20 NEEDS_WING = "needs_wing": BOOL;
    21 FLIGHTS_TO_BURNING = "flights_to_burning": INT;
    22 NEXT_SHOP_MIN = "next_shop_min": INT;
    23 NEXT_REST_MIN = "next_rest_min": INT;
    24 NEXT_ELITE_MIN = "next_elite_min": INT;
    25 NEXT_EVENT_MIN = "next_event_min": INT;
    26 NEXT_ELITE_MAX = "next_elite_max": INT;
    27 NEXT_REST_MAX = "next_rest_max": INT;
    28 NEXT_SHOP_MAX = "next_shop_max": INT;
    29 SHOP_FIGHTS_MIN = "shop_fights_min": INT;
    30 SHOP_FIGHTS_MAX = "shop_fights_max": INT;
    31 CAMPFIRE_FIGHTS_MIN = "campfire_fights_min": INT;
    32 CAMPFIRE_FIGHTS_MAX = "campfire_fights_max": INT;
    33 EARLY_ELITE_MIN = "early_elite_min": INT;
    34 EARLY_ELITE_MAX = "early_elite_max": INT;
    35 EARLY_REST_MIN = "early_rest_min": INT;
    36 EARLY_REST_MAX = "early_rest_max": INT;
    37 LATE_ELITE_MIN = "late_elite_min": INT;
    38 LATE_ELITE_MAX = "late_elite_max": INT;
    39 LATE_REST_MIN = "late_rest_min": INT;
    40 LATE_REST_MAX = "late_rest_max": INT;
    41 ELITE1_REST_MAX = "elite1_rest_max": INT;
    42 ELITE2_REST_MAX = "elite2_rest_max": INT;
    43 ELITE3_REST_MAX = "elite3_rest_max": INT;
    44 ELITE1_MONSTER_MIN = "elite1_monster_min": INT;
    45 ELITE2_MONSTER_MIN = "elite2_monster_min": INT;
    46 ELITE3_MONSTER_MIN = "elite3_monster_min": INT;
    47 RESTED_ELITE_MAX = "rested_elite_max": INT;
}

/// `paths.green_key` codes (schema 1.19).
pub const GREEN_KEY_OFF: u8 = 0;
pub const GREEN_KEY_REACHABLE: u8 = 1;
pub const GREEN_KEY_UNREACHABLE: u8 = 2;
pub const GREEN_KEY_HELD: u8 = 3;

columns! {
    /// `bags [48, 3] i16` (schema 1.19; `sts_engine::next_rooms`): the public distributions of
    /// what the next rooms would bring, written at every decision of an act or run episode
    /// (combat included), zero in combat episodes. Rows `(bag, id, p)`, grouped by bag in the
    /// order of the codes, unused rows zero; `p` in units of 1/10000, each non-empty bag summing
    /// to exactly 10000 (its largest entry absorbs the rounding); rows past 48 are counted in
    /// `scalars.obs_overflow`. A bag is empty where it is undefined (between acts before the next
    /// act's lists exist; TheEnding has no `?`).
    ///
    /// - `bag`: 1 NEXT_MONSTER, the encounter the next MONSTER room would start (during a normal
    ///   fight the one after it; a `?` that rolls a fight pops the same list); 2 NEXT_ELITE, the
    ///   same for the elite list (the burning elite is its head with a buff); 3 QROLL, the next
    ///   `?` room's outcome; 4 EVENT, the event an EVENT outcome would start.
    /// - `id`: bags 1-2 the encounter's `EncounterId` index + 1 (`scalars.act_boss_id`'s coding);
    ///   bag 3 the outcome's `E_ROOM_SYMBOL` code (MONSTER, ELITE, SHOP, TREASURE or EVENT); bag 4
    ///   the event's id + 1 (`scalars.event_id`'s coding).
    /// - `p`: the probability in 1/10000.
    mod bg; static BAG_COLUMNS;
    0 BAG = "bag": INT;
    1 ID = "id": INT;
    2 P = "p": INT;
}

/// `bags.bag` codes (schema 1.19), in the table's row order.
pub const BAG_NEXT_MONSTER: i16 = 1;
pub const BAG_NEXT_ELITE: i16 = 2;
pub const BAG_QROLL: i16 = 3;
pub const BAG_EVENT: i16 = 4;

// The engine's bags (`sts_engine::next_rooms`) are written as they come: its codes, its rows and
// its line-up slots must be the schema's, and bag 3's ids the `E_ROOM_SYMBOL` codes (the view's
// constants, which `the_1_19_tables_follow_the_mask` checks against the enum's names).
const _: () = {
    use crate::sts::view::{
        ROOM_SYMBOL_ELITE, ROOM_SYMBOL_EVENT, ROOM_SYMBOL_MONSTER, ROOM_SYMBOL_SHOP,
        ROOM_SYMBOL_TREASURE,
    };
    use sts_engine::next_rooms as nr;
    assert!(nr::BAG_ROWS == BAG_ROWS);
    assert!(nr::BAG_NEXT_MONSTER as i16 == BAG_NEXT_MONSTER);
    assert!(nr::BAG_NEXT_ELITE as i16 == BAG_NEXT_ELITE);
    assert!(nr::BAG_QROLL as i16 == BAG_QROLL);
    assert!(nr::BAG_EVENT as i16 == BAG_EVENT);
    assert!(nr::ENCOUNTER_MONSTER_SLOTS == ENCOUNTER_MONSTER_SLOTS);
    assert!(nr::SYMBOL_MONSTER as i32 == ROOM_SYMBOL_MONSTER);
    assert!(nr::SYMBOL_ELITE as i32 == ROOM_SYMBOL_ELITE);
    assert!(nr::SYMBOL_SHOP as i32 == ROOM_SYMBOL_SHOP);
    assert!(nr::SYMBOL_TREASURE as i32 == ROOM_SYMBOL_TREASURE);
    assert!(nr::SYMBOL_EVENT as i32 == ROOM_SYMBOL_EVENT);
};

columns! {
    /// `cards_draw [96, 3] i16` (schema 1.21, the draw odds; the user's design of 2026-10-14;
    /// [`crate::sts::draw`]): the rows of `cards`, as `cards_b` is (row `r` describes `cards` row
    /// `r`), written at every combat decision (the room in COMBAT), zero out of combat and on every
    /// row that is not a draw-pile row (`loc` DRAW: a card at a public position, `pos_known`, or a
    /// group of the rest). Each column is the probability, in units of 1/10000 (0..=10000, rounded
    /// to nearest from float64), that at least one copy of the row's card is among the next `h`
    /// cards drawn **from the draw pile alone** (no reshuffle: the discard pile and the hand play no
    /// part), for the horizons `h` = D, D + 3 and 2D, D = `next_hand.next_draw` (its doc):
    /// - a card at a public position `pos`: 10000 when `pos < h`, else 0;
    /// - a group of `count` copies: the cards at no public position fill the pile's other slots in a
    ///   uniformly random order, so with `N` such cards and `u` such slots among the first `h`
    ///   (`h` less the public positions below `h`), the hypergeometric `1 - C(N - count, u) /
    ///   C(N, u)`, exact;
    /// - 10000 on every draw-pile row when `h` is at least the pile's size (all of it is drawn).
    ///
    /// A function of the public state alone: the pile's size, the multiset of its cards at no
    /// public position and the public positions (Frozen Eye makes every position public).
    mod cd; static CARD_DRAW_COLUMNS;
    0 P_DRAW_D = "p_draw_d": INT;
    1 P_DRAW_D3 = "p_draw_d3": INT;
    2 P_DRAW_2D = "p_draw_2d": INT;
}

columns! {
    /// `next_hand [16] i16` (schema 1.21, the next turn's sampled hands; the user's design of
    /// 2026-10-14; [`crate::sts::draw`]): "what would I hold if I ended the turn now and survived",
    /// written at every combat decision (the room in COMBAT), zero out of combat; 9-15 reserved.
    /// - `next_draw`: D, `player.gameHandSize` as it stands at the decision, at least 0: what the
    ///   next turn's start draws (Draw Reduction lowers it while held, and the turn start reads it
    ///   before the stack's end-of-round removal runs, so the stack's last turn still draws one less
    ///   and D says so; Battle Trance's no-draw is this turn's and leaves it).
    /// - The min and max over ten sampled hands of four totals at card values (the cards' base
    ///   values: no power, relic or enemy state), saturated to `i16`: `next_block_*`, the base block
    ///   of every card with a block effect (`base_block` above 0); `next_attack_*`, the base damage
    ///   (`base_damage` above 0) times the card's hit count (Twin Strike 2, Pummel and Sword
    ///   Boomerang their magic number, the encoding's typed `hits`; else 1); `next_block_e_*` and
    ///   `next_attack_e_*`, the most block (attack) a subset of the hand's playable cards gives
    ///   within `energy_master` (a 0/1 knapsack over each card's `cost`; unplayable cards, cost
    ///   -2, skipped). An X-cost card (cost -1) counts at `energy_master`: it costs all of it and
    ///   its values are multiplied by it (Whirlwind's hits).
    ///
    /// A hand: the current hand's cards that stay (the retain flag, every card under Runic
    /// Pyramid but the ethereal ones, which exhaust), then D draws while the hand holds fewer than
    /// 10 cards: from the draw pile top first (a card at a public position is that card, the others
    /// uniformly without replacement from the pile's cards at no public position), then, the pile
    /// spent, from the reshuffle pool (the discard pile and the hand's cards the turn's end
    /// discards: neither staying nor ethereal) uniformly without replacement. The sampler is
    /// SplitMix64 seeded by the constant 19930101 at every observation, over the public multisets
    /// in a canonical order (the sorted card keys, never a pile's order): a function of the public
    /// state alone.
    mod nh; static NEXT_HAND_COLUMNS;
    0 NEXT_DRAW = "next_draw": INT;
    1 NEXT_BLOCK_MIN = "next_block_min": INT;
    2 NEXT_BLOCK_MAX = "next_block_max": INT;
    3 NEXT_ATTACK_MIN = "next_attack_min": INT;
    4 NEXT_ATTACK_MAX = "next_attack_max": INT;
    5 NEXT_BLOCK_E_MIN = "next_block_e_min": INT;
    6 NEXT_BLOCK_E_MAX = "next_block_e_max": INT;
    7 NEXT_ATTACK_E_MIN = "next_attack_e_min": INT;
    8 NEXT_ATTACK_E_MAX = "next_attack_e_max": INT;
}

/// `cards_draw`'s unit (schema 1.21): a probability of 1 is 10000, as `bags.p`'s.
pub const DRAW_P_UNIT: i16 = 10000;

columns! {
    /// `act_deck [64, 8] i16` (schema 1.22, the act-deck table; docs/research/
    /// 2026-10-16-option-xattn-design.md §2.1 as amended on 2026-10-16; [`crate::sts::act_deck`]):
    /// per legal SELECT_CARD or CHOOSE_OPTION action, its atomic effects ([`DeckChange`]), one row
    /// each, in the order the game applies them; rows sorted by `slot`, zero rows after the last
    /// (an action that changes neither the master deck, the relics nor the max HP has no row).
    /// Written at the CARD_REWARD, SHOP, DECK_SELECT and BOSS_RELIC decisions of act and run
    /// episodes (v1), zero at every other decision. Past 64 rows whole actions are dropped, never
    /// a row of one (the table holds the rows of a prefix of the actions in slot order), and the
    /// rows dropped are counted in `scalars.obs_overflow` (a 2,000-run corpus peaked at 50 rows).
    /// - `slot`: the action index (SELECT_CARD 111..=206, CHOOSE_OPTION 207..=238);
    /// - `change`: [`E_DECK_CHANGE`];
    /// - `card_id`, `upgrades`: the card added, removed, upgraded or duplicated (id + 1) and its
    ///   upgrades after the action (an egg's upgrade on obtain included), 0 for none;
    /// - `relic_id`: the relic obtained (id + 1), 0 for none. `ADD_RELIC` Black Blood is the boss
    ///   relic screen's starter swap: Burning Blood, the relic in slot 0, leaves
    ///   (`instantObtain(player, 0, true)`, J:screens/select/BossRelicSelectScreen.java:205-206,
    ///   J:relics/AbstractRelic.java:221-224); no row says so, the reader applies it;
    /// - `max_hp_delta`: a MAX_HP row's max HP change (signed);
    /// - `enc_id`, `p_permille`: a FIGHT row's encounter (id + 1) and the probability of that
    ///   encounter given the action, in 1/1000 (an action's FIGHT rows sum to at most 1000, the
    ///   rest is no fight); unused (0) in v1.
    ///
    /// A function of the public state alone: the rows the actions address, the option rows, the
    /// open grid's opener, purpose and rows, the deck, the relics (Omamori's charges, the eggs,
    /// Darkstone Periapt) and the max HP. A grid pick describes the pick's effect once the grid
    /// closes, with the picks the env then applies itself (a multi-pick grid down to one row);
    /// the pick of a multi-pick grid is otherwise the effect of that card alone.
    mod ad; static ACT_DECK_COLUMNS;
    0 SLOT = "slot": INT;
    1 CHANGE = "change": Kind::Enum(&E_DECK_CHANGE);
    2 CARD_ID = "card_id": Kind::Id(&V_CARD);
    3 UPGRADES = "upgrades": INT;
    4 RELIC_ID = "relic_id": Kind::Id(&V_RELIC);
    5 MAX_HP_DELTA = "max_hp_delta": INT;
    6 ENC_ID = "enc_id": Kind::Id(&V_ENCOUNTER);
    7 P_PERMILLE = "p_permille": INT;
}

columns! {
    /// `orbs [10, 3] i16` (schema 2.0; the Defect's orb slots, J:characters/AbstractPlayer.java
    /// `orbs`): row `r` is the player's orb slot `r` in list order, so row 0 is the orb evoked
    /// next (`orbs.get(0)`) and a channelled orb takes the first empty slot; rows past the slots
    /// are zero. Written at combat decisions (the room in COMBAT: a turn, and a select or a
    /// choice opened during a fight), all zero at every other decision (the reward screen after
    /// the fight included) and for a class with no orb slot.
    /// - `orb_id`: the orb's class in the vocabulary `orb`, the generated `OrbId` index + 1 (DARK
    ///   1, EMPTY 2, FROST 3, LIGHTNING 4, PLASMA 5); an empty slot (`EmptyOrbSlot`) is EMPTY, a
    ///   row past the slots 0, so the rows with an `orb_id` are the slots (`counts.orb`).
    /// - `passive`, `evoke`: the orb's `passiveAmount` and `evokeAmount`, the two numbers drawn
    ///   on the orb and in its tooltip, after Focus (a Dark orb's `evoke` is the damage it has
    ///   gathered; a Plasma's are its constants; an empty slot's are 0).
    ///
    /// Public: the orbs are drawn around the player with these numbers. Never here: a Lightning
    /// orb's random target and what a Chaos potion or card will channel (RNG draws).
    mod ob; static ORB_COLUMNS;
    0 ORB_ID = "orb_id": Kind::Id(&V_ORB);
    1 PASSIVE = "passive": INT;
    2 EVOKE = "evoke": INT;
}

columns! {
    /// `intents [60, 23] i16` (schema 2.1, the monsters' intents as distributions; the user's
    /// design of 2026-12-11, docs/research/2026-12-11-runic-dome/intents-table-spec.md §1;
    /// [`crate::sts::intents`], from `sts_engine::move_dist`): written at every combat decision
    /// (the room in COMBAT), all zero at every other; the rows past the written ones are zero
    /// (`move_id` 0: `counts.intent` counts the rows with one).
    ///
    /// **Rows.** For each row `r` of the `monsters` table, in that table's order, whose intent
    /// the game draws or would draw but for Runic Dome (the monster not dying, dead or
    /// escaping, the player alive: `monsters.intent`'s conditions other than Dome), first its
    /// NOW rows, then its NEXT rows:
    /// - NOW is the distribution of the move the monster holds, as the player knows it
    ///   (`move_dist::now`): where the intent is on screen, one row at `p` 10000 (its `icon`,
    ///   `dmg` and `hits` are the `monsters` row's `intent`, `intent_dmg` and `intent_hits`);
    ///   under Runic Dome the player's belief, fixed when the move was set (the script's odds
    ///   over the roll's outcomes from what the player knew then); under the research-only
    ///   `sts.dome_intents_shown` the true move, one row, as without Dome.
    /// - NEXT is the distribution of the move after it (`move_dist::next`: the class's own
    ///   script run on the monster as if each NOW move had been set and executed, with the
    ///   rest of the fight as it stands at the decision; under Dome the mixture over NOW). A
    ///   current move with no successor (an escape, a split, an explosion) contributes no NEXT
    ///   row, so a group's `p` may sum to less than 10000.
    /// - Within one (monster, when) group: the outcomes by probability, highest first, ties by
    ///   move byte ascending (then by the icon's code, the base damage, the hits); **at most
    ///   [`INTENT_CAP`] rows (five), the most likely ones, with their true probabilities** (not
    ///   renormalized, no "other" row: a shortfall from 10000 says a move has no successor, or
    ///   that something was cut: no distribution of the game holds more than five outcomes,
    ///   the Writhing Mass's under Runic Dome). An outcome is one set move with its numbers,
    ///   so **two rows of a group may hold the same `move_id`** (a Book of Stabbing's Multi-Stab
    ///   under Dome, whose hits differ by the hidden current move).
    /// - **No row at all** (NOW or NEXT, and nothing in the four `scalars` sums) for a monster
    ///   whose class's move distributions are not audited
    ///   (`sts_engine::monsters::move_dist_audited`), and under Runic Dome for a monster whose
    ///   current move this game did not see set (`NowSource::Unrecorded`: a state loaded in the
    ///   middle of a fight, the relic handed over mid-fight), where the engine would answer with
    ///   the true move.
    ///
    /// **Columns.**
    /// - `move_id`: the move's id in the vocabulary `move` plus one, as `monsters.last_move_1`
    ///   codes an executed move; 0 on an empty row.
    /// - `monster`: the `monsters` table row the intent belongs to (0-based).
    /// - `when`: `intent_when`, NOW 1 or NEXT 2.
    /// - `p`: the probability in units of 1/10000, rounded to nearest, at least 1 when the
    ///   probability is not zero.
    /// - `icon`: the move's intent, coded as `monsters.intent` (Java ordinal + 1; never HIDDEN).
    /// - `dmg`: for a move with an attack intent, the damage per hit it would display now
    ///   (`abstract_monster::displayed_damage` of the move's base damage: the monster's and the
    ///   player's powers and the stance as they stand at the decision, not as they will stand
    ///   when a NEXT move is set); 0 for any other intent. **An amount the player has not
    ///   seen:** a base damage rolled per monster at construction (a Louse's bite, a Darkling's
    ///   Nip: `MonsterClass::rolled_damage`) is public only once the number of that attack's
    ///   intent on screen, or its hit, told the base (`MonsterKnow::rolled_seen`: when in
    ///   doubt, not seen); until then `dmg` (and the sums) use the midpoint of the roll's range
    ///   at the run's ascension (rounded half up) in place of the base damage, except while
    ///   that attack's intent is on screen: then the number on screen.
    /// - `hits`: 1 for a single attack, a multi-hit's count; 0 for a move without an attack
    ///   intent.
    /// - `block` .. `void` and the flags `split` .. `to_draw`: `monsters::move_effects`' twelve
    ///   numbers and four flags (its `NUMBER_KEYS` and `FLAG_KEYS` orders; its module docs
    ///   define each), as the move would apply them if the monster executed it now.
    mod ic; static INTENT_COLUMNS;
    0 MOVE_ID = "move_id": Kind::Id(&V_MOVE);
    1 MONSTER = "monster": INT;
    2 WHEN = "when": Kind::Enum(&E_INTENT_WHEN);
    3 P = "p": INT;
    4 ICON = "icon": Kind::Enum(&E_INTENT);
    5 DMG = "dmg": INT;
    6 HITS = "hits": INT;
    7 BLOCK = "block": INT;
    8 BLOCK_ALLIES = "block_allies": INT;
    9 STR = "str": INT;
    10 WEAK = "weak": INT;
    11 VULN = "vuln": INT;
    12 FRAIL = "frail": INT;
    13 SUMMON = "summon": INT;
    14 SLIMED = "slimed": INT;
    15 BURN = "burn": INT;
    16 WOUND = "wound": INT;
    17 DAZED = "dazed": INT;
    18 VOID = "void": INT;
    19 SPLIT = "split": BOOL;
    20 DIES = "dies": BOOL;
    21 NOOP = "noop": BOOL;
    22 TO_DRAW = "to_draw": BOOL;
}

// The effect columns are `move_effects`' keys, in its orders.
const _: () = {
    use sts_engine::monsters::move_effects::MoveEffects;
    assert!(MoveEffects::NUMBER_KEYS.len() == ic::SPLIT - ic::BLOCK);
    assert!(MoveEffects::FLAG_KEYS.len() == ic::NAMED - ic::SPLIT);
    let mut k = 0;
    while k < MoveEffects::NUMBER_KEYS.len() {
        assert!(str_eq(
            MoveEffects::NUMBER_KEYS[k],
            INTENT_COLUMNS[ic::BLOCK + k].name
        ));
        k += 1;
    }
    let mut k = 0;
    while k < MoveEffects::FLAG_KEYS.len() {
        assert!(str_eq(
            MoveEffects::FLAG_KEYS[k],
            INTENT_COLUMNS[ic::SPLIT + k].name
        ));
        k += 1;
    }
};

/// `a == b`, at compile time.
const fn str_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

columns! {
    /// `counts [32] i16` (schema 1.23, the row's derived counts; [`crate::derive`]): per variable
    /// token type of the encoding spec, the rows of the table that make a token, by the
    /// featurizer's `exists` rules (`python/sts_train/encoding/featurizer.py`), and the
    /// per-option cross-attention block's per-row upper bounds (`xattn.counts`): a function of
    /// the row's other tables as written, the mask included. Columns 22-31 reserved.
    /// - `monster`: `monsters` rows with `monster_id` != 0; `card`: `cards` rows with `card_id`
    ///   != 0; `power`: `powers` rows with `power_id` != 0; `relic`: `relics` rows with
    ///   `relic_id` != 0; `potion`: `potions` rows with `slot_exists` != 0; `option`: `options`
    ///   rows with `kind` != 0; `room`: 1 where any `map` row has `symbol` != 0 (draft 11's ROOM
    ///   token), else 0; `mapnode`: the `map` rows with `symbol` != 0; `mapnode_map`: the same at
    ///   a MAP decision (`scalars.decision_kind`), else 0 (the featurizer's `map_tokens`);
    ///   `action`: the legal actions (`mask` != 0).
    /// - `xrows`: 1 for a **candidate row** of the block (out of combat: `scalars.turn` 0; some
    ///   `act_deck` row of a legal action with a change that is not NONE; at most 25 options,
    ///   `xattn.MAX_OPTIONS`), else 0; every bound below is 0 where `xrows` is 0. The block's
    ///   candidates are these at its kinds (the host ands the kind in; a superset never
    ///   undercounts).
    /// - `xopt`: the options (the distinct legal `act_deck` slots, a slot's rows adjacent);
    ///   `xbase`: the legal actions without a row (`action` - `xopt`); `xunit`: 1 + `xopt` +
    ///   min(the legal DEFERRED_REMOVE/UPGRADE/DUPLICATE rows, 2) x the DECK card rows (the
    ///   unit library's units before its own deduplication: a bound); `xfight`: the legal FIGHT
    ///   rows with an `enc_id`; `xy`: (`xopt` + `xbase`) x min(`xenc`, 14) (`xattn.MAX_ENC`) +
    ///   `xfight`, the Y tokens at one per encounter (the host multiplies by its statistics and
    ///   uses its own `max_enc` on `xenc`); `xtok`: the row's tokens as the first ten
    ///   columns count them with ROOM for the map and three fixed tokens (the host recomputes
    ///   it for its token types); `xwcard`: the DECK rows' cards (at most 64,
    ///   `gauntlet.DECK_SLOTS`) + the most ADD_CARD/DUPLICATE_CARD rows of one legal option (at
    ///   most 12, `xattn_units.MAX_STEPS`) + 1 where a deferred row is legal; `xwrelic`: the
    ///   relics + the most ADD_RELIC rows of one legal option (at most 12); `xenc`: the row's live
    ///   base encounters by the block's rule (`xattn_units.live_encounters`: the `bags` rows of
    ///   the next monster and elite with an id and a chance, the shown boss while it is ahead (out
    ///   of combat on or past its act's boss floor, or in a boss room, it is behind), and at A20
    ///   in Act 3 before the second boss's room the two other Act 3 bosses), 0 off a candidate.
    /// - `orb` (schema 2.0): `orbs` rows with `orb_id` != 0 (the player's orb slots, the empty
    ///   ones included; the encoding's ORB token type). `xtok` counts it too (0 on every
    ///   candidate row: a candidate is out of combat, where `orbs` is zero).
    /// - `intent` (schema 2.1): `intents` rows with `move_id` != 0 (the encoding's INTENT token
    ///   type; 0 out of combat, so `xtok` does not count it).
    mod cn; static COUNT_COLUMNS;
    0 MONSTER = "monster": INT;
    1 CARD = "card": INT;
    2 POWER = "power": INT;
    3 RELIC = "relic": INT;
    4 POTION = "potion": INT;
    5 OPTION = "option": INT;
    6 ROOM = "room": INT;
    7 MAPNODE = "mapnode": INT;
    8 MAPNODE_MAP = "mapnode_map": INT;
    9 ACTION = "action": INT;
    10 XROWS = "xrows": INT;
    11 XOPT = "xopt": INT;
    12 XBASE = "xbase": INT;
    13 XUNIT = "xunit": INT;
    14 XY = "xy": INT;
    15 XTOK = "xtok": INT;
    16 XWCARD = "xwcard": INT;
    17 XWRELIC = "xwrelic": INT;
    18 XFIGHT = "xfight": INT;
    19 XENC = "xenc": INT;
    20 ORB = "orb": INT;
    21 INTENT = "intent": INT;
}

columns! {
    /// `hashes [24, 2] i32` (schema 1.23, the row's per-table hashes; [`crate::derive`]): row
    /// `i` holds the 64-bit hash of observation table `OBS_TABLES[i]`'s bytes in this row, as
    /// written (the mask included), for the [`HASHED_TABLES`] tables before `counts`, in
    /// canonical order (17 since schema 2.0: row 16 is `orbs`'; 18 since 2.1: row 17 is
    /// `intents`'); the rows past them are reserved (zero) for tables to come. The function
    /// is [`crate::derive::table_hash`] (documented there; `python/sts_train/encoding/envsizes.py`
    /// reimplements it in numpy): the hash's low 32 bits as `lo` and its high 32 bits as `hi`,
    /// each reinterpreted as an `i32` (`hash = (hi as u32 as u64) << 32 | lo as u32 as u64`).
    /// The host combines any subset of tables into one 64-bit row key, so a pass's identical
    /// rows (every table the agent reads equal, byte for byte) are found without a device
    /// kernel or a host sync (`graphs.StaticRunner`, `--search-sizes env`).
    mod hs; static HASH_COLUMNS;
    0 LO = "lo": INT;
    1 HI = "hi": INT;
}

columns! {
    /// `events [32] i32`: deltas accumulated over every pass and auto-step of this agent
    /// step (§7.7). At a done step it describes the finished transition.
    ///
    /// Real engine: `hp_lost`/`hp_healed` are the drop/rise of the player's HP over the step,
    /// `dmg_taken` the damage the player took through block (Java's `damageReceivedThisCombat`),
    /// `dmg_dealt` the HP the monsters lost, `block_gained` the block the player gained, `kills`
    /// the monsters whose death started, `cards_played` the entries added to
    /// `cardsPlayedThisCombat`, `potions_used` the potions used (the agent's USE_POTION, and
    /// Fairy in a Bottle at death), `escaped` 1 at the step that ends the combat by the
    /// player's escape (Smoke Bomb; outcome ESCAPED, `combat_won` 0). Since 1.4 a slime's split
    /// (its SuicideAction) is no kill and the HP it gives its children no damage dealt (a monster
    /// spawned in the step counts the HP it lost since it spawned). Since M5 (track MB, with the
    /// first Act 2-3 users) any other death by a SuicideAction (an Exploder's explosion, a
    /// Transient's fade, a leader's minions at its death) is no kill either, and only the HP the
    /// monster lost before the action is damage dealt (`MonsterKnow::suicide_hp`,
    /// `sts::monster_deltas`). `elite_won`/`boss_won` are 1 with `combat_won` at a won combat in
    /// an elite or boss room. `stalled` (1.7) is 1 at
    /// the step the no-forward-progress rule ends the combat (outcome STALLED); that step also
    /// adds the player's remaining HP to `hp_lost` (and `ep_stats.hp` is 0), as a death would
    /// leave them, while `death` stays 0.
    ///
    /// **The fight's permanent gold** (schema 1.24; written only with `sts.gold_escrow`, in act
    /// and run episodes, as the run-state deltas are; else 0; the reward fix II design,
    /// docs/research/2026-10-19-persistent-charges-design.md "D's items"). A theft is no event
    /// (the gold is in the thief's escrow, `monsters.stolen_gold`), nor is a thief's death (its
    /// STOLEN_GOLD reward returns the escrow at the reward screen). `escrow_lost`: the stolen gold
    /// this step put beyond recovery: each Looter or Mugger whose escape began in the step (its
    /// EscapeAction's `isEscaping`, the monster not dying) takes its `stolenGold`; the player's
    /// escape (Smoke Bomb: `room.smoked`) forfeits the `stolenGold` of every thief that has not
    /// escaped, a living one's and a dead one's alike (the dead one's sits in the room's
    /// STOLEN_GOLD reward, which the smoked reward screen never shows: J:rooms/AbstractRoom.java:
    /// 354-355, J:screens/CombatRewardScreen.java:309-319), except in a **mugged room** (a thief
    /// has escaped: its ESCAPE move sets `room.mugged`, J:monsters/exordium/Looter.java:122,
    /// J:monsters/city/Mugger.java:124), whose whole reward screen is shown after the player's
    /// escape too (`mugged` is asked before `smoked`, J:rooms/AbstractRoom.java:352-355), so there
    /// only a living thief's escrow is lost; under Ectoplasm no reward can pay gold back
    /// (`gainGold`, J:characters/AbstractPlayer.java:799-801), so a theft is final at once: the
    /// step's rise of the thieves' `stolenGold`, and their escapes add nothing.
    /// `room_gold_lost`: 1 at the step that forfeits the room's own gold reward: in a MonsterRoom
    /// (not an elite's or a boss's), the escape that leaves every monster of the group escaped (a
    /// MonsterRoom pays `treasureRng.random(10, 20)` unless `haveMonstersEscaped()`,
    /// J:rooms/AbstractRoom.java:331-338, which is true only when every monster has escaped,
    /// J:monsters/MonsterGroup.java:123-131: one thief escaped and the other killed still pays);
    /// the player's escape from a MonsterRoom or a MonsterRoomElite that is not mugged (an elite's
    /// `treasureRng.random(25, 35)`, :328, added but never shown; a mugged room's screen pays
    /// its gold). `room_gold_x100`: at that
    /// step, 100 × the expected gold that reward would have paid the player, rounded half up:
    /// the mean over the eleven equally likely draws `x` of `x` plus Golden Idol's bonus
    /// `MathUtils.round(x * 0.25F)` (`RewardItem.applyGoldBonus`, J:rewards/RewardItem.java:97-106;
    /// no ascension scales these rooms' gold: A13's three quarters are the boss's,
    /// J:rooms/AbstractRoom.java:296-298), 0 under Ectoplasm: 1500 in a hallway (1891 with Golden
    /// Idol), 3000 at an elite (3764). It reads no RNG state ([`crate::sts::expected_room_gold_x100`]).
    /// `combat_gold_gained`: the gold the player gained while the room was in COMBAT
    /// (`sts_engine::game::Tally::gold_gained_combat`): Hand of Greed's `magicNumber`, 20 or 25
    /// upgraded, on a fatal hit (J:actions/unique/GreedAction.java:28-29,
    /// J:cards/colorless/HandOfGreed.java:28, 42), and Ceramic Fish's 9 when the fight adds a card
    /// to the master deck (Writhing Mass's Implant, its Parasite: J:relics/CeramicFish.java:31-33),
    /// a permanent gain too; 0 under Ectoplasm; the reward screen's claims come after the combat.
    mod ev; static EVENT_COLUMNS;
    0 DMG_DEALT = "dmg_dealt": INT;
    1 DMG_TAKEN = "dmg_taken": INT;
    2 HP_LOST = "hp_lost": INT;
    3 HP_HEALED = "hp_healed": INT;
    4 MAX_HP_DELTA = "max_hp_delta": INT;
    5 BLOCK_GAINED = "block_gained": INT;
    6 KILLS = "kills": INT;
    7 COMBAT_WON = "combat_won": INT;
    8 ELITE_WON = "elite_won": INT;
    9 BOSS_WON = "boss_won": INT;
    10 FLOOR_DELTA = "floor_delta": INT;
    11 ACT_DELTA = "act_delta": INT;
    12 GOLD_DELTA = "gold_delta": INT;
    13 CARDS_ADDED = "cards_added": INT;
    14 CARDS_REMOVED = "cards_removed": INT;
    15 CARDS_UPGRADED = "cards_upgraded": INT;
    16 RELICS_ADDED = "relics_added": INT;
    17 POTIONS_USED = "potions_used": INT;
    18 POTIONS_GAINED = "potions_gained": INT;
    19 VICTORY = "victory": INT;
    20 DEATH = "death": INT;
    21 TURNS_ENDED = "turns_ended": INT;
    22 AUTO_STEPS = "auto_steps": INT;
    23 ILLEGAL = "illegal": INT;
    24 FINAL_OVERFLOW = "final_overflow": INT;
    25 CARDS_PLAYED = "cards_played": INT;
    26 ESCAPED = "escaped": INT;
    27 STALLED = "stalled": INT;
    28 ESCROW_LOST = "escrow_lost": INT;
    29 ROOM_GOLD_LOST = "room_gold_lost": INT;
    30 ROOM_GOLD_X100 = "room_gold_x100": INT;
    31 COMBAT_GOLD_GAINED = "combat_gold_gained": INT;
}

columns! {
    /// `ep_stats [32] i32`: written at done steps, zero otherwise (§7.7). `encounter_id`,
    /// `start_hp`, `start_max_hp` and `sampler_id` say how the episode was drawn (the real game;
    /// 0 for the toy fixture), so results can be split per encounter. `hp` and `max_hp` (1.4) are
    /// the player's at the end (`hp` is 0 at a STALLED end, 1.7, as at a death). `content_mask_id`: 0 for exact content, else a nonzero digest of
    /// the content mask (config, so not in the observation). `ascension` (1.5): the episode's
    /// level, as `scalars.ascension` shows it. `scenario` (1.6): under the file sampler
    /// (`sampler_id` FILE) the scenario the episode played, numbered from 1 in file order (the
    /// table's row plus one; blank lines are not scenarios), 0 under the other samplers.
    /// `exam_encounter_id`, `exam_hp`, `exam_max_hp` (1.12): under the Act-2 exam (`sts.exam`),
    /// the exam's encounter once the episode entered it and the HP and max HP the run carried
    /// into it (after the heal); 0 without the exam or before it. `start_act`, `start_floor`
    /// (1.13): where the episode started (the spec's act and floor after the act episodes' node
    /// rule; act 1 and floor 0 for a run from Neow), so a run's acts climbed are `act -
    /// start_act`; `last_encounter_id` (1.13): the encounter of the episode's last combat (Java's
    /// `lastCombatMetricKey`: a combat room's encounter or an event fight's key), 0 before any:
    /// at a death, the fight that killed the player. `heart_killed` (1.16): 1 at a VICTORY in
    /// Act 4's TrueVictoryRoom (the Corrupt Heart killed, under the final act with the three
    /// keys), 0 at a VICTORY in Act 3's VictoryRoom and at every other end. `forfeit_keys` (1.25):
    /// at a FORFEIT end (`sts.key_forfeit`), the keys the forfeit's step made unobtainable as bits
    /// (1 ruby, 2 emerald, 4 sapphire: the `scalars` key columns' order), 0 at every other end.
    mod es; static EP_STAT_COLUMNS;
    0 FLOOR = "floor": INT;
    1 ACT = "act": INT;
    2 WIN = "win": BOOL;
    3 DECISIONS = "decisions": INT;
    4 TURNS = "turns": INT;
    5 PASSES = "passes": INT;
    6 DECK_SIZE = "deck_size": INT;
    7 RELICS = "relics": INT;
    8 AUTO_STEPS = "auto_steps": INT;
    9 CONTENT_MASK_ID = "content_mask_id": INT;
    10 SEED_LO = "seed_lo": BITS;
    11 SEED_HI = "seed_hi": BITS;
    12 OUTCOME = "outcome": Kind::Enum(&E_OUTCOME);
    13 FINAL_GEN = "final_gen": INT;
    14 HP = "hp": INT;
    15 ILLEGAL = "illegal_actions": INT;
    16 ENCOUNTER_ID = "encounter_id": Kind::Id(&V_ENCOUNTER);
    17 START_HP = "start_hp": INT;
    18 START_MAX_HP = "start_max_hp": INT;
    19 SAMPLER_ID = "sampler_id": Kind::Enum(&E_SAMPLER);
    20 MAX_HP = "max_hp": INT;
    21 ASCENSION = "ascension": INT;
    22 SCENARIO = "scenario": INT;
    23 EXAM_ENCOUNTER_ID = "exam_encounter_id": Kind::Id(&V_ENCOUNTER);
    24 EXAM_HP = "exam_hp": INT;
    25 EXAM_MAX_HP = "exam_max_hp": INT;
    26 START_ACT = "start_act": INT;
    27 START_FLOOR = "start_floor": INT;
    28 LAST_ENCOUNTER_ID = "last_encounter_id": Kind::Id(&V_ENCOUNTER);
    29 HEART_KILLED = "heart_killed": BOOL;
    30 FORFEIT_KEYS = "forfeit_keys": INT;
}

// Static per-id tables (§7.4), sent once.

columns! {
    /// `card_meta [512, 16] i16`.
    mod cm; static CARD_META_COLUMNS;
    0 TYPE = "type": Kind::Enum(&E_CARD_TYPE);
    1 RARITY = "rarity": Kind::Enum(&E_CARD_RARITY);
    2 COLOR = "color": Kind::Enum(&E_CARD_COLOR);
    3 TARGET = "target": Kind::Enum(&E_CARD_TARGET);
    4 COST = "cost": INT;
    5 COST_UPG = "cost_upgraded": INT;
    6 DAMAGE = "damage": INT;
    7 DAMAGE_UPG = "damage_upgrade_delta": INT;
    8 BLOCK = "block": INT;
    9 BLOCK_UPG = "block_upgrade_delta": INT;
    10 MAGIC = "magic": INT;
    11 MAGIC_UPG = "magic_upgrade_delta": INT;
    12 ETHEREAL = "ethereal": BOOL;
    13 EXHAUST = "exhaust": BOOL;
    14 INNATE = "innate": BOOL;
    15 RETAIN = "retain": BOOL;
}

columns! {
    /// `relic_meta [256, 4] i16`.
    mod rm; static RELIC_META_COLUMNS;
    0 TIER = "tier": Kind::Enum(&E_RELIC_TIER);
}

columns! {
    /// `potion_meta [64, 4] i16`. Column 2 (the old `usable_out_of_combat`) is reserved until a
    /// jar dump gives it a value (M1 plan Decision 10).
    mod pm; static POTION_META_COLUMNS;
    0 RARITY = "rarity": Kind::Enum(&E_POTION_RARITY);
    1 TARGET_REQUIRED = "target_required": BOOL;
    2 RESERVED2 = "": RESERVED;
    3 POTENCY = "potency": INT;
}

columns! {
    /// `power_meta [256, 4] i16`: reserved until a power-metadata dump exists (M1 plan
    /// Decision 10; the old `type` and `stacks` had no jar source). A power's BUFF/DEBUFF is the
    /// per-instance `powers.power_type`.
    mod wm; static POWER_META_COLUMNS;
    0 RESERVED0 = "": RESERVED;
    1 RESERVED1 = "": RESERVED;
}

columns! {
    /// `monster_meta [128, 4] i16`: reserved until a monster-metadata dump exists (M1 plan
    /// Decision 10; the old type/act/hp_min/hp_max had no jar source).
    mod mm; static MONSTER_META_COLUMNS;
    0 RESERVED0 = "": RESERVED;
    1 RESERVED1 = "": RESERVED;
    2 RESERVED2 = "": RESERVED;
    3 RESERVED3 = "": RESERVED;
}

columns! {
    /// `encounter_meta [128, 8, 2] i16` (schema 1.19, the spec's §2.2b; `sts::meta`): each
    /// encounter's expected monsters. Row = the encounter coding (`EncounterId` index + 1, as
    /// `scalars.act_boss_id` and `bags.id` of bags 1-2; row 0 empty), then up to
    /// [`ENCOUNTER_MONSTER_SLOTS`] `(monster_id, count)` pairs, unused pairs zero: `monster_id` in
    /// the coding of `monsters.monster_id` (the id + 1), `count` the expected number of that
    /// monster in the encounter in units of 1/100 (a fixed line-up's exact count × 100; a random
    /// line-up's expectation under the spawn rules, `helpers/MonsterHelper.java`), from
    /// `sts_engine::next_rooms::encounter_monster_counts`.
    mod em; static ENCOUNTER_META_COLUMNS;
    0 MONSTER_ID = "monster_id": Kind::Id(&V_MONSTER);
    1 COUNT = "count": INT;
}

/// The `(monster_id, count)` pairs per encounter of `encounter_meta` (schema 1.19).
pub const ENCOUNTER_MONSTER_SLOTS: usize = 8;

columns! {
    /// `move_meta [1024, 4] i16`: move vocabulary id → (monster, Java move byte). Columns 2 and
    /// 3 (the old intent and base damage) are reserved until a move dump gives them values (M1
    /// plan Decision 10).
    mod vm; static MOVE_META_COLUMNS;
    0 MONSTER_ID = "monster_id": Kind::Id(&V_MONSTER);
    1 MOVE_BYTE = "move_byte": INT;
    2 RESERVED2 = "": RESERVED;
    3 RESERVED3 = "": RESERVED;
}

// ---------------------------------------------------------------------------------------------
// Tables
// ---------------------------------------------------------------------------------------------

pub const SCALARS: usize = 80;
pub const CARD_COLS: usize = 15;
pub const CARD_B_COLS: usize = 12;
pub const MONSTER_COLS: usize = 24;
pub const POWER_ROWS: usize = 64;
/// 10 since schema 2.3 (8 until 2.2: the held card's `card_cost` and `card_free_to_play_once`
/// are appended).
pub const POWER_COLS: usize = 10;
pub const POTION_COLS: usize = 8;
pub const OPTION_COLS: usize = 12;
pub const RELIC_ROWS: usize = 48;
/// 9 since schema 2.2 (6 until 2.1: Orange Pellets' three `need_*` columns are appended).
pub const RELIC_COLS: usize = 9;
pub const MAP_ROWS: usize = 106;
pub const MAP_COLS: usize = 3;
/// `paths` (schema 1.19): the current node (1.26: or the root), then one row per MAP option (at
/// most 7 per row of the map, Wing Boots included); 48 columns since 1.26 (20 at 1.19, 22 at
/// 1.20).
pub const PATH_ROWS: usize = 8;
pub const PATH_COLS: usize = 48;
/// `bags` (schema 1.19): `sts_engine::next_rooms::BAG_ROWS`.
pub const BAG_ROWS: usize = 48;
pub const BAG_COLS: usize = 3;
/// `cards_draw` (schema 1.21): one row per `cards` row, the three horizons.
pub const CARD_DRAW_COLS: usize = 3;
/// `next_hand` (schema 1.21): nine named columns, 9-15 reserved.
pub const NEXT_HAND: usize = 16;
/// `act_deck` (schema 1.22): compact rows, one per atomic effect of a legal action.
pub const ACT_DECK_ROWS: usize = 64;
pub const ACT_DECK_COLS: usize = 8;
/// `act_deck.p_permille`'s unit: a probability of 1 is 1000.
pub const FIGHT_P_UNIT: i16 = 1000;
/// `orbs` (schema 2.0): one row per orb slot (`sts_engine::orbs::MAX_ORBS`), three columns.
pub const ORB_ROWS: usize = 10;
pub const ORB_COLS: usize = 3;
const _: () = assert!(ORB_ROWS == sts_engine::orbs::MAX_ORBS);
/// `intents` (schema 2.1): per monster row at most [`INTENT_CAP`] NOW rows and as many NEXT
/// rows, so every row fits; 23 columns. The cap is five: the most outcomes a distribution of
/// the game holds (the Writhing Mass's five moves under Runic Dome, up to 14.5% of the mass in
/// the fifth; counted over every class, 2026-12-12).
pub const INTENT_CAP: usize = 5;
pub const INTENT_ROWS: usize = 2 * INTENT_CAP * MAX_MONSTERS;
pub const INTENT_COLS: usize = 23;
const _: () = assert!(INTENT_ROWS == 60 && ic::NAMED == INTENT_COLS);
/// `counts` (schema 1.23): 22 named columns (20 until 1.26, 21 at 2.0), 22-31 reserved.
pub const COUNTS: usize = 32;
/// `hashes` (schema 1.23): one row per hashed observation table (`HASHED_TABLES` of them), the
/// rest reserved; two `i32` halves per row.
pub const HASH_ROWS: usize = 24;
pub const HASH_COLS: usize = 2;
/// The observation tables `hashes` covers: the ones before `counts` in `OBS_TABLES` (every table
/// of schema 1.22, since 2.0 `orbs` and since 2.1 `intents`; `counts` and `hashes` themselves
/// are derived from them and not hashed).
pub const HASHED_TABLES: usize = 18;
pub const EVENTS: usize = 32;
pub const EP_STATS: usize = 32;

/// Default final-pool depth per env (§7.7).
pub const DEFAULT_KF: usize = 8;

pub static T_SCALARS: TableSpec = TableSpec {
    name: "scalars",
    shape: &[SCALARS],
    dtype: Dtype::I32,
    columns: SCALAR_COLUMNS,
    role: Role::Obs,
};
pub static T_CARDS: TableSpec = TableSpec {
    name: "cards",
    shape: &[CARD_ROWS, CARD_COLS],
    dtype: Dtype::I16,
    columns: CARD_COLUMNS,
    role: Role::Obs,
};
pub static T_CARDS_B: TableSpec = TableSpec {
    name: "cards_b",
    shape: &[CARD_ROWS, CARD_B_COLS],
    dtype: Dtype::U8,
    columns: CARD_B_COLUMNS,
    role: Role::Obs,
};
pub static T_HAND_DMG: TableSpec = TableSpec {
    name: "hand_dmg",
    shape: &[MAX_HAND, MAX_MONSTERS],
    dtype: Dtype::I16,
    columns: HAND_DMG_COLUMNS,
    role: Role::Obs,
};
pub static T_MONSTERS: TableSpec = TableSpec {
    name: "monsters",
    shape: &[MAX_MONSTERS, MONSTER_COLS],
    dtype: Dtype::I16,
    columns: MONSTER_COLUMNS,
    role: Role::Obs,
};
pub static T_POWERS: TableSpec = TableSpec {
    name: "powers",
    shape: &[POWER_ROWS, POWER_COLS],
    dtype: Dtype::I16,
    columns: POWER_COLUMNS,
    role: Role::Obs,
};
pub static T_POTIONS: TableSpec = TableSpec {
    name: "potions",
    shape: &[MAX_POTIONS, POTION_COLS],
    dtype: Dtype::I16,
    columns: POTION_COLUMNS,
    role: Role::Obs,
};
pub static T_OPTIONS: TableSpec = TableSpec {
    name: "options",
    shape: &[OPTION_ROWS, OPTION_COLS],
    dtype: Dtype::I16,
    columns: OPTION_COLUMNS,
    role: Role::Obs,
};
pub static T_RELICS: TableSpec = TableSpec {
    name: "relics",
    shape: &[RELIC_ROWS, RELIC_COLS],
    dtype: Dtype::I16,
    columns: RELIC_COLUMNS,
    role: Role::Obs,
};
pub static T_MAP: TableSpec = TableSpec {
    name: "map",
    shape: &[MAP_ROWS, MAP_COLS],
    dtype: Dtype::U8,
    columns: MAP_COLUMNS,
    role: Role::Obs,
};
pub static T_MASK: TableSpec = TableSpec {
    name: "mask",
    shape: &[ACTION_COUNT],
    dtype: Dtype::U8,
    columns: &[],
    role: Role::Obs,
};
pub static T_PATHS: TableSpec = TableSpec {
    name: "paths",
    shape: &[PATH_ROWS, PATH_COLS],
    dtype: Dtype::U8,
    columns: PATH_COLUMNS,
    role: Role::Obs,
};
pub static T_BAGS: TableSpec = TableSpec {
    name: "bags",
    shape: &[BAG_ROWS, BAG_COLS],
    dtype: Dtype::I16,
    columns: BAG_COLUMNS,
    role: Role::Obs,
};
pub static T_CARDS_DRAW: TableSpec = TableSpec {
    name: "cards_draw",
    shape: &[CARD_ROWS, CARD_DRAW_COLS],
    dtype: Dtype::I16,
    columns: CARD_DRAW_COLUMNS,
    role: Role::Obs,
};
pub static T_NEXT_HAND: TableSpec = TableSpec {
    name: "next_hand",
    shape: &[NEXT_HAND],
    dtype: Dtype::I16,
    columns: NEXT_HAND_COLUMNS,
    role: Role::Obs,
};
pub static T_ACT_DECK: TableSpec = TableSpec {
    name: "act_deck",
    shape: &[ACT_DECK_ROWS, ACT_DECK_COLS],
    dtype: Dtype::I16,
    columns: ACT_DECK_COLUMNS,
    role: Role::Obs,
};
pub static T_ORBS: TableSpec = TableSpec {
    name: "orbs",
    shape: &[ORB_ROWS, ORB_COLS],
    dtype: Dtype::I16,
    columns: ORB_COLUMNS,
    role: Role::Obs,
};
pub static T_INTENTS: TableSpec = TableSpec {
    name: "intents",
    shape: &[INTENT_ROWS, INTENT_COLS],
    dtype: Dtype::I16,
    columns: INTENT_COLUMNS,
    role: Role::Obs,
};
pub static T_COUNTS: TableSpec = TableSpec {
    name: "counts",
    shape: &[COUNTS],
    dtype: Dtype::I16,
    columns: COUNT_COLUMNS,
    role: Role::Obs,
};
pub static T_HASHES: TableSpec = TableSpec {
    name: "hashes",
    shape: &[HASH_ROWS, HASH_COLS],
    dtype: Dtype::I32,
    columns: HASH_COLUMNS,
    role: Role::Obs,
};
pub static T_EVENTS: TableSpec = TableSpec {
    name: "events",
    shape: &[EVENTS],
    dtype: Dtype::I32,
    columns: EVENT_COLUMNS,
    role: Role::Ring,
};
pub static T_EP_STATS: TableSpec = TableSpec {
    name: "ep_stats",
    shape: &[EP_STATS],
    dtype: Dtype::I32,
    columns: EP_STAT_COLUMNS,
    role: Role::Ring,
};
pub static T_TERMINATED: TableSpec = TableSpec {
    name: "terminated",
    shape: &[],
    dtype: Dtype::U8,
    columns: &[],
    role: Role::Ring,
};
pub static T_TRUNCATED: TableSpec = TableSpec {
    name: "truncated",
    shape: &[],
    dtype: Dtype::U8,
    columns: &[],
    role: Role::Ring,
};
pub static T_OUTCOME: TableSpec = TableSpec {
    name: "outcome",
    shape: &[],
    dtype: Dtype::U8,
    columns: &[],
    role: Role::Ring,
};
pub static T_ERROR_CODE: TableSpec = TableSpec {
    name: "error_code",
    shape: &[],
    dtype: Dtype::U8,
    columns: &[],
    role: Role::Ring,
};
/// −1, or the env's final-pool slot holding this step's pre-reset observation.
pub static T_FINAL_REF: TableSpec = TableSpec {
    name: "final_ref",
    shape: &[],
    dtype: Dtype::I16,
    columns: &[],
    role: Role::Ring,
};
/// Final pool only: the env's 1-based final-write generation stored in each pool slot; a
/// ring entry is valid iff `final_gen[i, final_ref] == ep_stats[FINAL_GEN]`.
pub static T_FINAL_GEN: TableSpec = TableSpec {
    name: "final_gen",
    shape: &[],
    dtype: Dtype::I32,
    columns: &[],
    role: Role::Final,
};

/// Observation tables, in canonical order (the same order in the ring and the final pool).
/// Within a major version tables are only ever appended (`paths` and `bags`, schema 1.19, after
/// `mask`; `cards_draw` and `next_hand`, schema 1.21, after `bags`; `act_deck`, schema 1.22,
/// after `next_hand`; `counts` and `hashes`, schema 1.23, after `act_deck`). The raw tables come
/// first and the two derived tables last: `hashes` row `i` is `OBS_TABLES[i]`'s for `i <`
/// [`HASHED_TABLES`], and the row-group key and the binding accept a table index below
/// `HASHED_TABLES` alone (`crate::sizes`, `sts_py::row_sizes`), so the hashed tables are a
/// prefix of this list. Schema 2.0 therefore inserted `orbs` at index 16, before `counts` and
/// `hashes` (which moved to 17 and 18; the major version moved every later byte offset anyway,
/// through the wider `scalars`). A raw table added by a later version goes there too, under a
/// version that says so; consumers read tables by name. Schema 2.1 inserted `intents` at index
/// 17 (`counts` and `hashes` at 18 and 19).
pub static OBS_TABLES: [&TableSpec; 20] = [
    &T_SCALARS,
    &T_CARDS,
    &T_CARDS_B,
    &T_HAND_DMG,
    &T_MONSTERS,
    &T_POWERS,
    &T_POTIONS,
    &T_OPTIONS,
    &T_RELICS,
    &T_MAP,
    &T_MASK,
    &T_PATHS,
    &T_BAGS,
    &T_CARDS_DRAW,
    &T_NEXT_HAND,
    &T_ACT_DECK,
    &T_ORBS,
    &T_INTENTS,
    &T_COUNTS,
    &T_HASHES,
];

// The derived tables sit right after the hashed ones, and `hashes` has a row for each of those.
const _: () = {
    assert!(HASHED_TABLES + 2 == OBS_TABLES.len());
    assert!(HASHED_TABLES <= HASH_ROWS);
};

/// Ring-only buffers, in canonical order.
pub static RING_ONLY: [&TableSpec; 7] = [
    &T_EVENTS,
    &T_EP_STATS,
    &T_TERMINATED,
    &T_TRUNCATED,
    &T_OUTCOME,
    &T_ERROR_CODE,
    &T_FINAL_REF,
];

/// Static tables, in canonical order (`static_digest` digests them in it); `encounter_meta`
/// (schema 1.19) sits beside `monster_meta`, and every lookup is by name.
pub static STATIC_TABLES: [&TableSpec; 9] = [
    &TableSpec {
        name: "card_meta",
        shape: &[512, 16],
        dtype: Dtype::I16,
        columns: CARD_META_COLUMNS,
        role: Role::Static,
    },
    &TableSpec {
        name: "relic_meta",
        shape: &[256, 4],
        dtype: Dtype::I16,
        columns: RELIC_META_COLUMNS,
        role: Role::Static,
    },
    &TableSpec {
        name: "potion_meta",
        shape: &[64, 4],
        dtype: Dtype::I16,
        columns: POTION_META_COLUMNS,
        role: Role::Static,
    },
    &TableSpec {
        name: "power_meta",
        shape: &[256, 4],
        dtype: Dtype::I16,
        columns: POWER_META_COLUMNS,
        role: Role::Static,
    },
    &TableSpec {
        name: "monster_meta",
        shape: &[128, 4],
        dtype: Dtype::I16,
        columns: MONSTER_META_COLUMNS,
        role: Role::Static,
    },
    &TableSpec {
        name: "encounter_meta",
        shape: &[V_ENCOUNTER.size as usize, ENCOUNTER_MONSTER_SLOTS, 2],
        dtype: Dtype::I16,
        columns: ENCOUNTER_META_COLUMNS,
        role: Role::Static,
    },
    &TableSpec {
        name: "move_meta",
        shape: &[1024, 4],
        dtype: Dtype::I16,
        columns: MOVE_META_COLUMNS,
        role: Role::Static,
    },
    &TableSpec {
        name: "event_option_meta",
        shape: &[128, 24, 4],
        dtype: Dtype::I16,
        columns: &[],
        role: Role::Static,
    },
    &TableSpec {
        name: "neow_meta",
        shape: &[24, 8, 4],
        dtype: Dtype::I16,
        columns: &[],
        role: Role::Static,
    },
];

/// Bytes the ring stores per env per step (all obs tables plus the ring-only buffers).
pub const fn bytes_per_step() -> usize {
    let mut n = 0;
    let mut i = 0;
    while i < OBS_TABLES.len() {
        n += OBS_TABLES[i].bytes();
        i += 1;
    }
    let mut i = 0;
    while i < RING_ONLY.len() {
        n += RING_ONLY[i].bytes();
        i += 1;
    }
    n
}

/// Bytes of one final-pool slot (obs tables plus `final_gen`).
pub const fn bytes_per_final_slot() -> usize {
    let mut n = T_FINAL_GEN.bytes();
    let mut i = 0;
    while i < OBS_TABLES.len() {
        n += OBS_TABLES[i].bytes();
        i += 1;
    }
    n
}

const _: () = assert!(bytes_per_step() <= BUDGET_BYTES);

fn kind_json(k: Kind) -> Value {
    match k {
        Kind::Reserved => json!({"kind": "reserved"}),
        Kind::Id(v) => json!({"kind": "id", "vocab": v.name, "size": v.size}),
        Kind::Int => json!({"kind": "int"}),
        Kind::Bool => json!({"kind": "bool"}),
        Kind::Enum(e) => json!({"kind": "enum", "enum": e.name, "size": e.n}),
        Kind::Bits => json!({"kind": "bits"}),
    }
}

fn table_json(t: &TableSpec) -> Value {
    let mut cols = Vec::new();
    if !t.columns.is_empty() {
        let width = *t.shape.last().unwrap();
        for k in 0..width {
            let mut c = match t.columns.get(k) {
                Some(col) if !matches!(col.kind, Kind::Reserved) => {
                    let mut c = kind_json(col.kind);
                    c["name"] = json!(col.name);
                    c
                }
                _ => json!({"name": format!("_reserved{k}"), "kind": "reserved"}),
            };
            c["offset"] = json!(k);
            cols.push(c);
        }
    }
    let role = match t.role {
        Role::Obs => "obs",
        Role::Ring => "ring",
        Role::Final => "final",
        Role::Static => "static",
    };
    json!({
        "name": t.name,
        "shape": t.shape,
        "dtype": t.dtype.numpy(),
        "role": role,
        "bytes": t.bytes(),
        "columns": cols,
    })
}

/// FNV-1a 64, for the schema fingerprint.
fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// FNV-1a 64 of the static per-id tables' contents: every table in [`STATIC_TABLES`] order,
/// every row, each value as little-endian `i16` bytes. `schema_value` reports it as
/// `static_digest`, so a checkpoint can tell whether the static tables it was trained with
/// changed (M1 plan Decision 10). (During the multi-character port, 2026-11-22 to schema 2.0,
/// the rows past the pre-port card, relic, potion and power ids were read as zero, so that the
/// digest stood still while the port appended ids; the switch ended that rule.)
pub fn static_digest(t: &crate::game::StaticTables) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for spec in STATIC_TABLES.iter() {
        let (_, v) = t
            .tables
            .iter()
            .find(|(s, _)| s.name == spec.name)
            .unwrap_or_else(|| panic!("static table {} missing", spec.name));
        assert_eq!(v.len(), spec.elems(), "static table {}", spec.name);
        for &x in v.iter() {
            for b in x.to_le_bytes() {
                h ^= b as u64;
                h = h.wrapping_mul(0x0100_0000_01b3);
            }
        }
    }
    h
}

/// The full schema as JSON (`env.schema()`); `game` names the game behind the env and
/// `statics` are its static tables (`env.static_tables()`), digested into `static_digest`.
///
/// `schema_hash` fingerprints the interface only (tables, columns, vocabularies, enums,
/// versions): it leaves out `game` and `static_digest`, which depend on the game.
pub fn schema_value(game: &str, statics: &crate::game::StaticTables) -> Value {
    let tables: Vec<Value> = OBS_TABLES
        .iter()
        .chain(RING_ONLY.iter())
        .chain(std::iter::once(&&T_FINAL_GEN))
        .map(|t| table_json(t))
        .collect();
    let statics_json: Vec<Value> = STATIC_TABLES.iter().map(|t| table_json(t)).collect();
    let vocabs: serde_json::Map<String, Value> = VOCABS
        .iter()
        .map(|v| (v.name.to_string(), json!(v.size)))
        .collect();
    let enums: serde_json::Map<String, Value> = ENUMS
        .iter()
        .map(|e| (e.name.to_string(), json!({"size": e.n, "values": e.values})))
        .collect();
    let mut v = json!({
        "schema_version": [SCHEMA_VERSION.0, SCHEMA_VERSION.1],
        "schema_version_i32": SCHEMA_VERSION_I32,
        "layout_version": crate::layout::LAYOUT_VERSION,
        "action_count": ACTION_COUNT,
        "bytes_per_step": bytes_per_step(),
        "bytes_per_final_slot": bytes_per_final_slot(),
        "budget_bytes": BUDGET_BYTES,
        "default_kf": DEFAULT_KF,
        "obs_tables": OBS_TABLES.iter().map(|t| t.name).collect::<Vec<_>>(),
        "ring_tables": RING_ONLY.iter().map(|t| t.name).collect::<Vec<_>>(),
        "tables": tables,
        "static_tables": statics_json,
        "vocabs": vocabs,
        "enums": enums,
    });
    // The fingerprint covers the interface only, not the game name or its static tables.
    let fp = fnv1a(v.to_string().as_bytes());
    v["schema_hash"] = json!(format!("{fp:016x}"));
    v["static_digest"] = json!(format!("{:016x}", static_digest(statics)));
    v["game"] = json!(game);
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::StaticTables;

    #[test]
    fn byte_budget_matches_design() {
        // DESIGN §8 table (schema 0.4): 7,980 B/step against the 8,192 B budget.
        assert_eq!(T_CARDS.bytes() + T_CARDS_B.bytes(), 2880 + 1152);
        // (Schema 2.3's `powers` is 10 columns: 1,280 B, 256 B more than the 1,024 B of 0.4 to 2.2.)
        assert_eq!(T_POWERS.bytes(), 1280);
        assert_eq!(T_OPTIONS.bytes(), 768);
        // (Schema 2.2's `relics` is 9 columns: 864 B, 288 B more than the 576 B of 0.4 to 2.1.)
        assert_eq!(T_RELICS.bytes(), 864);
        assert_eq!(T_MAP.bytes(), 318);
        assert_eq!(T_MONSTERS.bytes(), 288);
        // (Schema 2.0's `scalars` is 80 columns: 320 B, 64 B more than the 256 B of 0.4 to 1.26.)
        assert_eq!(T_SCALARS.bytes(), 320);
        assert_eq!(T_MASK.bytes(), 256);
        assert_eq!(T_EVENTS.bytes(), 128);
        assert_eq!(T_EP_STATS.bytes(), 128);
        assert_eq!(T_HAND_DMG.bytes(), 120);
        assert_eq!(T_POTIONS.bytes(), 80);
        let flags: usize = RING_ONLY[2..].iter().map(|t| t.bytes()).sum();
        assert_eq!(flags, 6);
        // Schema 1.19's tables: 448 B more, against a budget raised to 8,704 B (1.20's wider
        // `paths` 16 B more).
        // (1.26's 48-column `paths`: 208 B more than 1.20's 176, within the budget.)
        assert_eq!((T_PATHS.bytes(), T_BAGS.bytes()), (384, 288));
        // Schema 1.21's: 608 B more, against a budget raised to 9,216 B.
        assert_eq!((T_CARDS_DRAW.bytes(), T_NEXT_HAND.bytes()), (576, 32));
        // Schema 1.22's `act_deck`: 1,024 B more, against a budget raised to 10,240 B.
        assert_eq!(T_ACT_DECK.bytes(), 1024);
        // Schema 1.23's `counts` and `hashes`: 256 B more, against a budget raised to 10,752 B.
        assert_eq!((T_COUNTS.bytes(), T_HASHES.bytes()), (64, 192));
        // Schema 2.0's wider `scalars` (64 B more) and `orbs` (60 B), within the budget.
        assert_eq!(T_ORBS.bytes(), 60);
        // Schema 2.1's `intents`: 2,760 B more, against a budget raised to 13,824 B.
        assert_eq!(T_INTENTS.bytes(), 2760);
        // Schema 2.2's wider `relics`: 288 B more (48 rows x 3 columns x 2 B), within the budget
        // (112 B left). Schema 2.3's wider `powers`: 256 B more (64 rows x 2 columns x 2 B),
        // against a budget raised to 14,336 B.
        assert_eq!(
            bytes_per_step(),
            7980 + 464 + 608 + 1024 + 256 + 208 + 64 + 60 + 2760 + 288 + 256
        );
        assert_eq!((bytes_per_step(), BUDGET_BYTES), (13968, 14336));
        const { assert!(bytes_per_step() <= BUDGET_BYTES) };
    }

    #[test]
    fn named_columns_fit() {
        for t in OBS_TABLES
            .iter()
            .chain(RING_ONLY.iter())
            .chain(STATIC_TABLES.iter())
        {
            if !t.columns.is_empty() {
                assert!(t.columns.len() <= *t.shape.last().unwrap(), "{}", t.name);
            }
            for c in t.columns {
                // A declared reserved column has no name; every other column has one.
                assert_eq!(
                    c.name.is_empty(),
                    matches!(c.kind, Kind::Reserved),
                    "{}",
                    t.name
                );
            }
        }
        assert_eq!(cc::NAMED, CARD_COLS);
        assert_eq!(cb::NAMED, CARD_B_COLS);
        assert_eq!(rc::NAMED, RELIC_COLS);
        const { assert!(sc::NAMED <= SCALARS) };
        // Combat subset of the scalars is columns 0..32.
        assert_eq!(sc::OBS_OVERFLOW, 31);
        // The 0.4 additions sit where 0.3 had reserved columns.
        assert_eq!((pc::POWER_TYPE, mc::AUX0, mc::AUX1), (5, 19, 20));
        assert_eq!((es::ENCOUNTER_ID, es::SAMPLER_ID), (16, 19));
    }

    #[test]
    fn select_codes_name_their_enum_values() {
        let purposes = [
            (SelectPurpose::None, "NONE"),
            (SelectPurpose::Discard, "DISCARD"),
            (SelectPurpose::Exhaust, "EXHAUST"),
            (SelectPurpose::Upgrade, "UPGRADE"),
            (SelectPurpose::Remove, "REMOVE"),
            (SelectPurpose::Transform, "TRANSFORM"),
            (SelectPurpose::ToHand, "TO_HAND"),
            (SelectPurpose::ToDrawTop, "TO_DRAW_TOP"),
            (SelectPurpose::Retain, "RETAIN"),
            (SelectPurpose::Duplicate, "DUPLICATE"),
            (SelectPurpose::Bottle, "BOTTLE"),
            (SelectPurpose::Choose, "CHOOSE"),
            (SelectPurpose::ToDrawBottom, "TO_DRAW_BOTTOM"),
            (SelectPurpose::Play, "PLAY"),
            (SelectPurpose::Scry, "SCRY"),
        ];
        assert_eq!(purposes.len(), E_SELECT_PURPOSE.values.len());
        for (p, name) in purposes {
            assert_eq!(E_SELECT_PURPOSE.values[p as usize], name);
        }
        for (k, name) in [
            (SelectSourceKind::None, "NONE"),
            (SelectSourceKind::Card, "CARD"),
            (SelectSourceKind::Relic, "RELIC"),
            (SelectSourceKind::Potion, "POTION"),
            (SelectSourceKind::Event, "EVENT"),
            (SelectSourceKind::Campfire, "CAMPFIRE"),
            (SelectSourceKind::Shop, "SHOP"),
            (SelectSourceKind::Neow, "NEOW"),
            (SelectSourceKind::Power, "POWER"),
        ] {
            assert_eq!(E_SELECT_SOURCE.values[k as usize], name);
        }
        assert_eq!(
            E_SELECT_SOURCE.values.len(),
            SelectSourceKind::Power as usize + 1
        );
        assert_eq!(E_SKIP_MEANING.values[4], "CANCEL");
    }

    #[test]
    fn the_1_4_additions_sit_where_they_belong() {
        // HIDDEN follows Java's intents (ordinal + 1 up to UNKNOWN, 17); the end max HP takes
        // ep_stats' first reserved column; scalars 35 is reserved again.
        assert_eq!(E_INTENT.values.len(), INTENT_HIDDEN as usize + 1);
        assert_eq!(E_INTENT.values[INTENT_HIDDEN as usize], "HIDDEN");
        assert_eq!(E_INTENT.values[INTENT_HIDDEN as usize - 1], "UNKNOWN");
        assert!(E_INTENT.values.len() as u32 <= E_INTENT.n);
        assert_eq!(es::MAX_HP, 20);
        assert!(matches!(SCALAR_COLUMNS[35].kind, Kind::Reserved));
        assert_eq!(E_SELECT_SOURCE.n, 16);
    }

    #[test]
    fn the_1_5_additions_sit_where_they_belong() {
        // The level takes the meta range's first free scalar (after purge_cost) and ep_stats'
        // first reserved column.
        assert_eq!((sc::PURGE_COST, sc::ASCENSION), (40, 41));
        assert_eq!((es::MAX_HP, es::ASCENSION), (20, 21));
        assert!(matches!(SCALAR_COLUMNS[sc::ASCENSION].kind, Kind::Int));
    }

    #[test]
    fn the_1_6_additions_sit_where_they_belong() {
        // The scenario row takes ep_stats' first reserved column; FILE follows the samplers.
        assert_eq!((es::ASCENSION, es::SCENARIO), (21, 22));
        assert!(matches!(EP_STAT_COLUMNS[es::SCENARIO].kind, Kind::Int));
        assert_eq!(E_SAMPLER.values[4], "FILE");
        assert!(E_SAMPLER.values.len() as u32 <= E_SAMPLER.n);
    }

    #[test]
    fn the_1_7_additions_sit_where_they_belong() {
        // STALLED follows ESCAPED; the count takes the meta range's first free scalar (after
        // ascension) and `stalled` the first free events column (after escaped).
        assert_eq!(E_OUTCOME.values[Outcome::Stalled as usize], "STALLED");
        assert_eq!(Outcome::Stalled as usize, Outcome::Escaped as usize + 1);
        assert!(E_OUTCOME.values.len() as u32 <= E_OUTCOME.n);
        assert_eq!((sc::ASCENSION, sc::NO_PROGRESS_TURNS), (41, 42));
        assert_eq!((ev::ESCAPED, ev::STALLED), (26, 27));
    }

    #[test]
    fn the_1_8_additions_sit_where_they_belong() {
        // ACT_END follows STALLED; the meta tables and columns the act episodes write existed
        // (reserved or zero) from 0.4 on, so nothing moves; the select sources the deck grids
        // name were in the enum's values already.
        assert_eq!(E_OUTCOME.values[Outcome::ActEnd as usize], "ACT_END");
        assert_eq!(Outcome::ActEnd as usize, Outcome::Stalled as usize + 1);
        assert!(E_OUTCOME.values.len() as u32 <= E_OUTCOME.n);
        assert_eq!(
            (
                sc::ACT_BOSS_ID,
                sc::EVENT_ID,
                sc::EVENT_SCREEN,
                sc::PURGE_COST
            ),
            (37, 38, 39, 40)
        );
        assert_eq!(
            (oc::KIND, oc::ENABLED, oc::REF_ROW, oc::NAMED),
            (0, 9, 10, 11)
        );
        assert_eq!((mp::SYMBOL, mp::EDGES, mp::DYN, mp::NAMED), (0, 1, 2, 3));
        assert_eq!(
            (
                ev::FLOOR_DELTA,
                ev::GOLD_DELTA,
                ev::CARDS_ADDED,
                ev::RELICS_ADDED,
                ev::VICTORY
            ),
            (10, 12, 13, 16, 19)
        );
        assert_eq!(
            E_SELECT_SOURCE.values[SelectSourceKind::Neow as usize],
            "NEOW"
        );
    }

    #[test]
    fn the_1_10_additions_sit_where_they_belong() {
        // The entity kind is a new enum after the others (no frozen enum moves; schema 1.22
        // appends `deck_change` after it, schema 2.0 two more); the options table keeps its
        // columns (p4..p6 were zero for every EVENT row), its reserved column 11 stays reserved.
        assert_eq!(enum_at("deck_change"), enum_at("option_entity") + 1);
        assert_eq!(ENUMS[enum_at("option_entity") - 1].name, "sampler");
        for (code, name) in [
            (crate::sts::view::OPTION_ENTITY_CARD, "CARD"),
            (crate::sts::view::OPTION_ENTITY_POTION, "POTION"),
            (crate::sts::view::OPTION_ENTITY_RELIC, "RELIC"),
            (crate::sts::view::OPTION_ENTITY_ENCOUNTER, "ENCOUNTER"),
        ] {
            assert_eq!(E_OPTION_ENTITY.values[code as usize], name);
        }
        assert!(E_OPTION_ENTITY.values.len() as u32 <= E_OPTION_ENTITY.n);
        assert_eq!((oc::P4, oc::P6, oc::NAMED), (6, 8, 11));
    }

    #[test]
    fn the_1_11_additions_sit_where_they_belong() {
        // The five history-determined counters take the meta range's first free scalars (after
        // no_progress_turns), as plain ints; nothing else moves.
        assert_eq!(
            (
                sc::EVENT_CHANCE_MONSTER,
                sc::EVENT_CHANCE_SHOP,
                sc::EVENT_CHANCE_TREASURE,
                sc::CARD_BLIZZ_RANDOMIZER,
                sc::BLIZZARD_POTION_MOD,
                sc::FINAL_ACT
            ),
            (43, 44, 45, 46, 47, 48)
        );
        for c in &SCALAR_COLUMNS[sc::EVENT_CHANCE_MONSTER..sc::FINAL_ACT] {
            assert!(matches!(c.kind, Kind::Int), "{}", c.name);
        }
        assert!(SCHEMA_VERSION >= (1, 11));
        // The per-mille convention: the f32 sums of the game's steps round to their nominal
        // values (0.03 three times is 0.089999996; truncation would give 89).
        use crate::sts::view::per_mille;
        let (mut monster, mut shop, mut treasure) = (0.1f32, 0.03f32, 0.02f32);
        for k in 1..=12 {
            assert_eq!(
                (per_mille(monster), per_mille(shop), per_mille(treasure)),
                (100 * k, 30 * k, 20 * k),
                "after {} rolls",
                k - 1
            );
            monster += 0.1;
            shop += 0.03;
            treasure += 0.02;
        }
        assert_eq!(
            (per_mille(0.0), per_mille(0.0004), per_mille(0.0005)),
            (0, 0, 1)
        );
    }

    #[test]
    fn the_1_12_exam_columns_take_ep_stats_first_reserved_ones() {
        // The Act-2 exam's statistics (2026-10-06): after `scenario` (22), in columns 1.11 left
        // unnamed; the encounter an id column of the encounter vocabulary, as `encounter_id`.
        assert!(SCHEMA_VERSION >= (1, 12));
        assert_eq!(
            (
                es::SCENARIO,
                es::EXAM_ENCOUNTER_ID,
                es::EXAM_HP,
                es::EXAM_MAX_HP,
            ),
            (22, 23, 24, 25)
        );
        assert!(matches!(
            EP_STAT_COLUMNS[es::EXAM_ENCOUNTER_ID].kind,
            Kind::Id(v) if std::ptr::eq(v, &V_ENCOUNTER)
        ));
        assert!(EP_STAT_COLUMNS.len() <= EP_STATS);
    }

    #[test]
    fn the_1_13_run_columns_follow_the_exams() {
        // The run episodes' statistics (M5 track R): where the episode started and its last
        // fight, in columns 1.12 left unnamed; the encounter an id column, as `encounter_id`.
        assert!(SCHEMA_VERSION >= (1, 13));
        assert_eq!(
            (
                es::START_ACT,
                es::START_FLOOR,
                es::LAST_ENCOUNTER_ID,
                es::HEART_KILLED
            ),
            (26, 27, 28, 29)
        );
        assert!(matches!(
            EP_STAT_COLUMNS[es::LAST_ENCOUNTER_ID].kind,
            Kind::Id(v) if std::ptr::eq(v, &V_ENCOUNTER)
        ));
        assert!(EP_STAT_COLUMNS.len() <= EP_STATS);
    }

    #[test]
    fn the_1_16_final_act_columns_take_the_first_reserved_ones() {
        // The final act (track A4-E): the availability, the three keys and the facing while
        // Surrounded in the meta scalars 1.15 left reserved (after the history counters), as
        // bools; Heart killed after the run columns in ep_stats; the burning elite's node is the
        // room symbol EMERALD, in the enum since 0.1; the option kinds, the campfire's RECALL and
        // the keys' reward types were coded since 1.8. Nothing else moves.
        assert!(SCHEMA_VERSION >= (1, 16));
        assert_eq!(
            (
                sc::FINAL_ACT,
                sc::RUBY_KEY,
                sc::EMERALD_KEY,
                sc::SAPPHIRE_KEY,
                sc::FACING_LEFT,
            ),
            (48, 49, 50, 51, 52)
        );
        for c in &SCALAR_COLUMNS[sc::FINAL_ACT..=sc::FACING_LEFT] {
            assert!(matches!(c.kind, Kind::Bool), "{}", c.name);
        }
        assert_eq!(es::HEART_KILLED, 29);
        assert!(matches!(EP_STAT_COLUMNS[es::HEART_KILLED].kind, Kind::Bool));
        assert_eq!(
            E_ROOM_SYMBOL.values[crate::sts::view::ROOM_SYMBOL_EMERALD as usize],
            "EMERALD"
        );
        assert_eq!(
            crate::sts::view::campfire_option_code(
                sts_engine::ui::campfire::CampfireOptionKind::Recall
            ),
            6
        );
        use sts_engine::rewards::reward_item::RewardType;
        assert_eq!(
            (
                crate::sts::view::reward_type_code(RewardType::EmeraldKey),
                crate::sts::view::reward_type_code(RewardType::SapphireKey)
            ),
            (6, 7)
        );
        assert!(SCALAR_COLUMNS.len() <= SCALARS && EP_STAT_COLUMNS.len() <= EP_STATS);
    }

    #[test]
    fn the_1_17_free_kill_columns_take_the_next_reserved_ones() {
        // The free-kill export (track FK-1): three packed PLAY-slot words and a flags word, as
        // bits, in the meta scalars 1.16 left reserved. 70 PLAY slots fit 3 × 28 bits.
        assert!(SCHEMA_VERSION >= (1, 17));
        assert_eq!(
            (
                sc::FREE_KILL_PLAYS_0,
                sc::FREE_KILL_PLAYS_1,
                sc::FREE_KILL_PLAYS_2,
                sc::FREE_KILL_FLAGS,
            ),
            (53, 54, 55, 56)
        );
        for c in &SCALAR_COLUMNS[sc::FREE_KILL_PLAYS_0..=sc::FREE_KILL_FLAGS] {
            assert!(matches!(c.kind, Kind::Bits), "{}", c.name);
        }
        const { assert!(MAX_HAND * crate::layout::TARGETS_PER_SOURCE <= 3 * 28) };
        assert!(SCALAR_COLUMNS.len() <= SCALARS);
    }

    #[test]
    fn the_1_18_exempt_columns_follow_the_flags() {
        // The counter relics' exempt plays: three packed words after the flags, contiguous with
        // 53-56 so a consumer reads 53-59 as one slice.
        assert!(SCHEMA_VERSION >= (1, 18));
        // (Schema 2.0 names 60-65 after them.)
        assert_eq!(
            (
                sc::FREE_KILL_EXEMPT_0,
                sc::FREE_KILL_EXEMPT_1,
                sc::FREE_KILL_EXEMPT_2,
                sc::CHARACTER
            ),
            (57, 58, 59, 60)
        );
        for c in &SCALAR_COLUMNS[sc::FREE_KILL_EXEMPT_0..=sc::FREE_KILL_EXEMPT_2] {
            assert!(matches!(c.kind, Kind::Bits), "{}", c.name);
        }
        assert!(SCALAR_COLUMNS.len() <= SCALARS);
    }

    #[test]
    fn the_1_19_tables_follow_the_mask() {
        // The map paths and next-room bags (the spec's §2): two observation tables appended after
        // `mask`, every column named as the spec names it; nothing else moves.
        assert!(SCHEMA_VERSION >= (1, 19));
        // (Schema 1.21 appends two more after them.)
        let n = OBS_TABLES.iter().position(|t| t.name == "mask").unwrap();
        assert_eq!(
            (
                OBS_TABLES[n].name,
                OBS_TABLES[n + 1].name,
                OBS_TABLES[n + 2].name
            ),
            ("mask", "paths", "bags")
        );
        let names: Vec<&str> = PATH_COLUMNS.iter().map(|c| c.name).collect();
        assert_eq!(
            names,
            [
                "exists",
                "symbol",
                "row",
                "to_boss",
                "end_monster_min",
                "end_monster_max",
                "end_elite_min",
                "end_elite_max",
                "end_rest_min",
                "end_rest_max",
                "end_shop_min",
                "end_shop_max",
                "end_event_min",
                "end_event_max",
                "rest_monster_min",
                "rest_monster_max",
                "rest_elite_min",
                "rest_elite_max",
                "rest_none",
                "green_key",
                "needs_wing",
                "flights_to_burning",
                // Schema 1.26 (the map-route spec's §2.1, in its order).
                "next_shop_min",
                "next_rest_min",
                "next_elite_min",
                "next_event_min",
                "next_elite_max",
                "next_rest_max",
                "next_shop_max",
                "shop_fights_min",
                "shop_fights_max",
                "campfire_fights_min",
                "campfire_fights_max",
                "early_elite_min",
                "early_elite_max",
                "early_rest_min",
                "early_rest_max",
                "late_elite_min",
                "late_elite_max",
                "late_rest_min",
                "late_rest_max",
                "elite1_rest_max",
                "elite2_rest_max",
                "elite3_rest_max",
                "elite1_monster_min",
                "elite2_monster_min",
                "elite3_monster_min",
                "rested_elite_max",
            ]
        );
        assert!(SCHEMA_VERSION >= (1, 26));
        assert_eq!((pa::NAMED, PATH_COLS, PATH_ROWS), (48, 48, 8));
        assert_eq!((pa::FLIGHTS_TO_BURNING, pa::NEXT_SHOP_MIN), (21, 22));
        assert!(
            PATH_COLUMNS[pa::NEXT_SHOP_MIN..]
                .iter()
                .all(|c| matches!(c.kind, Kind::Int))
        );
        let names: Vec<&str> = BAG_COLUMNS.iter().map(|c| c.name).collect();
        assert_eq!(names, ["bag", "id", "p"]);
        assert_eq!((bg::NAMED, BAG_COLS, BAG_ROWS), (3, 3, 48));
        assert!(
            matches!(PATH_COLUMNS[pa::SYMBOL].kind, Kind::Enum(e) if std::ptr::eq(e, &E_ROOM_SYMBOL))
        );
        assert_eq!((T_PATHS.dtype, T_BAGS.dtype), (Dtype::U8, Dtype::I16));
        // The static `encounter_meta` beside `monster_meta`: a row per encounter id (+ 1), eight
        // (monster, count) pairs.
        let k = STATIC_TABLES
            .iter()
            .position(|t| t.name == "encounter_meta")
            .unwrap();
        assert_eq!(STATIC_TABLES[k - 1].name, "monster_meta");
        let em = STATIC_TABLES[k];
        assert_eq!(em.shape, [V_ENCOUNTER.size as usize, 8, 2]);
        let names: Vec<&str> = ENCOUNTER_META_COLUMNS.iter().map(|c| c.name).collect();
        assert_eq!(names, ["monster_id", "count"]);
        assert!(
            matches!(ENCOUNTER_META_COLUMNS[em::MONSTER_ID].kind, Kind::Id(v) if std::ptr::eq(v, &V_MONSTER))
        );
        const { assert!(crate::layout::OPTION_ROWS >= PATH_ROWS - 1) };
        // Bag 3's ids name the room symbols they are.
        use sts_engine::next_rooms as nr;
        for (code, name) in [
            (nr::SYMBOL_MONSTER, "MONSTER"),
            (nr::SYMBOL_ELITE, "ELITE"),
            (nr::SYMBOL_SHOP, "SHOP"),
            (nr::SYMBOL_TREASURE, "TREASURE"),
            (nr::SYMBOL_EVENT, "EVENT"),
        ] {
            assert_eq!(E_ROOM_SYMBOL.values[code as usize], name);
        }
        assert!(sts_engine::generated::ids::EncounterId::ALL.len() < V_ENCOUNTER.size as usize);
    }

    #[test]
    fn the_1_21_tables_follow_the_bags() {
        // The draw odds and the next turn's sampled hands (the user's design of 2026-10-14): two
        // observation tables appended after `bags`, `cards_draw` row-aligned with `cards`; nothing
        // else moves.
        assert!(SCHEMA_VERSION >= (1, 21));
        // (Schema 1.22 appends `act_deck` after them.)
        let n = OBS_TABLES
            .iter()
            .position(|t| t.name == "next_hand")
            .unwrap()
            + 1;
        assert_eq!(
            (
                OBS_TABLES[n - 3].name,
                OBS_TABLES[n - 2].name,
                OBS_TABLES[n - 1].name
            ),
            ("bags", "cards_draw", "next_hand")
        );
        let names: Vec<&str> = CARD_DRAW_COLUMNS.iter().map(|c| c.name).collect();
        assert_eq!(names, ["p_draw_d", "p_draw_d3", "p_draw_2d"]);
        assert_eq!((cd::NAMED, CARD_DRAW_COLS), (3, 3));
        assert_eq!(T_CARDS_DRAW.shape, [CARD_ROWS, CARD_DRAW_COLS]);
        assert_eq!(T_CARDS_DRAW.shape[0], T_CARDS.shape[0]);
        let names: Vec<&str> = NEXT_HAND_COLUMNS.iter().map(|c| c.name).collect();
        assert_eq!(
            names,
            [
                "next_draw",
                "next_block_min",
                "next_block_max",
                "next_attack_min",
                "next_attack_max",
                "next_block_e_min",
                "next_block_e_max",
                "next_attack_e_min",
                "next_attack_e_max",
            ]
        );
        assert_eq!((nh::NAMED, NEXT_HAND), (9, 16));
        assert_eq!(
            (T_CARDS_DRAW.dtype, T_NEXT_HAND.dtype),
            (Dtype::I16, Dtype::I16)
        );
        // The frozen tables keep their shapes (python/sts_env/tests/test_freeze.py); `scalars`
        // is 80 columns since the major version 2.0 (64 until 1.26; its first 64 as they were).
        assert_eq!((CARD_COLS, CARD_B_COLS, SCALARS), (15, 12, 80));
    }

    #[test]
    fn the_1_22_table_follows_next_hand() {
        // The act-deck table (docs/research/2026-10-16-option-xattn-design.md §2.1): one
        // observation table appended after `next_hand`, its change codes a new enum after the
        // others; nothing else moves.
        assert!(SCHEMA_VERSION >= (1, 22));
        // (Schema 1.23 appends `counts` and `hashes` after it.)
        let n = OBS_TABLES
            .iter()
            .position(|t| t.name == "act_deck")
            .unwrap()
            + 1;
        assert_eq!(
            (OBS_TABLES[n - 2].name, OBS_TABLES[n - 1].name),
            ("next_hand", "act_deck")
        );
        let names: Vec<&str> = ACT_DECK_COLUMNS.iter().map(|c| c.name).collect();
        assert_eq!(
            names,
            [
                "slot",
                "change",
                "card_id",
                "upgrades",
                "relic_id",
                "max_hp_delta",
                "enc_id",
                "p_permille"
            ]
        );
        assert_eq!((ad::NAMED, ACT_DECK_ROWS, ACT_DECK_COLS), (8, 64, 8));
        assert_eq!(T_ACT_DECK.dtype, Dtype::I16);
        // (Schema 2.0 appends `player_class` and `stance` after it.)
        assert_eq!(ENUMS[enum_at("deck_change") - 1].name, "option_entity");
        for (code, name) in [
            (DeckChange::None, "NONE"),
            (DeckChange::AddCard, "ADD_CARD"),
            (DeckChange::RemoveCard, "REMOVE_CARD"),
            (DeckChange::UpgradeCard, "UPGRADE_CARD"),
            (DeckChange::UpgradeAll, "UPGRADE_ALL"),
            (DeckChange::DuplicateCard, "DUPLICATE_CARD"),
            (DeckChange::AddRelic, "ADD_RELIC"),
            (DeckChange::MaxHp, "MAX_HP"),
            (DeckChange::Fight, "FIGHT"),
            (DeckChange::Random, "RANDOM"),
            (DeckChange::Deferred, "DEFERRED"),
            (DeckChange::DeferredRemove, "DEFERRED_REMOVE"),
            (DeckChange::DeferredUpgrade, "DEFERRED_UPGRADE"),
            (DeckChange::DeferredDuplicate, "DEFERRED_DUPLICATE"),
        ] {
            assert_eq!(E_DECK_CHANGE.values[code as usize], name);
            // The engine's codes are the schema's.
            let engine = sts_engine::deck_effect::Change::from_code(code as u8).unwrap();
            assert_eq!(engine as u8, code as u8);
        }
        assert_eq!(E_DECK_CHANGE.values.len(), 14);
        // The slots it names: SELECT_CARD and CHOOSE_OPTION, and they fit an i16.
        use crate::layout::{CARD_ROWS, CHOOSE_OPTION_BASE, OPTION_ROWS, SELECT_CARD_BASE};
        assert_eq!(
            (
                SELECT_CARD_BASE,
                CHOOSE_OPTION_BASE + OPTION_ROWS as u16 - 1
            ),
            (111, 238)
        );
        assert_eq!(
            SELECT_CARD_BASE as usize + CARD_ROWS,
            CHOOSE_OPTION_BASE as usize
        );
        // The frozen tables keep their shapes (python/sts_env/tests/test_freeze.py); `scalars`
        // is 80 columns since the major version 2.0 (64 until 1.26; its first 64 as they were).
        assert_eq!((CARD_COLS, CARD_B_COLS, SCALARS), (15, 12, 80));
    }

    #[test]
    fn the_1_23_tables_follow_act_deck() {
        // The derived tables (docs/research/2026-10-17-graph-keys.md §4): `counts` and `hashes`
        // appended after `act_deck`, `hashes` with a row per table before them; nothing else
        // moves, and no enum is added. (Schema 2.0 inserts `orbs` between `act_deck` and them,
        // 2.1 `intents` after `orbs`: the derived tables stay last, the hashed ones a prefix.)
        assert!(SCHEMA_VERSION >= (1, 23));
        let n = OBS_TABLES.len();
        assert_eq!(
            (
                OBS_TABLES[n - 5].name,
                OBS_TABLES[n - 4].name,
                OBS_TABLES[n - 3].name,
                OBS_TABLES[n - 2].name,
                OBS_TABLES[n - 1].name
            ),
            ("act_deck", "orbs", "intents", "counts", "hashes")
        );
        assert_eq!(HASHED_TABLES, n - 2);
        let names: Vec<&str> = COUNT_COLUMNS.iter().map(|c| c.name).collect();
        assert_eq!(
            names,
            [
                "monster",
                "card",
                "power",
                "relic",
                "potion",
                "option",
                "room",
                "mapnode",
                "mapnode_map",
                "action",
                "xrows",
                "xopt",
                "xbase",
                "xunit",
                "xy",
                "xtok",
                "xwcard",
                "xwrelic",
                "xfight",
                "xenc",
                // Schema 2.0.
                "orb",
                // Schema 2.1.
                "intent",
            ]
        );
        assert_eq!(
            (cn::XENC, cn::ORB, cn::INTENT, cn::NAMED, COUNTS),
            (19, 20, 21, 22, 32)
        );
        assert_eq!(T_COUNTS.dtype, Dtype::I16);
        let names: Vec<&str> = HASH_COLUMNS.iter().map(|c| c.name).collect();
        assert_eq!(names, ["lo", "hi"]);
        assert_eq!((hs::NAMED, HASH_ROWS, HASH_COLS), (2, 24, 2));
        assert_eq!(T_HASHES.dtype, Dtype::I32);
        assert!(
            ENUMS
                .iter()
                .all(|e| e.name != "counts" && e.name != "hashes")
        );
        // Every hashed table's bytes pad to the hash's 32-byte chunk without a second pass.
        for t in &OBS_TABLES[..HASHED_TABLES] {
            assert!(t.bytes() > 0, "{}", t.name);
        }
        // The frozen tables keep their shapes (python/sts_env/tests/test_freeze.py); `scalars`
        // is 80 columns since the major version 2.0 (64 until 1.26; its first 64 as they were).
        assert_eq!((CARD_COLS, CARD_B_COLS, SCALARS), (15, 12, 80));
    }

    #[test]
    fn the_1_24_columns_take_the_reserved_ones() {
        // The thieves' escrow takes `monsters`' first reserved columns (after aux1), the fight's
        // permanent gold the four reserved `events` columns (after stalled); no table, byte or
        // enum is added.
        assert!(SCHEMA_VERSION >= (1, 24));
        assert_eq!(
            (mc::AUX1, mc::STOLEN_GOLD, mc::GOLD_AT_RISK, mc::NAMED),
            (20, 21, 22, 23)
        );
        assert_eq!(MONSTER_COLS, 24);
        assert_eq!(
            (
                ev::STALLED,
                ev::ESCROW_LOST,
                ev::ROOM_GOLD_LOST,
                ev::ROOM_GOLD_X100,
                ev::COMBAT_GOLD_GAINED,
                ev::NAMED
            ),
            (27, 28, 29, 30, 31, 32)
        );
        assert_eq!(EVENTS, 32);
        for c in [mc::STOLEN_GOLD, mc::GOLD_AT_RISK] {
            assert!(matches!(MONSTER_COLUMNS[c].kind, Kind::Int));
        }
        for c in &EVENT_COLUMNS[ev::ESCROW_LOST..] {
            assert!(matches!(c.kind, Kind::Int), "{}", c.name);
        }
        // No enum was added with them: the two after `deck_change` are schema 2.0's, the third
        // 2.1's.
        assert_eq!(ENUMS.len(), enum_at("deck_change") + 4);
    }

    #[test]
    fn the_1_25_forfeit_follows_act_end() {
        // The key forfeit: FORFEIT follows ACT_END in the outcomes, `forfeit_keys` takes ep_stats'
        // first reserved column (after heart_killed); no table, byte or other enum value moves.
        assert!(SCHEMA_VERSION >= (1, 25));
        assert_eq!(E_OUTCOME.values[Outcome::Forfeit as usize], "FORFEIT");
        assert_eq!(Outcome::Forfeit as usize, Outcome::ActEnd as usize + 1);
        assert_eq!(E_OUTCOME.values.len(), Outcome::Forfeit as usize + 1);
        assert!(E_OUTCOME.values.len() as u32 <= E_OUTCOME.n);
        assert_eq!(
            (es::HEART_KILLED, es::FORFEIT_KEYS, es::NAMED),
            (29, 30, 31)
        );
        assert!(matches!(EP_STAT_COLUMNS[es::FORFEIT_KEYS].kind, Kind::Int));
        assert_eq!(EP_STATS, 32);
    }

    #[test]
    fn vocab_sizes_are_the_generated_ones() {
        // The id vocabularies are sized by `ids.lock` (DESIGN §7.4), which `xtask gen-data`
        // emits as `generated::schema_sizes`, in the same order.
        // Schema 2.0's `orb` follows them: the generator locks it beside that list
        // (`schema_sizes::ORBS`, with `STANCES`, which the schema writes as an enum).
        use sts_engine::generated::schema_sizes;
        let generated: Vec<_> = schema_sizes::ALL
            .iter()
            .chain(std::iter::once(&schema_sizes::ORBS))
            .collect();
        assert_eq!(VOCABS.len(), generated.len());
        for (v, g) in VOCABS.iter().zip(generated) {
            assert_eq!(v.size as usize, g.size, "{} vs {}", v.name, g.name);
            assert!(g.count <= g.size, "{}", g.name);
        }
        assert_eq!(VOCABS.last().unwrap().name, "orb");
        // An id column holds the index + 1: the largest orb id fits the vocabulary.
        assert!(sts_engine::generated::ids::OrbId::COUNT < V_ORB.size as usize);
    }

    /// The position of the enum `name` in [`ENUMS`].
    fn enum_at(name: &str) -> usize {
        ENUMS.iter().position(|e| e.name == name).unwrap()
    }

    #[test]
    fn the_2_0_additions_sit_where_they_belong() {
        use sts_engine::generated::enums::PlayerClass;
        use sts_engine::generated::ids::{OrbId, StanceId};
        assert!(SCHEMA_VERSION >= (2, 0));
        assert_eq!(SCHEMA_VERSION_I32 & !255, 512);
        // The scalars: 80 columns, the six new ones after the free-kill words (66-79 unnamed at
        // 2.0; 2.1 names 66-69).
        assert_eq!(SCALARS, 80);
        assert_eq!(
            (
                sc::FREE_KILL_EXEMPT_2,
                sc::CHARACTER,
                sc::STANCE,
                sc::LAST_CARD_TYPE,
                sc::MANTRA_GAINED,
                sc::FROST_CHANNELED,
                sc::LIGHTNING_CHANNELED,
                sc::INCOMING_EXP
            ),
            (59, 60, 61, 62, 63, 64, 65, 66)
        );
        let names: Vec<&str> = SCALAR_COLUMNS[60..66].iter().map(|c| c.name).collect();
        assert_eq!(
            names,
            [
                "character",
                "stance",
                "last_card_type",
                "mantra_gained",
                "frost_channeled",
                "lightning_channeled"
            ]
        );
        let is = |c: usize, e: &'static EnumSpec| matches!(SCALAR_COLUMNS[c].kind, Kind::Enum(x) if std::ptr::eq(x, e));
        assert!(is(sc::CHARACTER, &E_PLAYER_CLASS));
        assert!(is(sc::STANCE, &E_STANCE));
        assert!(is(sc::LAST_CARD_TYPE, &E_CARD_TYPE));
        for c in &SCALAR_COLUMNS[sc::MANTRA_GAINED..] {
            assert!(matches!(c.kind, Kind::Int), "{}", c.name);
        }
        // The two new enums follow `deck_change`; the class code is the ordinal + 1 and the
        // stance code is by name, in the schema's own order (NEUTRAL 0).
        let n = enum_at("deck_change");
        assert_eq!(
            (ENUMS[n + 1].name, ENUMS[n + 2].name),
            ("player_class", "stance")
        );
        assert_eq!(
            E_PLAYER_CLASS.values,
            ["NONE", "IRONCLAD", "THE_SILENT", "DEFECT", "WATCHER"]
        );
        for (class, name) in [
            (PlayerClass::Ironclad, "IRONCLAD"),
            (PlayerClass::TheSilent, "THE_SILENT"),
            (PlayerClass::Defect, "DEFECT"),
            (PlayerClass::Watcher, "WATCHER"),
        ] {
            assert_eq!(
                E_PLAYER_CLASS.values[player_class_code(class) as usize],
                name
            );
        }
        assert_eq!(PlayerClass::COUNT + 1, E_PLAYER_CLASS.values.len());
        assert_eq!(E_STANCE.values, ["NEUTRAL", "CALM", "WRATH", "DIVINITY"]);
        for (id, name) in [
            (StanceId::Neutral, "NEUTRAL"),
            (StanceId::Calm, "CALM"),
            (StanceId::Wrath, "WRATH"),
            (StanceId::Divinity, "DIVINITY"),
        ] {
            assert_eq!(E_STANCE.values[stance_code(id) as usize], name);
        }
        assert_eq!(
            (stance_code(StanceId::Neutral), StanceId::COUNT),
            (STANCE_NEUTRAL, E_STANCE.values.len())
        );
        assert_eq!(STANCE_NEUTRAL, 0);
        assert!(E_PLAYER_CLASS.values.len() as u32 <= E_PLAYER_CLASS.n);
        assert!(E_STANCE.values.len() as u32 <= E_STANCE.n);
        // The select codes: POWER after NEOW, PLAY and SCRY after TO_DRAW_BOTTOM, inside the
        // enums' allocated sizes.
        assert_eq!(
            (
                SelectSourceKind::Power as usize,
                E_SELECT_SOURCE.values.len(),
                E_SELECT_SOURCE.n
            ),
            (8, 9, 16)
        );
        assert_eq!(
            (
                SelectPurpose::Play as usize,
                SelectPurpose::Scry as usize,
                E_SELECT_PURPOSE.values.len(),
                E_SELECT_PURPOSE.n
            ),
            (13, 14, 15, 16)
        );
        // The table: at index 16 (the last hashed one at 2.0), three named columns, ten rows.
        assert_eq!(
            (OBS_TABLES[15].name, OBS_TABLES[16].name),
            ("act_deck", "orbs")
        );
        const { assert!(HASHED_TABLES >= 17 && HASHED_TABLES <= HASH_ROWS) };
        let names: Vec<&str> = ORB_COLUMNS.iter().map(|c| c.name).collect();
        assert_eq!(names, ["orb_id", "passive", "evoke"]);
        assert_eq!((ob::NAMED, ORB_ROWS, ORB_COLS), (3, 10, 3));
        assert_eq!(
            (T_ORBS.dtype, T_ORBS.shape),
            (Dtype::I16, &[10usize, 3][..])
        );
        assert!(matches!(ORB_COLUMNS[ob::ORB_ID].kind, Kind::Id(v) if std::ptr::eq(v, &V_ORB)));
        // The orb ids are the generated ones + 1, the empty slot an id of its own.
        assert_eq!(
            OrbId::ALL.map(|o| (o.index() + 1, o)),
            [
                (1, OrbId::Dark),
                (2, OrbId::Empty),
                (3, OrbId::Frost),
                (4, OrbId::Lightning),
                (5, OrbId::Plasma)
            ]
        );
        assert_eq!(cn::ORB, 20);
    }

    #[test]
    fn the_2_1_additions_sit_where_they_belong() {
        use sts_engine::monsters::move_effects::MoveEffects;
        assert!(SCHEMA_VERSION >= (2, 1));
        // The scalars: the four sums in columns 2.0 reserved, 70-79 unnamed.
        assert_eq!(
            (
                sc::INCOMING_EXP,
                sc::INCOMING_MAX,
                sc::INCOMING_NEXT_EXP,
                sc::INCOMING_NEXT_MAX,
                sc::NAMED,
                SCALARS
            ),
            (66, 67, 68, 69, 70, 80)
        );
        let names: Vec<&str> = SCALAR_COLUMNS[66..].iter().map(|c| c.name).collect();
        assert_eq!(
            names,
            [
                "incoming_exp",
                "incoming_max",
                "incoming_next_exp",
                "incoming_next_max"
            ]
        );
        for c in &SCALAR_COLUMNS[66..] {
            assert!(matches!(c.kind, Kind::Int), "{}", c.name);
        }
        // The table: at index 17, the last hashed one; the derived tables after it.
        assert_eq!(OBS_TABLES.len(), 20);
        assert_eq!(
            (
                OBS_TABLES[16].name,
                OBS_TABLES[17].name,
                OBS_TABLES[18].name,
                OBS_TABLES[19].name
            ),
            ("orbs", "intents", "counts", "hashes")
        );
        assert_eq!(HASHED_TABLES, 18);
        const { assert!(HASHED_TABLES <= HASH_ROWS) };
        assert_eq!(
            (T_INTENTS.dtype, T_INTENTS.shape),
            (Dtype::I16, &[60usize, 23][..])
        );
        assert_eq!(
            (INTENT_CAP, INTENT_ROWS, INTENT_COLS, ic::NAMED),
            (5, 60, 23, 23)
        );
        let names: Vec<&str> = INTENT_COLUMNS.iter().map(|c| c.name).collect();
        assert_eq!(
            names[..7],
            ["move_id", "monster", "when", "p", "icon", "dmg", "hits"]
        );
        // The effect columns are `move_effects`' keys, in its orders.
        assert_eq!(names[7..19], MoveEffects::NUMBER_KEYS);
        assert_eq!(names[19..], MoveEffects::FLAG_KEYS);
        assert!(
            matches!(INTENT_COLUMNS[ic::MOVE_ID].kind, Kind::Id(v) if std::ptr::eq(v, &V_MOVE))
        );
        assert!(
            matches!(INTENT_COLUMNS[ic::ICON].kind, Kind::Enum(e) if std::ptr::eq(e, &E_INTENT))
        );
        assert!(
            matches!(INTENT_COLUMNS[ic::WHEN].kind, Kind::Enum(e) if std::ptr::eq(e, &E_INTENT_WHEN))
        );
        // The new enum is the last; its codes are the constants.
        assert_eq!(ENUMS[ENUMS.len() - 1].name, "intent_when");
        assert_eq!(E_INTENT_WHEN.values, ["NONE", "NOW", "NEXT"]);
        assert_eq!((INTENT_WHEN_NOW, INTENT_WHEN_NEXT), (1, 2));
        // `counts.intent` in a column 2.0 reserved.
        assert_eq!((cn::INTENT, cn::NAMED), (21, 22));
    }

    /// Schema 2.2: Orange Pellets' three bits are the last three columns of `relics`, appended
    /// (a reader that addresses columns 0-5 by index reads what it read: the bridge's numpy
    /// network, which only refuses a table narrower than its export's), and nothing else moved.
    #[test]
    fn the_2_2_additions_sit_where_they_belong() {
        assert!(SCHEMA_VERSION >= (2, 2));
        assert_eq!((rc::NEED_ATTACK, rc::NEED_SKILL, rc::NEED_POWER), (6, 7, 8));
        assert_eq!((rc::NAMED, RELIC_COLS, RELIC_ROWS), (9, 9, 48));
        let names: Vec<&str> = RELIC_COLUMNS.iter().map(|c| c.name).collect();
        // 2.1's six columns at their indices, then the three new ones in the game's card-type
        // order (`AbstractCard.CardType`: ATTACK, SKILL, POWER).
        assert_eq!(
            names,
            [
                "relic_id",
                "counter",
                "used_up",
                "grayscale",
                "aux0",
                "aux1",
                "need_attack",
                "need_skill",
                "need_power"
            ]
        );
        assert!(
            matches!(RELIC_COLUMNS[rc::RELIC_ID].kind, Kind::Id(v) if std::ptr::eq(v, &V_RELIC))
        );
        for c in [rc::USED_UP, rc::GRAYSCALE] {
            assert!(matches!(RELIC_COLUMNS[c].kind, Kind::Bool), "{}", names[c]);
        }
        for c in [rc::COUNTER, rc::AUX0, rc::AUX1] {
            assert!(matches!(RELIC_COLUMNS[c].kind, Kind::Int), "{}", names[c]);
        }
        for c in &RELIC_COLUMNS[rc::NEED_ATTACK..] {
            assert!(matches!(c.kind, Kind::Bool), "{}", c.name);
        }
        assert_eq!(
            (T_RELICS.dtype, T_RELICS.shape, T_RELICS.bytes()),
            (Dtype::I16, &[48usize, 9][..], 864)
        );
        // Nothing else of 2.1 moved: the tables and their order, the hashed prefix, the scalars.
        assert_eq!((OBS_TABLES.len(), HASHED_TABLES), (20, 18));
        assert_eq!(OBS_TABLES[8].name, "relics");
        assert_eq!((sc::NAMED, SCALARS), (70, 80));
        assert_eq!(ENUMS[ENUMS.len() - 1].name, "intent_when");
        assert_eq!(bytes_per_step(), 13424 + 288 + 256);
    }

    /// Schema 2.3: the held card's raw cost and its free flag are the last two columns of
    /// `powers`, appended (a reader that addresses columns 0-7 by index reads what it read: the
    /// bridge's numpy network, which only refuses a table narrower than its export's), the same
    /// kinds as the `cards` / `cards_b` columns they repeat for the held card, and nothing else
    /// moved.
    #[test]
    fn the_2_3_additions_sit_where_they_belong() {
        assert_eq!(SCHEMA_VERSION, (2, 3));
        assert_eq!(SCHEMA_VERSION_I32, 515);
        assert_eq!((pc::CARD_COST, pc::CARD_FREE_TO_PLAY_ONCE), (8, 9));
        assert_eq!((pc::NAMED, POWER_COLS, POWER_ROWS), (10, 10, 64));
        let names: Vec<&str> = POWER_COLUMNS.iter().map(|c| c.name).collect();
        assert_eq!(
            names,
            [
                "owner",
                "power_id",
                "amount",
                "amount2",
                "just_applied",
                "power_type",
                "card_id",
                "card_upgrades",
                "card_cost",
                "card_free_to_play_once"
            ]
        );
        assert!(matches!(POWER_COLUMNS[pc::CARD_COST].kind, Kind::Int));
        assert!(matches!(CARD_COLUMNS[cc::COST].kind, Kind::Int));
        assert!(matches!(
            POWER_COLUMNS[pc::CARD_FREE_TO_PLAY_ONCE].kind,
            Kind::Bool
        ));
        assert!(matches!(
            CARD_B_COLUMNS[cb::FREE_TO_PLAY_ONCE].kind,
            Kind::Bool
        ));
        assert_eq!(
            (T_POWERS.dtype, T_POWERS.shape, T_POWERS.bytes()),
            (Dtype::I16, &[64usize, 10][..], 1280)
        );
        // Nothing else of 2.2 moved: the tables and their order, the hashed prefix, the scalars,
        // `relics`.
        assert_eq!((OBS_TABLES.len(), HASHED_TABLES), (20, 18));
        assert_eq!(OBS_TABLES[5].name, "powers");
        assert_eq!((sc::NAMED, SCALARS), (70, 80));
        assert_eq!((rc::NAMED, RELIC_COLS), (9, 9));
        assert_eq!(ENUMS[ENUMS.len() - 1].name, "intent_when");
        assert_eq!(bytes_per_step(), 13712 + 256);
    }

    #[test]
    fn schema_json_is_stable_shape() {
        let st = StaticTables::zeroed();
        let v = schema_value("toy", &st);
        assert_eq!(v["bytes_per_step"], 13968);
        assert_eq!(v["tables"].as_array().unwrap().len(), 28);
        assert_eq!(v["tables"][11]["name"], "paths");
        assert_eq!(v["tables"][12]["name"], "bags");
        assert_eq!(v["tables"][13]["name"], "cards_draw");
        assert_eq!(v["tables"][14]["name"], "next_hand");
        assert_eq!(v["tables"][15]["name"], "act_deck");
        assert_eq!(v["tables"][16]["name"], "orbs");
        assert_eq!(v["tables"][17]["name"], "intents");
        assert_eq!(v["tables"][18]["name"], "counts");
        assert_eq!(v["tables"][19]["name"], "hashes");
        assert_eq!(v["tables"][0]["shape"], json!([80]));
        assert_eq!(v["vocabs"]["orb"], 8);
        let cards = &v["tables"][1];
        assert_eq!(cards["name"], "cards");
        assert_eq!(cards["columns"].as_array().unwrap().len(), CARD_COLS);
        let powers = &v["tables"][5];
        assert_eq!(powers["name"], "powers");
        assert_eq!(powers["columns"][5]["name"], "power_type");
        assert_eq!(powers["columns"][6]["name"], "card_id");
        assert_eq!(powers["columns"][7]["kind"], "int");
        // A declared reserved column looks like a trailing one.
        let pm = &v["static_tables"][2];
        assert_eq!(pm["name"], "potion_meta");
        assert_eq!(
            pm["columns"][2],
            json!({"name": "_reserved2", "kind": "reserved", "offset": 2})
        );
        // The fingerprint ignores the game and its static tables; the digest does not.
        let mut other = StaticTables::zeroed();
        other.set("card_meta", 1, 0, 7);
        let w = schema_value("other", &other);
        assert_eq!(w["schema_hash"], v["schema_hash"]);
        assert_ne!(w["static_digest"], v["static_digest"]);
        assert_eq!(
            v["static_digest"],
            json!(format!("{:016x}", static_digest(&st)))
        );
    }

    /// The env's two fingerprints: `schema_hash` at schema 2.3 (2026-12-16: `powers`' `card_cost`
    /// and `card_free_to_play_once`; `9a15be64fa0bf4c7` at 2.2, 2026-12-15: `relics`' three
    /// `need_*` columns; `7e56c7256371a200` at 2.1, 2026-12-12: the `intents` table, `scalars`
    /// 66-69, `counts.intent`, the enum `intent_when`; `4f61020840b917f3` at 2.0),
    /// `static_digest` as **re-taken once, at the switch** to 2.0 (2026-11-23:
    /// one announced change of schema and encoder with a migration script for the kept
    /// networks, agreed with the training session). Recorded data and checkpoints are refused
    /// when either moves, so they move only with a declared change of the interface
    /// (`schema_hash`: a table, a column, an enum value, a vocabulary size) or of the static
    /// tables (`static_digest`: since the switch every row, so a card, relic, potion or power
    /// appended to a vocabulary moves it), and the change that moves one re-pins it here and in
    /// `python/sts_env/tests/test_schema.py` and `test_character.py`. Until the switch the pair
    /// was the multi-character port's base's (806b091c, schema 1.26): `91c39ffb8d66b3ce` and
    /// `d7ba0924b7f48600`, the latter over the pre-port ids' rows alone.
    #[test]
    fn port_pins_schema_hash_and_static_digest() {
        use crate::game::EnvGame;
        let st = crate::sts::StsGame::static_tables(&Default::default());
        let v = schema_value("sts", &st);
        assert_eq!(v["schema_hash"], "36779264876bcb1b");
        assert_eq!(v["static_digest"], "7b9c48c0aa9c2aa3");
        // The toy game's digest did not move at the switch (its static rows are all among the
        // pre-port ids' rows, which were digested before it too).
        let toy = crate::toy::ToyGame::static_tables(&Default::default());
        assert_eq!(
            schema_value("toy", &toy)["static_digest"],
            "c6c77db68752a48c"
        );
    }

    /// `static_digest` covers every row of every static table (schema 2.0: the multi-character
    /// port's frozen-row rule is gone): a value in a table's first row past the pre-port ids, or
    /// in its last row, moves it.
    #[test]
    fn static_digest_covers_every_row() {
        let base = StaticTables::zeroed();
        let d0 = static_digest(&base);
        for (table, pre_port_ids) in [
            ("card_meta", 133),
            ("relic_meta", 151),
            ("potion_meta", 33),
            ("power_meta", 78),
        ] {
            let rows = STATIC_TABLES
                .iter()
                .find(|t| t.name == table)
                .unwrap()
                .shape[0];
            for (row, col) in [(pre_port_ids + 1, 0), (rows - 1, 3)] {
                let mut t = StaticTables::zeroed();
                t.set(table, row, col, 7);
                assert_ne!(static_digest(&t), d0, "{table} row {row}");
            }
        }
        for spec in STATIC_TABLES.iter() {
            let mut t = StaticTables::zeroed();
            t.get_mut(spec.name)[spec.elems() - 1] = 1;
            assert_ne!(static_digest(&t), d0, "{}", spec.name);
        }
    }
}
