package selfsts.bridge;

import com.evacipated.cardcrawl.modthespire.Loader;
import com.evacipated.cardcrawl.modthespire.ModInfo;
import com.evacipated.cardcrawl.modthespire.lib.LineFinder;
import com.evacipated.cardcrawl.modthespire.lib.Matcher;
import com.evacipated.cardcrawl.modthespire.lib.SpireInsertLocator;
import com.evacipated.cardcrawl.modthespire.lib.SpireInsertPatch;
import com.evacipated.cardcrawl.modthespire.lib.SpirePatch;
import com.evacipated.cardcrawl.modthespire.patcher.PatchingException;
import com.megacrit.cardcrawl.cards.CardQueueItem;
import com.megacrit.cardcrawl.characters.AbstractPlayer;
import com.megacrit.cardcrawl.dungeons.AbstractDungeon;
import com.megacrit.cardcrawl.monsters.AbstractMonster;
import com.megacrit.cardcrawl.potions.AbstractPotion;
import java.util.Arrays;
import javassist.CtBehavior;

/**
 * The Surrounded facing (Shield and Spear, the final act): the real game turns the player toward a
 * targeted monster while Surrounded when a card is played by hand ({@code AbstractPlayer.playCard},
 * J:characters/AbstractPlayer.java:1474-1476) and when a potion is thrown from the pop-up
 * ({@code PotionPopUp}, J:ui/panels/PotionPopUp.java:226-228), and the facing decides which monster
 * gets Back Attack. CommunicationMod's {@code play} adds the {@code CardQueueItem} directly and its
 * {@code potion use} calls {@code potion.use(target)}, so neither turns the player. These insert
 * patches make the two commands turn the player as the game's own clicks do: {@code
 * player.flipHorizontal = m.drawX < player.drawX} when the player has Surrounded, with {@code m} the
 * command's target.
 *
 * <p>Inserts, not prefixes: they run only on the command's targeted path, after every check of the
 * command has passed (CommandExecutor.java 1.2.1: before line 236, the targeted {@code
 * cardQueue.add(new CardQueueItem(card, target_monster))} of a card whose target is ENEMY or
 * SELF_AND_ENEMY; before line 303, {@code selectedPotion.use(target_monster)} inside {@code
 * targetRequired}), so a refused command never turns the player, nor does an untargeted card given
 * a target index. The target is re-read from the command's tokens (already validated there), so the
 * patch needs no local variable table.
 *
 * <p>Anchored on the calls, not on line numbers: the first of the two {@code new CardQueueItem} in
 * {@code executePlayCommand} (the targeted branch comes first) and the first of the two {@code
 * AbstractPotion.use} calls in {@code executePotionCommand} (the targeted one). The patch fails
 * loudly (a {@code PatchingException}: ModTheSpire refuses to start the game) when CommunicationMod
 * is not the pinned version or an anchor does not match exactly twice (java/bridge-mod/build.sh runs
 * the same locators against the CommunicationMod.jar it builds with: check/AnchorCheck.java).
 */
public class SurroundedFacingPatch {
  /** The CommunicationMod build the anchors were checked against (ext-tools/CommunicationMod). */
  public static final String COMMUNICATION_MOD_VERSION = "1.2.1";

  /** Turns the player toward monster {@code index} of the room while Surrounded. */
  public static void face(int index) {
    AbstractPlayer p = AbstractDungeon.player;
    if (p == null || !p.hasPower("Surrounded")) {
      return;
    }
    AbstractMonster m = AbstractDungeon.getCurrRoom().monsters.monsters.get(index);
    p.flipHorizontal = m.drawX < p.drawX;
  }

  /** CommunicationMod's version as ModTheSpire loaded it, or null when it is not loaded. */
  public static String communicationModVersion() {
    if (Loader.MODINFOS == null) {
      return null;
    }
    for (ModInfo info : Loader.MODINFOS) {
      if ("CommunicationMod".equals(info.ID)) {
        return String.valueOf(info.ModVersion);
      }
    }
    return null;
  }

  /**
   * The lines of {@code matcher} in {@code method}, which must be exactly {@code expected}, under
   * the pinned CommunicationMod version.
   */
  static int[] anchor(CtBehavior method, Matcher matcher, int expected) throws Exception {
    String version = communicationModVersion();
    if (!COMMUNICATION_MOD_VERSION.equals(version)) {
      throw new PatchingException(
          method,
          "self-sts bridge: CommunicationMod "
              + version
              + " is not the version the Surrounded facing patch is anchored to ("
              + COMMUNICATION_MOD_VERSION
              + "): check its CommandExecutor and update java/bridge-mod");
    }
    int[] lines = LineFinder.findAllInOrder(method, matcher);
    if (lines.length != expected) {
      throw new PatchingException(
          method,
          "self-sts bridge: the Surrounded facing patch expected "
              + expected
              + " matches, found "
              + Arrays.toString(lines)
              + ": CommunicationMod's CommandExecutor changed; update java/bridge-mod");
    }
    return lines;
  }

  @SpirePatch(requiredModId = "CommunicationMod", cls = "communicationmod.CommandExecutor", method = "executePlayCommand")
  public static class Play {
    @SpireInsertPatch(locator = Locator.class)
    public static void Insert(String[] tokens) {
      // The targeted branch: `target_monster` is the room's monster tokens[2].
      face(Integer.parseInt(tokens[2]));
    }

    private static class Locator extends SpireInsertLocator {
      @Override
      public int[] Locate(CtBehavior method) throws Exception {
        int[] lines = anchor(method, new Matcher.NewExprMatcher(CardQueueItem.class), 2);
        return new int[] {lines[0]};
      }
    }
  }

  @SpirePatch(requiredModId = "CommunicationMod", cls = "communicationmod.CommandExecutor", method = "executePotionCommand")
  public static class Potion {
    @SpireInsertPatch(locator = Locator.class)
    public static void Insert(String[] tokens) {
      // Inside `targetRequired`: `target_monster` is the room's monster tokens[3].
      face(Integer.parseInt(tokens[3]));
    }

    private static class Locator extends SpireInsertLocator {
      @Override
      public int[] Locate(CtBehavior method) throws Exception {
        int[] lines = anchor(method, new Matcher.MethodCallMatcher(AbstractPotion.class, "use"), 2);
        return new int[] {lines[0]};
      }
    }
  }
}
