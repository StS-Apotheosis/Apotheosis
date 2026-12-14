package selfsts.bridge;

import com.evacipated.cardcrawl.modthespire.lib.SpirePatch;
import com.evacipated.cardcrawl.modthespire.lib.SpirePrefixPatch;
import com.evacipated.cardcrawl.modthespire.lib.SpireReturn;
import com.megacrit.cardcrawl.dungeons.AbstractDungeon;
import com.megacrit.cardcrawl.rooms.ShopRoom;
import com.megacrit.cardcrawl.ui.buttons.CancelButton;

/**
 * CommunicationMod 1.2.1 offers Proceed but not Cancel on COMBAT_REWARD, even
 * when Orrery opened the reward screen inside a shop and the visible control is Back.
 * Expose and activate the game's actual cancel button for that screen only.
 */
public final class ShopRewardBack {
  private ShopRewardBack() {}

  private static CancelButton button() {
    if (!AbstractDungeon.isScreenUp
        || AbstractDungeon.screen != AbstractDungeon.CurrentScreen.COMBAT_REWARD
        || AbstractDungeon.currMapNode == null
        || !(AbstractDungeon.getCurrRoom() instanceof ShopRoom)
        || AbstractDungeon.player == null || !AbstractDungeon.player.hasRelic("Orrery")
        || AbstractDungeon.overlayMenu == null) return null;
    CancelButton button = AbstractDungeon.overlayMenu.cancelButton;
    return button != null && !button.isHidden ? button : null;
  }

  @SpirePatch(cls = "communicationmod.ChoiceScreenUtils", method = "isCancelButtonAvailable", paramtypez = {})
  public static class Available {
    @SpirePrefixPatch
    public static SpireReturn<Boolean> prefix() {
      return button() == null ? SpireReturn.Continue() : SpireReturn.Return(true);
    }
  }

  @SpirePatch(cls = "communicationmod.ChoiceScreenUtils", method = "pressCancelButton", paramtypez = {})
  public static class Press {
    @SpirePrefixPatch
    public static SpireReturn<Void> prefix() {
      CancelButton back = button();
      if (back == null) return SpireReturn.Continue();
      back.hb.clicked = true;
      return SpireReturn.Return(null);
    }
  }
}
