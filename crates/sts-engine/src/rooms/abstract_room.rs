//! Java: com/megacrit/cardcrawl/rooms/AbstractRoom.java — `update()` (the room stage of a pass,
//! DESIGN §4.3) with the end-battle block (R-BATTLE-END) and the COMPLETE phase, `updateObjects()`,
//! `endTurn()`, `endBattle()`, the reward helpers (`addGoldToRewards`, `addStolenGoldToRewards`,
//! `addRelicToRewards`, `addNoncampRelicToRewards`, `addPotionToRewards`, `addCardToRewards`),
//! `getCardRarity`, `alterCardRarityProbabilities`, `spawnRelicAndObtain` and the anonymous
//! end-turn action `AbstractRoom$1`.

use crate::actions::clear_card_queue_action::ClearCardQueueAction;
use crate::actions::common::discard_at_end_of_turn_action::DiscardAtEndOfTurnAction;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::common::enable_end_turn_button_action::EnableEndTurnButtonAction;
use crate::actions::common::end_turn_action::EndTurnAction;
use crate::actions::common::gain_energy_and_enable_controls_action::GainEnergyAndEnableControlsAction;
use crate::actions::common::monster_start_turn_action::MonsterStartTurnAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::{self, add_to_bottom};
use crate::actions::{Action, ActionBase, ActionClass, Calls};
use crate::canonical::fields::FieldDecl;
use crate::cards::{abstract_card, card_group};
use crate::characters::abstract_player::{self, get_relic};
use crate::creature::{self, Creature};
use crate::dungeons::abstract_dungeon;
use crate::events;
use crate::game::{EngineError, Game, Outcome, Stop};
use crate::generated::enums::{CardRarity, RelicTier, RoomPhase};
use crate::generated::ids::RelicId;
use crate::monsters::monster_group;
use crate::num::jround;
use crate::relics::{self, Relic};
use crate::rewards::reward_item::{self, HiddenDraw, RelicDraw, RewardItem, RewardType};
use crate::rooms::{RoomClass, monster_room, monster_room_elite};
use crate::screens::combat_reward_screen;
use crate::settle;
use crate::ui::{overlay_menu, proceed_button};
use crate::vfx::{self, Effect};
use crate::{rng, site};

/// The combat inner loop's call cap per pass (a progress guard, DESIGN §4.3).
pub const INNER_LOOP_CAP: u32 = 100_000;

/// `AbstractRoom.update()` (:199-412): the base body (the subclasses' overrides,
/// `rooms::update`, call it first).
pub fn update(g: &mut Game) {
    match g.room.phase {
        // :220-222: the event's dialogs poll their buttons.
        RoomPhase::Event => events::update_dialog(g),
        RoomPhase::Combat => combat_branch(g),
        RoomPhase::Complete => complete_branch(g),
        RoomPhase::Incomplete => {}
    }
    abstract_player::update(g);
    // player.updateAnimations: cosmetic
}

/// The COMPLETE case of `update()` (:382-403): with no screen up, `am.update()`, the event's
/// dialog (`event.updateDialog()`), and, once the manager is empty and no fade-out runs, the
/// Proceed button shown after `rewardPopOutTimer` (a timer: readiness only, DESIGN §4.8 R-GATE;
/// the button is shown at once) when the room has no event, or an event that is not an
/// `AbstractImageEvent` and has no focus (:395-399). Java's wait frames run effects stages, so an
/// effect created done (an Omamori-negated obtain: Astrolabe's transform at the boss chest) can be
/// gone in Java and still listed here at the decision; done effects are not state, neither dump
/// records them (canonical_state.md §11, DESIGN §4.7), so the wait stays readiness only.
fn complete_branch(g: &mut Game) {
    if !g.ui.is_screen_up {
        game_action_manager::update(g);
        if g.room.event.is_some() {
            events::update_dialog(g);
        }
        if game_action_manager::is_empty(g) && !g.is_fading_out {
            // rewardPopOutTimer: readiness (its frames' only effect, a done effect's removal, is
            // not state)
            let show = match g.room.event.as_deref() {
                None => true,
                Some(e) => e.kind != events::EventType::Image && !e.has_focus,
            };
            if show {
                proceed_button::show(g);
            }
        }
    }
}

/// `updateObjects()` (:171-194): the souls (R-SOUL: none in flight), the room's potions (events
/// spawn them, track D) and the room's spawned relics: each relic's `update()`, the done ones
/// removed from `relics` (R-RELIC: a `spawnRelicAndObtain` fly-in completes here, in the pass
/// after the spawn, DESIGN §4.9).
pub fn update_objects(g: &mut Game) {
    let mut i = 0;
    while i < g.room.relics.len() {
        let idx = g.room.relics[i];
        relics::update(g, idx);
        if g.player.relics[idx].is_done {
            g.room.relics.remove(i);
        } else {
            i += 1;
        }
    }
}

/// `spawnRelicAndObtain(x, y, relic)` (:586-598): a duplicate Circlet increments the held one's
/// counter; otherwise the relic is spawned (its position: display), added to the room's `relics`
/// and `obtain()`ed into `player.relics`, then `isObtained = true`, `isAnimating = false`
/// (display), `isDone = false` and `flash()` (display). Its `onEquip` runs at `updateObjects` in
/// the next pass (R-RELIC).
pub fn spawn_relic_and_obtain(g: &mut Game, relic: Relic) {
    if relic.id == RelicId::Circlet && abstract_player::has_relic(g, RelicId::Circlet) {
        let circ = get_relic(g, RelicId::Circlet).expect("hasRelic");
        g.player.relics[circ].counter = g.player.relics[circ].counter.wrapping_add(1);
        // circ.flash(): display
    } else {
        // relic.spawn(x, y): position and animation state
        // `this.relics.add(relic)` precedes `relic.obtain()` in Java; the index is the one
        // `obtain` appends at (a non-Circlet relic is always added).
        let Some(idx) = relics::obtain(g, relic) else {
            // Every relic but a duplicate Circlet (tested above) is added, unless the content
            // gate stopped the episode (`relics::content_gate`).
            return;
        };
        g.room.relics.push(idx);
        let r = &mut g.player.relics[idx];
        r.is_obtained = true;
        // isAnimating = false: display
        r.is_done = false;
        // flash(): display
    }
}

/// `getCardRarity(roll)` (:128-130 → :132-160), virtual: `MonsterRoomBoss` always RARE
/// (J:rooms/MonsterRoomBoss.java:30-33); `MonsterRoomElite` the base body (the Elite Swarm mod is
/// off, J:rooms/MonsterRoomElite.java:102-105); `ShopRoom` and `RestRoom` the base body without
/// the relics' alterations (`getCardRarity(roll, false)`: J:rooms/ShopRoom.java:45-48,
/// J:rooms/RestRoom.java:38-40, so N'loth's Gift does not triple the rare band of Dream
/// Catcher's reward at a campfire; the M5 integration's first survival divergence); the base
/// body for the rest.
pub fn get_card_rarity(g: &mut Game, roll: i32) -> CardRarity {
    match g.room.class {
        RoomClass::MonsterRoomBoss => CardRarity::Rare,
        RoomClass::MonsterRoomElite => monster_room_elite::get_card_rarity(g, roll),
        RoomClass::ShopRoom => crate::rooms::shop_room::get_card_rarity(g, roll),
        RoomClass::RestRoom => get_card_rarity_base(g, roll, false),
        // `MonsterRoom` and every other room class: `AbstractRoom`'s body.
        _ => get_card_rarity_base(g, roll, true),
    }
}

/// `getCardRarity(roll, useAlternation)` (:132-160), the base body: `rareCardChance` and
/// `uncommonCardChance` start at the room's base chances, `alterCardRarityProbabilities` lets the
/// relics change them; `roll < rareCardChance` is RARE (a roll at or past the base rare chance
/// flashes the relic that raised it: display), `roll >= rare + uncommon` COMMON, else UNCOMMON
/// (the same flash for the uncommon band).
pub fn get_card_rarity_base(g: &mut Game, roll: i32, use_alternation: bool) -> CardRarity {
    let base_rare = g.room.base_rare_card_chance;
    let base_uncommon = g.room.base_uncommon_card_chance;
    let mut rare_card_chance = base_rare;
    let mut uncommon_card_chance = base_uncommon;
    if use_alternation {
        alter_card_rarity_probabilities(g, &mut rare_card_chance, &mut uncommon_card_chance);
    }
    if roll < rare_card_chance {
        if roll >= base_rare {
            // `for (r : relics) if (r.changeRareCardRewardChance(base) > base) r.flash()`: the
            // hooks are pure in scope and the flash is display.
        }
        CardRarity::Rare
    } else if roll >= rare_card_chance.wrapping_add(uncommon_card_chance) {
        CardRarity::Common
    } else {
        if roll >= base_rare.wrapping_add(base_uncommon) {
            // the same for changeUncommonCardRewardChance: display
        }
        CardRarity::Uncommon
    }
}

/// Not Java (`crate::know`'s hidden card rarities): the bands [`get_card_rarity`] reads a roll
/// against in the current room, `(rare, uncommon)`: a roll below `rare` is RARE, at or past
/// `rare + uncommon` COMMON, else UNCOMMON ([`rarity_in_bands`]); a boss room's every roll RARE
/// (`(i32::MAX, 0)`). The same dispatch and the same relic hooks, in the same order (pure: they
/// only scale the chances), as [`get_card_rarity`]; the elite room's own 10/40 base chances are
/// the room's fields as there.
pub fn card_rarity_bands(g: &mut Game) -> (i32, i32) {
    let (rare, uncommon) = (
        g.room.base_rare_card_chance,
        g.room.base_uncommon_card_chance,
    );
    match g.room.class {
        RoomClass::MonsterRoomBoss => (i32::MAX, 0),
        RoomClass::ShopRoom | RoomClass::RestRoom => (rare, uncommon),
        _ => {
            let (mut rare, mut uncommon) = (rare, uncommon);
            alter_card_rarity_probabilities(g, &mut rare, &mut uncommon);
            (rare, uncommon)
        }
    }
}

/// Not Java: the rarity of `roll` (the counter added) in the bands of [`card_rarity_bands`], as
/// [`get_card_rarity_base`] decides it.
pub fn rarity_in_bands(roll: i32, rare: i32, uncommon: i32) -> CardRarity {
    if roll < rare {
        CardRarity::Rare
    } else if roll >= rare.wrapping_add(uncommon) {
        CardRarity::Common
    } else {
        CardRarity::Uncommon
    }
}

/// `alterCardRarityProbabilities()` (:162-170): every relic's `changeRareCardRewardChance`, then
/// every relic's `changeUncommonCardRewardChance`, each fed the running value.
fn alter_card_rarity_probabilities(g: &mut Game, rare: &mut i32, uncommon: &mut i32) {
    let mut i = 0;
    while i < g.player.relics.len() {
        let cme_len = g.player.relics.len();
        *rare = relics::change_rare_card_reward_chance(g, i, *rare);
        i += 1;
        crate::cme_guard!(cme_len, g.player.relics.len(), i);
    }
    let mut i = 0;
    while i < g.player.relics.len() {
        let cme_len = g.player.relics.len();
        *uncommon = relics::change_uncommon_card_reward_chance(g, i, *uncommon);
        i += 1;
        crate::cme_guard!(cme_len, g.player.relics.len(), i);
    }
}

/// The COMBAT case of `update()` (:223-381), without timers (DESIGN §4.3 `combat_branch`).
fn combat_branch(g: &mut Game) {
    // :224 monsters.update(): pending deaths and escapes finalise only at a release point (R-DEATH).
    if g.release.point {
        monster_group::update_at_release_point(g);
    }
    if !g.room.combat_start_pending {
        // :230-243, repeated while the queue is busy (§4.4).
        let mut calls = 0u32;
        // DESIGN §4.4: no IMMEDIATE (or PROCESS) effect is created and no relic enters
        // R-RELIC's Pending inside the loop, or skipping the other stages would not be exact.
        #[cfg(debug_assertions)]
        let loop_guard = (
            vfx::immediate_or_process_pending(g),
            g.player.relics.iter().filter(|r| !r.is_done).count(),
        );
        loop {
            #[cfg(debug_assertions)]
            {
                debug_assert!(
                    loop_guard.0 || !vfx::immediate_or_process_pending(g),
                    "an IMMEDIATE effect was created inside the combat inner loop (DESIGN §4.4)"
                );
                debug_assert!(
                    g.player.relics.iter().filter(|r| !r.is_done).count() <= loop_guard.1,
                    "a relic entered R-RELIC's Pending inside the combat inner loop (DESIGN §4.4)"
                );
            }
            if !g.ui.is_screen_up {
                // Not Java (the golden test's bridge only; `game::TailCut`): an armed cut counts
                // the calls of `am.update()` a pending fight end's tail gets and, with none left,
                // ends the pass before the next one, whose boundary is then a release point with
                // the manager still busy (`settle::tail_cut_due`). Never taken unarmed. (The
                // combat-start window below has no count: a kill in the pre-battle queue is cut
                // only at 0.)
                if let Some(left) = g.tail_cut.left
                    && settle::post_kill_pending(g)
                {
                    if left == 0 {
                        break;
                    }
                    g.tail_cut.left = Some(left - 1);
                }
                game_action_manager::update(g);
                if !monster_group::are_monsters_basically_dead(g) && g.player.c.hp > 0 {
                    abstract_player::update_input(g);
                }
            }
            // :237-239 player.combatUpdate(): cosmetic
            if g.player.is_ending_turn {
                end_turn(g);
            }
            if g.ui.is_screen_up
                || !settle::busy(g)
                || g.cfg.one_am_update_per_pass
                || g.error.is_some()
            {
                break;
            }
            calls += 1;
            if calls >= INNER_LOOP_CAP {
                g.error = Some(EngineError::InnerLoopCap);
                break;
            }
        }
    } else {
        // :244-279, R-GATE: the turn-1 block runs once the pre-battle queue is idle
        // (`currentAction == null && actions.isEmpty()`); until then Java calls am.update()
        // (with no isScreenUp check and no updateInput in this window).
        let mut calls = 0u32;
        loop {
            if g.am.current.is_none() && game_action_manager::is_empty(g) {
                turn_one_block(g);
                break;
            }
            game_action_manager::update(g);
            if g.cfg.one_am_update_per_pass || g.error.is_some() {
                break;
            }
            calls += 1;
            if calls >= INNER_LOOP_CAP {
                g.error = Some(EngineError::InnerLoopCap);
                break;
            }
        }
    }
    // :281-373, R-BATTLE-END: the end-battle block runs where the manager is fully idle.
    if g.room.is_battle_over && g.am.actions.is_empty() {
        g.room.skip_monster_turn = false;
        if g.am.fully_idle() {
            end_battle_block(g);
        }
    }
    // :380 monsters.updateAnimations(): updatePowers → cosmetic
}

/// The turn-1 block of the combat-start window (:251-278).
fn turn_one_block(g: &mut Game) {
    g.am.turn_has_ended = true;
    if !g.ui.is_screen_up {
        vfx::add_to_top_level(g, Effect::BattleStart);
    }
    let e = g.player.energy_master;
    add_to_bottom(
        g,
        Action::GainEnergyAndEnableControls(GainEnergyAndEnableControlsAction::new(e)),
    );
    abstract_player::apply_start_of_combat_pre_draw_logic(g);
    let n = g.player.game_hand_size;
    let d = DrawCardAction::new(g, Some(Creature::Player), n, false);
    add_to_bottom(g, Action::DrawCard(d));
    add_to_bottom(
        g,
        Action::EnableEndTurnButton(EnableEndTurnButtonAction::new()),
    );
    overlay_menu::show_combat_panels(g);
    abstract_player::apply_start_of_combat_logic(g);
    // Careless/ControlledChaos daily mods: not in scope
    g.room.skip_monster_turn = false;
    abstract_player::apply_start_of_turn_relics(g);
    abstract_player::apply_start_of_turn_post_draw_relics(g);
    abstract_player::apply_start_of_turn_cards(g);
    creature::apply_start_of_turn_powers(g, Creature::Player);
    abstract_player::apply_start_of_turn_orbs(g);
    // am.useNextCombatActions(): nextCombatActions has no caller in the jar
    g.room.combat_start_pending = false;
}

/// The end-battle block (:285-377), R-BATTLE-END. With `stop = combat_end` the block does not
/// run: the scenario ends with `COMBAT_WON` at this point (protocol.md §6.3). Otherwise, literally:
/// phase COMPLETE (the VICTORY sound is display, `endBattleTimer = 0` the timer); the gold: a boss
/// adds `100 + miscRng.random(-5, 5)`, `MathUtils.round(tmp * 0.75F)` of it from A13 (javap:
/// `i2f`, `fmul 0.75f`, `round(F)`), an elite `treasureRng.random(25, 35)`, a monster room whose
/// monsters have not all escaped `treasureRng.random(10, 20)` (the daily-run constants, the
/// slain counters, the Cursed Run curse and the logging are off or not modelled); then, unless
/// this is the Act-3 (or Act-4) boss, `dropReward()`, `addPotionToRewards()` and, when
/// `rewardAllowed`, the reward screen: `openCombat(TEXT[0])` after a mug, `openCombat(TEXT[1],
/// true)` after a Smoke Bomb, else `open()`. The POST_COMBAT save (its `card_seed_before_roll`
/// and `card_randomizer_before_roll`) and `GameSavedEffect` are not modelled; `loadingSave` and
/// `loading_post_combat` are false.
fn end_battle_block(g: &mut Game) {
    if g.cfg.stop == Stop::CombatEnd {
        if g.outcome.is_none() {
            g.outcome = Some(Outcome::CombatWon);
        }
        return;
    }
    g.room.phase = RoomPhase::Complete;
    // CardCrawlGame.sound.play("VICTORY"): display
    // endBattleTimer = 0.0F: R-BATTLE-END
    if g.room.class == RoomClass::MonsterRoomBoss {
        // `!CardCrawlGame.loadingSave`, `!Settings.isDailyRun`
        let tmp = 100i32.wrapping_add(rng!(
            g,
            MiscRng.random_range(-5, 5),
            site!("AbstractRoom#update")
        ));
        if g.ascension_level >= 13 {
            add_gold_to_rewards(g, jround(tmp as f32 * 0.75));
        } else {
            add_gold_to_rewards(g, tmp);
        }
        // ModHelper.isModEnabled("Cursed Run"): off
    } else if g.room.class == RoomClass::MonsterRoomElite {
        // CardCrawlGame.elites1Slain++ and the log line: not modelled
        let gold = rng!(
            g,
            TreasureRng.random_range(25, 35),
            site!("AbstractRoom#update")
        );
        add_gold_to_rewards(g, gold);
    } else if g.room.class.is_monster_room() && !monster_group::have_monsters_escaped(g) {
        // CardCrawlGame.monstersSlain++ and the log line: not modelled
        let gold = rng!(
            g,
            TreasureRng.random_range(10, 20),
            site!("AbstractRoom#update")
        );
        add_gold_to_rewards(g, gold);
    }
    // `!(room instanceof MonsterRoomBoss) || !(dungeon instanceof TheBeyond) && !(dungeon
    // instanceof TheEnding) || Settings.isEndless`: the Act-3 (and Act-4) boss gives no rewards.
    if g.room.class != RoomClass::MonsterRoomBoss || !(g.act_num == 3 || g.act_num == 4) {
        // `!AbstractDungeon.loading_post_combat`
        drop_reward(g);
        add_potion_to_rewards(g);
        // card_seed_before_roll = cardRng.counter, card_randomizer_before_roll =
        // cardBlizzRandomizer: the POST_COMBAT save's fields (not modelled)
        if g.room.reward_allowed {
            if g.room.mugged {
                combat_reward_screen::open_combat(g, false);
            } else if g.room.smoked {
                combat_reward_screen::open_combat(g, true);
            } else {
                combat_reward_screen::open(g);
            }
            // SaveFile(POST_COMBAT), SaveAndContinue.save, GameSavedEffect: not modelled
            // (O7 stubs the saver); loading_post_combat = false
        }
    }
}

/// `dropReward()`, virtual: `AbstractRoom`'s is empty (:500-501); `MonsterRoom`'s rolls a relic
/// only under the Vintage daily mod (J:rooms/MonsterRoom.java:24-31, and `MonsterRoomBoss`
/// inherits it); `MonsterRoomElite`'s drops the elite relic (J:rooms/MonsterRoomElite.java:70-80).
fn drop_reward(g: &mut Game) {
    match g.room.class {
        RoomClass::MonsterRoomElite => monster_room_elite::drop_reward(g),
        RoomClass::MonsterRoom | RoomClass::MonsterRoomBoss => monster_room::drop_reward(g),
        // `AbstractRoom.dropReward()` is empty (:500-501).
        _ => {}
    }
}

/// `addRelicToRewards(tier)` (:629-631): a RELIC item of `returnRandomRelic(tier)`, its draw
/// marked hidden until a reward screen shows it (not Java: `RewardItem::hidden`, the
/// determinizer's).
pub fn add_relic_to_rewards(g: &mut Game, tier: RelicTier) {
    let r = abstract_dungeon::return_random_relic(g, tier);
    push_drawn_relic(g, r, tier, RelicDraw::Plain);
}

/// `addNoncampRelicToRewards(tier)` (:650-652): a RELIC item of
/// `returnRandomNonCampfireRelic(tier)` (Black Star's second relic), marked as
/// [`add_relic_to_rewards`]'s.
pub fn add_noncamp_relic_to_rewards(g: &mut Game, tier: RelicTier) {
    let r = abstract_dungeon::return_random_non_campfire_relic(g, tier);
    push_drawn_relic(g, r, tier, RelicDraw::NonCampfire);
}

/// `addRelicToRewards(AbstractDungeon.returnRandomScreenlessRelic(tier))` (the relic overload over
/// a screenless draw: Mysterious Sphere's rare), marked as [`add_relic_to_rewards`]'s.
pub fn add_screenless_relic_to_rewards(g: &mut Game, tier: RelicTier) {
    let r = abstract_dungeon::return_random_screenless_relic(g, tier);
    push_drawn_relic(g, r, tier, RelicDraw::Screenless);
}

fn push_drawn_relic(g: &mut Game, r: Relic, tier: RelicTier, kind: RelicDraw) {
    let mut it = RewardItem::relic(r);
    it.hidden = Some(HiddenDraw::Relic {
        tier,
        tier_rolled: false,
        kind,
    });
    g.room.rewards.push(it);
}

/// Not Java: the last RELIC item's tier was drawn by `returnRandomRelicTier()` (Dead
/// Adventurer's `addRelicToRewards(returnRandomRelicTier())`): hidden too (the determinizer).
pub fn note_hidden_relic_tier(g: &mut Game) {
    if let Some(it) = g
        .room
        .rewards
        .iter_mut()
        .rev()
        .find(|it| it.ty == RewardType::Relic)
        && let Some(HiddenDraw::Relic { tier_rolled, .. }) = &mut it.hidden
    {
        *tier_rolled = true;
    }
}

/// Not Java: `rolled` of the GOLD item's amount was `miscRng.random(lo, hi)`, hidden until a
/// reward screen shows it (a combat event's pre-added gold; the determinizer re-rolls it). One
/// rolled add per GOLD item: a second rolled add to the same item (merged by
/// `addGoldToRewards`) would overwrite the mark, losing the first roll's range. No event does
/// that (Dead Adventurer, Mushrooms, Masked Bandits and Mysterious Sphere add one roll each;
/// Dead Adventurer's later fixed 30 merges outside the mark).
pub fn note_hidden_gold(g: &mut Game, rolled: i32, lo: i32, hi: i32) {
    if let Some(it) = g
        .room
        .rewards
        .iter_mut()
        .find(|it| it.ty == RewardType::Gold)
    {
        it.hidden = Some(HiddenDraw::Gold { rolled, lo, hi });
    }
}

/// `addCardReward(rewardItem)` (:827-831): the item, when it has cards (Sensory Stone's
/// colorless rewards).
pub fn add_card_reward(g: &mut Game, item: RewardItem) {
    if !item.cards.is_empty() {
        g.room.rewards.push(item);
    }
}

/// `addCardToRewards()` (:666-671): a CARD item, added only when it has cards (events).
pub fn add_card_to_rewards(g: &mut Game) {
    if let Some(it) = RewardItem::card(g)
        && !it.cards.is_empty()
    {
        g.room.rewards.push(it);
    }
}

/// `addPotionToRewards()` (:673-704): the chance is `40 + blizzardPotionMod` for an elite room,
/// a monster room whose monsters have not all escaped, or an event room (track D), 100 with White
/// Beast Statue, 0 with four rewards already; then `potionRng.random(0, 99) >= chance`
/// (`!Settings.isDebug`) raises `blizzardPotionMod` by 10, else a POTION item of
/// `returnRandomPotion()` and the mod drops by 10. The log line and the floor metric are not
/// modelled. Not Java: with `rewardAllowed` false (Colosseum's first fight) the roll's result is
/// never shown, so its delta and chance are recorded in `g.know.potion_roll` for the env and the
/// determinizer (`crate::know`).
pub fn add_potion_to_rewards(g: &mut Game) {
    // Not Java: crate::world (the mod read below carries a hidden roll's part).
    if g.know.potion_roll.is_some() {
        crate::world::mark(g, crate::world::WorldRead::PotionRoll);
    }
    let mut chance = 0;
    if g.room.class == RoomClass::MonsterRoomElite {
        chance = 40i32.wrapping_add(g.rng.blizzard_potion_mod);
    } else if g.room.class.is_monster_room() && !monster_group::have_monsters_escaped(g) {
        // `else if (this instanceof MonsterRoom) { if (!haveMonstersEscaped()) … }` (:678-683)
        chance = 40i32.wrapping_add(g.rng.blizzard_potion_mod);
    } else if g.room.class == RoomClass::EventRoom {
        // (:679-681): a combat event's room (Dead Adventurer, Mushrooms).
        chance = 40i32.wrapping_add(g.rng.blizzard_potion_mod);
    }
    if abstract_player::has_relic(g, RelicId::WhiteBeastStatue) {
        chance = 100;
    }
    if g.room.rewards.len() >= 4 {
        chance = 0;
    }
    // logger.info("POTION CHANCE: " + chance)
    let roll = rng!(
        g,
        PotionRng.random_range(0, 99),
        site!("AbstractRoom#addPotionToRewards")
    );
    let delta = if roll >= chance {
        g.rng.blizzard_potion_mod = g.rng.blizzard_potion_mod.wrapping_add(10);
        10
    } else {
        // metricData.potions_floor_spawned: metrics
        let p = abstract_dungeon::return_random_potion(g, false);
        g.room.rewards.push(RewardItem::potion(p));
        g.rng.blizzard_potion_mod = g.rng.blizzard_potion_mod.wrapping_sub(10);
        -10
    };
    if !g.room.reward_allowed {
        g.know.potion_roll = Some(crate::know::HiddenPotionRoll { delta, chance });
    }
}

/// `addRelicToRewards(relic)` (:654-656): a RELIC item of a given relic (Mushrooms' Odd Mushroom,
/// the Wheel's screenless relic).
pub fn add_relic_object_to_rewards(g: &mut Game, relic: Relic) {
    g.room.rewards.push(RewardItem::relic(relic));
}

/// `addSapphireKey(item)` (:631-633): `rewards.add(new RewardItem(item, SAPPHIRE_KEY))`, the
/// key and `room.rewards[item]` linked to each other (J:rewards/RewardItem.java:70-77).
pub fn add_sapphire_key(g: &mut Game, item: usize) {
    let key = g.room.rewards.len() as u32;
    g.room.rewards[item].relic_link = Some(key);
    g.room.rewards.push(RewardItem::sapphire_key(item as u32));
}

/// `removeOneRelicFromRewards()` (:635-648): the first RELIC item leaves the list (N'loth's
/// Mask), and the next item too when it is the one the relic's `relicLink` names (`i.hasNext()
/// && rewardItem.relicLink == i.next()`: a chest's sapphire key right after its relic). The
/// links of the items after them are indices into the list ([`RewardItem::relic_link`]), so they
/// move down with the items.
pub fn remove_one_relic_from_rewards(g: &mut Game) {
    if let Some(i) = g
        .room
        .rewards
        .iter()
        .position(|it| it.ty == RewardType::Relic)
    {
        let link = g.room.rewards[i].relic_link;
        g.room.rewards.remove(i);
        let mut removed = 1;
        if i < g.room.rewards.len() && link == Some((i + 1) as u32) {
            g.room.rewards.remove(i);
            removed = 2;
        }
        for it in &mut g.room.rewards {
            if let Some(l) = it.relic_link.as_mut()
                && *l as usize > i
            {
                *l -= removed;
            }
        }
    }
}

/// `addPotionToRewards(potion)` (:658-660): a POTION item of a given potion (Neow's three, the
/// Lab's, The Woman in Blue's).
pub fn add_potion_object_to_rewards(g: &mut Game, potion: crate::potions::Potion) {
    g.room.rewards.push(RewardItem::potion(potion));
}

/// `addGoldToRewards(gold)` (:702-711): adds to the first GOLD item (`incrementGold`), else a
/// new GOLD item.
pub fn add_gold_to_rewards(g: &mut Game, gold: i32) {
    let idol = reward_item::gold_bonus_applies(g);
    let mut i = 0;
    while i < g.room.rewards.len() {
        if g.room.rewards[i].ty == RewardType::Gold {
            g.room.rewards[i].increment_gold(idol, gold);
            return;
        }
        i += 1;
    }
    let it = RewardItem::gold(g, gold);
    g.room.rewards.push(it);
}

/// `endTurn()` (:414-449).
pub fn end_turn(g: &mut Game) {
    creature::apply_end_of_turn_triggers(g, Creature::Player);
    add_to_bottom(g, Action::ClearCardQueue(ClearCardQueueAction::new()));
    add_to_bottom(
        g,
        Action::DiscardAtEndOfTurn(DiscardAtEndOfTurnAction::new()),
    );
    for pile in [
        card_group::Pile::Draw,
        card_group::Pile::Discard,
        card_group::Pile::Hand,
    ] {
        let mut i = 0;
        while i < card_group::pile(g, pile).len() {
            let cme_len = card_group::pile(g, pile).len();
            let c = card_group::pile(g, pile)[i];
            abstract_card::reset_attributes(&mut g.cards[c]);
            i += 1;
            crate::cme_guard!(cme_len, card_group::pile(g, pile).len(), i);
        }
    }
    // hoveredCard: always null in the engine
    add_to_bottom(g, Action::AbstractRoom1(AbstractRoom1::default()));
    g.player.is_ending_turn = false;
}

/// `endBattle()` (:451-498). Reached only from release-point finalisation (§4.8), never inside
/// an action's `update()` (asserted, together with `am.clear()` in `game_action_manager::update`).
pub fn end_battle(g: &mut Game) {
    debug_assert!(
        g.release.finalising,
        "endBattle outside release-point finalisation (DESIGN §4.8)"
    );
    // Not Java: the free-kill detector's win point (`crate::free_kill`), in its clones only.
    if g.fk.on {
        crate::free_kill::note_end_battle(g);
    }
    // Not Java (the golden test's bridge only; `game::TailCut`): an armed cut ends with the fight
    // and says whether it dropped a busy queue (a HAND_SELECT's suspended action is R-DEATH's own
    // release, not the cut's).
    if let Some(left) = g.tail_cut.left.take() {
        g.tail_cut.cut = left == 0 && !g.ui.is_screen_up && settle::busy(g);
    }
    g.room.is_battle_over = true;
    // SHRUG_IT_OFF achievement: not modelled
    // `getRelic("Meat on the Bone")`: the first one. Its `addToTop` is wiped by `am.clear()`
    // below; its heal stands.
    if let Some(i) = get_relic(g, RelicId::MeatOnTheBone) {
        crate::relics::on_trigger(g, i);
    }
    abstract_player::on_victory(g);
    // endBattleTimer = 0.25F: R-BATTLE-END; COME_AT_ME/champion counters, metrics: not modelled
    game_action_manager::clear(g);
    // inSingleTargetMode = false: UI
    abstract_player::release_card(g);
    card_group::refresh_hand_layout(g);
    // resetControllerValues: controller mode only
    overlay_menu::hide_combat_panels(g);
}

/// `addStolenGoldToRewards(gold)` (:713-722): adds to the first STOLEN_GOLD item
/// (`incrementGold`), else a new one (`new RewardItem(gold, true)`: no RNG).
pub fn add_stolen_gold_to_rewards(g: &mut Game, gold: i32) {
    let idol = reward_item::gold_bonus_applies(g);
    let mut i = 0;
    while i < g.room.rewards.len() {
        if g.room.rewards[i].ty == RewardType::StolenGold {
            g.room.rewards[i].increment_gold(idol, gold);
            return;
        }
        i += 1;
    }
    let it = RewardItem::stolen_gold(g, gold);
    g.room.rewards.push(it);
}

/// The `goldAmt` of the room's first STOLEN_GOLD item, if any (what a killed thief left).
pub fn stolen_gold_reward(g: &Game) -> Option<i32> {
    g.room
        .rewards
        .iter()
        .find(|r| r.ty == RewardType::StolenGold)
        .map(|r| r.gold_amt)
}

/// `isBattleEnding()` (:724-730): `isBattleOver`, else `monsters != null &&
/// monsters.areMonstersBasicallyDead()`. Only a monster room has a group (`RoomClass::None`, the
/// room before the first transition, has none).
pub fn is_battle_ending(g: &Game) -> bool {
    if g.room.is_battle_over {
        true
    } else {
        g.room.class != RoomClass::None && monster_group::are_monsters_basically_dead(g)
    }
}

/// The anonymous action `endTurn()` queues (:435-447), `rooms.AbstractRoom$1` [CALLS(single)].
#[derive(Clone, Debug, PartialEq, Default)]
pub struct AbstractRoom1 {
    pub base: ActionBase,
}

impl ActionClass for AbstractRoom1 {
    const CLASS: &'static str = "rooms.AbstractRoom$1";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    fn update(&mut self, g: &mut Game) {
        add_to_bottom(g, Action::EndTurn(EndTurnAction::new()));
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
        if !g.room.skip_monster_turn {
            add_to_bottom(g, Action::MonsterStartTurn(MonsterStartTurnAction::new()));
        }
        g.am.monster_attacks_queued = false;
        self.base.is_done = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// `isBattleEnding()` (J:rooms/AbstractRoom.java:724-730), java-cited (Decision 15; the
    /// jar-derived killers are track TL's Spore Cloud fixture and lockstep): `isBattleOver` alone
    /// is enough; otherwise every monster "basically dead" (dying or escaping, not yet dead);
    /// a room without a group (`monsters == null`) is not ending.
    #[test]
    fn is_battle_ending_branches() {
        let g = Game::new(7);
        assert_eq!(g.room.class, RoomClass::None);
        assert!(g.mons.list.is_empty());
        assert!(!is_battle_ending(&g));

        let spec = CombatSpec::ironclad_starter(3, EncounterId::Cultists3);
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(g.room.class, RoomClass::MonsterRoom);
        assert!(!is_battle_ending(&g));
        g.room.is_battle_over = true;
        assert!(is_battle_ending(&g));
        g.room.is_battle_over = false;
        g.mons.list[0].c.is_dying = true;
        g.mons.list[1].c.is_escaping = true;
        assert!(!is_battle_ending(&g));
        g.mons.list[2].c.is_dying = true;
        assert!(g.mons.list.iter().all(|m| !m.c.is_dead && !m.escaped));
        assert!(is_battle_ending(&g));
    }

    /// `removeOneRelicFromRewards()` (J:rooms/AbstractRoom.java:635-648) under N'loth's Mask with
    /// Matryoshka and the final act's sapphire key: a chest's rewards are [Matryoshka's relic
    /// (`onChestOpen`), gold, the chest's relic, its sapphire key] (J:rewards/chests/
    /// AbstractChest.java:57-100), the last two linked. The first RELIC item (Matryoshka's) leaves;
    /// the item after it (the gold) is not its link, so it stays; the chest's relic and its key
    /// keep naming each other at their new indices (1 and 2). With the chest's relic first, its
    /// key leaves with it.
    #[test]
    fn nloths_mask_keeps_the_sapphire_link_behind_matryoshkas_relic() {
        let relic = |id| RewardItem::relic(Relic::make_copy(id));
        let mut g = Game::new(7);
        g.room.rewards.push(relic(RelicId::Anchor));
        g.room.rewards.push(RewardItem::gold(&g, 25));
        g.room.rewards.push(relic(RelicId::BagOfMarbles));
        add_sapphire_key(&mut g, 2);
        assert_eq!(g.room.rewards[2].relic_link, Some(3));
        assert_eq!(g.room.rewards[3].relic_link, Some(2));
        remove_one_relic_from_rewards(&mut g);
        let tys: Vec<RewardType> = g.room.rewards.iter().map(|it| it.ty).collect();
        assert_eq!(
            tys,
            [RewardType::Gold, RewardType::Relic, RewardType::SapphireKey]
        );
        assert_eq!(
            g.room.rewards[1].relic.as_ref().map(|r| r.id),
            Some(RelicId::BagOfMarbles)
        );
        assert_eq!(g.room.rewards[0].relic_link, None);
        assert_eq!(g.room.rewards[1].relic_link, Some(2));
        assert_eq!(g.room.rewards[2].relic_link, Some(1));

        // Without Matryoshka's relic: [gold, the chest's relic, its key] -> [gold].
        remove_one_relic_from_rewards(&mut g);
        let tys: Vec<RewardType> = g.room.rewards.iter().map(|it| it.ty).collect();
        assert_eq!(tys, [RewardType::Gold]);
    }
}
