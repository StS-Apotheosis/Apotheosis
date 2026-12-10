//! Java: com/megacrit/cardcrawl/vfx/campfire/CampfireSleepEffect.java,
//! com/megacrit/cardcrawl/vfx/campfire/CampfireSmithEffect.java,
//! com/megacrit/cardcrawl/vfx/campfire/CampfireTokeEffect.java,
//! com/megacrit/cardcrawl/vfx/campfire/CampfireLiftEffect.java,
//! com/megacrit/cardcrawl/vfx/campfire/CampfireDigEffect.java,
//! com/megacrit/cardcrawl/vfx/campfire/CampfireRecallEffect.java — the rest site's
//! PROCESS effects (DESIGN §4.7): ported literally, their `duration` decremented by `TICK` once
//! per effects stage (the oracle's harness tick), their steps at the Java thresholds. The screen
//! colour, sounds, shakes, flashes and the fire are display. `CampfireRecallEffect` is the final
//! act's (the ruby key).
//!
//! Durations are stored as the float's bits (`u32`), so the effect stays `Eq` and the arithmetic
//! is Java's float subtraction (javap: `getDeltaTime()F`, `fsub`, `fcmpg`).

use crate::actions::TICK;
use crate::cards::{abstract_card, card_group};
use crate::characters::abstract_player::{self, get_relic, has_relic};
use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::RelicId;
use crate::relics;
use crate::rewards::reward_item::RewardItem;
use crate::screens::{card_reward_screen, combat_reward_screen, grid_select_screen};
use crate::ui::proceed_button;
use crate::vfx::Effect;

/// `CampfireSleepEffect.FAST_MODE_DUR` (:27): `startingDuration` under FAST_MODE (:32-36).
pub const SLEEP_STARTING_DURATION: f32 = 1.5;
/// `CampfireSmithEffect.DUR`, `CampfireTokeEffect.DUR` (:24): 1.5 s.
pub const SMITH_DUR: f32 = 1.5;
/// `CampfireLiftEffect.DUR`, `CampfireDigEffect.DUR` (:17): 2.0 s.
pub const LIFT_DUR: f32 = 2.0;

/// `new CampfireSleepEffect()` (J:vfx/campfire/CampfireSleepEffect.java:31-51): the FAST_MODE
/// duration, `cutFireSound` (audio), `proceedButton.hide()`, `healAmount = (int)(maxHealth *
/// 0.3F)` (javap: `i2f`, `ldc 0.3f`, `fmul`, `f2i`; the "Night Terrors" mod is off), plus 15 with
/// Regal Pillow.
pub fn new_sleep(g: &mut Game) -> Effect {
    proceed_button::hide(g);
    let mut heal_amount = (g.player.c.max_hp as f32 * 0.3) as i32;
    if has_relic(g, RelicId::RegalPillow) {
        heal_amount += 15;
    }
    Effect::CampfireSleep {
        duration: SLEEP_STARTING_DURATION.to_bits(),
        has_healed: false,
        heal_amount,
    }
}

/// `new CampfireSmithEffect()` (J:vfx/campfire/CampfireSmithEffect.java:28-32): `duration =
/// 1.5F`, `proceedButton.hide()`.
pub fn new_smith(g: &mut Game) -> Effect {
    proceed_button::hide(g);
    Effect::CampfireSmith {
        duration: SMITH_DUR.to_bits(),
        opened_screen: false,
    }
}

/// `new CampfireTokeEffect()` (J:vfx/campfire/CampfireTokeEffect.java:27-31): `duration = 1.5F`,
/// `proceedButton.hide()`.
pub fn new_toke(g: &mut Game) -> Effect {
    proceed_button::hide(g);
    Effect::CampfireToke {
        duration: SMITH_DUR.to_bits(),
        opened_screen: false,
    }
}

/// `new CampfireLiftEffect()` (J:vfx/campfire/CampfireLiftEffect.java:21-25): `duration = 2.0F`,
/// `cutFireSound` (audio). Proceed is not hidden here.
pub fn new_lift(_g: &mut Game) -> Effect {
    Effect::CampfireLift {
        duration: LIFT_DUR.to_bits(),
        has_trained: false,
    }
}

/// `new CampfireDigEffect()` (J:vfx/campfire/CampfireDigEffect.java:20-24): `duration = 2.0F`,
/// `cutFireSound` (audio).
pub fn new_dig(_g: &mut Game) -> Effect {
    Effect::CampfireDig {
        duration: LIFT_DUR.to_bits(),
        has_dug: false,
    }
}

/// `CampfireRecallEffect.DUR` (:17): 2.0 s.
pub const RECALL_DUR: f32 = 2.0;

/// `new CampfireRecallEffect()` (J:vfx/campfire/CampfireRecallEffect.java:21-26): `duration =
/// 2.0F`; the screen colour and `cutFireSound` are display and audio.
pub fn new_recall(_g: &mut Game) -> Effect {
    Effect::CampfireRecall {
        duration: RECALL_DUR.to_bits(),
        has_recalled: false,
    }
}

/// `duration = duration - Gdx.graphics.getDeltaTime()` at the harness tick.
fn tick(duration: &mut u32) -> f32 {
    let d = f32::from_bits(*duration) - TICK;
    *duration = d.to_bits();
    d
}

/// One literal `update()` of a campfire effect; true when `isDone`.
pub fn update(g: &mut Game, e: &mut Effect) -> bool {
    match e {
        Effect::CampfireSleep {
            duration,
            has_healed,
            heal_amount,
        } => sleep_update(g, duration, has_healed, *heal_amount),
        Effect::CampfireSmith {
            duration,
            opened_screen,
        } => smith_update(g, duration, opened_screen),
        Effect::CampfireToke {
            duration,
            opened_screen,
        } => toke_update(g, duration, opened_screen),
        Effect::CampfireLift {
            duration,
            has_trained,
        } => lift_update(g, duration, has_trained),
        Effect::CampfireDig { duration, has_dug } => dig_update(g, duration, has_dug),
        Effect::CampfireRecall {
            duration,
            has_recalled,
        } => recall_update(g, duration, has_recalled),
        _ => unreachable!("not a campfire effect: {e:?}"),
    }
}

/// `CampfireSleepEffect.update()` (:53-83): the heal (and the relics' `onRest`) once `duration <
/// startingDuration - 0.5F`; at `duration < startingDuration / 2.0F` Dream Catcher's card reward
/// (`getRewardCards` and `cardRewardScreen.open(cards, null, header)`, track E), done, the room
/// COMPLETE (`AbstractRoom.waitTimer = 0.0F` is the combat gate's static).
fn sleep_update(g: &mut Game, duration: &mut u32, has_healed: &mut bool, heal_amount: i32) -> bool {
    let d = tick(duration);
    // updateBlackScreenColor: display
    if d < SLEEP_STARTING_DURATION - 0.5 && !*has_healed {
        // playSleepJingle: audio (MathUtils.random, unseeded)
        *has_healed = true;
        // Regal Pillow's flash: display
        abstract_player::heal(g, heal_amount);
        let mut i = 0;
        while i < g.player.relics.len() {
            let cme_len = g.player.relics.len();
            relics::on_rest(g, i);
            i += 1;
            crate::cme_guard!(cme_len, g.player.relics.len(), i);
        }
    }
    if d < SLEEP_STARTING_DURATION / 2.0 {
        if has_relic(g, RelicId::DreamCatcher) {
            // :73-78 getRelic("Dream Catcher").flash(): display; `getRewardCards()` (cardRng),
            // then, when it has cards, `cardRewardScreen.open(rewardCards, null, TEXT[0])` (no
            // reward item: Singing Bowl's button removes nothing).
            let Some(reward_cards) = abstract_dungeon::get_reward_cards(g) else {
                // The draw stopped the episode (`content_missing`).
                return true;
            };
            if !reward_cards.is_empty() {
                crate::public_rewards::note_dream_catcher(g, &reward_cards);
                card_reward_screen::open(g, &reward_cards, None);
            }
        }
        // fadeIn(): audio
        g.room.combat_start_pending = false;
        g.room.phase = RoomPhase::Complete;
        return true;
    }
    false
}

/// `CampfireSmithEffect.update()` (:34-70): ticks only while no screen is up; consumes the
/// upgrade grid's selection (`c.upgrade()`, `bottledCardUpgradeCheck`: text); opens the grid on
/// the upgradable cards once `duration < 1.0F` (then the relics' `onSmith`); done at `duration <
/// 0.0F`, the room COMPLETE only if the campfire UI is `hidden`.
fn smith_update(g: &mut Game, duration: &mut u32, opened_screen: &mut bool) -> bool {
    let mut d = f32::from_bits(*duration);
    if !g.ui.is_screen_up {
        d = tick(duration);
        // updateBlackScreenColor: display
    }
    if !g.ui.is_screen_up && !g.ui.grid.deck_selected.is_empty() && g.ui.grid.for_upgrade {
        let selected = std::mem::take(&mut g.ui.grid.deck_selected);
        for &c in &selected {
            // UpgradeShineEffect into effectsQueue: cosmetic; metrics
            abstract_card::upgrade_in(g, abstract_card::CardAt::Master(c));
            // bottledCardUpgradeCheck(c): the bottled relics' descriptions (text)
            // ShowCardBrieflyEffect(c.makeStatEquivalentCopy()) into effectsQueue: cosmetic
        }
        // selectedCards.clear() (taken above); fadeIn(): audio
    }
    if d < 1.0 && !*opened_screen {
        *opened_screen = true;
        let group = card_group::master_deck_upgradable(g);
        grid_select_screen::open_master_deck(g, group, 1, true, false, true, false);
        let mut i = 0;
        while i < g.player.relics.len() {
            let cme_len = g.player.relics.len();
            relics::on_smith(g, i);
            i += 1;
            crate::cme_guard!(cme_len, g.player.relics.len(), i);
        }
    }
    if d < 0.0 {
        if g.room.campfire.as_ref().is_some_and(|c| c.hidden) {
            g.room.combat_start_pending = false;
            g.room.phase = RoomPhase::Complete;
            // cutFireSound: audio
        }
        return true;
    }
    false
}

/// `CampfireTokeEffect.update()` (:33-65): as Smith's with the purge grid (`forPurge`): the
/// selected card leaves the master deck (`masterDeck.removeCard`, J:cards/CardGroup.java:176-185:
/// `onRemoveFromMasterDeck` and the relics' `onMasterDeckChange`); the grid opens on the
/// purgeable cards without the bottled ones.
fn toke_update(g: &mut Game, duration: &mut u32, opened_screen: &mut bool) -> bool {
    let mut d = f32::from_bits(*duration);
    if !g.ui.is_screen_up {
        d = tick(duration);
    }
    if !g.ui.is_screen_up && !g.ui.grid.deck_selected.is_empty() && g.ui.grid.for_purge {
        let card = g.ui.grid.deck_selected[0];
        // metrics; sound; PurgeCardEffect into topLevelEffects: cosmetic
        card_group::remove_from_master_deck(g, card);
        g.ui.grid.deck_selected.clear();
    }
    if d < 1.0 && !*opened_screen {
        *opened_screen = true;
        let purgeable = card_group::master_deck_purgeable(g);
        let group = card_group::without_bottled_cards(g, &purgeable);
        grid_select_screen::open_master_deck(g, group, 1, false, false, true, true);
    }
    if d < 0.0 {
        if g.room.campfire.as_ref().is_some_and(|c| c.hidden) {
            g.room.combat_start_pending = false;
            g.room.phase = RoomPhase::Complete;
        }
        return true;
    }
    false
}

/// `CampfireLiftEffect.update()` (:28-49): Girya's counter rises once `duration < 1.0F`; done at
/// `duration < 0.0F`, the room COMPLETE.
fn lift_update(g: &mut Game, duration: &mut u32, has_trained: &mut bool) -> bool {
    let d = tick(duration);
    if d < 1.0 && !*has_trained {
        *has_trained = true;
        if let Some(i) = get_relic(g, RelicId::Girya) {
            // flash, sound, screen shake, metrics: display
            g.player.relics[i].counter += 1;
        }
        // BorderFlashEffect: cosmetic
    }
    if d < 0.0 {
        // fadeIn(): audio
        g.room.phase = RoomPhase::Complete;
        return true;
    }
    false
}

/// `CampfireDigEffect.update()` (:27-45): once `duration < 1.0F` the room's rewards become one
/// relic of a rolled tier (`returnRandomRelic(returnRandomRelicTier())`), the room COMPLETE and
/// the combat reward screen opens; done at `duration < 0.0F` (the room COMPLETE again).
fn dig_update(g: &mut Game, duration: &mut u32, has_dug: &mut bool) -> bool {
    let d = tick(duration);
    if d < 1.0 && !*has_dug {
        *has_dug = true;
        // sound: display
        g.room.rewards.clear();
        let tier = abstract_dungeon::return_random_relic_tier(g);
        let r = abstract_dungeon::return_random_relic(g, tier);
        g.room.rewards.push(RewardItem::relic(r));
        g.room.phase = RoomPhase::Complete;
        combat_reward_screen::open(g);
        // metrics
    }
    if d < 0.0 {
        // fadeIn(): audio
        g.room.phase = RoomPhase::Complete;
        return true;
    }
    false
}

/// `CampfireRecallEffect.update()` (:28-45): once `duration < 1.0F` the room's rewards are
/// cleared, the ruby key's `ObtainKeyEffect` goes to `topLevelEffects` and the room is COMPLETE
/// (the sound and the metrics are not modelled); done at `duration < 0.0F` (`fadeIn()` is audio;
/// the room COMPLETE again).
fn recall_update(g: &mut Game, duration: &mut u32, has_recalled: &mut bool) -> bool {
    let d = tick(duration);
    // updateBlackScreenColor: display
    if d < 1.0 && !*has_recalled {
        *has_recalled = true;
        // sound ATTACK_MAGIC_SLOW_2: audio
        g.room.rewards.clear();
        crate::vfx::add_to_top_level(
            g,
            crate::vfx::obtain_key_effect::new(crate::vfx::obtain_key_effect::KeyColor::Red),
        );
        g.room.phase = RoomPhase::Complete;
        // metricData.addCampfireChoiceData("RECALL"): metrics
    }
    if d < 0.0 {
        // ((RestRoom) getCurrRoom()).fadeIn(): audio
        g.room.phase = RoomPhase::Complete;
        return true;
    }
    false
}
