//! Java: com/megacrit/cardcrawl/actions/utility/UseCardAction.java   [CALLS(first)]
//!
//! `UseCardAction` declares its own public `target`, shadowing `AbstractGameAction.target`: the
//! constructor writes the subclass field (the monster), `setValues` the base one (the player).
//! Both are kept and dumped (the subclass one as the `f` field `target`).

use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::{add_to_bottom, add_to_top};
use crate::actions::utility::hand_check_action::HandCheckAction;
use crate::actions::utility::show_card_action::ShowCardAction;
use crate::actions::utility::show_card_and_poof_action::ShowCardAndPoofAction;
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::card_group::{self, Pile};
use crate::cards::{CardRef, abstract_card};
use crate::characters::abstract_player::has_relic;
use crate::cov;
use crate::coverage::Cov;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::{CardId, RelicId};
use crate::powers;
use crate::relics;
use crate::{rng, site};

/// `DUR` = 0.15F (:19).
const DUR: f32 = 0.15;

#[derive(Clone, Debug, PartialEq)]
pub struct UseCardAction {
    pub base: ActionBase,
    pub target_card: CardRef,
    /// The shadowing subclass field `target`.
    pub target: Option<Creature>,
    pub exhaust_card: bool,
    pub return_to_hand: bool,
    pub rebound_card: bool,
}

impl UseCardAction {
    /// `new UseCardAction(card, target)` (:21-74): the `onUseCard` hooks run here, on the action
    /// under construction (the powers' and relics' hooks may set `exhaustCard` or read `target`).
    pub fn new(g: &mut Game, card: CardRef, target: Option<Creature>) -> Self {
        // The field initialisers (:14-18: `target = null`, `reboundCard = false`), then :22-29.
        let mut a = UseCardAction {
            base: ActionBase::default(),
            target_card: card,
            target,
            exhaust_card: false,
            return_to_hand: false,
            rebound_card: false,
        };
        if g.cards[card].exhaust_on_use_once || g.cards[card].exhaust {
            a.exhaust_card = true;
        }
        a.base.set_values(Some(Creature::Player), None, 1);
        a.base.duration = DUR;
        let dont = g.cards[card].dont_trigger_on_use;
        let mut i = 0;
        while i < g.player.c.powers.len() {
            let cme_len = g.player.c.powers.len();
            let p = g.player.c.powers[i];
            if !dont {
                powers::on_use_card(g, p, card, &mut a);
            }
            i += 1;
            crate::cme_guard!(cme_len, g.player.c.powers.len(), i);
        }
        let mut i = 0;
        while i < g.player.relics.len() {
            let cme_len = g.player.relics.len();
            if !dont {
                relics::on_use_card(g, i, card, &mut a);
            }
            i += 1;
            crate::cme_guard!(cme_len, g.player.relics.len(), i);
        }
        for pile in [Pile::Hand, Pile::Discard, Pile::Draw] {
            let mut i = 0;
            while i < card_group::pile(g, pile).len() {
                let cme_len = card_group::pile(g, pile).len();
                let c = card_group::pile(g, pile)[i];
                if !dont {
                    abstract_card::trigger_on_card_played(g, c, card);
                }
                i += 1;
                crate::cme_guard!(cme_len, card_group::pile(g, pile).len(), i);
            }
        }
        let mut mi = 0;
        while let Some(m) = g.mons.ref_at(mi) {
            let cme_len = g.mons.list.len();
            mi += 1;
            let me = Creature::Monster(m);
            let mut i = 0;
            while i < g.core(me).powers.len() {
                let cme_len = g.core(me).powers.len();
                let p = g.core(me).powers[i];
                if !dont {
                    powers::on_use_card(g, p, card, &mut a);
                }
                i += 1;
                crate::cme_guard!(cme_len, g.core(me).powers.len(), i);
            }
            crate::cme_guard!(cme_len, g.mons.list.len(), mi);
        }
        a.base.action_type = Some(if a.exhaust_card {
            ActionType::Exhaust
        } else {
            ActionType::Use
        });
        a
    }
}

impl ActionClass for UseCardAction {
    const CLASS: &'static str = "actions.utility.UseCardAction";
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("targetCard", FieldType::Card),
        FieldDecl::new("target", FieldType::Creature),
        FieldDecl::new("exhaustCard", FieldType::Bool),
        FieldDecl::new("returnToHand", FieldType::Bool),
        FieldDecl::new("reboundCard", FieldType::Bool),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:80-154).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == DUR {
            let c = self.target_card;
            if g.cards[c].id == CardId::Slimed {
                cov!(g, Cov::SlimedPlayed);
            }
            let dont = g.cards[c].dont_trigger_on_use;
            let mut i = 0;
            while i < g.player.c.powers.len() {
                let cme_len = g.player.c.powers.len();
                let p = g.player.c.powers[i];
                if !dont {
                    powers::on_after_use_card(g, p, c, self);
                }
                i += 1;
                crate::cme_guard!(cme_len, g.player.c.powers.len(), i);
            }
            let mut mi = 0;
            while let Some(m) = g.mons.ref_at(mi) {
                let cme_len = g.mons.list.len();
                mi += 1;
                let me = Creature::Monster(m);
                let mut i = 0;
                while i < g.core(me).powers.len() {
                    let cme_len = g.core(me).powers.len();
                    let p = g.core(me).powers[i];
                    if !g.cards[c].dont_trigger_on_use {
                        powers::on_after_use_card(g, p, c, self);
                    }
                    i += 1;
                    crate::cme_guard!(cme_len, g.core(me).powers.len(), i);
                }
                crate::cme_guard!(cme_len, g.mons.list.len(), mi);
            }
            g.cards[c].free_to_play_once = false;
            g.cards[c].is_in_autoplay = false;
            if g.cards[c].purge_on_use {
                // :99-104: the card is shown and poofed; no pile receives it.
                add_to_top(g, Action::ShowCardAndPoof(ShowCardAndPoofAction::new(c)));
                self.base.is_done = true;
                g.player.card_in_use = None;
                return;
            }
            if g.cards[c].card_type() == CardType::Power {
                // :106-120: queue front afterwards: WaitAction(0.1F) (FAST_MODE), ShowCardAction.
                add_to_top(g, Action::ShowCard(ShowCardAction::new(c)));
                add_to_top(g, Action::cosmetic(CosmeticClass::Wait));
                card_group::empower(g, Pile::Hand, c);
                self.base.is_done = true;
                card_group::apply_powers_hand(g);
                // hand.glowCheck(): cosmetic
                g.player.card_in_use = None;
                return;
            }
            g.player.card_in_use = None;
            let mut spoon_proc = false;
            if self.exhaust_card
                && has_relic(g, RelicId::StrangeSpoon)
                && g.cards[c].card_type() != CardType::Power
            {
                spoon_proc = rng!(
                    g,
                    CardRandomRng.random_boolean(),
                    site!("UseCardAction#update")
                );
            }
            if self.exhaust_card && !spoon_proc {
                cov!(g, Cov::CardExhaustedOnUse);
                card_group::move_to_exhaust_pile(g, Pile::Hand, c);
                // checkForPactAchievement: not modelled
            } else {
                // spoonProc: getRelic("Strange Spoon").flash(): cosmetic
                // :136-141. No Ironclad content sets any of the three flags (the jar dump's
                // flags of every red, colorless, curse and status card; `reboundCard` only
                // ReboundPower), so an Ironclad always takes the discard pile.
                if self.rebound_card {
                    // ReboundPower (Defect): the top of the draw pile, public
                    // (`soul_group::on_to_deck` pushes the card as known).
                    card_group::move_to_deck(g, Pile::Hand, c, false);
                } else if g.cards[c].shuffle_back {
                    // `shuffleBackIntoDrawPile` (Tantrum): a random spot on `cardRandomRng`,
                    // hidden (`add_to_random_spot_draw` marks the position unknown).
                    card_group::move_to_deck(g, Pile::Hand, c, true);
                } else if g.cards[c].return_to_hand {
                    // `moveToHand(c)` then `onCardDrawOrDiscard()`: set only by deprecated
                    // Watcher cards and actions (FlickerReturnToHandAction, RetreatingHandAction:
                    // the census's unreached classes), so it has no live user and stays a stop.
                    crate::content_missing(g, "UseCardAction returnToHand");
                } else {
                    card_group::move_to_discard_pile(g, Pile::Hand, c);
                }
            }
            g.cards[c].exhaust_on_use_once = false;
            g.cards[c].dont_trigger_on_use = false;
            add_to_bottom(g, Action::HandCheck(HandCheckAction::new()));
        }
        self.base.tick_duration();
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            cx.card(self.target_card),
            cx.creature(self.target),
            Value::Bool(self.exhaust_card),
            Value::Bool(self.return_to_hand),
            Value::Bool(self.rebound_card),
        ]
    }

    fn visit_cards(&self, _g: &Game, v: &mut dyn FnMut(CardRef)) {
        v(self.target_card);
    }
}
