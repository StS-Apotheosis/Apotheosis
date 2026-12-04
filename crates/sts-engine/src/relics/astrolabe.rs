//! Java: com/megacrit/cardcrawl/relics/Astrolabe.java
//!
//! A boss relic whose `onEquip` transforms three purgeable cards (upgraded, on `miscRng`): at
//! once with three or fewer, else through a three-card grid over the purgeable cards that its
//! `update()` poll consumes in the overlay stage (DESIGN §4.9-§4.10).

use crate::cards::{Card, card_group};
use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::generated::enums::CurrentScreen;
use crate::generated::ids::RelicId;
use crate::relics::{RelicClass, RelicData};
use crate::rng::Stream;
use crate::screens::grid_select_screen;
use crate::vfx::card_manip::show_card_and_obtain_effect;

/// `Astrolabe`.
pub struct Astrolabe;

/// The generated id the class registers under (`RelicId::Astrolabe`).
pub const ID: RelicId = RelicId::Astrolabe;

crate::java_fields! {
    /// J:relics/Astrolabe.java:13
    pub struct Fields {
        cards_selected: bool = "cardsSelected",
    }
}

// `new Astrolabe()` (:15-17): `Relic::make_copy` builds the object from the jar dump; its field
// initialiser is `new_data` below.

/// `giveCards(group)` (:56-74) on `group`, the master-deck cards' values (the purgeable group
/// itself or the grid's selection, taken before any removal: Java iterates the objects, and the
/// deck's indices move as they leave): `cardsSelected = true`; per card,
/// `masterDeck.removeCard(card)` (by identity, with the relics' `onMasterDeckChange`),
/// `transformCard(card, true, miscRng)` and, as the screen is never TRANSFORM, the transformed
/// card into `topLevelEffectsQueue` through a `ShowCardAndObtainEffect` (`getTransformedCard()`;
/// its position is display); then `selectedCards.clear()` and `rewardPopOutTimer = 0.25F`
/// (readiness, DESIGN §4.8: at the boss chest Java's wait frames remove an Omamori-negated
/// curse's done effect that Rust still lists at the next decision, which no dump records,
/// canonical_state.md §11). `untip`, `unhover` and `displayCount` are display.
fn give_cards(g: &mut Game, i: usize, group: &[Card]) {
    Astrolabe::f_mut(g, i).cards_selected = true;
    for card in group {
        // card.untip(); card.unhover(): display
        card_group::master_deck_remove_card(g, card.uid);
        let transformed = abstract_dungeon::transform_card(g, card, true, Stream::MiscRng);
        if g.error.is_some() {
            return;
        }
        // `screen != TRANSFORM && transformedCard != null` (the TRANSFORM screen is never up).
        // `new ShowCardAndObtainEffect(…, false)`: `convergeCards` false (:67).
        if g.ui.screen != CurrentScreen::Transform
            && let Some(t) = transformed
        {
            let e = show_card_and_obtain_effect::with_converge(g, t, false);
            g.fx.top_level_queue.push(e);
        }
    }
    g.ui.grid.selected.clear();
    g.ui.grid.deck_selected.clear();
    // getCurrRoom().rewardPopOutTimer = 0.25F: readiness only
}

impl RelicClass for Astrolabe {
    /// Every override is ported (`onEquip`, `update`).
    const PORTED: bool = true;
    type Fields = Fields;

    /// The field initialiser: `cardsSelected = true` (:13).
    fn new_data() -> RelicData {
        RelicData::Astrolabe(Fields {
            cards_selected: true,
        })
    }

    /// `onEquip()` (:25-46): `cardsSelected = false`; `tmp` is the master deck's purgeable cards
    /// (`addToTop`: deck order); none → `cardsSelected = true`; three or fewer → `giveCards(tmp)`;
    /// else the grid opens on `tmp` for three cards (no upgrade, transform, cancel or purge), with
    /// `previousScreen = screen` first when a screen is up (the banner is display).
    fn on_equip(g: &mut Game, i: usize) {
        Self::f_mut(g, i).cards_selected = false;
        let tmp = card_group::master_deck_purgeable(g);
        if tmp.is_empty() {
            Self::f_mut(g, i).cards_selected = true;
        } else if tmp.len() <= 3 {
            let cards: Vec<Card> = tmp
                .iter()
                .map(|&k| g.player.master_deck[k].clone())
                .collect();
            give_cards(g, i, &cards);
        } else if !g.ui.is_screen_up {
            grid_select_screen::open_master_deck(g, tmp, 3, false, false, false, false);
        } else {
            // dynamicBanner.hide(): display
            g.ui.previous_screen = Some(g.ui.screen);
            grid_select_screen::open_master_deck(g, tmp, 3, false, false, false, false);
        }
    }

    /// The `update()` poll's guard, `!cardsSelected && selectedCards.size() == 3` (:51).
    fn grid_poll_armed(g: &Game, i: usize) -> bool {
        !Self::f(g, i).cards_selected && g.ui.grid.deck_selected.len() == 3
    }

    /// `update()` (:49-54) after the base fly-in: `!cardsSelected && selectedCards.size() == 3`
    /// → `giveCards(selectedCards)`.
    fn update(g: &mut Game, i: usize) {
        if Self::grid_poll_armed(g, i) {
            let cards: Vec<Card> =
                g.ui.grid
                    .deck_selected
                    .iter()
                    .map(|&k| g.player.master_deck[k].clone())
                    .collect();
            give_cards(g, i, &cards);
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:20-22): text
    //   makeCopy (:77-79): the constructor (`new`)
}
