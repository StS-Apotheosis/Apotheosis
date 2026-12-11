//! Java: com/megacrit/cardcrawl/relics/CallingBell.java
//!
//! A boss relic whose `onEquip` shows Curse of the Bell on a confirmation grid (its confirm
//! obtains the curse); its `update()` poll then opens COMBAT_REWARD with three screenless relics
//! (common, uncommon, rare on `relicRng`) as soon as no screen is up, in whatever room it is
//! (DESIGN §4.9). The card reward that screen's setup draws is cleared unseen: its rarities are a
//! hidden draw of `crate::know`.

use crate::cards::abstract_card;
use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::generated::enums::RelicTier;
use crate::generated::ids::{CardId, RelicId};
use crate::relics::{RelicClass, RelicData};
use crate::rewards::reward_item::RewardItem;
use crate::screens::{combat_reward_screen, grid_select_screen};

/// `CallingBell`.
pub struct CallingBell;

/// The generated id the class registers under (`RelicId::CallingBell`).
pub const ID: RelicId = RelicId::CallingBell;

crate::java_fields! {
    /// J:relics/CallingBell.java:15
    pub struct Fields {
        cards_received: bool = "cardsReceived",
    }
}

// `new CallingBell()` (:17-19): `Relic::make_copy` builds the object from the jar dump; its field
// initialiser is `new_data` below.

impl RelicClass for CallingBell {
    /// Every override is ported (`onEquip`, `update`).
    const PORTED: bool = true;
    type Fields = Fields;

    /// The field initialiser: `cardsReceived = true` (:15).
    fn new_data() -> RelicData {
        RelicData::CallingBell(Fields {
            cards_received: true,
        })
    }

    /// `onEquip()` (:27-35): `cardsReceived = false`; `bellCurse = new CurseOfTheBell()` (a card
    /// object of its own, never shown: it only advances the object ids), `markCardAsSeen`
    /// (profile), a new group holding `bellCurse.makeCopy()` (`addToBottom` of one card), and the
    /// confirmation grid on it. The sound's `MathUtils.random` pitch is unseeded (display).
    fn on_equip(g: &mut Game, i: usize) {
        Self::f_mut(g, i).cards_received = false;
        let mut bell_curse = abstract_card::make_copy(CardId::CurseOfTheBell, &mut g.ids);
        let copy = abstract_card::make_copy_in(g, abstract_card::CardAt::Value(&mut bell_curse));
        let c = g.cards.push(copy);
        grid_select_screen::open_confirmation_grid(g, vec![c]);
        // CardCrawlGame.sound.playA("BELL", MathUtils.random(-0.2F, -0.3F)): display
    }

    /// `update()` (:38-56) after the base fly-in: `!cardsReceived && !isScreenUp` →
    /// `combatRewardScreen.open()` (its `setupItemReward` draws a card reward outside a
    /// TreasureRoom or RestRoom, which the next line drops), `rewards.clear()`, a RELIC item of
    /// `returnRandomScreenlessRelic` for COMMON, UNCOMMON and RARE in that order (`relicRng`),
    /// `positionRewards()`, the Proceed label (text), `cardsReceived = true`, `rewardPopOutTimer`
    /// (readiness). The click on the relic's own hitbox (a sound and a flash) is display. Not
    /// Java: the dropped card reward's rarities moved `cardBlizzRandomizer` unseen (the boss
    /// chest's room, `TreasureRoomBoss`, is no `TreasureRoom`; Neow's room after a boss swap),
    /// recorded as hidden (`crate::know`, `g.know.card_roll`).
    fn update(g: &mut Game, i: usize) {
        if !Self::f(g, i).cards_received && !g.ui.is_screen_up {
            let hidden = crate::know::begin_hidden_card_draw(g);
            combat_reward_screen::open(g);
            if g.error.is_some() {
                crate::know::end_hidden_card_draw(g, hidden, 0);
                return;
            }
            // Every card item goes (their rarities rolled one after the other, in one room).
            let unseen =
                g.ui.combat_reward
                    .rewards
                    .iter()
                    .filter(|it| it.ty == crate::rewards::reward_item::RewardType::Card)
                    .map(|it| it.cards.len())
                    .sum();
            g.ui.combat_reward.rewards.clear();
            crate::know::end_hidden_card_draw(g, hidden, unseen);
            for tier in [RelicTier::Common, RelicTier::Uncommon, RelicTier::Rare] {
                let r = abstract_dungeon::return_random_screenless_relic(g, tier);
                g.ui.combat_reward.rewards.push(RewardItem::relic(r));
            }
            combat_reward_screen::position_rewards(g);
            // overlayMenu.proceedButton.setLabel(DESCRIPTIONS[2]): text
            Self::f_mut(g, i).cards_received = true;
            // getCurrRoom().rewardPopOutTimer = 0.25F: readiness only
        }
        // hb.hovered && InputHelper.justClickedLeft: a sound and a flash (display)
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:22-24): text
    //   makeCopy (:59-61): the constructor (`new`)
}
