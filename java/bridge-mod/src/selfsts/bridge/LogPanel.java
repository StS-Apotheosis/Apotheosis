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
 * oldest rows go first), {@code width} the panel's width in the text's measures, {@code y} its top as a fraction of
 * the window's height (absent: below the relic row), {@code on_screens} whether it also shows over a full screen
 * (the map, a reward, a shop: off by default, where it would cover cards or map nodes).
 *
 * <p>This class is the payload and the line layout (columns for the floor and the room, the text wrapped by measured
 * width); nothing of the game's. {@link HudOverlay} draws it at the top left and {@link Advisor} reads the key that
 * hides it ({@code -Dselfsts.log.key}, default {@code L}).
 */
final class LogPanel {
  static final int MAX_ROWS = 32;
  static final int MAX_ROW_LINES = 6;
  static final int MAX_SEGMENTS = 16;
  static final int MAX_TEXT = 160;

  /** One room. */
  static final class Row {
    String floor = "";
    String room = "";
    String roomColor = "dim";
    final List<HudOverlay.Line> lines = new ArrayList<>();
    boolean fresh;
    /** The win probability at the floor's end and its change (version 17), or null. */
    String win;
    String change;
    String changeColor = "text";
  }

  /** One drawn line: the row's floor and room on its first line, then the text's segments. */
  static final class Drawn {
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
  float width = 600.0F;
  boolean onScreens;
  float y = -1.0F;

  /** The layout, made once per payload and scale ({@link #layout}). */
  List<Drawn> drawn;
  float floorW;
  float roomW;
  float textW;
  /** The win column's two parts (0: no row tells a win probability) and the space between them. */
  float winW;
  float changeW;
  float winGap;
  float laidAt;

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
        r.floor = ro.has("f") ? clip(ro.get("f").getAsString(), 4) : "";
        JsonArray room = ro.getAsJsonArray("room");
        r.room = clip(room.get(0).getAsString(), 24).replace("[", "[[");
        r.roomColor = room.size() > 1 ? room.get(1).getAsString() : "dim";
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
   * Lays the rows out for a text column of at most {@code maxText} (the panel's width less its columns): each row's
   * lines wrapped at spaces by measured width, a wrapped line's continuation indented; the floor shown on the first
   * kept row of each floor, with the floor's win probability; and the oldest rows dropped until at most {@link
   * #maxLines} lines are left (a single row longer than that keeps its first lines). The win column's width comes off
   * the text's.
   */
  void layout(Measure m, float panelW, float padX, float gap, float scale) {
    if (drawn != null && laidAt == scale) {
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
    List<List<Drawn>> perRow = new ArrayList<>();
    for (Row r : rows) {
      List<Drawn> out = new ArrayList<>();
      for (HudOverlay.Line line : r.lines) {
        wrap(line, r, m, maxText, indent, out);
      }
      if (!out.isEmpty()) {
        out.get(0).room = r.room;
        out.get(0).roomColor = r.roomColor;
        out.get(0).floor = r.floor;
        out.get(0).win = r.win;
        out.get(0).change = r.change;
        out.get(0).changeColor = r.changeColor;
      }
      perRow.add(out);
    }
    int total = 0;
    int first = perRow.size();
    while (first > 0 && (total + perRow.get(first - 1).size() <= maxLines || first == perRow.size())) {
      first--;
      total += perRow.get(first).size();
    }
    List<Drawn> all = new ArrayList<>();
    String lastFloor = null;
    for (int i = first; i < perRow.size(); i++) {
      List<Drawn> out = perRow.get(i);
      if (!out.isEmpty()) {
        Drawn head = out.get(0);
        if (head.floor != null && head.floor.equals(lastFloor)) {
          head.floor = null;  // (said on the floor's first kept row, as its win probability)
          head.win = null;
          head.change = null;
        } else {
          lastFloor = head.floor;
        }
      }
      for (Drawn d : out) {
        if (all.size() < maxLines) {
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
  }

  private static void wrap(HudOverlay.Line line, Row r, Measure m, float maxText, float indent, List<Drawn> out) {
    Drawn cur = new Drawn();
    cur.fresh = r.fresh;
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
          cur.fresh = r.fresh;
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
