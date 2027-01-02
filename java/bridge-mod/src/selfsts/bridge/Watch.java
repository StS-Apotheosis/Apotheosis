package selfsts.bridge;

import basemod.BaseMod;
import basemod.interfaces.PostUpdateSubscriber;
import com.evacipated.cardcrawl.modthespire.lib.SpireInitializer;
import com.evacipated.cardcrawl.modthespire.lib.SpirePatch;
import com.evacipated.cardcrawl.modthespire.lib.SpirePrefixPatch;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import selfsts.canon.Dumpable;
import selfsts.decisions.Decisions;
import selfsts.decisions.Hands;
import selfsts.decisions.Quiet;

/**
 * Watching (version 32; step 2 of docs/research/2026-12-30-own-mod/HANDOFF.md): while CommunicationMod plays, the mod
 * works out for itself, at every frame's end, whether the game stands at a decision, which one and what is legal there,
 * with the code lockstep verifies ({@code selfsts.decisions}), and hands the agent what it saw. The agent holds it
 * against the engine ({@code python/sts_bridge/watch.py}). Nothing is decided by it, nothing of the game's is written.
 *
 * <p><b>What is seen,</b> as a timeline of events, each {@code [what, frame, ms, ...]}, sent with the next state message
 * ({@code selfsts.watch}, {@link #report}):
 *
 * <ul>
 *   <li>{@code ["=", frame, ms, q, d]}, {@code ["=", frame, ms, q, d, legal]} or {@code ["=", frame, ms, q, d, legal,
 *       early]}: a look that differs from the one before. {@code q} is the oracle's own test on the live game ({@link Quiet#blocker} with nothing held, then
 *       {@link Decisions#detect}): the kind of the decision, {@code "-"} (quiet, but no decision), or {@code "!"} and what
 *       it waits for. {@code d} is {@link Dumpable}'s, which knows the live game's differences from the oracle (its class
 *       docs): the kind, or {@code "!"} and its blocker. {@code early} (only where {@code q} is none): the
 *       decision that stands there while something only draws ({@link Quiet#live}, {@code Decisions}' {@code live}: a card on
 *       its way, a monster's death, the shop's rug, a Proceed not popped out yet), which is where a bot at full speed moves. {@code legal} (at a
 *       {@code q} or an {@code early} decision): the inputs in the engine's words, in byte order, joined by commas;
 *   <li>{@code ["C", frame, ms, command]}: a command CommunicationMod is about to carry out ({@link Command}).
 * </ul>
 *
 * <p>{@code frame} counts the updates: a command and the look at the end of the update it ran in have the same number,
 * and so has a message built in that update (the report's {@code f}). {@code ms} is this JVM's clock.
 *
 * <p><b>It must not hurt a run:</b> every entry catches every {@code Throwable}; a look that throws is an event ({@code
 * "!exception:..."}), and after {@link #MAX_ERRORS} in a row the watch is off until the game restarts, and says so. On
 * only under {@code -Dselfsts.watch=on} (launch's default; {@code --no-watch}).
 */
@SpireInitializer
public final class Watch implements PostUpdateSubscriber {
  public static final boolean ON = "on".equals(System.getProperty("selfsts.watch"));
  /** Events kept between two messages: past it the oldest go ({@code dropped} counts them). */
  static final int MAX_EVENTS = 1000;
  static final int MAX_ERRORS = 600;
  static final int SLOW_LOOKS = 600;
  static final long SLOW_NANOS = 1_000_000L;
  private static final int MAX_TEXT = 200;

  /** The watch carries nothing out: an input's steps are never run. */
  private static final class NoHands implements Hands {
    private static IllegalStateException never() {
      return new IllegalStateException("the watch carries no input out");
    }

    @Override
    public void moveTo(float x, float y) {
      throw never();
    }

    @Override
    public void press() {
      throw never();
    }

    @Override
    public void release() {
      throw never();
    }

    @Override
    public void key(int key) {
      throw never();
    }

    @Override
    public void waited(String why) {}
  }

  /** Built at the first look, inside its catch: a class that does not load must not reach the game either. */
  private static Decisions decisions;
  private static Decisions live;
  private static final long START = System.nanoTime();

  // ---- the game thread's
  /** The updates finished ({@link #tick}). */
  private static long frame;
  private static List<Object> events = new ArrayList<>();
  private static int dropped;
  private static String q;
  private static String d;
  private static String legal;
  private static String early;
  private static long looks;
  private static long nanos;
  private static long worst;
  private static int errors;
  /** Of the looks since the last reckoning ({@link #slow}). */
  private static int counted;
  private static long countedNanos;
  private static String off;

  /** ModTheSpire's entry: subscribed only when on. */
  public static void initialize() {
    if (ON) {
      BaseMod.subscribe(new Watch());
    }
  }

  @Override
  public void receivePostUpdate() {
    tick();
  }

  /** A frame's end. */
  public static void tick() {
    frame++;
    look(frame);
  }

  /** What the oracle's test says of the game now (class docs, {@code q}), as of the last look. */
  public static String kind() {
    return q;
  }

  /** The legal inputs of the last look (class docs), null at no decision. */
  public static String legal() {
    return legal;
  }

  private static void look(long at) {
    if (off != null) {
      return;
    }
    try {
      long t0 = System.nanoTime();
      String nowQ;
      String nowLegal = null;
      String nowEarly = null;
      try {
        if (decisions == null) {
          decisions = new Decisions(new NoHands());
          live = new Decisions(new NoHands(), true);
        }
        String b = Quiet.blocker(false);
        Decisions.Decision x = b == null ? decisions.detect() : null;
        nowQ = b != null ? "!" + b : x == null ? "-" : x.kind;
        if (x == null && Quiet.live() == null) {
          x = live.detect();
          nowEarly = x == null ? null : x.kind;
        }
        nowLegal = x == null ? null : String.join(",", x.legal.keySet());
        errors = 0;
      } catch (Throwable t) {
        nowQ = "!exception:" + cut(CanonReply.describe(t));
        if (++errors >= MAX_ERRORS) {
          off = "after " + MAX_ERRORS + " looks in a row that threw: " + nowQ;
        }
      }
      String[] look = Dumpable.look(); // (it catches everything itself)
      String nowD = look[1] == null ? look[0] : "!" + cut(look[1]);
      long spent = System.nanoTime() - t0;
      looks++;
      nanos += spent;
      worst = Math.max(worst, spent);
      if (slow(spent)) {
        off = "too slow here: " + SLOW_LOOKS + " looks took more than " + SLOW_NANOS / 1000L + " us each on average";
      }
      if (nowQ.equals(q) && nowD.equals(d) && Objects.equals(nowLegal, legal) && Objects.equals(nowEarly, early)) {
        return;
      }
      q = nowQ;
      d = nowD;
      legal = nowLegal;
      early = nowEarly;
      if (legal == null) {
        event("=", at, q, d);
      } else if (early == null) {
        event("=", at, q, d, legal);
      } else {
        event("=", at, q, d, legal, early);
      }
    } catch (Throwable t) {
      off = "the look itself failed: " + t;
    }
  }

  /**
   * Whether the looks cost the game too much: {@link #SLOW_LOOKS} in a row (ten seconds) above {@link #SLOW_NANOS} on average
   * (38 us over the first twelve real games; a slow machine, or another mod's cards that are slow to ask).
   */
  static boolean slow(long spent) {
    counted++;
    countedNanos += spent;
    if (counted < SLOW_LOOKS) {
      return false;
    }
    boolean much = countedNanos / counted > SLOW_NANOS;
    counted = 0;
    countedNanos = 0;
    return much;
  }

  private static void event(String what, long at, Object... rest) {
    List<Object> e = new ArrayList<>(3 + rest.length);
    e.add(what);
    e.add(at);
    e.add(ms());
    e.addAll(Arrays.asList(rest));
    if (events.size() >= MAX_EVENTS) {
      events.remove(0);
      dropped++;
    }
    events.add(e);
  }

  private static long ms() {
    return (System.nanoTime() - START) / 1_000_000L;
  }

  private static String cut(String s) {
    return s.length() > MAX_TEXT ? s.substring(0, MAX_TEXT) : s;
  }

  /**
   * {@code selfsts.watch} of the message being built ({@link RngStatePatch}), null when off: {@code f} and {@code ms} (the
   * update it is built in), {@code events} since the message before (a look taken now among them, so the last one says
   * what the message shows), {@code dropped} when some were lost, {@code looks}, {@code us} and {@code max_us} (how many
   * looks since the message before, their microseconds and the longest one's), and {@code off} once the watch is.
   */
  static Map<String, Object> report() {
    if (!ON) {
      return null;
    }
    long at = frame + 1;
    look(at);
    LinkedHashMap<String, Object> m = new LinkedHashMap<>();
    m.put("f", at);
    m.put("ms", ms());
    m.put("events", events);
    if (dropped > 0) {
      m.put("dropped", dropped);
    }
    m.put("looks", looks);
    m.put("us", nanos / 1000L);
    m.put("max_us", worst / 1000L);
    if (off != null) {
      m.put("off", off);
    }
    events = new ArrayList<>();
    dropped = 0;
    looks = 0;
    nanos = 0;
    worst = 0;
    return m;
  }

  /** CommunicationMod's commands, as they are carried out (before the update they run in). */
  @SpirePatch(requiredModId = "CommunicationMod", cls = "communicationmod.CommandExecutor", method = "executeCommand", paramtypez = {String.class})
  public static class Command {
    @SpirePrefixPatch
    public static void Prefix(String command) {
      if (!ON || off != null) {
        return;
      }
      try {
        event("C", frame + 1, cut(String.valueOf(command)));
      } catch (Throwable t) {
        off = "the command hook failed: " + t;
      }
    }
  }
}
