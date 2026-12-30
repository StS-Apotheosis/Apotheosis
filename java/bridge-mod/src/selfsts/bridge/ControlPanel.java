package selfsts.bridge;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import java.util.ArrayList;
import java.util.List;

/**
 * The control panel (version 27; the user, 2026-12-29: "a heads-up display", mostly for streaming): the bridge's options
 * as checkboxes and sliders in the game window, at the top right below the relic row; a key hides it ({@link
 * Advisor#controlsShown}, {@code H}).
 *
 * <p>This class is the panel without the game: what it holds ({@link State}), where everything stands ({@link #layout}),
 * what a press at a point means ({@link #at}, {@link #stopAt}) and when the panel owns a mouse button ({@link Button}).
 * {@link HudOverlay} draws the layout, {@link ControlClicks} feeds it the mouse, {@link Advisor} holds the flags it
 * moves (the keys move the same ones). build.sh's check (check/ControlCheck.java) works it by hand and draws it into a
 * picture. Coordinates are libGDX's: y up from the window's bottom.
 *
 * <p>The payload's {@code controls} ({@link Setup}: python/sts_bridge/advisor.py) turns the panel on and says what only
 * the agent knows: whether this run can search, and the banned cards. No {@code controls}, no panel: an older agent.
 */
public final class ControlPanel {
  private ControlPanel() {}

  /** What a press can hit. */
  public enum Id { ADVISOR, SEARCH, HINTS, LOG, DECK, COMBAT, MACRO, SPEED }

  /** The panel's width in a 1920-pixel window: beside every large enemy's intent (drawn to x 1586 at most), flush right. */
  static final float WIDTH = 300.0F;
  /** The text's size against the other panels' (0.9, the deck panel's, at first: the user, 2026-12-29, "a little larger"). */
  public static final float TEXT = 1.05F;
  /** How far above or below its track a dragged slider still follows the mouse (in a 1080-pixel window). */
  static final float BAND = 70.0F;
  /**
   * How strongly the panel is drawn (the user, 2026-12-29: transparent all the time, lit up under the cursor): its
   * parchment and what stands on it, at rest, at rest over a monster's intent, and lit ({@link #box}, {@link #ink}).
   */
  static final float[] BOX = {0.22F, 0.10F, 0.85F};
  static final float[] INK = {0.55F, 0.35F, 1.0F};
  /** Seconds from rest to lit, and back. */
  static final float LIGHT_SECONDS = 0.15F;
  static final int MAX_BANS = 40;
  static final int BAN_LINES = 2;

  /** What the agent says of the run ({@code controls}). */
  public static final class Setup {
    /** Whether the search can be switched (a run started with the full search). */
    public boolean search;
    /** What stands beside a search that cannot be. */
    public String note = "";
    public final List<String> bans = new ArrayList<>();

    /** A payload's {@code controls}, or null when it is not one. */
    public static Setup parse(JsonElement e) {
      try {
        JsonObject o = e.getAsJsonObject();
        Setup s = new Setup();
        s.search = o.has("search") && o.get("search").getAsBoolean();
        if (o.has("note")) {
          s.note = clip(o.get("note").getAsString(), 24);
        }
        if (o.has("ban")) {
          JsonArray a = o.getAsJsonArray("ban");
          for (JsonElement b : a) {
            if (s.bans.size() >= MAX_BANS) {
              break;
            }
            s.bans.add(clip(b.getAsString(), 32));
          }
        }
        return s;
      } catch (RuntimeException ex) {
        return null;
      }
    }

    /** As text (the check). */
    public String describe() {
      return "search=" + search + (note.isEmpty() ? "" : " note=" + note) + (bans.isEmpty() ? "" : " ban=" + String.join(",", bans));
    }
  }

  private static String clip(String t, int n) {
    // (The fonts read libGDX colour markup: a bracket must be doubled to print.)
    return (t.length() > n ? t.substring(0, n) : t).replace("[", "[[");
  }

  /** What the panel shows: the mod's own flags at this frame. */
  public static final class State {
    public boolean autoplay = true;
    public boolean search = true;
    public boolean hints = true;
    public boolean log = true;
    public boolean deck;
    /** Seconds; negative: none adopted yet (the slider is not drawn as movable). */
    public float combat;
    public float macro;
    /** How fast a fight goes ({@link AnimationSpeed#now}). */
    public float speed = 1.0F;
    public Setup setup = new Setup();
    /** The keys' names: who plays, the hints, the log, the deck, the panel. */
    public String advisorKey = "P";
    public String hintsKey = "T";
    public String logKey = "L";
    public String deckKey = "C";
    public String controlsKey = "H";
    public Words words = Words.ENGLISH;
  }

  /** The width of a text in the panel's font, plain or bold. */
  public interface Measure {
    float width(String t, boolean bold);
  }

  /** A line of text: its top left corner (its top right one: {@code right}), drawn {@code squeeze} times as wide. */
  public static final class Text {
    public String text;
    public String color;
    public boolean bold;
    public boolean right;
    public float x;
    public float y;
    public float squeeze = 1.0F;
  }

  /** Something to press: its area, and for a checkbox where its box stands, for a slider its track. */
  public static final class Item {
    public Id id;
    public boolean slider;
    /** Whether a press does something (a search this run cannot make is drawn dim and stays as it is). */
    public boolean live = true;
    /** Drawn dim: not {@link #live}, or without effect at the moment (the hints while the network plays with no delay). */
    public boolean dim;
    public boolean on;
    public float value;
    /** A slider's stops, evenly spaced on its track. */
    public float[] stops;
    public float x;
    public float y;
    public float w;
    public float h;
    /** The checkbox's middle and its side. */
    public float cx;
    public float cy;
    public float side;
    /** The slider's track, left to right, at {@link #cy}, and its knob. */
    public float x0;
    public float x1;
    public float knob;

    boolean holds(float px, float py) {
      return px >= x && px <= x + w && py >= y && py <= y + h;
    }
  }

  /** The panel laid out. */
  public static final class Layout {
    public float x;
    public float y;
    public float w;
    public float h;
    public float s;
    public final List<Item> items = new ArrayList<>();
    public final List<Text> texts = new ArrayList<>();

    /** Whether a point is on the panel. */
    public boolean over(float px, float py) {
      return px >= x && px <= x + w && py >= y && py <= y + h;
    }
  }

  /** The parchment's opacity: {@code lit} from 0 (at rest) to 1, {@code intent}: the panel stands over an intent. */
  public static float box(float lit, boolean intent) {
    return BOX[intent ? 1 : 0] + (BOX[2] - BOX[intent ? 1 : 0]) * lit;
  }

  /** The opacity of the text, the boxes and the sliders. */
  public static float ink(float lit, boolean intent) {
    return INK[intent ? 1 : 0] + (INK[2] - INK[intent ? 1 : 0]) * lit;
  }

  /** {@code lit} after {@code seconds} with the cursor on the panel ({@code over}) or off it. */
  public static float light(float lit, boolean over, float seconds) {
    float d = Math.max(0.0F, seconds) / LIGHT_SECONDS;
    return Math.max(0.0F, Math.min(1.0F, over ? lit + d : lit - d));
  }

  /** What is pressed at a point: an item, or null (the panel's parchment). */
  public static Item at(Layout l, float px, float py) {
    for (Item i : l.items) {
      if (i.holds(px, py)) {
        return i;
      }
    }
    return null;
  }

  /** Where a delay stands on a slider's track, 0 to 1: the stops evenly spaced, a delay between two between them. */
  public static float place(float delay, float[] stops) {
    int n = stops.length - 1;
    if (!(delay > stops[0])) {
      return 0.0F;
    }
    for (int i = 1; i <= n; i++) {
      if (delay <= stops[i]) {
        return (i - 1 + (delay - stops[i - 1]) / (stops[i] - stops[i - 1])) / n;
      }
    }
    return 1.0F;
  }

  /** The stop nearest to {@code px} on a slider's track. */
  public static float stopAt(Item slider, float px) {
    float[] stops = slider.stops;
    int n = stops.length - 1;
    float t = (px - slider.x0) / (slider.x1 - slider.x0);
    return stops[Math.max(0, Math.min(n, Math.round(t * n)))];
  }

  /**
   * Whether a dragged slider follows a mouse at height {@code py}: not one far above or below it. CommunicationMod's
   * {@code click} command moves the real cursor: a jump in the middle of a drag leaves the slider where it was.
   */
  public static boolean follows(Item slider, float py, float s) {
    return Math.abs(py - slider.cy) <= BAND * s;
  }

  /**
   * The layout with its top right corner at ({@code right}, {@code top}); {@code s}: {@code Settings.scale}; {@code k}:
   * the measures of the panel's text (the scale times its size). Rows: the title; the advisor, the search, the hints; the
   * log and the deck side by side; each delay's label over its slider, and the animations' speed; the banned cards, where there are any.
   */
  public static Layout layout(State st, float right, float top, float s, float k, float[] stops, Measure m) {
    Layout l = new Layout();
    Words w = st.words;
    l.s = s;
    l.w = WIDTH * s;
    l.x = right - l.w;
    float pad = 17.0F * s;
    float row = 25.5F * k;
    float in = l.x + pad;
    float out = right - pad;
    float y = top - 14.0F * k;
    text(l, w.controls, "gold", true, false, in, y, out - in, m);
    text(l, st.controlsKey + w.hide, "dim", false, true, out, y, out - in, m);
    y -= 29.0F * k;

    check(l, Id.ADVISOR, w.advisor, st.advisorKey, !st.autoplay, true, false, in, out, y, row, k, m);
    y -= row;
    check(l, Id.SEARCH, w.search, st.setup.search ? "" : "none yet".equals(st.setup.note) ? w.none : st.setup.note, st.setup.search && st.search, st.setup.search, !st.setup.search, in,
        out, y, row, k, m);
    y -= row;
    // (While the network plays its hints stand on the cards only as long as a delay holds each move: at none they are dim.)
    check(l, Id.HINTS, w.hints, st.hintsKey, st.hints, true, st.autoplay && !(st.combat > 0.0F || st.macro > 0.0F), in, out, y, row, k, m);
    y -= row;
    float mid = in + (out - in) * 0.52F;
    check(l, Id.LOG, w.log, st.logKey, st.log, true, false, in, mid - 12.0F * s, y, row, k, m);
    check(l, Id.DECK, w.deck, st.deckKey, st.deck, true, false, mid, out, y, row, k, m);
    y -= row + 2.0F * k;

    y = slider(l, Id.COMBAT, w.combat, st.combat < 0.0F ? "" : w.seconds(st.combat), st.combat, stops, in, out, y, s, k, m);
    y = slider(l, Id.MACRO, w.macro, st.macro < 0.0F ? "" : w.seconds(st.macro), st.macro, stops, in, out, y, s, k, m);
    y = slider(l, Id.SPEED, w.speed, AnimationSpeed.text(st.speed), st.speed, AnimationSpeed.STOPS, in, out, y, s, k, m);

    for (String line : banned(st.setup.bans, out - in, w, m)) {
      text(l, line, "dim", false, false, in, y, out - in, m);
      y -= 24.0F * k;
    }
    l.y = y - 9.0F * k;
    l.h = top - l.y;
    return l;
  }

  private static Text text(Layout l, String t, String color, boolean bold, boolean right, float x, float y, float room, Measure m) {
    Text d = new Text();
    d.text = t;
    d.color = color;
    d.bold = bold;
    d.right = right;
    d.x = x;
    d.y = y;
    float w = m.width(t, bold);
    d.squeeze = w > room && w > 0.0F ? Math.max(0.5F, room / w) : 1.0F;
    l.texts.add(d);
    return d;
  }

  private static void check(Layout l, Id id, String label, String tail, boolean on, boolean live, boolean dim, float x0, float x1, float y,
      float row, float k, Measure m) {
    Item i = new Item();
    i.id = id;
    i.on = on;
    i.live = live;
    i.dim = dim;
    i.x = x0 - 5.0F * l.s;
    i.w = x1 - x0 + 10.0F * l.s;
    i.y = y - row + 4.0F * k;
    i.h = row;
    i.side = 30.0F * k;
    i.cx = x0 + 9.0F * k;
    i.cy = y - 8.0F * k;
    l.items.add(i);
    float from = x0 + 25.0F * k;
    float gap = 7.0F * k;
    float lw = m.width(label, false);
    float tw = tail.isEmpty() ? 0.0F : m.width(tail, false) + gap;
    float q = Math.min(1.0F, Math.max(0.5F, (x1 - from) / Math.max(1.0F, lw + tw)));
    Text a = text(l, label, dim ? "dim" : "text", false, false, from, y, x1 - from, m);
    a.squeeze = q;
    if (!tail.isEmpty()) {
      Text b = text(l, tail, "dim", false, false, from + (lw + gap) * q, y, x1 - from, m);
      b.squeeze = q;
    }
  }

  private static float slider(Layout l, Id id, String label, String shown, float value, float[] stops, float in, float out, float y, float s, float k,
      Measure m) {
    float room = out - in;
    text(l, label, "text", false, false, in, y, room * 0.72F, m);
    text(l, shown, "gold", false, true, out, y, room * 0.3F, m);
    Item i = new Item();
    i.id = id;
    i.slider = true;
    i.live = value >= 0.0F;
    i.dim = !i.live;
    i.value = value;
    i.stops = stops;
    i.cy = y - 32.5F * k;
    i.x0 = in + 9.0F * s;
    i.x1 = out - 9.0F * s;
    i.knob = i.x0 + place(value, stops) * (i.x1 - i.x0);
    i.x = in - 5.0F * s;
    i.w = room + 10.0F * s;
    i.h = 28.0F * k;
    i.y = i.cy - i.h / 2.0F;
    l.items.add(i);
    return y - 49.0F * k;
  }

  /** The banned cards in at most {@link #BAN_LINES} lines of {@code room}: as many names as fit, then how many more. */
  static List<String> banned(List<String> bans, float room, Words w, Measure m) {
    List<String> out = new ArrayList<>();
    if (bans.isEmpty()) {
      return out;
    }
    String line = w.banned + bans.get(0);
    for (int i = 1; i < bans.size(); i++) {
      String more = "  +" + (bans.size() - i) + w.more;
      boolean last = out.size() == BAN_LINES - 1;
      String next = line + w.comma + bans.get(i);
      if (m.width(next + (last && i < bans.size() - 1 ? more : ""), false) <= room) {
        line = next;
      } else if (last) {
        line += more;
        break;
      } else {
        out.add(line + w.comma.trim());
        line = bans.get(i);
      }
    }
    out.add(line);
    return out;
  }

  /**
   * One mouse button, and whether its press is the panel's: a press that begins on the panel is the panel's until the
   * button is up again, wherever the mouse goes meanwhile and wherever it is let go; a press that began elsewhere (a card
   * dragged over the panel) stays the game's. {@link ControlClicks} withholds the button from the game while {@link
   * #step} says so: the game then goes on as if nobody had touched it.
   */
  public static final class Button {
    private boolean was;
    private boolean held;
    /** Of the last {@link #step}: whether a press of the panel's began (any before it is over), and whether the panel's press is over. */
    public boolean began;
    public boolean ended;

    /**
     * The button at one look: {@code down} now; {@code touched}, {@code let}: a press, a release since the last look (the
     * input events': a click shorter than a frame has both and is never seen down); {@code over}: the mouse on the
     * panel. True: the game must not see the button, nor those events.
     */
    public boolean step(boolean down, boolean touched, boolean let, boolean over) {
      boolean press = touched || (down && !was);
      was = down;
      began = false;
      ended = false;
      if (held && touched && (!let || !down)) {
        held = false;  // (a new press, the last one's release never seen: the window had lost the mouse; or a whole click since)
        ended = !over;
      }
      if (held) {
        if (down && !let) {
          return true;
        }
        held = down && touched;  // (let go and pressed again between two looks: the panel's still, the mouse has not gone far)
        began = held && over;
        ended = !held;
        return true;
      }
      if (!press || !over) {
        return false;
      }
      began = true;
      held = down || !let;  // (a click over within the frame is over already)
      ended = !held;
      return true;
    }
  }
}
