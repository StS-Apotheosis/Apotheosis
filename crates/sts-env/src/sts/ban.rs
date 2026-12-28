//! Banned cards ([`StsConfig::banned_cards`], the user's `./play --ban`, 2026-12-28; empty by
//! default: the env of before, bit for bit; no schema change): cards the agent does not pick,
//! upgrade into or play. Each entry names a card and the versions it bans: the un-upgraded one, the
//! upgraded one (upgraded any number of times) or both.
//!
//! **A mask convention** like the reopens ([`super::reopen`]): [`Bans::find`] names the flat
//! actions of the current decision that a ban forbids, and `StsGame::refresh_legal` takes them out
//! of the mask before it reads the playability flags from it, so the observation (`playable_now`,
//! `selectable`, `options.enabled`, `act_deck`) agrees with the mask. The engine's legal set is
//! untouched. What it forbids, by decision:
//! - **COMBAT_TURN:** PLAY of a banned hand card. Havoc, Mayhem, Distilled Chaos and the like play
//!   cards past the mask, and may play a banned one (the user: "which we cannot control").
//! - **HAND_SELECT, GRID_SELECT, CARD_CHOICE** (inside a fight), by what the picks are for: a card
//!   to have or to copy (the choice of new cards; Dual Wield; Exhume and the other fetches;
//!   Omniscience's play) that is banned; a card to upgrade (Armaments) whose upgraded version is.
//!   Picks that exhaust, discard, retain or put a card back are free.
//! - **CARD_REWARD, the SHOP screen, DECK_SELECT:** a pick that would put a banned version into the
//!   master deck, by the version the deck gets ([`sts_engine::deck_effect`]: the eggs upgrade what
//!   they obtain, Omamori wards off a curse): a card reward (Neow's, Orrery's), a shop card, The
//!   Library's grid, an upgrade, a copy (Dolly's Mirror, the Duplicator). Removing and transforming
//!   are free; what an effect adds or upgrades at random is not a pick.
//! - **CAMPFIRE and NEOW:** Smith, and Neow's "upgrade a card", when every card the grid would show
//!   upgrades into a banned version: neither grid has a way back.
//! - **EVENT** ([`button`]): a button that hands over a banned card by name (Council of Ghosts'
//!   Apparitions), one that opens an upgrade grid of banned upgrades alone (as Smith), and Back to
//!   Basics' "Simplicity" when it would make a banned version of a starter Strike or Defend.
//!
//! **Never stranded:** where nothing but potion verbs would stay, the mask is the one without the
//! ban (three banned cards from an attack potion).
//!
//! **Not covered:** Match and Keep (`StsConfig::match_game_auto` flips by position, and can win a
//! banned card); what upgrades many cards at once whatever they are (Mind Bloom's "I am Awake",
//! Armaments+, Apotheosis, Blessing of the Forge); and an upgrade grid of banned upgrades alone that
//! a human opened under the advisor (the guard then lets one through).
//!
//! **Held** ([`StsConfig::banned_cards_hold`], off; the bridge's alone, as
//! `EnvConfig::play_caps_hold`): the mask stays the game's and `StsGame::banned_actions` names the
//! actions, while the observation's flags read as under the ban (a banned Alchemize alone moves the
//! mask itself: no discard waits for its potion, `StsConfig::discard_only_for_waiting_potion`). A ban that leaves END_TURN alone
//! would otherwise end the turn as an auto step, which the bridge sends to the real game: it would
//! cut off a human who plays with the advisor. The bridge takes the actions out of the network's
//! mask itself.
//!
//! It reads public state alone (the hand, the offers, the deck and the relics).

use super::act_deck::ActDeckScratch;
use super::encode::CardRow;
use super::mask::Rows;
use super::view::{
    OPTION_KIND_CAMPFIRE, OPTION_KIND_EVENT, OPTION_KIND_NEOW, PublicView, campfire_option_code,
    neow_type_code,
};
use crate::layout::{
    ACTION_COUNT, CARD_ROWS, CHOOSE_OPTION_BASE, IS_POTION_VERB, MAX_HAND, OPTION_ROWS, PLAY_BASE,
    SELECT_CARD_BASE, TARGETS_PER_SOURCE,
};
use crate::schema::{Loc, SelectPurpose, cc};
use sts_engine::Game;
use sts_engine::deck_effect::{Change, DeckCtx, Effect, Pick, upgradable};
use sts_engine::events::OptionRow;
use sts_engine::generated::enums::{CardTags, NeowRewardType};
use sts_engine::generated::ids::{CardId, EventId};
use sts_engine::settle::DecisionKind as EngineKind;
use sts_engine::ui::campfire::CampfireOptionKind;

/// One entry of [`super::StsConfig::banned_cards`]: a card and which of its versions are banned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BannedCard {
    pub id: CardId,
    /// The un-upgraded card.
    pub base: bool,
    /// The upgraded card, however often (Searing Blow).
    pub upgraded: bool,
}

impl BannedCard {
    /// Parses an entry of `sts.banned_cards`: a card's Java id (`"Feel No Pain"`: both versions),
    /// the upgraded version alone with a trailing `+` (`"Rampage+"`), the un-upgraded one alone
    /// with a trailing `-` (`"Second Wind-"`). (No Java id ends with either.)
    pub fn parse(name: &str) -> Result<BannedCard, String> {
        let (id, base, upgraded) = if let Some(id) = name.strip_suffix('+') {
            (id, false, true)
        } else if let Some(id) = name.strip_suffix('-') {
            (id, true, false)
        } else {
            (name, true, true)
        };
        Ok(BannedCard {
            id: CardId::from_java_id(id).ok_or_else(|| format!("unknown card {id:?}"))?,
            base,
            upgraded,
        })
    }
}

/// What an event's button does to the deck by the agent's own choice ([`button`]).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Button {
    /// Hands over this card.
    Gives(CardId),
    /// Opens a grid to upgrade one card, with no way back.
    UpgradesOne,
    /// Upgrades every starter Strike and Defend.
    UpgradesStarters,
}

/// The event buttons the ban reads, by the event, the button's label (the index into its OPTIONS;
/// `events::OptionRow::label`) and its second number. A card by name: J:events/city/
/// Ghosts.java:37-39 (accept; its text at A15+ is 3), Vampires.java:41-44 (accept, or the Blood
/// Vial for it), Nest.java:44 (join), DrugDealer.java:32 (J.A.X.), J:events/beyond/
/// WindingHalls.java:66 (embrace the madness), J:events/shrines/NoteForYourself.java:38 (take the
/// card). An upgrade: UpgradeShrine.java:27, AccursedBlacksmith.java:33, J:events/exordium/
/// LivingWall.java:32 (grow), Designer.java:172 (the adjustment that upgrades one card; :179, the
/// other form, names the two it upgrades at random), J:events/city/BackToBasics.java:32
/// (simplicity). The curses events hand over are prices, not picks: banning one changes nothing.
fn button(event: EventId, label: i32, second: i32) -> Option<Button> {
    Some(match (event, label) {
        (EventId::Ghosts, 0 | 3) => Button::Gives(CardId::Ghostly),
        (EventId::Vampires, 0 | 3) => Button::Gives(CardId::Bite),
        (EventId::Nest, 0) => Button::Gives(CardId::RitualDagger),
        (EventId::DrugDealer, 0) => Button::Gives(CardId::JAX),
        (EventId::WindingHalls, 1) => Button::Gives(CardId::Madness),
        // (The pinned profile's note: `note_for_yourself::NOTE_CARD`.)
        (EventId::NoteForYourself, 1) => Button::Gives(CardId::IronWave),
        (EventId::UpgradeShrine | EventId::AccursedBlacksmith, 0) => Button::UpgradesOne,
        (EventId::LivingWall, 2) => Button::UpgradesOne,
        (EventId::Designer, 1) if second == 0 => Button::UpgradesOne,
        (EventId::BackToBasics, 1) => Button::UpgradesStarters,
        _ => return None,
    })
}

/// What a pick inside a fight makes of the card picked.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Use {
    /// The card as it is, to have, to copy or to play.
    AsIs,
    /// The card upgraded.
    Upgraded,
    /// Neither: any card may be picked.
    Free,
}

fn use_of(purpose: SelectPurpose) -> Use {
    match purpose {
        SelectPurpose::Choose
        | SelectPurpose::ToHand
        | SelectPurpose::Duplicate
        | SelectPurpose::Play => Use::AsIs,
        SelectPurpose::Upgrade => Use::Upgraded,
        _ => Use::Free,
    }
}

/// The config's bans as a table, and the current decision's banned actions.
#[derive(Clone, Debug)]
pub struct Bans {
    /// Per card id: bit 0 the un-upgraded version, bit 1 the upgraded one.
    cards: Vec<u8>,
    /// The banned legal actions of the decision last read ([`Self::find`]).
    actions: [bool; ACTION_COUNT],
    any: bool,
    deck: ActDeckScratch,
    options: Vec<OptionRow>,
}

impl Bans {
    /// The table of `list` (a card named twice: the versions of both entries), `None` for an empty
    /// one.
    pub fn new(list: &[BannedCard]) -> Option<Box<Bans>> {
        if list.is_empty() {
            return None;
        }
        let mut cards = vec![0u8; CardId::ALL.len()];
        for b in list {
            cards[b.id.index()] |= b.base as u8 | (b.upgraded as u8) << 1;
        }
        Some(Box::new(Bans {
            cards,
            actions: [false; ACTION_COUNT],
            any: false,
            deck: ActDeckScratch::new(),
            options: Vec::with_capacity(OPTION_ROWS),
        }))
    }

    /// Whether the card upgraded `upgrades` times is banned.
    pub fn holds(&self, id: CardId, upgrades: i32) -> bool {
        self.cards[id.index()] & (1 << (upgrades > 0) as u8) != 0
    }

    /// The banned legal actions of the decision last read.
    pub fn actions(&self) -> &[bool; ACTION_COUNT] {
        &self.actions
    }

    /// Whether [`Self::actions`] holds any.
    pub fn any(&self) -> bool {
        self.any
    }

    /// Finds the actions of `mask` (the current decision's, its rows `rows`, the grid's sorted keys
    /// `keys`) that the ban forbids; none where nothing but potion verbs would stay (module docs).
    pub fn find(&mut self, g: &Game, rows: &Rows, keys: &[(CardRow, u32)], mask: &[u8]) {
        self.actions = [false; ACTION_COUNT];
        self.any = false;
        let Some(kind) = rows.kind else { return };
        self.mark(&PublicView::new(g), kind, rows, keys);
        let mut stays = false;
        for (a, banned) in self.actions.iter_mut().enumerate() {
            *banned &= mask[a] != 0;
            self.any |= *banned;
            stays |= mask[a] != 0 && !*banned && !IS_POTION_VERB[a];
        }
        if self.any && !stays {
            self.actions = [false; ACTION_COUNT];
            self.any = false;
        }
    }

    /// Marks every action of the decision that would play, take or make a banned version, legal or
    /// not.
    fn mark(&mut self, v: &PublicView<'_>, kind: EngineKind, rows: &Rows, keys: &[(CardRow, u32)]) {
        const SELECT: usize = SELECT_CARD_BASE as usize;
        const OPTION: usize = CHOOSE_OPTION_BASE as usize;
        // A grid row's card: its group's key.
        let grid = |row: usize| {
            let i = rows.grid_pick(row)?;
            let k = &keys.iter().find(|k| k.1 as usize == i)?.0;
            let id = usize::try_from(k.a[cc::CARD_ID] - 1).ok()?;
            Some((CardId::from_index(id)?, k.a[cc::UPGRADES] as i32))
        };
        match kind {
            EngineKind::CombatTurn => {
                for (h, c) in v.hand().take(MAX_HAND).enumerate() {
                    if self.holds(c.id, c.upgrades) {
                        let base = PLAY_BASE as usize + h * TARGETS_PER_SOURCE;
                        self.actions[base..base + TARGETS_PER_SOURCE].fill(true);
                    }
                }
            }
            EngineKind::HandSelect | EngineKind::GridSelect | EngineKind::CardChoice => {
                let Some(s) = v.select() else { return };
                let up = match (kind, use_of(s.purpose)) {
                    // (The choice of new cards, whatever opened it.)
                    (EngineKind::CardChoice, _) | (_, Use::AsIs) => 0,
                    (_, Use::Upgraded) => 1,
                    (_, Use::Free) => return,
                };
                match kind {
                    EngineKind::HandSelect => {
                        for (h, c) in v.hand().take(MAX_HAND).enumerate() {
                            self.actions[SELECT + h] = self.holds(c.id, c.upgrades + up);
                        }
                    }
                    EngineKind::CardChoice => {
                        for (i, c) in v.choices().take(CARD_ROWS - MAX_HAND).enumerate() {
                            self.actions[SELECT + MAX_HAND + i] = self.holds(c.id, c.upgrades);
                        }
                    }
                    _ => {
                        for r in MAX_HAND..CARD_ROWS {
                            self.actions[SELECT + r] =
                                grid(r).is_some_and(|(id, u)| self.holds(id, u + up));
                        }
                    }
                }
            }
            EngineKind::CardReward => {
                self.with_deck(v, |b, ctx| {
                    for (i, c) in v.choices().take(CARD_ROWS - MAX_HAND).enumerate() {
                        b.actions[SELECT + MAX_HAND + i] =
                            b.makes(ctx, |e| e.obtain(c.id, c.upgrades));
                    }
                });
            }
            EngineKind::Shop => self.with_deck(v, |b, ctx| {
                v.for_each_shop_card(|c, slot, _| {
                    if slot < CARD_ROWS - MAX_HAND {
                        b.actions[SELECT + MAX_HAND + slot] =
                            b.makes(ctx, |e| e.obtain(c.id, c.upgrades));
                    }
                });
            }),
            EngineKind::DeckSelect => {
                let Some(s) = v.select() else { return };
                let offer = v.grid().is_some_and(|g| g.source() == Loc::OfferGrid);
                let duplicator = v.event_id() == EventId::Duplicator.index() as i32 + 1;
                let pick = match s.purpose {
                    SelectPurpose::Upgrade => Some(Pick::Upgrade),
                    SelectPurpose::Duplicate => Some(Pick::Duplicate),
                    // The Library's new cards (no pick of the deck's), the Duplicator's copy; the
                    // other plain grids transform or give a card away.
                    SelectPurpose::Choose if offer => None,
                    SelectPurpose::Choose if duplicator => Some(Pick::Duplicate),
                    _ => return,
                };
                self.with_deck(v, |b, ctx| {
                    for r in MAX_HAND..CARD_ROWS {
                        b.actions[SELECT + r] = grid(r).is_some_and(|(id, u)| {
                            b.makes(ctx, |e| match pick {
                                Some(p) => e.pick(p, id, u),
                                None => e.obtain(id, u),
                            })
                        });
                    }
                });
            }
            EngineKind::Campfire | EngineKind::Neow | EngineKind::Event => {
                let mut options = std::mem::take(&mut self.options);
                let all = self.upgrades_all_banned(v);
                self.with_deck(v, |b, ctx| {
                    let mut i = 0;
                    v.for_each_option(kind, &mut options, |o| {
                        let banned = match o.kind {
                            OPTION_KIND_CAMPFIRE => {
                                all && o.content_id
                                    == campfire_option_code(CampfireOptionKind::Smith)
                            }
                            OPTION_KIND_NEOW => {
                                all && o.content_id == neow_type_code(NeowRewardType::UpgradeCard)
                            }
                            OPTION_KIND_EVENT => usize::try_from(o.content_id - 1)
                                .ok()
                                .and_then(EventId::from_index)
                                .and_then(|e| button(e, o.p[0], o.p[2]))
                                .is_some_and(|x| match x {
                                    Button::Gives(c) => b.makes(ctx, |e| e.obtain(c, 0)),
                                    Button::UpgradesOne => all,
                                    Button::UpgradesStarters => ctx.deck.iter().any(|d| {
                                        let base = &d.id.def().base;
                                        (base.has_tag(CardTags::StarterStrike)
                                            || base.has_tag(CardTags::StarterDefend))
                                            && upgradable(d)
                                            && b.holds(d.id, d.upgrades + 1)
                                    }),
                                }),
                            _ => false,
                        };
                        if i < OPTION_ROWS {
                            b.actions[OPTION + i] = banned;
                        }
                        i += 1;
                    });
                });
                self.options = options;
            }
            EngineKind::Terminal
            | EngineKind::Map
            | EngineKind::MatchGame
            | EngineKind::CombatReward
            | EngineKind::BossRelic
            | EngineKind::Chest => {}
        }
    }

    /// `f` with the public deck state the deck effects read.
    fn with_deck(&mut self, v: &PublicView<'_>, f: impl FnOnce(&mut Bans, &DeckCtx<'_>)) {
        let mut s = std::mem::take(&mut self.deck);
        f(self, &s.read(v));
        self.deck = s;
    }

    /// Whether the action `act` describes puts a banned version into the master deck.
    fn makes<'a>(&self, ctx: &'a DeckCtx<'a>, act: impl FnOnce(&mut Effect<'a>)) -> bool {
        let mut e = Effect::new(ctx);
        act(&mut e);
        e.atoms().iter().any(|a| {
            matches!(
                a.change,
                Change::AddCard | Change::UpgradeCard | Change::DuplicateCard
            ) && a.card.is_some_and(|(id, u)| self.holds(id, u))
        })
    }

    /// Whether the deck has a card to upgrade and every one upgrades into a banned version.
    fn upgrades_all_banned(&mut self, v: &PublicView<'_>) -> bool {
        let mut s = std::mem::take(&mut self.deck);
        let mut left = s.read(v).deck.iter().filter(|d| upgradable(d)).peekable();
        let all = left.peek().is_some() && left.all(|d| self.holds(d.id, d.upgrades + 1));
        self.deck = s;
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_parse_and_hold_their_versions() {
        let b = |s: &str| BannedCard::parse(s).unwrap();
        let bans = Bans::new(&[
            b("Feel No Pain"),
            b("Rampage+"),
            b("Second Wind-"),
            b("Searing Blow+"),
        ])
        .unwrap();
        for (id, base, upgraded) in [
            (CardId::FeelNoPain, true, true),
            (CardId::Rampage, false, true),
            (CardId::SecondWind, true, false),
            (CardId::SearingBlow, false, true),
            (CardId::Bash, false, false),
        ] {
            assert_eq!(
                (bans.holds(id, 0), bans.holds(id, 1), bans.holds(id, 7)),
                (base, upgraded, upgraded),
                "{id:?}"
            );
        }
        // The two halves named apart are the whole.
        assert!(BannedCard::parse("Not A Card").is_err());
        assert!(BannedCard::parse("").is_err());
        let both = Bans::new(&[b("Bash+"), b("Bash-")]).unwrap();
        assert!(both.holds(CardId::Bash, 0) && both.holds(CardId::Bash, 1));
        assert!(Bans::new(&[]).is_none());
        // No Java id ends with a suffix, so an entry reads one way.
        for id in CardId::ALL {
            assert!(!id.java_id().ends_with(['+', '-']), "{}", id.java_id());
        }
    }
}
