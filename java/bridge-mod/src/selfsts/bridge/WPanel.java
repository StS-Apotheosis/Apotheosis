package selfsts.bridge;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;

/**
 * The win-probability panel (version 10; the agent's side is python/sts_bridge/wtrack.py): the predicted probability
 * that the run kills the Heart as a sparkline, with the latest value as text ({@code Win 91.2%}). The agent chooses the
 * points (W(y) at each map selection screen the run has reached; since 2026-11-17 also the win-probability V at each of
 * the player's turn starts in a fight, and the run's end) and thins a series past {@link #MAX_POINTS} itself: the panel
 * draws what it is sent. This class is the payload and the geometry alone, no drawing and nothing of the game's (so
 * {@code check/HudCheck.java} can draw the same layout without a window); {@link HudOverlay} draws it.
 *
 * <p>The payload's {@code w}: {@code p} the probabilities in order (each in [0, 1], at most {@link #MAX_POINTS}),
 * {@code act} each point's act (the same length), {@code lo} and {@code hi} the y-range (the agent's rule: the series'
 * own range widened about its middle to at least 10 points, inside [0, 1]), {@code lo_text} and {@code hi_text} its
 * labels, {@code text} the latest value as shown, {@code label} its label. Anything else is malformed ({@link #parse}
 * returns null).
 *
 * <p>The layout, in the measures of the HUD's text ({@code k = Settings.scale * HudOverlay.FONT_SCALE}): one row in a
 * box of {@link #width} by {@link #height}: the value ({@code Win 91.2%}) at the left, centred on the box's middle, the
 * chart in the middle, the range's labels in a column at its right (the top label at the chart's top, the bottom one at
 * its bottom). One row keeps the box short: at the overlay's anchor (below the relic row) its bottom stays above the map
 * screen's legend (J:map/Legend.java:18-19, 143-144: its parchment's top at about 825 of 1080 at any scale), while a
 * stacked layout reached into it. Points are evenly spaced over the chart's width (the first at its left edge, the
 * latest at its right edge; a single point at the right), y linear in p over [lo, hi]; an act boundary is marked midway
 * between the last point of an act and the first of the next.
 */
public final class WPanel {
  static final int MAX_POINTS = 256;
  static final int MAX_TEXT = 24;
  /** The box's measures in units of k (class docs). */
  static final float PAD_X = 18.0F;
  static final float PAD_Y = 12.0F;
  static final float TEXT_W = 112.0F;
  static final float GAP_X = 10.0F;
  static final float CHART_W = 166.0F;
  static final float CHART_H = 44.0F;
  static final float LABEL_GAP = 8.0F;
  static final float LABEL_W = 50.0F;  // ("100%" in the body font, with room)

  final float[] p;
  final int[] act;
  final float lo;
  final float hi;
  final String loText;
  final String hiText;
  final String text;
  final String label;

  private WPanel(float[] p, int[] act, float lo, float hi, String loText, String hiText, String text, String label) {
    this.p = p;
    this.act = act;
    this.lo = lo;
    this.hi = hi;
    this.loText = loText;
    this.hiText = hiText;
    this.text = text;
    this.label = label;
  }

  /** The payload's {@code w} as a panel, or null when it is not one (class docs; any exception: null). */
  public static WPanel parse(JsonElement e) {
    try {
      JsonObject o = e.getAsJsonObject();
      JsonArray ps = o.getAsJsonArray("p");
      JsonArray acts = o.getAsJsonArray("act");
      int n = ps.size();
      if (n == 0 || n > MAX_POINTS || acts.size() != n) {
        return null;
      }
      float[] p = new float[n];
      int[] act = new int[n];
      for (int i = 0; i < n; i++) {
        p[i] = ps.get(i).getAsFloat();
        act[i] = acts.get(i).getAsInt();
        if (!(p[i] >= 0.0F && p[i] <= 1.0F)) {
          return null;
        }
      }
      float lo = o.get("lo").getAsFloat();
      float hi = o.get("hi").getAsFloat();
      if (!(lo >= 0.0F && hi <= 1.0F && hi > lo)) {
        return null;
      }
      return new WPanel(p, act, lo, hi, text(o, "lo_text"), text(o, "hi_text"), text(o, "text"), text(o, "label"));
    } catch (Exception ex) {
      return null;
    }
  }

  private static String text(JsonObject o, String key) {
    String t = o.get(key).getAsString();
    t = t.length() > MAX_TEXT ? t.substring(0, MAX_TEXT) : t;
    return t.replace("[", "[[");  // the tip fonts read libGDX colour markup: a bracket must be doubled to print
  }

  /** The box's width in units of k. */
  public static float width() {
    return PAD_X + TEXT_W + GAP_X + CHART_W + LABEL_GAP + LABEL_W + PAD_X;
  }

  /** The box's height in units of k. */
  public static float height() {
    return PAD_Y + CHART_H + PAD_Y;
  }

  /**
   * The geometry in screen pixels (libGDX's: y up) for a box whose top is {@code top} and right edge {@code right}, at
   * {@code k} pixels per unit: {@code x, y, w, h} the box (y its bottom), {@code textX} the value's left and {@code midY}
   * the row's middle (the value is centred on it), {@code cx0, cy0, cx1, cy1} the chart, {@code labelX} the range
   * labels' right edge, {@code px, py} the points and {@code marks} the act boundaries' x.
   */
  public Layout layout(float right, float top, float k) {
    Layout l = new Layout();
    l.w = width() * k;
    l.h = height() * k;
    l.x = right - l.w;
    l.y = top - l.h;
    l.midY = l.y + 0.5F * l.h;
    l.textX = l.x + PAD_X * k;
    l.cx0 = l.textX + (TEXT_W + GAP_X) * k;
    l.cx1 = l.cx0 + CHART_W * k;
    l.cy0 = l.y + PAD_Y * k;
    l.cy1 = l.cy0 + CHART_H * k;
    l.labelX = l.x + l.w - PAD_X * k;
    int n = p.length;
    l.px = new float[n];
    l.py = new float[n];
    for (int i = 0; i < n; i++) {
      l.px[i] = n == 1 ? l.cx1 : l.cx0 + (l.cx1 - l.cx0) * i / (n - 1);
      float f = (p[i] - lo) / (hi - lo);
      l.py[i] = l.cy0 + (l.cy1 - l.cy0) * Math.max(0.0F, Math.min(1.0F, f));
    }
    int marks = 0;
    for (int i = 1; i < n; i++) {
      if (act[i] != act[i - 1]) {
        marks++;
      }
    }
    l.marks = new float[marks];
    for (int i = 1, m = 0; i < n; i++) {
      if (act[i] != act[i - 1]) {
        l.marks[m++] = 0.5F * (l.px[i - 1] + l.px[i]);
      }
    }
    return l;
  }

  /** {@link #layout}'s result. */
  public static final class Layout {
    public float x, y, w, h;
    public float textX, midY, labelX;
    public float cx0, cy0, cx1, cy1;
    public float[] px, py, marks;
  }

  /** The panel as text (the check): its value, label, range and points. */
  public String label() {
    return label;
  }

  public String text() {
    return text;
  }

  public String loText() {
    return loText;
  }

  public String hiText() {
    return hiText;
  }

  public String describe() {
    StringBuilder b = new StringBuilder();
    b.append(label).append(' ').append(text).append(" [").append(loText).append(", ").append(hiText).append("] ");
    for (int i = 0; i < p.length; i++) {
      b.append(i == 0 ? "" : ",").append(act[i]).append(':').append(p[i]);
    }
    return b.toString();
  }
}
