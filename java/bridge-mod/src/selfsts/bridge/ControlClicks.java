package selfsts.bridge;

import com.evacipated.cardcrawl.modthespire.lib.SpireInstrumentPatch;
import com.evacipated.cardcrawl.modthespire.lib.SpirePatch;
import com.megacrit.cardcrawl.core.CardCrawlGame;
import com.megacrit.cardcrawl.helpers.input.InputHelper;
import javassist.CannotCompileException;
import javassist.expr.ExprEditor;
import javassist.expr.MethodCall;

/**
 * The control panel's clicks (version 27; {@link ControlPanel}): a press that begins on the panel is the panel's until the
 * button is up, and the game never learns of it (a stray click while the network plays can end the run).
 *
 * <p>The game reads the mouse in one place, {@code InputHelper.updateFirst} (J:helpers/input/InputHelper.java:51-118), once
 * a frame: the cursor's place first, then {@code Gdx.input.isButtonPressed} of the left and the right button, which with
 * the events' {@code touchDown} and {@code touchUp} become {@code justClickedLeft}, {@code isMouseDown}, {@code
 * justReleasedClickLeft} and the right button's. An instrument patch routes those two reads through {@link #button}, which
 * answers "up" for a button the panel holds and takes its two events back: the game goes on as if nobody had pressed.
 *
 * <p><b>CommunicationMod clicks through the same flags</b> (a boss relic, the boss's node, the merchant, Match and Keep's
 * cards, its {@code click} command: it sets {@code justClickedLeft} itself, after {@code updateFirst} in the frame or
 * later). Nothing here writes a flag of the game's results, and {@code updateFirst} only ever raises them, so a click of
 * the agent's in the very frame of a press on the panel is the game's as ever.
 *
 * <p>The log panel's scroll bar ({@link LogPanel.Scroll}; version 35) is held the same way, and the wheel over that panel is its own.
 *
 * <p>A failure here lets every click through from then on: the panel is off, the game is as without it. The edit fails
 * loudly if {@code updateFirst} ever reads the buttons otherwise; build.sh applies it to the pinned jar and requires both
 * reads (check/AnchorCheck.java).
 */
public final class ControlClicks {
  private ControlClicks() {}

  private static final ControlPanel.Button LEFT = new ControlPanel.Button();
  private static final ControlPanel.Button RIGHT = new ControlPanel.Button();
  private static boolean broken;

  /** What the game reads of button {@code which} (0 left, 1 right): {@code down}, or up while the panel holds it. */
  public static boolean button(boolean down, int which) {
    if (OwnHands.busy()) {
      return which == 0 && OwnHands.pressed(); // (the network's move by this mod's own hands: under the panel too)
    }
    if (broken) {
      return down;
    }
    try {
      boolean over = !CardCrawlGame.isPopupOpen
          && (HudOverlay.overControls(InputHelper.mX, InputHelper.mY) || HudOverlay.overLogBar(InputHelper.mX, InputHelper.mY));
      if (which == 0) {
        // (The wheel over the log panel scrolls it, and not the map or the list under it.)
        if ((InputHelper.scrolledUp || InputHelper.scrolledDown) && !CardCrawlGame.isPopupOpen
            && HudOverlay.logWheel(InputHelper.mX, InputHelper.mY, InputHelper.scrolledUp)) {
          InputHelper.scrolledUp = false;
          InputHelper.scrolledDown = false;
        }
        if (!LEFT.step(down, InputHelper.touchDown, InputHelper.touchUp, over)) {
          if (LEFT.ended) {
            HudOverlay.controlsLetGo();
          }
          return down;
        }
        HudOverlay.controlsMouse(InputHelper.mX, InputHelper.mY, LEFT.began, LEFT.ended);
        InputHelper.touchDown = false;
        InputHelper.touchUp = false;
        return false;
      }
      // (The right button does nothing on the panel, and nothing to the game under it. It has no events of its own.)
      return which == 1 && RIGHT.step(down, false, false, over) ? false : down;
    } catch (Throwable e) {
      broken = true;
      HudOverlay.controlsOff("its clicks failed: " + e);
      return down;
    }
  }

  /** Whether the clicks have failed (the panel is then not drawn: nothing would answer). */
  static boolean broken() {
    return broken;
  }

  /** Routes {@code updateFirst}'s reads of the mouse buttons through {@link #button}; counts its edits. */
  public static final class Editor extends ExprEditor {
    public int edits;

    @Override
    public void edit(MethodCall m) throws CannotCompileException {
      if ("isButtonPressed".equals(m.getMethodName()) && "com.badlogic.gdx.Input".equals(m.getClassName())) {
        if (++edits > 2) {
          throw new CannotCompileException("self-sts bridge: updateFirst reads the mouse buttons more than twice: update ControlClicks");
        }
        m.replace("$_ = selfsts.bridge.ControlClicks.button($proceed($$), $1);");
      }
    }
  }

  @SpirePatch(clz = InputHelper.class, method = "updateFirst")
  public static class Mouse {
    @SpireInstrumentPatch
    public static ExprEditor Instrument() {
      return new Editor();
    }
  }
}
