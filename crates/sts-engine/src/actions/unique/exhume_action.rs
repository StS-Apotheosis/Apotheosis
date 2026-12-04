//! Java: com/megacrit/cardcrawl/actions/unique/ExhumeAction.java   [CALLS(suspend)]
//!
//! Return an exhausted card to the hand (Exhume): the only card at once, a pick on the grid
//! otherwise, with the pile's Exhumes set aside while the grid is up (`exhumes`). The grid opens
//! on the exhaust pile itself (it can cancel, but combat never shows the cancel button); its pick
//! closes it, and this action reads the selection in the next pass (DESIGN §4.10).

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::card_group::{self, Pile};
use crate::cards::{CardRef, HeldCards, abstract_card};
use crate::creature::{Creature, has_power};
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::{CardId, PowerId};
use crate::generated::ui_consts::ACTION_DUR_FAST;
use crate::screens::grid_select_screen;

#[derive(Clone, Debug, PartialEq)]
pub struct ExhumeAction {
    pub base: ActionBase,
    /// `p`: `AbstractDungeon.player`.
    pub p: Creature,
    pub upgrade: bool,
    /// `exhumes`: the exhaust pile's Exhume cards, held out while the grid is up.
    pub exhumes: HeldCards,
}

impl ExhumeAction {
    /// `new ExhumeAction(upgrade)` (:21-27): `setValues(p, player, this.amount)` with `amount`
    /// still 0, then `duration = ACTION_DUR_FAST`.
    pub fn new(upgrade: bool) -> Self {
        let mut base = ActionBase::default();
        base.set_values(Some(Creature::Player), Some(Creature::Player), 0);
        base.action_type = Some(ActionType::CardManipulation);
        base.duration = ACTION_DUR_FAST;
        ExhumeAction {
            base,
            p: Creature::Player,
            upgrade,
            exhumes: HeldCards::new(),
        }
    }

    /// The per-card block both branches run on a card leaving the exhaust pile for the hand
    /// (:43-50, :86-93): `hand.addToHand(c)`, Corruption's free skill (the two CorruptionPower
    /// sites, :44 and :87), `exhaustPile.removeCard(c)`, the upgrade.
    fn to_hand(&self, g: &mut Game, c: CardRef) {
        card_group::add_to_hand(g, c);
        if has_power(g, Creature::Player, PowerId::Corruption)
            && g.cards[c].card_type() == CardType::Skill
        {
            abstract_card::set_cost_for_turn(&mut g.cards[c], -9);
        }
        card_group::remove_card(&mut g.player.exhaust, c);
        if self.upgrade && abstract_card::can_upgrade(&g.cards[c]) {
            abstract_card::upgrade_in(g, abstract_card::CardAt::Arena(c));
        }
        // unhover: UI
    }
}

impl ActionClass for ExhumeAction {
    const CLASS: &'static str = "actions.unique.ExhumeAction";
    const CALLS: Calls = Calls::Suspend;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("p", FieldType::Creature),
        FieldDecl::new("upgrade", FieldType::Bool),
        FieldDecl::new("exhumes", FieldType::Cards),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:29-113).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_FAST {
            if g.player.hand.len() == 10 {
                // createHandIsFullDialog(): a thought bubble
                self.base.is_done = true;
            } else if g.player.exhaust.is_empty() {
                self.base.is_done = true;
            } else if g.player.exhaust.len() == 1 {
                if g.cards[g.player.exhaust[0]].id == CardId::Exhume {
                    self.base.is_done = true;
                } else {
                    // :41-55 (unfadeOut, unhover, fadingOut: display)
                    let c = *g.player.exhaust.last().expect("one card");
                    self.to_hand(g, c);
                    self.base.is_done = true;
                }
            } else {
                // :58-62 stopGlowing, unhover, unfadeOut: display. :64-72 the Exhumes leave the
                // pile (an Iterator with remove, in pile order).
                let mut i = 0;
                while i < g.player.exhaust.len() {
                    let c = g.player.exhaust[i];
                    if g.cards[c].id == CardId::Exhume {
                        g.player.exhaust.remove(i);
                        self.exhumes.push(c);
                    } else {
                        i += 1;
                    }
                }
                if g.player.exhaust.is_empty() {
                    g.player.exhaust.extend_from_slice(&self.exhumes);
                    self.exhumes.clear();
                    self.base.is_done = true;
                } else {
                    // open(exhaustPile, 1, TEXT[0], false): canCancel
                    grid_select_screen::open(g, Pile::Exhaust, 1, false, false, true, false);
                    self.base.tick_duration();
                }
            }
        } else {
            if !g.ui.grid.selected.is_empty() {
                // :84-109, a for-each over selectedCards (its body changes the piles only)
                let mut i = 0;
                while i < g.ui.grid.selected.len() {
                    let c = g.ui.grid.selected[i];
                    i += 1;
                    self.to_hand(g, c);
                }
                g.ui.grid.selected.clear();
                card_group::refresh_hand_layout(g);
                g.player.exhaust.extend_from_slice(&self.exhumes);
                self.exhumes.clear();
                // the exhaust pile's unhover and target positions: display
            }
            self.base.tick_duration();
        }
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            cx.creature(Some(self.p)),
            Value::Bool(self.upgrade),
            cx.cards(&self.exhumes),
        ]
    }

    fn visit_cards(&self, _g: &Game, v: &mut dyn FnMut(CardRef)) {
        for &c in &self.exhumes {
            v(c);
        }
    }
}
