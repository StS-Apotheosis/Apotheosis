//! Java: com/megacrit/cardcrawl/relics/BottledLightning.java
//!
//! Its effect is a core site: the bottled card (`inBottleLightning` on a master-deck card) starts
//! the combat on top of the draw pile (`CardGroup.initializeDeck`, `card_group::initialize_deck`).
//! Its acquisition (M3, track E): `onEquip` opens a one-card grid over the master deck's purgeable
//! attacks and the `update()` poll bottles the pick in the overlay stage (DESIGN §4.9-§4.10). A
//! combat spec obtains it without `onEquip`: empty (`card` null, no deck card flagged), or holding
//! the master-deck card its entry names (`RelicEntry::card`, `relics::bottle_master_card`, as the
//! save loader restores a bottle; protocol.md §4.5), on both sides.

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::DeckCard;
use crate::cards::card_group;
use crate::game::Game;
use crate::generated::enums::{CardRarity, CardType, RoomPhase};
use crate::generated::ids::RelicId;
use crate::relics::{RelicClass, RelicData};
use crate::screens::grid_select_screen;
use crate::ui::cancel_button;

/// `BottledLightning`.
pub struct BottledLightning;

/// The generated id the class registers under (`RelicId::BottledLightning`).
pub const ID: RelicId = RelicId::BottledLightning;

crate::java_fields! {
    /// J:relics/BottledLightning.java:13-14
    pub struct Fields {
        card_selected: bool = "cardSelected",
        /// The bottled master-deck card (Java's object: the master card itself), by `uid`; once
        /// the card leaves the master deck the field keeps Java's object, the removed value in
        /// the arena (`DeckCard::Held`, [`crate::relics::keep_removed_master_card`]). In Act 1
        /// only Astrolabe's transform, Empty Cage's purge, Pandora's Box and We Meet Again's
        /// give-away can take a bottled card: the shop's and the campfire's purges and the
        /// other events' grids leave bottled cards out (`CardGroup.getGroupWithoutBottledCards`,
        /// J:cards/CardGroup.java:1155-1165).
        card: DeckCard = "card",
    }
}

// `new BottledLightning()` (:16-18): `Relic::make_copy` builds the object from the jar dump; its field
// initialisers are `new_data` below.

// Private helpers (not ported):
//   getCard() (:25-27): a copy of the bottled card; no in-scope caller (save loading)
//   setDescriptionAfterLoading() (:79-84): text

/// `masterDeck.getPurgeableCards().getSkills()` (J:cards/CardGroup.java:1037-1047, 1101-1103, 1113-1123):
/// the purgeable skills as master-deck indices, in reverse deck order (`getCardsOfType` adds each
/// card with `addToBottom`, an insert at 0).
fn purgeable_skills(g: &Game) -> Vec<usize> {
    let mut out: Vec<usize> = card_group::master_deck_purgeable(g)
        .into_iter()
        .filter(|&k| g.player.master_deck[k].card_type() == CardType::Skill)
        .collect();
    out.reverse();
    out
}

impl RelicClass for BottledLightning {
    /// Ported in full: its combat hook and its acquisition (`onEquip`, `update`, `onUnequip`,
    /// `canSpawn`).
    const PORTED: bool = true;
    type Fields = Fields;

    /// The field initialisers: `cardSelected = true`, `card = null` (:13-14).
    fn new_data() -> RelicData {
        RelicData::BottledLightning(Fields {
            card_selected: true,
            card: DeckCard::None,
        })
    }

    /// `onEquip()` (:30-51): with a purgeable skill in the master deck, `cardSelected = false`;
    /// with a screen up the cancel button hidden and `previousScreen = screen` (the banner is
    /// display); the room INCOMPLETE; the grid opens on the purgeable skills for one card (no
    /// upgrade, transform, cancel or purge).
    fn on_equip(g: &mut Game, i: usize) {
        if !purgeable_skills(g).is_empty() {
            Self::f_mut(g, i).card_selected = false;
            if g.ui.is_screen_up {
                // dynamicBanner.hide(): display
                cancel_button::hide(g);
                g.ui.previous_screen = Some(g.ui.screen);
            }
            g.room.phase = RoomPhase::Incomplete;
            let group = purgeable_skills(g);
            grid_select_screen::open_master_deck(g, group, 1, false, false, false, false);
        }
    }

    /// `onUnequip()` (:54-61): the bottled card, if it is still in the master deck
    /// (`getSpecificCard`: identity), loses `inBottleLightning`.
    fn on_unequip(g: &mut Game, i: usize) {
        if let Some(uid) = Self::f(g, i).card.master()
            && let Some(card_in_deck) = card_group::master_card_mut(g, uid)
        {
            card_in_deck.in_bottle_lightning = false;
        }
    }

    /// The `update()` poll's guard, `!cardSelected && !selectedCards.isEmpty()` (:66).
    fn grid_poll_armed(g: &Game, i: usize) -> bool {
        !Self::f(g, i).card_selected && !g.ui.grid.deck_selected.is_empty()
    }

    /// `card`, the bottled card (Not Java: the hook of [`crate::relics::deck_card`]).
    fn deck_card(g: &Game, i: usize) -> DeckCard {
        Self::f(g, i).card
    }

    fn set_deck_card(g: &mut Game, i: usize, card: DeckCard) {
        Self::f_mut(g, i).card = card;
    }

    /// `update()` (:64-77) after the base fly-in: `!cardSelected && !selectedCards.isEmpty()` →
    /// `cardSelected = true`, `card = selectedCards.get(0)` with `inBottleLightning` set, the room
    /// COMPLETE, `selectedCards.clear()`; the description and tips are text.
    fn update(g: &mut Game, i: usize) {
        if Self::grid_poll_armed(g, i) {
            let k = g.ui.grid.deck_selected[0];
            g.player.master_deck[k].in_bottle_lightning = true;
            let uid = g.player.master_deck[k].uid;
            let f = Self::f_mut(g, i);
            f.card_selected = true;
            f.card = DeckCard::Master(uid);
            g.room.phase = RoomPhase::Complete;
            g.ui.grid.selected.clear();
            g.ui.grid.deck_selected.clear();
        }
    }

    /// `atBattleStart()` (:87-90): a placeholder at the top, with or without a bottled card.
    fn at_battle_start(g: &mut Game, _i: usize) {
        // flash: cosmetic
        add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
    }

    /// `canSpawn()` (:93-101): a master-deck skill that is not BASIC.
    fn can_spawn(g: &Game) -> bool {
        g.player
            .master_deck
            .iter()
            .any(|c| c.card_type() == CardType::Skill && c.def().rarity != CardRarity::Basic)
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:21-23): text
    //   makeCopy (:104-106): the constructor (`new`)
}
