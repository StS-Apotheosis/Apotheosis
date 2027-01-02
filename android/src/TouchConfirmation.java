package communicationmod;

import basemod.ReflectionHacks;
import com.megacrit.cardcrawl.cards.AbstractCard;
import com.megacrit.cardcrawl.dungeons.AbstractDungeon;
import com.megacrit.cardcrawl.dungeons.AbstractDungeon.CurrentScreen;
import com.megacrit.cardcrawl.relics.AbstractRelic;
import com.megacrit.cardcrawl.screens.CardRewardScreen;
import com.megacrit.cardcrawl.screens.select.BossRelicSelectScreen;
import com.megacrit.cardcrawl.shop.ShopScreen;
import com.megacrit.cardcrawl.shop.StorePotion;
import com.megacrit.cardcrawl.shop.StoreRelic;
import com.megacrit.cardcrawl.ui.buttons.ConfirmButton;
import communicationmod.patches.AbstractRelicUpdatePatch;
import communicationmod.patches.CardRewardScreenPatch;
import communicationmod.patches.ShopScreenPatch;
import java.util.List;

/** One AI choice awaiting Amethyst's second tap. Never confirm a different selection. */
final class TouchConfirmation {
    private final CurrentScreen screen;
    private final Object target;
    private final int gold;
    private int frames = 12;
    private boolean sentConfirm;

    private TouchConfirmation(Object target) {
        this.target = target;
        screen = AbstractDungeon.screen;
        gold = AbstractDungeon.player.gold;
    }

    static TouchConfirmation afterChoice(String command) {
        switch (AbstractDungeon.screen) {
            case CARD_REWARD:
                if (CardRewardScreenPatch.doHover) {
                    return new TouchConfirmation(CardRewardScreenPatch.hoverCard);
                }
                break;
            case BOSS_REWARD:
                if (AbstractRelicUpdatePatch.doHover) {
                    return new TouchConfirmation(AbstractRelicUpdatePatch.hoverRelic);
                }
                break;
            case SHOP:
                // Use the exact index ordering and affordability filter of CommunicationMod.
                List<?> offers = ReflectionHacks.privateStaticMethod(ChoiceScreenUtils.class,
                        "getAvailableShopItems").invoke();
                int index;
                try {
                    index = Integer.parseInt(command.substring("choose ".length()).trim());
                } catch (NumberFormatException ignored) {
                    return null;
                }
                if (offers != null && index >= 0 && index < offers.size()) {
                    Object item = offers.get(index);
                    // Purge opens its own GRID and the agent confirms the card there.
                    if (item instanceof AbstractCard || item instanceof StoreRelic || item instanceof StorePotion) {
                        return new TouchConfirmation(item);
                    }
                }
                break;
            default:
                break;
        }
        return null;
    }

    private ConfirmButton selectedButton() {
        switch (screen) {
            case CARD_REWARD:
                CardRewardScreen rewards = AbstractDungeon.cardRewardScreen;
                AbstractCard reward = ReflectionHacks.getPrivate(rewards, CardRewardScreen.class, "touchCard");
                return target == reward && rewards.rewardGroup.contains(reward) ? rewards.confirmButton : null;
            case BOSS_REWARD:
                BossRelicSelectScreen boss = AbstractDungeon.bossRelicScreen;
                return target == boss.touchRelic && boss.relics.contains(target) && !boss.touchRelic.isObtained
                        ? boss.confirmButton : null;
            case SHOP:
                ShopScreen shop = AbstractDungeon.shopScreen;
                AbstractCard card = ReflectionHacks.getPrivate(shop, ShopScreen.class, "touchCard");
                if (shop.touchRelic != null) return target == shop.touchRelic ? shop.confirmButton : null;
                if (card != null) return target == card ? shop.confirmButton : null;
                return target == shop.touchPotion ? shop.confirmButton : null;
            default:
                return null;
        }
    }

    void cancel() {
        if (screen == CurrentScreen.CARD_REWARD) CardRewardScreenPatch.doHover = false;
        if (screen == CurrentScreen.BOSS_REWARD) AbstractRelicUpdatePatch.doHover = false;
        if (screen == CurrentScreen.SHOP) ShopScreenPatch.doHover = false;
    }

    boolean waitingForCard() {
        return screen == CurrentScreen.CARD_REWARD && AbstractDungeon.screen == screen
                && AbstractDungeon.isScreenUp && AbstractDungeon.cardRewardScreen.rewardGroup.contains(target);
    }

    boolean finished() {
        if (AbstractDungeon.screen != screen || AbstractDungeon.player == null ||
                (screen == CurrentScreen.CARD_REWARD && !waitingForCard()) ||
                (screen == CurrentScreen.SHOP && AbstractDungeon.player.gold != gold) ||
                (target instanceof AbstractRelic && ((AbstractRelic) target).isObtained)) {
            cancel();
            return true;
        }
        // Amethyst switches touch mode inside game methods, so observe the selected object.
        ConfirmButton button = selectedButton();
        if (!sentConfirm && button != null && !button.isDisabled) {
            cancel();
            button.hb.clicked = true;
            System.out.println("[Apotheosis] Confirm " + screen + " " + target.getClass().getSimpleName());
            if (screen != CurrentScreen.CARD_REWARD) return true;
            // The game consumes the second tap in the next update. The offer is still visible
            // this frame and cannot acknowledge the choice or start a second decision.
            sentConfirm = true;
            frames = 12;
            return false;
        }
        if (--frames > 0) return false;
        cancel();
        System.err.println("[Apotheosis] Selection unavailable on " + screen + ", refresh");
        GameStateListener.setTimeout(1);
        return true;
    }
}
