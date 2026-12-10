//! Reconstruct `cardBlizzRandomizer` strictly from publicly inspectable reward cards.
//!
//! Hidden card draws that are never shown on screen (for example, Neow's `ThreeSmallPotions`
//! generating and discarding a card reward inside `combat_reward_screen::open`) mutate
//! `g.rng.card_blizz_randomizer` without changing any public state. This module tracks the
//! offset solely from reward cards available to inspect, while loaded saves and scenarios
//! initialize `g.know.visible_rarity_offset` from their loaded value.

use crate::Game;
use crate::cards::CardRef;
use crate::dungeons::abstract_dungeon::{
    CARD_BLIZZ_GROWTH, CARD_BLIZZ_MAX_OFFSET, CARD_BLIZZ_START_OFFSET,
};
use crate::generated::enums::{CardRarity, CurrentScreen};
use crate::rewards::reward_item::RewardType;

pub fn rarity_offset(g: &Game) -> i32 {
    g.know.visible_rarity_offset.unwrap_or(CARD_BLIZZ_START_OFFSET)
}

fn update(g: &Game, cards: &[CardRef], colorless: bool) -> i32 {
    cards.iter().fold(rarity_offset(g), |offset, &card| {
        match g.cards[card].def().rarity {
            CardRarity::Rare => CARD_BLIZZ_START_OFFSET,
            CardRarity::Common if !colorless => {
                (offset - CARD_BLIZZ_GROWTH).max(CARD_BLIZZ_MAX_OFFSET)
            }
            _ => offset,
        }
    })
}

pub fn note_dream_catcher(g: &mut Game, cards: &[CardRef]) {
    g.know.visible_rarity_offset = Some(update(g, cards, false));
}

pub fn note_reward_screen(g: &mut Game) {
    if !g.ui.is_screen_up || g.ui.screen != CurrentScreen::CombatReward {
        return;
    }
    // Opening a card item and pressing Skip leaves it on the reward screen; all card items
    // currently on the CombatReward screen can be inspected for free at this decision.
    for index in 0..g.ui.combat_reward.rewards.len() {
        let item = &g.ui.combat_reward.rewards[index];
        if item.ty != RewardType::Card || item.rarity_observed {
            continue;
        }
        let offset = update(g, &item.cards, item.rarity_colorless);
        let room_slot = item.room_slot;
        g.know.visible_rarity_offset = Some(offset);
        g.ui.combat_reward.rewards[index].rarity_observed = true;
        if let Some(slot) = room_slot.and_then(|slot| g.room.rewards.get_mut(slot as usize)) {
            slot.rarity_observed = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::determinize;
    use crate::rewards::reward_item::RewardItem;

    #[test]
    fn unseen_card_draw_does_not_shift_public_rarity_offset() {
        let mut a = Game::new_run(17, 20, None);
        let mut b = a.clone();
        // Simulate a hidden card reward generated and discarded before any screen is shown.
        let _discarded = RewardItem::card(&mut b);
        b.rng.card_blizz_randomizer = 2;

        assert_eq!(rarity_offset(&a), CARD_BLIZZ_START_OFFSET);
        assert_eq!(rarity_offset(&b), CARD_BLIZZ_START_OFFSET);

        determinize::determinize(&mut a, 901);
        determinize::determinize(&mut b, 901);
        assert_eq!(a.rng.card_blizz_randomizer, CARD_BLIZZ_START_OFFSET);
        assert_eq!(b.rng.card_blizz_randomizer, CARD_BLIZZ_START_OFFSET);
    }

    #[test]
    fn visible_combat_reward_cards_update_public_rarity_offset_once() {
        let mut g = Game::new_run(17, 20, None);
        let item = RewardItem::card(&mut g).expect("card reward");
        let expected = g.rng.card_blizz_randomizer;
        g.ui.is_screen_up = true;
        g.ui.screen = CurrentScreen::CombatReward;
        g.ui.combat_reward.rewards.push(item);

        note_reward_screen(&mut g);
        assert_eq!(rarity_offset(&g), expected);
        // Re-observing the same open screen must not double-count.
        note_reward_screen(&mut g);
        assert_eq!(rarity_offset(&g), expected);
    }
}
