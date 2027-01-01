package selfsts.bridge;

import com.google.gson.JsonParser;
import com.megacrit.cardcrawl.core.Settings;
import com.megacrit.cardcrawl.dungeons.AbstractDungeon;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.LinkedHashMap;
import java.util.Map;
import selfsts.canon.Canon;
import selfsts.canon.CanonError;
import selfsts.canon.Dumpable;
import selfsts.canon.Extras;
import selfsts.canon.Fields;
import selfsts.canon.Json;

/**
 * The game's canonical state on the agent's request (version 20; notes/communication-mod-notes.md
 * "Recovering after losing track", the wire): the bridge has lost track of the game and adopts the
 * game's own state in its engine ({@code sts_engine::canonical::load}).
 *
 * <ul>
 *   <li><b>Request:</b> a datagram on the overlay's port ({@link HudOverlay}, {@code
 *       -Dselfsts.hud.port}) carrying {@code {"canon": {"seq": N}}}, alone or beside the other keys.
 *       The listener only stores the latest {@code seq} ({@link HudOverlay#canonRequested}): a newer
 *       request replaces a pending one.
 *   <li><b>Reply</b> ({@link #reply}, from {@link RngStatePatch}'s postfix, on the game thread, in the
 *       call that builds CommunicationMod's state message): when a request is pending and {@link
 *       Dumpable} says the game stands at a settled decision (since version 21 every kind of one, not only the map
 *       between rooms and a fight's plain turn; the engine's reader refuses, as {@code unsupported}, a state it
 *       does not take, and the agent asks again), {@code selfsts.canon} = {@code {seq, state,
 *       hash, extras, fields_digest, width, height}}: the canonical state's text as a string (the
 *       oracle's writer, {@link Canon#dump}, with a new registry and no dump-point update, so {@code
 *       orphans} is {@code []}), its FNV-1a-64 ({@code 0x%016x}, the writer's), the side values ({@link
 *       Extras#snapshot}: read in the state's own traversal, since their lists name cards by the state's
 *       card table), also as a string holding the canonical writer's text of their object, so that a
 *       record's null members reach the agent ({@link #assemble}: a map handed to CommunicationMod's Gson
 *       loses them, and an object of our own is written by its fields; version 20's jar sent the map), the
 *       field list's digest (FNV-1a-64 of the file's bytes) and the window's {@code
 *       Settings.WIDTH} and {@code HEIGHT} ({@code draw_x} stays in the window's units: the agent
 *       rescales), and {@code ms} and {@code fields_ms}, the milliseconds this reply's build and the
 *       field list's one parse took. The request is then answered. At a moment that is not dumpable
 *       nothing is added and the request stays pending. A reply never answers a request a newer one
 *       replaced.
 *   <li><b>Errors:</b> any {@code Throwable} while building answers {@code {seq, error}} (the class and
 *       message); after {@link #MAX_ERRORS} in a row the mod stops trying until the game restarts (a
 *       latch) and answers every later request with the error at once. Only an error at one of version
 *       20's two moments counts toward the latch (the map between rooms on the map screen, a fight's plain
 *       turn: {@link #countsTowardLatch}), with the errors that come before any dump (the field list, the
 *       dumpable test): a dump that fails at one of version 21's kinds (a shop, an event, a reward screen:
 *       the writer has less real-game evidence there) is answered as an error and leaves the count as it
 *       was, so it cannot switch the recovery off in fights. A dump with warnings (an
 *       {@code unported:} class, whose {@code f} the writer leaves null) is answered as an error too,
 *       not counted toward the latch (the writer worked; the state is not whole). A {@link Dumpable}
 *       test that throws at {@link #MAX_ERRORS} state messages in a row is answered as an error (one
 *       throw alone only waits: the request stays pending), so a game build the test cannot read
 *       ends in an answer, never in silence.
 *   <li><b>The field list</b> ({@code canonical_fields.json}, which the writer's {@code f} records follow):
 *       the file the system property {@link #FIELDS_PROPERTY} names (the agent writes the engine's text
 *       there at launch), read and parsed once, on a thread of its own ({@link #prepare}, started by
 *       the listener at the first request: the parse resolves every class the list names, too long
 *       for the game's frame); until it is done a request stays pending. Without the property, or
 *       with a file that does not read or parse, every request is answered with that error.
 * </ul>
 *
 * <p>Nothing of the game's is written (reads and {@code setAccessible} only), and nothing may throw into
 * the game's frame: {@link #reply} catches every {@code Throwable}.
 */
public final class CanonReply {
  private CanonReply() {}

  static final String FIELDS_PROPERTY = "selfsts.canon.fields";
  static final int MAX_ERRORS = 3;

  /** The game thread's: the last {@code seq} answered. */
  private static Long answered;
  private static int errorsInRow;
  /** Non-null once latched: the error every later request is answered with. */
  private static String latched;
  /** The game thread's: state messages in a row at which {@link Dumpable}'s test threw. */
  private static int blockerThrows;
  private static final java.util.concurrent.atomic.AtomicBoolean PREPARING =
      new java.util.concurrent.atomic.AtomicBoolean();
  /** The field list once parsed ({@link #prepare}'s thread writes it once, the game thread reads it). */
  private static volatile Prepared prepared;
  /** The answer when the parse's thread could not even describe its error (built ahead: no allocation then). */
  private static final Prepared FIELDS_THREAD_DIED =
      new Prepared(null, null, "the field list: its thread failed without a description", 0L);

  /** The parsed field list with its digest, or the error of reading it. */
  private static final class Prepared {
    final Fields fields;
    final String digest;
    final String error;
    final long ms;

    Prepared(Fields fields, String digest, String error, long ms) {
      this.fields = fields;
      this.digest = digest;
      this.error = error;
      this.ms = ms;
    }
  }

  /** Adds {@code canon} to {@code selfsts} when a request is pending and the moment allows (class docs). */
  static void reply(Map<String, Object> mod) {
    Long seq = HudOverlay.canonRequested();
    if (seq == null || seq.equals(answered)) {
      return;
    }
    Map<String, Object> out;
    boolean counts = true; // an error before the dump (the field list, the dumpable test) counts, as before
    try {
      if (latched != null) {
        out = error(seq, latched);
      } else {
        Prepared p = prepared;
        if (p == null) {
          prepare(); // the listener started it at the request; until it is done the request stays pending
          return;
        }
        if (p.error != null) {
          throw new IllegalStateException(p.error);
        }
        String[] look = Dumpable.look();
        String blocker = look[1];
        if (blocker != null) {
          if (!blocker.startsWith("exception:")) {
            blockerThrows = 0;
            return;
          }
          if (++blockerThrows < MAX_ERRORS) {
            return; // one throw alone only waits
          }
          blockerThrows = 0;
          throw new IllegalStateException("the dumpable test: " + blocker);
        }
        blockerThrows = 0;
        counts = countsTowardLatch(look[0]);
        out = build(seq, p, false);
        errorsInRow = 0;
      }
    } catch (Throwable t) {
      String msg = describe(t);
      if (counts && ++errorsInRow >= MAX_ERRORS && latched == null) {
        latched = "after " + MAX_ERRORS + " errors in a row: " + msg;
      }
      out = error(seq, msg);
    }
    try {
      if (!seq.equals(HudOverlay.canonRequested())) {
        return; // a newer request came while this one was built: it stays pending
      }
      mod.put("canon", out);
      answered = seq;
    } catch (Throwable t) {
      // the message without canon: the request stays pending
    }
  }

  /**
   * Whether a dump's error at a moment of this kind counts toward the latch (class docs): version 20's two
   * moments, a fight's plain turn and the map between rooms on the map screen ({@link Dumpable}'s {@code MAP}
   * is also a complete room whose Proceed button shows, with no screen: version 21's). Any doubt counts.
   */
  static boolean countsTowardLatch(String kind) {
    try {
      if ("COMBAT_TURN".equals(kind)) {
        return true;
      }
      if ("MAP".equals(kind)) {
        return AbstractDungeon.isScreenUp && AbstractDungeon.screen == AbstractDungeon.CurrentScreen.MAP;
      }
      return kind == null;
    } catch (Throwable t) {
      return true;
    }
  }

  /** The state now, asked for by nobody ({@link Stand}: a decision stands, something may still be under way); {@code {seq, error}} else; null: not yet. */
  static Map<String, Object> unasked(long n) {
    try {
      Prepared p = prepared;
      if (p == null) {
        prepare();
        return null; // (not read yet: the next message)
      }
      return p.error != null ? error(n, p.error) : build(n, p, true);
    } catch (Throwable t) {
      return error(n, describe(t));
    }
  }

  /** CommunicationMod's own action in the game's queue, its mark of a turn's end: the writer does not know it, and it does nothing to the game. */
  private static final String TURN_MARK = "unported:communicationmod.EndOfTurnAction";

  private static Map<String, Object> build(long seq, Prepared p, boolean marked) throws Exception {
    long t0 = System.nanoTime();
    Extras.Snapshot s = Extras.snapshot(p.fields); // the state and its side values, of one traversal
    Canon.Dump d = s.dump;
    if (!d.warnings().isEmpty() && !(marked && d.warnings().size() == 1 && d.warnings().contains(TURN_MARK))) {
      return error(seq, "the dump has warnings " + d.warnings());
    }
    return assemble(
        seq, d.canonical(), d.hash(), s.extras, p.digest, Settings.WIDTH, Settings.HEIGHT,
        (System.nanoTime() - t0) / 1_000_000L, p.ms);
  }

  /**
   * The reply's members (class docs). Every value is a {@code String} or a number: nothing here needs a JSON writer
   * to be told how to write it. The side values go as the state goes, as the canonical writer's text in a string:
   * CommunicationMod writes its message with a Gson of its own (the library copied into its jar under {@code
   * com.autoplay.gson}, pom.xml's relocation), which drops every null member of a map at any depth and knows
   * nothing of an adapter annotated with the game's {@code com.google.gson} (an object of ours carrying the text
   * came out as {@code {"json": "..."}} in the real game, 2026-12-06). A string it can only write as a string.
   * Public for the build's check (check/HudCheck.java), which hands this map to that Gson on the build's class
   * path; the proof in the game is a real-game run with {@code --recover-check}, whose {@code recover_check.ndjson}
   * must show the side values' own keys (no path {@code json}) and {@code extras_form} {@code text}.
   */
  public static LinkedHashMap<String, Object> assemble(
      long seq, String state, String hash, Map<String, Object> extras, String fieldsDigest, int width, int height,
      long ms, long fieldsMs) {
    LinkedHashMap<String, Object> c = new LinkedHashMap<>();
    c.put("seq", seq);
    c.put("state", state);
    c.put("hash", hash);
    c.put("extras", Json.write(extras));
    c.put("fields_digest", fieldsDigest);
    c.put("width", width);
    c.put("height", height);
    c.put("ms", ms);
    c.put("fields_ms", fieldsMs);
    return c;
  }

  private static Map<String, Object> error(long seq, String message) {
    LinkedHashMap<String, Object> c = new LinkedHashMap<>();
    c.put("seq", seq);
    c.put("error", message);
    return c;
  }

  /**
   * Starts, once, the thread that reads and parses the field list (class docs); returns at once. The
   * listener calls it at a request, so the list is usually ready before the game's next state message.
   * Reads the file and resolves the classes it names (without initialising them): nothing of the game's
   * is touched, and whatever goes wrong becomes the error every request is answered with.
   */
  static void prepare() {
    if (!PREPARING.compareAndSet(false, true)) {
      return;
    }
    try {
      Thread t =
          new Thread(
              () -> {
                // Whatever happens here, `prepared` is set before the thread ends (a request must end in
                // an answer) and nothing leaves the thread (the game's uncaught-exception handler reports).
                Prepared p = FIELDS_THREAD_DIED;
                try {
                  long t0 = System.nanoTime();
                  try {
                    String path = System.getProperty(FIELDS_PROPERTY);
                    if (path == null || path.trim().isEmpty()) {
                      throw new IllegalStateException("no -D" + FIELDS_PROPERTY + " (the field list's file)");
                    }
                    byte[] bytes = Files.readAllBytes(Paths.get(path.trim()));
                    Fields parsed = Fields.parse(new JsonParser().parse(new String(bytes, StandardCharsets.UTF_8)));
                    p = new Prepared(parsed, Json.hex64(fnv1a64(bytes)), null, (System.nanoTime() - t0) / 1_000_000L);
                  } catch (Throwable e) {
                    p = new Prepared(null, null, "the field list: " + describe(e), (System.nanoTime() - t0) / 1_000_000L);
                  }
                } catch (Throwable e) {
                  // the error's own description failed (out of memory, say): the fixed answer below
                } finally {
                  prepared = p;
                }
              },
              "selfsts-canon-fields");
      t.setDaemon(true);
      t.start();
    } catch (Throwable e) {
      prepared = new Prepared(null, null, "the field list: " + describe(e), 0L);
    }
  }

  /** FNV-1a-64 of bytes (the writer's {@code Json.fnv1a64}, over the bytes as they are). */
  static long fnv1a64(byte[] bytes) {
    long h = 0xcbf29ce484222325L;
    for (byte b : bytes) {
      h ^= (b & 0xff);
      h *= 0x100000001b3L;
    }
    return h;
  }

  /** The error's class and message (and its cause's, when it wraps one; a writer error's detail). */
  static String describe(Throwable t) {
    StringBuilder b = new StringBuilder(t.getClass().getName());
    if (t.getMessage() != null) {
      b.append(": ").append(t.getMessage());
    }
    if (t instanceof CanonError && ((CanonError) t).detail != null) {
      try {
        b.append(' ').append(Json.write(((CanonError) t).detail));
      } catch (Throwable ignored) {
        // the message alone
      }
    }
    Throwable c = t.getCause();
    if (c != null && c != t) {
      b.append(" (caused by ").append(c.getClass().getName());
      if (c.getMessage() != null) {
        b.append(": ").append(c.getMessage());
      }
      b.append(')');
    }
    String s = b.toString();
    return s.length() > 2000 ? s.substring(0, 2000) + "..." : s;
  }
}
