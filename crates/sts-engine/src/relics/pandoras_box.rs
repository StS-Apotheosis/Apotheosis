//! Java: com/megacrit/cardcrawl/relics/PandorasBox.java
//!
//! A boss relic whose `onEquip` takes every Strike and Defend (the STARTER_STRIKE and
//! STARTER_DEFEND tags) out of the master deck and shows as many truly random cards (on
//! `cardRandomRng`, previewed by the relics' `onPreviewObtainCard`) on a confirmation grid, whose
//! confirm obtains them; its `update()` poll only sets the room's reward timer (readiness).

use crate::cards::card_group;
use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::generated::enums::{CardTags, CurrentScreen};
use crate::generated::ids::RelicId;
use crate::helpers::card_library;
use crate::relics::{self, RelicClass, RelicData};
use crate::screens::grid_select_screen;

/// `PandorasBox`.
pub struct PandorasBox;

/// The generated id the class registers under (`RelicId::PandorasBox`).
pub const ID: RelicId = RelicId::PandorasBox;

crate::java_fields! {
    /// J:relics/PandorasBox.java:14-15
    pub struct Fields {
        count: i32 = "count",
        called_transform: bool = "calledTransform",
    }
}

// `new PandorasBox()` (:17-20): `Relic::make_copy` builds the object from the jar dump; its field
// initialisers are `new_data` below. `removeStrikeTip()` (:22-39) edits the tips (text).

impl RelicClass for PandorasBox {
    /// Every override is ported (`onEquip`, `update`).
    const PORTED: bool = true;
    type Fields = Fields;

    /// The field initialisers: `count = 0`, `calledTransform = true` (:14-15).
    fn new_data() -> RelicData {
        RelicData::PandorasBox(Fields {
            count: 0,
            called_transform: true,
        })
    }

    /// `onEquip()` (:47-76): `calledTransform = false`; the master deck's STARTER_DEFEND and
    /// STARTER_STRIKE cards leave it through its iterator (`i.remove()`: no `removeCard`, so no
    /// `onMasterDeckChange`), each counted in `count`; with `count > 0`, `count` cards are made,
    /// each `returnTrulyRandomCard().makeCopy()` (`markCardAsSeen`, `isSeen`: profile) previewed by
    /// every relic's `onPreviewObtainCard` and added to the bottom of a new group (`addToBottom`:
    /// the group is in reverse order of drawing), then the confirmation grid opens on the group.
    fn on_equip(g: &mut Game, i: usize) {
        Self::f_mut(g, i).called_transform = false;
        let mut k = 0;
        while k < g.player.master_deck.len() {
            // `e.hasTag(...)`: the tags are the card class's, static here (`CardDef::base`).
            let base = &g.player.master_deck[k].def().base;
            if base.has_tag(CardTags::StarterDefend) || base.has_tag(CardTags::StarterStrike) {
                card_group::master_deck_detach(g, k);
                let f = Self::f_mut(g, i);
                f.count = f.count.wrapping_add(1);
            } else {
                k += 1;
            }
        }
        let count = Self::f(g, i).count;
        if count > 0 {
            let mut group = Vec::with_capacity(count as usize);
            for _ in 0..count {
                let Some(id) = abstract_dungeon::return_truly_random_card(g) else {
                    return;
                };
                let card = card_library::get_card_make_copy_in(g, id);
                let c = g.cards.push(card);
                // UnlockTracker.markCardAsSeen, card.isSeen = true: profile
                let mut r = 0;
                while r < g.player.relics.len() {
                    let cme_len = g.player.relics.len();
                    relics::on_preview_obtain_card(g, r, c);
                    r += 1;
                    crate::cme_guard!(cme_len, g.player.relics.len(), r);
                }
                group.insert(0, c);
            }
            grid_select_screen::open_confirmation_grid(g, group);
        }
    }

    /// `update()` (:79-85) after the base fly-in: `!calledTransform && screen != GRID` →
    /// `calledTransform = true`, `rewardPopOutTimer = 0.25F` (readiness only, DESIGN §4.8).
    fn update(g: &mut Game, i: usize) {
        if !Self::f(g, i).called_transform && g.ui.screen != CurrentScreen::Grid {
            Self::f_mut(g, i).called_transform = true;
            // getCurrRoom().rewardPopOutTimer = 0.25F: readiness only
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:42-44): text
    //   makeCopy (:88-90): the constructor (`new`)
}
