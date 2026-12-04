//! Java: com/megacrit/cardcrawl/actions/unique/ApplyStasisAction.java   [CALLS(multi)]
//!
//! Bronze Orb's Stasis (M5, track MCB; registered with M5's scaffold pass, S0). Every call
//! re-checks "draw and discard both empty" (:26); the first call
//! takes a card on `cardRandomRng` (rare, then uncommon, then common, then any: :29-57) from the
//! draw pile, or from the discard pile when the draw pile is empty, into limbo (:58); the last call
//! queues `ApplyPowerAction(owner, owner, new StasisPower(owner, card))` and `ShowCardAction(card)`
//! on top (:70-74). So a take that empties both piles applies nothing and leaves the card in
//! limbo (the census's B item, docs/research/2026-09-27-time-model-decision.json). Core code may
//! not name the power class (the leaf-reference lint), so the Bronze Orb passes StasisPower's
//! constructor ([`PowerCardCtor`]).

use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::utility::show_card_action::ShowCardAction;
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::CardRef;
use crate::cards::card_group::{self, Pile};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::CardRarity;
use crate::generated::ui_consts::ACTION_DUR_LONG;
use crate::powers::PowerCardCtor;
use crate::{rng, site};

#[derive(Clone, Debug, PartialEq)]
pub struct ApplyStasisAction {
    pub base: ActionBase,
    /// `owner` (:13).
    pub owner: Creature,
    /// `startingDuration` (:14).
    pub starting_duration: f32,
    /// `card` (:15): null until the first call takes one.
    pub card: Option<CardRef>,
    /// Not Java state: `new StasisPower(owner, card)` (:72), from the Bronze Orb's class.
    pub stasis: PowerCardCtor,
}

impl ApplyStasisAction {
    /// `new ApplyStasisAction(owner)` (:17-22): WAIT, `duration` and `startingDuration`
    /// `ACTION_DUR_LONG`; `setValues` is never called.
    pub fn new(owner: Creature, stasis: PowerCardCtor) -> Self {
        let base = ActionBase {
            action_type: Some(ActionType::Wait),
            duration: ACTION_DUR_LONG,
            ..ActionBase::default()
        };
        ApplyStasisAction {
            base,
            owner,
            starting_duration: ACTION_DUR_LONG,
            card: None,
            stasis,
        }
    }
}

/// The pile's first non-null pick of `getRandomCard(cardRandomRng, RARE)`, `(…, UNCOMMON)`,
/// `(…, COMMON)` and `getRandomCard(cardRandomRng)` (:31-37, :44-50); the pile is not empty.
fn get_random_card(g: &mut Game, pile: Pile) -> CardRef {
    for rarity in [CardRarity::Rare, CardRarity::Uncommon, CardRarity::Common] {
        if let Some(c) = get_random_card_of_rarity(g, pile, rarity) {
            return c;
        }
    }
    // getRandomCard(rng) (J:cards/CardGroup.java:553-555): no sort.
    let n = card_group::pile(g, pile).len() as i32;
    let k = rng!(
        g,
        CardRandomRng.random(n - 1),
        site!("CardGroup#getRandomCard")
    );
    card_group::pile(g, pile)[k as usize]
}

/// `getRandomCard(rng, rarity)` (J:cards/CardGroup.java:579-595): the pile's cards of `rarity`
/// (the class's constant rarity) in `Collections.sort` order (stable, by `cardID`: the generated
/// `sort_rank`; equal ids keep their pile order), then `rng.random(size - 1)`; `None` (the
/// "No cards left" log line) with no draw when there is none. Counted, not sorted: no
/// allocation.
fn get_random_card_of_rarity(g: &mut Game, pile: Pile, rarity: CardRarity) -> Option<CardRef> {
    let of_rarity = |g: &Game, c: CardRef| g.cards[c].id.def().rarity == rarity;
    let n = card_group::pile(g, pile)
        .iter()
        .filter(|&&c| of_rarity(g, c))
        .count() as i32;
    if n == 0 {
        return None;
    }
    let k = rng!(
        g,
        CardRandomRng.random(n - 1),
        site!("CardGroup#getRandomCard")
    ) as usize;
    let cards = card_group::pile(g, pile);
    let rank = |c: CardRef| g.cards[c].id.def().sort_rank;
    cards
        .iter()
        .enumerate()
        .filter(|&(_, &c)| of_rarity(g, c))
        .find(|&(i, &c)| {
            let before = cards
                .iter()
                .enumerate()
                .filter(|&(j, &o)| {
                    of_rarity(g, o) && (rank(o) < rank(c) || (rank(o) == rank(c) && j < i))
                })
                .count();
            before == k
        })
        .map(|(_, &c)| c)
}

impl ActionClass for ApplyStasisAction {
    const CLASS: &'static str = "actions.unique.ApplyStasisAction";
    const CALLS: Calls = Calls::Multi;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("owner", FieldType::Creature),
        FieldDecl::new("startingDuration", FieldType::Float),
        FieldDecl::new("card", FieldType::Card),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:25-76), literally: every call returns done while the draw and discard piles
    /// are both empty (:26), so a card taken as the last one of the two stays in limbo and no
    /// StasisPower is applied. The first call (`duration == startingDuration`) takes the card:
    /// from the discard pile when the draw pile is empty, else from the draw pile, by rarity
    /// (RARE, then UNCOMMON, then COMMON, then any card: [`get_random_card`]), out of its pile
    /// (`removeCard`) and into limbo at index 0 (`addToBottom`, J:cards/CardGroup.java:508-510).
    /// Its angle, draw scale, target position, `lighten`, `unfadeOut`, `unhover`, `untip` and
    /// `stopGlowing` are display. Every call ticks; the call that finishes with a card queues,
    /// at the top, the ApplyPowerAction (the three-argument form: stack amount = the power's
    /// -1), then ShowCardAction above it.
    fn update(&mut self, g: &mut Game) {
        if g.player.draw.is_empty() && g.player.discard.is_empty() {
            self.base.is_done = true;
        } else {
            if self.base.duration == self.starting_duration {
                let c = if g.player.draw.is_empty() {
                    let c = get_random_card(g, Pile::Discard);
                    card_group::remove_card(&mut g.player.discard, c);
                    c
                } else {
                    let c = get_random_card(g, Pile::Draw);
                    g.know.draw.remove(c); // not Java: crate::know
                    card_group::remove_card(&mut g.player.draw, c);
                    c
                };
                g.player.limbo.insert(0, c);
                self.card = Some(c);
            }
            self.base.tick_duration();
            if self.base.is_done
                && let Some(c) = self.card
            {
                let p = self.stasis.call(self.owner, c);
                let stack = p.amount;
                let a = ApplyPowerAction::new(g, Some(self.owner), Some(self.owner), p, stack);
                add_to_top(g, Action::ApplyPower(a));
                add_to_top(g, Action::ShowCard(ShowCardAction::new(c)));
            }
        }
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            cx.creature(Some(self.owner)),
            Value::f32(self.starting_duration),
            cx.card_opt(self.card),
        ]
    }

    fn visit_cards(&self, _g: &Game, v: &mut dyn FnMut(CardRef)) {
        if let Some(c) = self.card {
            v(c);
        }
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/unique/ApplyStasisAction.java; J:cards/CardGroup.java:553-595): the
    //! per-call re-check, the rarity order and the stable sort of the pick, limbo index 0, and
    //! what the finishing call queues. The Bronze Orb's fights pin the numbers in lockstep and
    //! the jar fixtures (`tests/fixtures/mcb/`).

    use super::*;
    use crate::cards::abstract_card;
    use crate::generated::ids::{CardId, EncounterId, PowerId};
    use crate::powers::Power;
    use crate::rng::Stream;
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// A stand-in for StasisPower's constructor (core code may not name the class).
    fn stasis(owner: Creature, _card: CardRef) -> Power {
        Power::base(PowerId::Stasis, owner)
    }

    fn card(g: &mut Game, id: CardId) -> CardRef {
        let c = abstract_card::make_copy(id, &mut g.ids);
        g.cards.push(c)
    }

    /// A Cultist fight at its first decision whose draw and discard piles are new cards of the
    /// given ids (index 0 first), and the action, owned by the Cultist.
    fn game(seed: i64, draw: &[CardId], discard: &[CardId]) -> (Game, ApplyStasisAction) {
        let spec = CombatSpec::ironclad_starter(seed, EncounterId::Cultist);
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        g.player.draw.clear();
        for &id in draw {
            let c = card(&mut g, id);
            g.player.draw.push(c);
        }
        g.know.draw.reset(g.player.draw.len());
        g.player.discard.clear();
        for &id in discard {
            let c = card(&mut g, id);
            g.player.discard.push(c);
        }
        g.am.actions.clear();
        let owner = Creature::Monster(g.mons.list[0].r);
        (g, ApplyStasisAction::new(owner, PowerCardCtor(stasis)))
    }

    fn counter(g: &Game) -> i32 {
        g.rng.get(Stream::CardRandomRng).counter
    }

    /// :26: both piles empty, done on the first call with nothing taken, drawn or queued.
    #[test]
    fn empty_piles_finish_at_once() {
        let (mut g, mut a) = game(3, &[], &[]);
        let (n, limbo) = (counter(&g), g.player.limbo.clone());
        a.update(&mut g);
        assert!(a.base.is_done && a.card.is_none());
        assert_eq!((counter(&g), &g.player.limbo), (n, &limbo));
        assert!(g.am.actions.is_empty());
    }

    /// :26-58 then :26 again: the last card of draw plus discard (here the discard pile's, the
    /// draw pile being empty) goes to limbo; the second call finds both piles empty and ends
    /// the action without a StasisPower, the card left in limbo.
    #[test]
    fn the_last_card_stays_in_limbo() {
        let (mut g, mut a) = game(3, &[], &[CardId::StrikeR]);
        let c = g.player.discard[0];
        a.update(&mut g);
        assert_eq!(a.card, Some(c));
        assert!(!a.base.is_done && g.player.discard.is_empty());
        assert_eq!(g.player.limbo, vec![c]);
        a.update(&mut g);
        assert!(a.base.is_done);
        assert!(g.am.actions.is_empty());
        assert_eq!(g.player.limbo, vec![c]);
    }

    /// :44-58, :70-74: the draw pile's only RARE card is taken (one `cardRandomRng` draw, for
    /// the one-card list) and goes to limbo index 0, ahead of a card already there; the
    /// action runs to the end of ACTION_DUR_LONG and queues ShowCardAction above the
    /// ApplyPowerAction of the power (owner as target and source, stack amount -1).
    #[test]
    fn takes_the_rarest_and_queues_show_card_then_the_power() {
        let draw = [
            CardId::StrikeR,
            CardId::Anger,
            CardId::Bludgeon,
            CardId::Inflame,
        ];
        let (mut g, mut a) = game(3, &draw, &[CardId::Wound]);
        let rare = g.player.draw[2];
        let held = card(&mut g, CardId::DefendR);
        g.player.limbo.push(held);
        let n = counter(&g);
        a.update(&mut g);
        assert_eq!((a.card, counter(&g)), (Some(rare), n + 1));
        assert_eq!(g.player.limbo, vec![rare, held]);
        assert_eq!(g.player.draw.len(), 3);
        assert!(!g.player.draw.contains(&rare));
        let mut calls = 1;
        while !a.base.is_done {
            a.update(&mut g);
            calls += 1;
        }
        // tickDuration (J:actions/AbstractGameAction.java:67-72) from ACTION_DUR_LONG at TICK.
        let (mut d, mut want) = (ACTION_DUR_LONG, 0);
        while d >= 0.0 {
            d -= crate::actions::TICK;
            want += 1;
        }
        assert_eq!(calls, want);
        assert_eq!(g.am.actions.len(), 2);
        match (&g.am.actions[0], &g.am.actions[1]) {
            (Action::ShowCard(s), Action::ApplyPower(p)) => {
                assert_eq!(s.card, rare);
                assert_eq!(
                    (p.base.target, p.base.source),
                    (Some(a.owner), Some(a.owner))
                );
                assert_eq!(p.base.amount, -1);
                assert_eq!(g.powers[p.power_to_apply].id, PowerId::Stasis);
            }
            other => panic!("{other:?}"),
        }
    }

    /// :31-37 and CardGroup.java:579-595: with an empty draw pile the discard pile is used;
    /// with no RARE or UNCOMMON there the COMMON cards are sorted by `cardID`, stably (two
    /// Angers keep their pile order), and `cardRandomRng.random(size - 1)` picks among them.
    #[test]
    fn the_pick_is_stable_sorted_by_card_id() {
        use CardId::*;
        let discard = [Clothesline, Anger, StrikeR, Anger, Cleave];
        for seed in 0..12 {
            let (mut g, mut a) = game(seed, &[], &discard);
            let d = g.player.discard.clone();
            // Anger (1), Anger (3), Cleave (4), Clothesline (0); Strike is BASIC.
            let sorted = [d[1], d[3], d[4], d[0]];
            let mut r = *g.rng.get(Stream::CardRandomRng);
            let k = r.random(3) as usize;
            a.update(&mut g);
            assert_eq!(a.card, Some(sorted[k]), "seed {seed}");
            assert_eq!(g.player.limbo[0], sorted[k]);
            assert_eq!(g.player.discard.len(), 4);
        }
    }

    /// :50 and CardGroup.java:553-555: a pile with no RARE, UNCOMMON or COMMON card (the BASIC
    /// starter cards) draws once over the whole pile, unsorted (the three rarity lists draw
    /// nothing).
    #[test]
    fn no_rarity_left_picks_from_the_whole_pile() {
        let draw = [CardId::DefendR, CardId::Bash, CardId::StrikeR];
        let (mut g, mut a) = game(5, &draw, &[]);
        let d = g.player.draw.clone();
        let mut r = *g.rng.get(Stream::CardRandomRng);
        let k = r.random(2) as usize;
        let n = counter(&g);
        a.update(&mut g);
        assert_eq!((a.card, counter(&g)), (Some(d[k]), n + 1));
    }
}
