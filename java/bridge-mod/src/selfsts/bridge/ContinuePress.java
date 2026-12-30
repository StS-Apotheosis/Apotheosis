package selfsts.bridge;

import basemod.BaseMod;
import basemod.interfaces.PostUpdateSubscriber;
import com.badlogic.gdx.Gdx;
import com.evacipated.cardcrawl.modthespire.lib.SpireInitializer;
import com.megacrit.cardcrawl.characters.AbstractPlayer;
import com.megacrit.cardcrawl.core.CardCrawlGame;
import com.megacrit.cardcrawl.saveAndContinue.SaveAndContinue;
import com.megacrit.cardcrawl.screens.mainMenu.MainMenuScreen;
import com.megacrit.cardcrawl.screens.mainMenu.MenuButton;

/**
 * The main menu's Continue, pressed once (version 23; the user, 2026-12-09: a resumed run, python/sts_bridge/launch.py
 * {@code --resume} and {@code --resume-save}). The bridge puts the save to resume where the game reads it (its game
 * folder's {@code saves/CLASS.autosave}, profile slot 0; any class's since version 31, the Ironclad's alone before) and starts the game with the JVM property {@code
 * selfsts.continue=on}; at the first frame the main menu stands with its Continue button (which the menu shows when a
 * save exists, J:screens/mainMenu/MainMenuScreen.java {@code setMainMenuButtons}) and a class's save in place,
 * this presses it: the button's own effect, as its click runs it (J:screens/mainMenu/MenuButton.java {@code update}:
 * {@code buttonEffect}, whose {@code RESUME_GAME} case darkens the menu and calls {@code resumeGame}, then {@code
 * hideMenuButtons}). The game then loads the save by its normal path (CardCrawlGame's {@code loadingSave}), and the
 * agent joins the loaded run. Nothing else is touched; without the property this class is not subscribed. Once pressed
 * (or failed) it unsubscribes (BaseMod's {@code unsubscribeLater}) and does nothing more, so a run that ends back at the
 * main menu is not continued again. A menu that stands
 * {@link #PATIENCE} frames without the button or the save is said once in the game's log (the agent ends the run after
 * its own wait, pointing there).
 */
@SpireInitializer
public final class ContinuePress implements PostUpdateSubscriber {
  public static final String PROPERTY = "selfsts.continue";
  public static final boolean ON = "on".equals(System.getProperty(PROPERTY));
  /** Frames the main menu may stand without its Continue button or the save before the log says so (two seconds). */
  static final int PATIENCE = 120;

  private boolean done;
  private int waited;

  /** ModTheSpire's entry: subscribed only under {@code -Dselfsts.continue=on}. */
  public static void initialize() {
    if (ON) {
      BaseMod.subscribe(new ContinuePress());
      System.out.println("selfsts continue: on (the main menu's Continue is pressed once, on the save in place)");
    }
  }

  /** The menu's Continue button ({@code RESUME_GAME}), or null. */
  static MenuButton resumeButton(MainMenuScreen m) {
    if (m.buttons == null) {
      return null;
    }
    for (MenuButton b : m.buttons) {
      if (b.result == MenuButton.ClickResult.RESUME_GAME) {
        return b;
      }
    }
    return null;
  }

  /**
   * The save Continue loads: the first class's that has one, in the game's own order (J:characters/CharacterManager.java
   * {@code loadChosenCharacter}; the launcher puts one there), or null.
   */
  static String save() {
    for (AbstractPlayer p : CardCrawlGame.characterManager.getAllCharacters()) {
      String path = SaveAndContinue.getPlayerSavePath(p.chosenClass);
      if (Gdx.files.local(path).exists()) {
        return path;
      }
    }
    return null;
  }

  @Override
  public void receivePostUpdate() {
    if (done) {
      return;
    }
    try {
      MainMenuScreen m = CardCrawlGame.mainMenuScreen;
      if (CardCrawlGame.mode != CardCrawlGame.GameMode.CHAR_SELECT || m == null || m.isFadingOut
          || m.screen != MainMenuScreen.CurScreen.MAIN_MENU) {
        return;
      }
      String path = save();
      MenuButton resume = resumeButton(m);
      if (resume == null || path == null) {
        if (++waited == PATIENCE) {
          System.out.println("selfsts continue: the main menu shows no Continue for a save (" + (path == null ? "none in saves/: not put there, or found corrupt by the game and taken away"
              : path + ": no Continue button, the game found no valid save") + "); nothing pressed");
        }
        return;
      }
      done = true;
      BaseMod.unsubscribeLater(this); // (after this frame's subscribers: BaseMod.publishPostUpdate)
      System.out.println("selfsts continue: pressing Continue (" + path + ")");
      resume.buttonEffect();
      m.hideMenuButtons();
    } catch (Throwable t) {
      done = true;
      BaseMod.unsubscribeLater(this);
      System.err.println("selfsts continue: failed: " + t);
    }
  }
}
