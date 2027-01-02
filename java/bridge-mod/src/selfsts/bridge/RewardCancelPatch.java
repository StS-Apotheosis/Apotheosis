package selfsts.bridge;

import com.evacipated.cardcrawl.modthespire.lib.SpirePatch;
import com.evacipated.cardcrawl.modthespire.lib.SpirePrefixPatch;
import com.evacipated.cardcrawl.modthespire.lib.SpireReturn;
import com.megacrit.cardcrawl.dungeons.AbstractDungeon;
import com.megacrit.cardcrawl.ui.buttons.CancelButton;

/**
 * A reward screen's cancel button as CommunicationMod's cancel command (version 24, 2026-12-14).
 *
 * <p>A reward screen that a relic opens outside a fight shows the overlay's cancel button (Skip):
 * Orrery's and Cauldron's in a shop, Tiny House's at the boss chest ({@code
 * CombatRewardScreen.open(String)} and {@code reopen()}, J:screens/CombatRewardScreen.java:268-283,
 * 244-266). CommunicationMod 1.2.1 as released (its GitHub release and the Steam Workshop's item,
 * 2022-01-17, the jar players install) never offers a cancel command at {@code COMBAT_REWARD}: its
 * {@code isCancelButtonAvailable(COMBAT_REWARD)} returns false, so the only way off such a screen is
 * {@code proceed}, which in a shop leaves for the map. Upstream fixed it in its source (commit
 * 4c63e56 of 2022-08-27, merged 2023-01-20: "Allow shop 'combat' rewards like cauldron to be skipped")
 * without a release or a version change: a build from its source also says 1.2.1 (ext-tools' own build is one). The bridge's
 * {@code skip} there was refused in every player's game (public issue #13, Tiny House; Apotheosis PR #15,
 * Orrery: the diagnosis and the first patch, by laizitengwanggededaozei, ported here for every
 * reward screen).
 *
 * <p>The patch makes both builds the same: at a reward screen whose cancel button shows, the cancel
 * command is offered (as {@code skip}, the later build's word), and taking it clicks the button, so
 * the game's own handler runs later in the same frame (CommunicationMod runs commands in BaseMod's pre-update hook,
 * before {@code overlayMenu.update}; {@code CancelButton.update}: the button hides, then
 * {@code closeCurrentScreen()}, J:ui/buttons/CancelButton.java), as a player's click does and as the
 * engine models the bridge's {@code skip} ({@code ui::cancel_button::update}). The later build's own
 * press closes the screen without hiding the button; the click replaces it there too. Anywhere else
 * (another screen, the button hidden, a read that fails) CommunicationMod runs as it is.
 *
 * <p>Prefixes on the three public methods CommunicationMod's command executor calls ({@code
 * isCancelCommandAvailable}, {@code getAvailableCommands}, {@code executeCancelCommand}); both builds
 * have them with these signatures (java/bridge-mod/check/AnchorCheck.java checks the jar it builds
 * with). The condition is CommunicationMod's own for a reward screen ({@code getCurrentChoiceType}:
 * the screen up and {@code COMBAT_REWARD}) and the later build's for its cancel ({@code
 * isCombatRewardCloseAvailable}: the overlay's cancel button not hidden).
 */
public final class RewardCancelPatch {
  private RewardCancelPatch() {}

  /** The word the later build offers for a reward screen's cancel. */
  public static final String WORD = "skip";

  /** The overlay's cancel button when a reward screen is up and shows it, else null (never throws). */
  public static CancelButton shown() {
    try {
      if (!AbstractDungeon.isScreenUp
          || AbstractDungeon.screen != AbstractDungeon.CurrentScreen.COMBAT_REWARD
          || AbstractDungeon.overlayMenu == null) {
        return null;
      }
      CancelButton button = AbstractDungeon.overlayMenu.cancelButton;
      return button != null && !button.isHidden ? button : null;
    } catch (Throwable e) {
      return null;
    }
  }

  @SpirePatch(requiredModId = "CommunicationMod", cls = "communicationmod.ChoiceScreenUtils", method = "isCancelButtonAvailable", paramtypez = {})
  public static class Available {
    @SpirePrefixPatch
    public static SpireReturn<Boolean> Prefix() {
      return shown() == null ? SpireReturn.Continue() : SpireReturn.Return(true);
    }
  }

  @SpirePatch(requiredModId = "CommunicationMod", cls = "communicationmod.ChoiceScreenUtils", method = "getCancelButtonText", paramtypez = {})
  public static class Text {
    @SpirePrefixPatch
    public static SpireReturn<String> Prefix() {
      return shown() == null ? SpireReturn.Continue() : SpireReturn.Return(WORD);
    }
  }

  @SpirePatch(requiredModId = "CommunicationMod", cls = "communicationmod.ChoiceScreenUtils", method = "pressCancelButton", paramtypez = {})
  public static class Press {
    @SpirePrefixPatch
    public static SpireReturn<Void> Prefix() {
      CancelButton button = shown();
      if (button == null) {
        return SpireReturn.Continue();
      }
      button.hb.clicked = true;
      return SpireReturn.Return();
    }
  }
}
