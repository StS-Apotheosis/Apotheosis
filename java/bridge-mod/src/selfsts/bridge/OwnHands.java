package selfsts.bridge;

import com.evacipated.cardcrawl.modthespire.lib.SpirePatch;
import com.evacipated.cardcrawl.modthespire.lib.SpirePostfixPatch;
import com.evacipated.cardcrawl.modthespire.lib.SpirePrefixPatch;
import com.evacipated.cardcrawl.modthespire.lib.SpireReturn;
import com.megacrit.cardcrawl.core.CardCrawlGame;
import com.megacrit.cardcrawl.dungeons.AbstractDungeon;
import com.megacrit.cardcrawl.helpers.input.InputAction;
import com.megacrit.cardcrawl.helpers.input.InputHelper;
import java.util.HashSet;
import java.util.Set;
import selfsts.decisions.Decisions;
import selfsts.decisions.Hands;
import selfsts.decisions.Quiet;

/**
 * The network's moves carried out by this mod itself (step 3a of a bridge of our own,
 * docs/research/2026-12-30-own-mod/HANDOFF.md; off unless {@code -Dselfsts.hands=own}, {@code launch --own-hands}).
 *
 * <p>The agent sends {@code do KIND INPUT}, the decision it means and the engine's own word for the move ({@code do COMBAT_TURN
 * play 0 t1}, {@code do MAP opt 2}), where it sent CommunicationMod's. The command comes in by CommunicationMod's door ({@link Door}), and CommunicationMod still says
 * when the game stands at a decision and what it shows; what is done is {@link Decisions}' {@code Act} for that input at
 * the decision the game stands at in that very frame ({@code live}: what only draws is not waited for), the steps lockstep
 * runs against the real jar, a frame each. An input that is not legal there is refused, and nothing is touched.
 *
 * <p><b>The frame</b> is the oracle's: a step, then the game's whole update, which reads the mouse and the keys at its start
 * ({@code InputHelper.updateFirst}). So a step runs as the update begins ({@link Frame}), and the press or the position it
 * asks for is what that update reads ({@link Mouse}, {@link ControlClicks#button}, {@link Key}), instead of the player's own
 * mouse, which is not moved and is theirs again once the move is done.
 */
public final class OwnHands implements Hands {
  public static final String PROPERTY = "selfsts.hands";
  public static final boolean ON = "own".equalsIgnoreCase(System.getProperty(PROPERTY)) || Pipe.ON;
  static final String VERB = "do ";
  /** Frames a step may wait for what it waits for (ten seconds). */
  static final int PATIENCE = 600;
  /** Updates a click may wait for the game to take it. */
  static final int LINGER = 60;

  private static final OwnHands HANDS = new OwnHands();
  private static Decisions decisions;
  private static Decisions.Act act;
  private static String input;
  private static int next;
  private static int waits;
  /** From the first step to the end: the mouse's button is then the move's. */
  private static boolean begun;
  /** Why the last move failed, until a message has told it; null: it did not. */
  private static String failed;
  private static int done;
  /** The updates CommunicationMod's report has waited since the last move; negative: it waits for nothing. */
  private static int held = -1;

  private static boolean placed;
  private static int x;
  private static int y;
  private static boolean down;
  private static boolean keptDown;
  private static boolean keptUp;
  private static final Set<Integer> keys = new HashSet<>();
  /**
   * What the player's own hands have done that the game has taken: a mouse button pressed and let go, each (the game acts on the one or the
   * other: End Turn, a dragged card and a room on the map on the release), off our panels; the game's keys; a controller's buttons.
   */
  private static long touches;
  /** A move ended with its button down: the release the game then sees is no one's. */
  private static boolean ownRelease;
  /** CommunicationMod's commands not read yet; null: not to be had. */
  private static java.lang.reflect.Field unread = ON && !Pipe.ON ? queue() : null;

  private OwnHands() {}

  static long touches() {
    return touches;
  }

  /** The moves made so far. */
  static int made() {
    return done;
  }

  /** These hands, for a look that moves nothing ({@link Say}). */
  static Hands hands() {
    return HANDS;
  }

  // ------------------------------------------------------------------ the move

  /** The move {@code in} begins: its first step runs with the next update. */
  static void begin(String in) throws NoMove {
    if (act != null) {
      throw new NoMove("Invalid command: do. " + input + " is not done yet");
    }
    if (decisions == null) {
      decisions = new Decisions(HANDS, true);
    }
    act = look(in);
    input = in;
    next = 0;
    waits = 0;
    begun = false;
  }

  /** The steps of {@code in} at the decision the game stands at now. */
  private static Decisions.Act look(String in) throws NoMove {
    String b = Quiet.live();
    if (b == null && Pipe.ON && Say.view() != null) {
      b = "the player, who looks at something (" + Say.view() + ")";
    }
    Decisions.Decision d = b == null ? decisions.detect() : null;
    // (The kind first: a map the player opens on a finished room is a MAP decision to `detect`, and "opt 0" a way to go there.)
    int cut = in.indexOf(' ');
    Decisions.Act a = d == null || cut < 0 || !d.kind.equals(in.substring(0, cut)) ? null : d.legal.get(in.substring(cut + 1));
    if (a == null) {
      throw new NoMove("Invalid command: do. " + in + " is no move " + (b != null ? "while the game waits for " + b
          : d == null ? "here: no decision stands" : "at " + d.kind + ": " + String.join(",", d.legal.keySet())));
    }
    return a;
  }

  /** Whether a move is being made: the mouse and its button are then this class's. */
  static boolean busy() {
    return begun;
  }

  static boolean pressed() {
    return down;
  }

  /**
   * As an update begins: a move that has come in begins with it, not in its middle, where CommunicationMod reads its commands
   * (a frame sooner). One that is no move here stays there for CommunicationMod, which answers with {@link #begin}'s refusal.
   */
  static void take() {
    if (act != null || unread == null) {
      return;
    }
    try {
      java.util.Queue<?> q = (java.util.Queue<?>) unread.get(null);
      Object head = q == null ? null : q.peek();
      if (head instanceof String && ((String) head).startsWith(VERB)) {
        begin(((String) head).substring(VERB.length()).trim());
        q.remove();
        Watch.Command.Prefix((String) head);
        Theirs.taken();
      }
    } catch (NoMove e) {
      return;
    } catch (Throwable t) {
      unread = null; // (they come by the Door then)
      System.err.println("selfsts hands: CommunicationMod's queue: " + CanonReply.describe(t));
    }
  }

  private static java.lang.reflect.Field queue() {
    try {
      java.lang.reflect.Field f = communicationmod.CommunicationMod.class.getDeclaredField("readQueue");
      f.setAccessible(true);
      return f;
    } catch (Throwable t) {
      return null;
    }
  }

  /** As an update begins: the next step, once what it waits for is there. */
  static void step() {
    if (act == null) {
      return;
    }
    try {
      if (!begun) {
        // (The game sees no press while the player holds the button, and taking it away would be a release: they let go first.)
        if (InputHelper.isMouseDown && ++waits <= PATIENCE) {
          return;
        }
        // The command came in an earlier update, and the first step may have to wait: what stands now is what counts, and until
        // the step runs the mouse is the player's.
        Decisions.Act now = look(input);
        if (ready(now.steps.get(0))) {
          act = now;
          begun = true;
          run();
        }
      } else if (next == act.steps.size()) {
        waits++; // (`stepped`: the click is not taken yet)
      } else if (ready(act.steps.get(next))) {
        run();
      }
    } catch (Throwable t) {
      over("its step " + next + " threw " + CanonReply.describe(t));
    }
  }

  /** Whether what {@code s} waits for is there; the move is given up where it does not come. */
  private static boolean ready(Decisions.Step s) {
    if (s.waitUntil() == null || s.waitUntil().getAsBoolean()) {
      return true;
    }
    if (++waits > PATIENCE) {
      over("it waited in vain for: " + s.label());
    }
    return false;
  }

  private static void run() {
    waits = 0;
    act.steps.get(next).run().run();
    next++;
  }

  /**
   * As an update ends: a key is down for one frame; with the last step's frame the move is over and checked, or once the game
   * has taken its click ({@code Act.taken}; {@link #LINGER} updates at most, then it is taken back: {@code Act.undo}).
   */
  static void stepped() {
    keys.clear();
    if (act == null || !begun || next < act.steps.size()) {
      return;
    }
    try {
      if (act.taken != null && !act.taken.getAsBoolean()) {
        if (waits < LINGER) {
          return;
        }
        over("not taken: the click still waited after " + LINGER + " updates");
        return;
      }
      over(act.verify == null || act.verify.getAsBoolean() ? null : "not taken: " + act.verifyWhat);
    } catch (Throwable t) {
      over("its check threw " + CanonReply.describe(t));
    }
  }

  private static void over(String why) {
    String what = input;
    Runnable undo = why == null || act == null || !begun ? null : act.undo; // (nothing of it was done before its first step)
    act = null;
    input = null;
    begun = false;
    placed = false;
    ownRelease = down;
    down = false;
    keys.clear();
    done++;
    if (why != null) {
      failed = what + ": " + why;
      System.err.println("selfsts hands: " + failed);
      try {
        if (undo != null) {
          undo.run();
        }
      } catch (Throwable t) {
        System.err.println("selfsts hands: taking it back threw " + CanonReply.describe(t));
      }
    }
    held = 0;
    if (!Pipe.ON) {
      Theirs.changed();
    } // (CommunicationMod reports the move's outcome: once the game stands, `holds`)
  }

  /**
   * Whether CommunicationMod's report has to wait: during a move (a potion's menu open), and after one until the game stands
   * at a decision again or the run is over, {@link #PATIENCE} updates at most. Its own commands tell it when to look (and when
   * not to: a campfire, a shop's removal); these moves do not go through them. Its own tests all come after this one.
   */
  static boolean holds() {
    stepped(); // (the update's work is done: a move that ends with it is answered in it)
    if (act != null) {
      return true;
    }
    if (held < 0) {
      return false;
    }
    try {
      AbstractDungeon.CurrentScreen s = AbstractDungeon.screen;
      if (++held <= PATIENCE && s != AbstractDungeon.CurrentScreen.DEATH && s != AbstractDungeon.CurrentScreen.VICTORY
          && (Quiet.live() != null || decisions.detect() == null || Stand.unfinished())) {
        return true;
      }
    } catch (Throwable t) {
      System.err.println("selfsts hands: the look after a move threw " + CanonReply.describe(t));
    }
    held = -1;
    return false;
  }

  /**
   * After a move to a room: the game walks there only while the map is open (its node's short wait, J:map/MapRoomNode.java:178-203), and a
   * player may put the map away in that very moment; nothing would happen then until somebody opened it again. So it is opened again, by the
   * game's own key for it, once nothing of the player's lies over the room (the monkey's find, bridge_1798855079).
   */
  static void mapAgain() {
    AbstractDungeon.CurrentScreen s = AbstractDungeon.screen;
    boolean looking = Say.view() != null || AbstractDungeon.isScreenUp && s != AbstractDungeon.CurrentScreen.COMBAT_REWARD;
    if (act != null || s == AbstractDungeon.CurrentScreen.MAP || !"mapNodeWait".equals(Quiet.live())) {
      away = 0;
    } else if (!looking && ++away % AWAY == 0) {
      System.out.println("selfsts hands: the map was put away on the way to a room: opened again");
      keys.add(com.megacrit.cardcrawl.helpers.input.InputActionSet.map.getKey()); // (for the next update: cleared as it ends)
    }
  }

  private static int away;
  private static final int AWAY = 30;

  /** {@code selfsts.hands}: the moves made, and why the last one failed (told once). */
  static java.util.Map<String, Object> report() {
    java.util.LinkedHashMap<String, Object> m = new java.util.LinkedHashMap<>();
    m.put("done", done);
    if (failed != null) {
      m.put("failed", failed);
      failed = null;
    }
    return m;
  }

  /** {@code selfsts.at} ({@link Stand}): once after each move. */
  static void stand(java.util.Map<String, Object> mod) {
    if (act != null) {
      return;
    }
    if (decisions == null) {
      decisions = new Decisions(HANDS, true);
    }
    Stand.put(mod, decisions, done);
  }

  /** CommunicationMod's listener, where it speaks (loaded only then). */
  private static final class Theirs {
    static void taken() {
      communicationmod.GameStateListener.registerCommandExecution();
    }

    static void changed() {
      communicationmod.GameStateListener.registerStateChange();
    }
  }

  // ------------------------------------------------------------------ the mouse and the keys

  @Override
  public void moveTo(float px, float py) {
    placed = true;
    x = (int) px;
    y = (int) py;
  }

  @Override
  public void press() {
    down = true;
  }

  @Override
  public void release() {
    down = false;
  }

  @Override
  public void key(int key) {
    keys.add(key);
  }

  @Override
  public void waited(String why) {}

  // ------------------------------------------------------------------ the patches

  @SpirePatch(requiredModId = "CommunicationMod", cls = "communicationmod.CommandExecutor", method = "executeCommand", paramtypez = {String.class})
  public static class Door {
    @SpirePrefixPatch
    public static SpireReturn<Boolean> Prefix(String command) throws communicationmod.InvalidCommandException {
      if (!ON || command == null || !command.startsWith(VERB)) {
        return SpireReturn.Continue();
      }
      try {
        begin(command.substring(VERB.length()).trim());
      } catch (NoMove e) {
        throw new communicationmod.InvalidCommandException(e.getMessage());
      }
      return SpireReturn.Return(true);
    }
  }

  @SpirePatch(requiredModId = "CommunicationMod", cls = "communicationmod.GameStateListener", method = "hasDungeonStateChanged")
  public static class Report {
    @SpirePrefixPatch
    public static SpireReturn<Boolean> Prefix() {
      return Pipe.ON || (ON && holds()) ? SpireReturn.Return(false) : SpireReturn.Continue(); // (mute, where this mod speaks itself)
    }
  }

  @SpirePatch(clz = CardCrawlGame.class, method = "update")
  public static class Frame {
    @SpirePrefixPatch
    public static void Prefix(CardCrawlGame __instance) {
      if (ON) {
        CanonReply.prepare(); // (once: the field list is read in the menu, before the first move's word, `Stand`)
        if (Pipe.ON) {
          Pipe.before();
        } else {
          take();
        }
        step();
      }
    }

    @SpirePostfixPatch
    public static void Postfix(CardCrawlGame __instance) {
      if (ON) {
        stepped();
        if (Pipe.ON) {
          Pipe.after();
        }
      }
    }
  }

  /**
   * The mouse's place, once {@code updateFirst} has read the player's: as asked for, not cut to the window as a real mouse's is.
   * A shop's cards slide in from above it, and the first move there comes while they are outside (bridge_1798792679: a card at
   * 1,459 of 1,080); CommunicationMod, which names the card under the mouse itself, takes it there too.
   */
  @SpirePatch(clz = InputHelper.class, method = "updateFirst")
  public static class Mouse {
    /**
     * The player's own press or release while a move has the button: kept for the first update after it (the game is told of
     * them by two flags its window sets between updates, and would take them for the move's).
     */
    @SpirePrefixPatch
    public static void Prefix() {
      if (begun) {
        keptDown |= InputHelper.touchDown;
        keptUp |= InputHelper.touchUp;
        InputHelper.touchDown = false;
        InputHelper.touchUp = false;
      } else if (keptDown || keptUp) {
        InputHelper.touchDown |= keptDown;
        InputHelper.touchUp |= keptUp;
        keptDown = false;
        keptUp = false;
      }
    }

    @SpirePostfixPatch
    public static void Postfix() {
      if (placed) {
        InputHelper.mX = x;
        InputHelper.mY = y;
      }
      if (begun) {
        return;
      }
      // (A press on our own panels never gets here: `ControlClicks`.)
      if (InputHelper.justReleasedClickLeft && !ownRelease || InputHelper.justClickedLeft || InputHelper.justClickedRight
          || InputHelper.justReleasedClickRight) {
        touches++;
      }
      ownRelease = false;
    }
  }

  @SpirePatch(clz = com.megacrit.cardcrawl.helpers.controller.CInputAction.class, method = "isJustPressed")
  public static class Controller {
    @SpirePostfixPatch
    public static boolean Postfix(boolean __result) {
      if (__result) {
        touches++;
      }
      return __result;
    }
  }

  @SpirePatch(clz = InputAction.class, method = "isJustPressed")
  public static class Key {
    @SpirePostfixPatch
    public static boolean Postfix(boolean __result, InputAction __instance) {
      if (__result) {
        touches++;
      }
      return __result || (ON && !keys.isEmpty() && keys.contains(__instance.getKey()));
    }
  }
}
