package selfsts.bridge;

import basemod.ReflectionHacks;
import com.evacipated.cardcrawl.modthespire.lib.SpirePatch;
import com.evacipated.cardcrawl.modthespire.lib.SpirePrefixPatch;
import com.evacipated.cardcrawl.modthespire.lib.SpireReturn;
import com.megacrit.cardcrawl.dungeons.AbstractDungeon;
import com.megacrit.cardcrawl.ui.FtueTip;
import com.megacrit.cardcrawl.ui.buttons.GotItButton;

/**
 * At a first-time tip, CommunicationMod's {@code click Left X Y} presses the tip's "Got it" button (version 26, 2026-12-24).
 *
 * <p>Proceed on a reward screen that still holds three relics (Calling Bell's, left behind) shows an FtueTip the first
 * time in an act (J:ui/buttons/ProceedButton.java:145-159, 255-269). CommunicationMod has no command for it but {@code
 * click}, which moves the cursor and calls the left button down for one frame, and the bridge's {@code click Left 1080
 * 700} (python/sts_bridge/agent.py {@code TIP_GOT_IT}) had two faults: the place is right in a 16:9 window alone, and on
 * macOS the moved cursor is back where it was a frame later (LWJGL warps the pointer without an event and reads the last
 * event's place at the next poll), while the button needs the cursor on it at the press and at the release a frame
 * later (J:helpers/Hitbox.java:35-44). So there the click never pressed it, in any window (seen in the real game,
 * 2026-12-24).
 *
 * <p>The patch clicks the button itself ({@code hb.clicked}, as {@link RewardCancelPatch} does): the game's own handler
 * runs later in the same frame (J:ui/FtueTip.java:73-84). Nothing else can be clicked while a tip is up, so the place
 * the command names does not matter. The cursor stays the player's. At any other screen, for another button, or when a
 * read fails, CommunicationMod's click runs as it is. Its reply comes as after any click: at the next state change, or
 * after the command's default of 100 frames.
 */
public final class TipPatch {
  private TipPatch() {}

  static final int TIMEOUT_FRAMES = 100;

  /** The button of the tip on the screen, else null (never throws). */
  public static GotItButton shown() {
    try {
      if (!AbstractDungeon.isScreenUp || AbstractDungeon.screen != AbstractDungeon.CurrentScreen.FTUE || AbstractDungeon.ftue == null) {
        return null;
      }
      return (GotItButton) ReflectionHacks.getPrivate(AbstractDungeon.ftue, FtueTip.class, "button");
    } catch (Throwable e) {
      return null;
    }
  }

  @SpirePatch(requiredModId = "CommunicationMod", cls = "communicationmod.CommandExecutor", method = "executeClickCommand", paramtypez = {String[].class})
  public static class Click {
    @SpirePrefixPatch
    public static SpireReturn<Void> Prefix(String[] tokens) {
      GotItButton button = tokens.length >= 4 && "left".equalsIgnoreCase(tokens[1]) ? shown() : null;
      if (button == null) {
        return SpireReturn.Continue();
      }
      button.hb.clicked = true;
      communicationmod.GameStateListener.setTimeout(TIMEOUT_FRAMES);
      return SpireReturn.Return();
    }
  }
}
