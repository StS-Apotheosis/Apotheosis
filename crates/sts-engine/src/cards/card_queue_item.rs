//! Java: com/megacrit/cardcrawl/cards/CardQueueItem.java

use crate::cards::CardRef;
use crate::know::HiddenTarget;
use crate::monsters::MonRef;

/// `CardQueueItem`: a `None` card is the end-of-turn marker (`new CardQueueItem()`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CardQueueItem {
    pub card: Option<CardRef>,
    pub monster: Option<MonRef>,
    pub energy_on_use: i32,
    pub ignore_energy_total: bool,
    pub autoplay_card: bool,
    pub random_target: bool,
    pub is_end_turn_auto_play: bool,
    /// Not Java, not canonical state: `monster` is a random target the player has not seen
    /// ([`HiddenTarget`]; `NewQueueCardAction::rolled`).
    pub rolled: HiddenTarget,
}

impl CardQueueItem {
    /// `new CardQueueItem()`: the end-of-turn marker.
    pub fn end_turn_marker() -> Self {
        CardQueueItem {
            card: None,
            monster: None,
            energy_on_use: 0,
            ignore_energy_total: false,
            autoplay_card: false,
            random_target: false,
            is_end_turn_auto_play: false,
            rolled: HiddenTarget::NONE,
        }
    }

    /// `new CardQueueItem(card, isEndTurnAutoPlay)` (J:cards/CardQueueItem.java:22-25) →
    /// `this(card, null)`, the two-argument constructor with `EnergyPanel.getCurrentEnergy()`
    /// (`current_energy`), false, false.
    pub fn end_turn_auto_play(
        card: CardRef,
        current_energy: i32,
        is_end_turn_auto_play: bool,
    ) -> Self {
        let mut item = CardQueueItem::new(card, None, current_energy, false, false);
        item.is_end_turn_auto_play = is_end_turn_auto_play;
        item
    }

    /// `new CardQueueItem(card, monster, setEnergyOnUse, ignoreEnergyTotal, autoplayCard)`; the
    /// two-argument UI constructor passes `EnergyPanel.getCurrentEnergy()`, false, false.
    pub fn new(
        card: CardRef,
        monster: Option<MonRef>,
        energy_on_use: i32,
        ignore_energy_total: bool,
        autoplay_card: bool,
    ) -> Self {
        CardQueueItem {
            card: Some(card),
            monster,
            energy_on_use,
            ignore_energy_total,
            autoplay_card,
            random_target: false,
            is_end_turn_auto_play: false,
            rolled: HiddenTarget::NONE,
        }
    }
}
