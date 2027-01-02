package selfsts.bridge;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import java.util.ArrayList;
import java.util.List;

/**
 * The log panel (version 14; the agent's side is python/sts_bridge/recent.py): the run's last rooms, what happened in
 * each and what was chosen, as the summary printed after a run tells them. Under autoplay the choices between fights
 * (a card reward, rest or smith, an event's option) pass too fast to read; this keeps them on screen for the fight
 * that follows.
 *
 * <p>The payload ({@code log} inside the advisor's {@code adv}): {@code {"rows": [{"f": floor, "room": [text, colour],
 * "lines": [[[text, colour], ...], ...], "new": bool, "w": [value, change, colour]}, ...], "title", "max_lines",
 * "width", "on_screens", "y"}}. A row is one room; its lines are segments in the overlay's colours ({@link
 * HudOverlay#color}). {@code new} marks the newest floor's rows (drawn at full strength, the older ones dimmer).
 * {@code w} (version 17; the user, 2026-11-19) is the win probability at the floor's end and its change from the
 * floor before, as text ({@code 94.8%}, {@code +9.8}): drawn once a floor, on the line that names the floor, in a
 * column of its own at the panel's right. {@code max_lines} bounds the drawn lines (the
 * oldest rows go first), {@code width} the panel's width in the text's measures (the same whatever the lines hold, since version 35), {@code y} its top as a fraction of
 * the window's height (absent: below the relic row), {@code on_screens} whether it also shows over a full screen
 * (the map, a reward, a shop: off by default, where it would cover cards or map nodes).
 *
 * <p>This class is the payload and the line layout (columns for the floor and the room, the text wrapped by measured
 * width); nothing of the game's. {@link HudOverlay} draws it at the top left and {@link Advisor} reads the key that
 * hides it ({@code -Dselfsts.log.key}, default {@code L}).
 */
public final class LogPanel {
  static final int MAX_ROWS = 32;
  /** The rows kept of a run ({@link #join}): a run has about a hundred. */
  static final int MAX_KEPT = 400;
  static final int MAX_ROW_LINES = 6;
  static final int MAX_SEGMENTS = 16;
  static final int MAX_TEXT = 160;

  /** One room. */
  static final class Row {
    /** Its number in the run (the payload's {@code n}; version 35), or -1: a row that is not kept. */
    int n = -1;
    String floor = "";
    String room = "";
    String roomColor = "dim";
    final List<HudOverlay.Line> lines = new ArrayList<>();
    boolean fresh;
    /** The win probability at the floor's end and its change (version 17), or null. */
    String win;
    String change;
    String changeColor = "text";
    /** How many of its last lines say what the network would have chosen (the payload's {@code notes}): not shown while the hints are hidden. */
    int notes;
    /** Its lines as last wrapped, and for which width and scale (kept: a payload brings a few new rows, and every old one again). */
    List<Drawn> wrapped;
    float wrappedFor;
    float wrappedAt;
  }

  /** One drawn line: the row's floor and room on its first line, then the text's segments. */
  static final class Drawn {
    /** The row whose first line this is, or null. */
    Row head;
    /** Of a note ({@link Row#notes}). */
    boolean note;
    String floor;
    String room;
    String roomColor;
    /** On the line that names a floor: its win probability and the change (null: none told). */
    String win;
    String change;
    String changeColor;
    final List<String> texts = new ArrayList<>();
    final List<String> colors = new ArrayList<>();
    boolean fresh;
    float width;
  }

  /** How a string measures in the panel's font. */
  interface Measure {
    float width(String text);
  }

  final List<Row> rows = new ArrayList<>();
  String title = "Last rooms";
  int maxLines = 9;
  float width = 636.0F;
  boolean onScreens;
  /** Transparent over a full screen, where it is otherwise not drawn ({@code HudOverlay.renderLog}). */
  boolean faint;
  float y = -1.0F;

  /** The layout, made once per payload and scale ({@link #layout}): every line of every row; {@link #view} says which are shown. */
  List<Drawn> drawn;
  float floorW;
  float roomW;
  float textW;
  /** The win column's two parts (0: no row tells a win probability) and the space between them. */
  float winW;
  float changeW;
  float winGap;
  float laidAt;
  private boolean laidHints;

  /** The rows told so far by number, whatever payload told them ({@link #join}). */
  private static final java.util.TreeMap<Integer, Row> KEPT = new java.util.TreeMap<>();

  /**
   * The payload's rows with every row told before them (version 35): a datagram holds the newest rooms alone, and the panel
   * scrolls through the run. A row told again replaces its old self (its win probability comes late); rows past the payload's
   * newest are another run's, and go. (While the hints are hidden the agent leaves its notes out, and rows of nothing else: what
   * was told of them before is kept, and not shown: {@link Row#notes}.) A payload without numbers is left as it is. The listener's thread.
   */
  static LogPanel join(LogPanel p) {
    if (p == null) {
      return null;
    }
    for (Row r : p.rows) {
      if (r.n < 0) {
        return p;
      }
    }
    synchronized (KEPT) {
      for (Row r : p.rows) {
        KEPT.put(r.n, r);
      }
      KEPT.tailMap(p.rows.get(p.rows.size() - 1).n, false).clear();
      while (KEPT.size() > MAX_KEPT) {
        KEPT.pollFirstEntry();
      }
      for (Row r : KEPT.headMap(p.rows.get(0).n, false).values()) {
        r.fresh = false;
      }
      p.rows.clear();
      p.rows.addAll(KEPT.values());
    }
    return p;
  }

  /** The first line shown when nobody has scrolled: the newest lines. */
  int rest() {
    return Math.max(0, drawn.size() - maxLines);
  }

  /** The lines shown from {@code from} on, each floor named (with its win probability) on the first of its rows that is shown. */
  List<Drawn> view(int from) {
    int first = Math.max(0, Math.min(from, rest()));
    List<Drawn> out = drawn.subList(first, Math.min(drawn.size(), first + maxLines));
    String last = null;
    for (Drawn d : out) {
      boolean named = d.head != null && !d.head.floor.equals(last);
      d.floor = named ? d.head.floor : null;
      d.win = named ? d.head.win : null;
      d.change = named ? d.head.change : null;
      if (d.head != null) {
        last = d.head.floor;
      }
    }
    return out;
  }

  /**
   * Where the panel is scrolled to (version 35; the user, 2027-01-01): the newest lines, or, once the wheel or the bar has moved
   * it, a line of the run that stays where it is while rooms are added. It goes back to the newest by itself when the
   * mouse has been away for {@link #AWAY} seconds: nobody watches an old floor unawares. Game thread.
   */
  public static final class Scroll {
    public static final float AWAY = 10.0F;
    /** The lines a notch of the wheel moves. */
    public static final int NOTCH = 2;
    private int top = -1;
    private float away;
    /** Where in the thumb the mouse took it, from its top, or -1: not held. */
    private float grip = -1.0F;

    /** The first line to show of {@code total}, {@code shown} at a time. */
    public int from(int total, int shown) {
      int rest = Math.max(0, total - shown);
      if (top >= rest && grip < 0.0F) {
        top = -1;
      }
      return top < 0 ? rest : Math.min(top, rest);
    }

    /** A notch of the wheel. */
    public void wheel(boolean up, int total, int shown) {
      int now = from(total, shown);
      top = Math.max(0, now + (up ? -NOTCH : NOTCH));
      from(total, shown);
      away = 0.0F;
    }

    /** A frame: {@code over}: the mouse is on the panel. */
    public void tick(boolean over, float seconds) {
      away = over || grip >= 0.0F ? 0.0F : away + seconds;
      if (away >= AWAY) {
        top = -1;
      }
    }

    /** How far the thumb's top is below the track's; the thumb is {@code high}, whatever there is to scroll (the game's own). */
    public float thumbAt(float track, float high, int total, int shown) {
      int rest = Math.max(1, total - shown);
      return (track - high) * from(total, shown) / rest;
    }

    /** The bar pressed {@code down} below the track's top: the thumb is taken where it was hit, or comes to the mouse. */
    public void take(float down, float track, float high, int total, int shown) {
      float at = thumbAt(track, high, total, shown);
      grip = down >= at && down <= at + high ? down - at : high / 2.0F;
      drag(down, track, high, total, shown);
    }

    public void drag(float down, float track, float high, int total, int shown) {
      float free = track - high;
      if (grip < 0.0F || free <= 0.0F) {
        return;
      }
      top = Math.round(Math.max(0.0F, Math.min(1.0F, (down - grip) / free)) * Math.max(0, total - shown));
      away = 0.0F;
    }

    public void letGo() {
      grip = -1.0F;
    }

    public boolean held() {
      return grip >= 0.0F;
    }
  }

  static LogPanel parse(JsonElement e) {
    try {
      JsonObject o = e.getAsJsonObject();
      LogPanel p = new LogPanel();
      for (JsonElement re : o.getAsJsonArray("rows")) {
        if (p.rows.size() >= MAX_ROWS) {
          break;
        }
        JsonObject ro = re.getAsJsonObject();
        Row r = new Row();
        r.n = ro.has("n") ? ro.get("n").getAsInt() : -1;
        r.floor = ro.has("f") ? clip(ro.get("f").getAsString(), 4) : "";
        JsonArray room = ro.getAsJsonArray("room");
        r.room = clip(room.get(0).getAsString(), 24).replace("[", "[[");
        r.roomColor = room.size() > 1 ? room.get(1).getAsString() : "dim";
        r.notes = ro.has("notes") ? ro.get("notes").getAsInt() : 0;
        r.fresh = ro.has("new") && ro.get("new").getAsBoolean();
        try {  // (a win that is not as told above costs the row its win, not the panel its rows)
          if (ro.has("w") && ro.get("w").isJsonArray() && ro.getAsJsonArray("w").size() > 0) {
            JsonArray w = ro.getAsJsonArray("w");
            String win = clip(w.get(0).getAsString(), 8).replace("[", "[[");
            String change = w.size() > 1 && !w.get(1).isJsonNull() && !w.get(1).getAsString().isEmpty()
                ? clip(w.get(1).getAsString(), 8).replace("[", "[[") : null;
            String changeColor = w.size() > 2 && !w.get(2).isJsonNull() ? w.get(2).getAsString() : "text";
            r.win = win;
            r.change = change;
            r.changeColor = changeColor;
          }
        } catch (Exception ex) {
          r.win = null;
          r.change = null;
        }
        for (JsonElement le : ro.getAsJsonArray("lines")) {
          if (r.lines.size() >= MAX_ROW_LINES) {
            break;
          }
          HudOverlay.Line line = new HudOverlay.Line();
          for (JsonElement se : le.getAsJsonArray()) {
            if (line.texts.size() >= MAX_SEGMENTS) {
              break;
            }
            JsonArray seg = se.getAsJsonArray();
            // The fonts read libGDX colour markup: a bracket must be doubled to print.
            line.texts.add(clip(seg.get(0).getAsString(), MAX_TEXT).replace("[", "[["));
            line.colors.add(seg.size() > 1 ? seg.get(1).getAsString() : "text");
          }
          if (!line.texts.isEmpty()) {
            r.lines.add(line);
          }
        }
        r.notes = Math.max(0, r.notes - (ro.getAsJsonArray("lines").size() - r.lines.size()));
        if (!r.lines.isEmpty()) {
          p.rows.add(r);
        }
      }
      if (o.has("title")) {
        p.title = o.get("title").isJsonNull() ? null : clip(o.get("title").getAsString(), 40);
      }
      if (o.has("max_lines")) {
        p.maxLines = Math.max(1, Math.min(40, o.get("max_lines").getAsInt()));
      }
      if (o.has("width")) {
        p.width = Math.max(200.0F, Math.min(1200.0F, o.get("width").getAsFloat()));
      }
      if (o.has("on_screens")) {
        p.onScreens = o.get("on_screens").getAsBoolean();
      }
      if (o.has("faint")) {
        p.faint = o.get("faint").getAsBoolean();
      }
      if (o.has("y")) {
        p.y = o.get("y").getAsFloat();
      }
      return p.rows.isEmpty() ? null : p;
    } catch (Exception ex) {
      return null;
    }
  }

  private static String clip(String s, int n) {
    return s.length() > n ? s.substring(0, n) : s;
  }

  /** The payload as text (the check): the title, then a line per row, {@code floor room[*] [win change] | line / line}. */
  String describe() {
    StringBuilder b = new StringBuilder();
    b.append(title).append(" max=").append(maxLines);
    for (Row r : rows) {
      b.append('\n').append(r.floor).append(' ').append(r.room).append(r.fresh ? "*" : "")
          .append(r.win == null ? "" : " [" + r.win + (r.change == null ? "" : " " + r.change) + "]").append(" |");
      for (int i = 0; i < r.lines.size(); i++) {
        b.append(i == 0 ? " " : " / ");
        HudOverlay.Line l = r.lines.get(i);
        for (int j = 0; j < l.texts.size(); j++) {
          b.append(l.texts.get(j));
        }
      }
    }
    return b.toString();
  }

  /**
   * Lays every row out for a text column of at most {@code maxText} (the panel's width less its columns): each row's
   * lines wrapped at spaces by measured width, a wrapped line's continuation indented. Which {@link #maxLines} of them are
   * shown, and where a floor is named, {@link #view} says. The win column's width comes off the text's.
   */
  void layout(Measure m, float panelW, float padX, float gap, float scale, boolean hints) {
    if (drawn != null && laidAt == scale && laidHints == hints) {
      return;
    }
    floorW = 0.0F;
    roomW = 0.0F;
    winW = 0.0F;
    changeW = 0.0F;
    for (Row r : rows) {
      floorW = Math.max(floorW, m.width(r.floor));
      roomW = Math.max(roomW, m.width(r.room));
      winW = Math.max(winW, r.win == null ? 0.0F : m.width(r.win));
      changeW = Math.max(changeW, r.change == null ? 0.0F : m.width(r.change));
    }
    winGap = changeW > 0.0F ? m.width(" ") : 0.0F;
    float winCol = winW > 0.0F ? gap + winW + winGap + changeW : 0.0F;
    float maxText = Math.max(120.0F * scale, panelW - 2.0F * padX - floorW - roomW - 2.0F * gap - winCol);
    float indent = m.width("   ");
    List<Drawn> all = new ArrayList<>();
    for (Row r : rows) {
      if (r.wrapped == null || r.wrappedFor != maxText || r.wrappedAt != scale) {
        List<Drawn> out = new ArrayList<>();
        for (int i = 0; i < r.lines.size(); i++) {
          int from = out.size();
          wrap(r.lines.get(i), m, maxText, indent, out);
          for (Drawn d : out.subList(from, out.size())) {
            d.note = i >= r.lines.size() - r.notes;
          }
        }
        if (!out.isEmpty()) {
          out.get(0).head = r;
          out.get(0).room = r.room;
          out.get(0).roomColor = r.roomColor;
          out.get(0).changeColor = r.changeColor;
        }
        r.wrapped = out;
        r.wrappedFor = maxText;
        r.wrappedAt = scale;
      }
      for (Drawn d : r.wrapped) {
        d.fresh = r.fresh;
        if (hints || !d.note) {
          all.add(d);
        }
      }
    }
    textW = 0.0F;
    for (Drawn d : all) {
      textW = Math.max(textW, d.width);
    }
    drawn = all;
    laidAt = scale;
    laidHints = hints;
  }

  private static void wrap(HudOverlay.Line line, Measure m, float maxText, float indent, List<Drawn> out) {
    Drawn cur = new Drawn();
    float x = 0.0F;
    for (int j = 0; j < line.texts.size(); j++) {
      String color = line.colors.get(j);
      // Words with the space that follows them, so a break falls between words.
      for (String word : line.texts.get(j).split("(?<= )")) {
        if (word.isEmpty()) {
          continue;
        }
        float w = m.width(word);
        if (x + w > maxText && x > indent + 0.5F) {
          cur.width = x;
          out.add(cur);
          cur = new Drawn();
          cur.texts.add("   ");
          cur.colors.add("text");
          x = indent;
        }
        int last = cur.texts.size() - 1;
        if (last >= 0 && cur.colors.get(last).equals(color)) {
          cur.texts.set(last, cur.texts.get(last) + word);
        } else {
          cur.texts.add(word);
          cur.colors.add(color);
        }
        x += w;
      }
    }
    cur.width = x;
    out.add(cur);
  }
}
