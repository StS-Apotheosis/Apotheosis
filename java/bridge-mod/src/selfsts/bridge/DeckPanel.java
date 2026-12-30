package selfsts.bridge;

import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;

/**
 * The deck panel (version 15): the cards the player holds, one name each with its count ({@code Strike x4}), in
 * columns. In a fight the cards still in play (the hand, the draw pile and the discard pile, with a card being played),
 * elsewhere the run's deck. The mod reads the piles itself each frame ({@link HudOverlay}): the list is the game's own,
 * live through a card's play, and the agent sends only how to draw it.
 *
 * <p>The payload ({@code deck} inside the advisor's {@code adv}; absent: no panel): {@code {"scale", "min_scale", "sort",
 * "upgraded", "title", "rows", "rare", "uncommon", "intents"}}. {@code scale} is the text's size against the other
 * panels' (0.9: the user's, 2026-11-19), {@code min_scale} the size it may shrink to where the place is too small for
 * the list (0.76; {@link #fit}); {@code
 * sort} is {@code "rarity"} (rare cards, uncommon, common, then the starter's and the special ones, then status and
 * curse cards; each by name), {@code "name"} (by name, status and curse cards last) or {@code "type"} (attacks, skills,
 * powers, statuses, curses, each by name); {@code upgraded} says how an upgraded card is told: {@code "bold"} (its whole
 * name in green and in the bold face, over its rarity's tint: the user's choice, 2026-11-19), {@code "name"} (in green,
 * as on the game's cards), {@code "plus"} (its plus sign alone in green) or {@code "none"}; {@code title} is
 * the first cell's word, drawn in the panels' title face (it is followed by the number of cards; null: no such cell); {@code rows} bounds the rows (0:
 * as many as the place holds); {@code rare} and {@code uncommon} are the tints of those cards' names (hex RRGGBB);
 * {@code intents} says when the column in a fight leaves a monster's intent free: {@code "playing"} (while the human
 * plays), {@code "always"} or {@code "never"}.
 *
 * <p>This class is the payload, the list ({@link Tally}) and the layout ({@link #fit}); nothing of the game's.
 *
 * <p><b>The layout is steady</b> (the user, 2026-11-19: a panel as wide as its text, its columns as wide as their
 * widest names, moved and flowed anew with every card played). The panel fills its span from edge to edge, whatever
 * it holds. Its columns are equally wide, as many as the span holds of a reference name ({@link #REF}) in the bold
 * face at the text's size: nothing of the list decides their number or their place. A name wider than its cell runs into the gap beside
 * it, then is drawn narrower (to {@link #MIN_SQUEEZE}), then cut short.
 *
 * <p>The cells fill the panel along its long side. The band, wide and low, is filled across, row after row: a name
 * that comes or goes moves the names after it by one cell and no other, and the rows grow downward. The right column
 * (two names a row, tall, no wider than {@link #columnWidth}) is filled down, column after column (the user, 2026-11-19): the rare cards head the first
 * column, the uncommon ones follow, and the second column goes on where the first ends.
 *
 * <p>The column stands at the window's right in a fight too (the user, 2026-11-19: "the two column layout (so narrower
 * but potentially taller) is better, even if it covers up the enemy sometimes"). While the human plays it does not
 * hide what an enemy is about to do: the cells that would stand on a monster's intent are left empty ({@link #grid}'s
 * holes), the list goes on below them, and the overlay draws that intent again over the panel. While the network
 * plays the list is whole and the intent under it covered (the user, 2026-11-19, of the gap: "maybe it's fine to have
 * [it] be covered up"); the style's {@code intents} sets either for both.
 *
 * <p>The span is the whole band between the panels beside it. Where a monster or its intent stands in the band the
 * rows end above it, and the text steps down to the style's smallest before an attack, a skill or a power is left out
 * ({@link #fit}); only where no size shows them all does the panel take the part of the band the monsters leave free
 * that shows the most (the last cell then counts the names left out: status and curse cards, the last of the list,
 * first). Within a room a choice once made is kept while it still shows them all.
 */
public final class DeckPanel {
  static final int MAX_NAME = 40;
  static final int MAX_CELLS = 120;
  /**
   * A column is at least as wide as this text in the bold face (an upgraded card's). Measured in the panel's regular
   * font at 22 pixels: 127, against 118 for {@code Shrug It Off+}, 143 for {@code Ghostly Armor+} and 155 for {@code
   * Feel No Pain+ x2}, the long names of an ordinary deck; the bold face is about 8% wider. The band from the log
   * panel to the window's right edge then holds eight columns at the text's own size, each wide enough for those
   * names with the gap beside it.
   */
  public static final String REF = "Feel No Pain+";
  /** The narrowest a name is drawn against its own width before it is cut short. */
  public static final float MIN_SQUEEZE = 0.8F;

  /** How to draw the panel (the payload). */
  public static final class Style {
    public float scale = 0.9F;
    public float minScale = 0.76F;
    /** 0 by rarity, 1 by name, 2 by type. */
    public int sort;
    /** How an upgraded card is told: 3 its whole name in green and bold, 2 in green, 1 its plus sign alone, 0 not at all. */
    public int upgraded = 3;
    public String title = "Deck";
    public int rows;
    /** The tints of a rare and an uncommon card's name (hex RRGGBB). */
    public String rare = "f1d27c";
    public String uncommon = "9fd4ee";
    /** When the column's cells leave a monster's intent free: 2 always, 1 while the human plays, 0 never. */
    public int intents = 1;

    /** Two styles that draw alike hash alike (a payload repeated each second lays nothing out again). */
    @Override
    public int hashCode() {
      return describe().hashCode();
    }

    @Override
    public boolean equals(Object o) {
      return o instanceof Style && ((Style) o).describe().equals(describe());
    }

    public static Style parse(JsonElement e) {
      try {
        JsonObject o = e.getAsJsonObject();
        Style s = new Style();
        if (o.has("scale")) {
          s.scale = Math.max(0.5F, Math.min(1.5F, o.get("scale").getAsFloat()));
        }
        if (o.has("min_scale")) {
          s.minScale = Math.max(0.5F, Math.min(1.5F, o.get("min_scale").getAsFloat()));
        }
        if (o.has("sort")) {
          String by = o.get("sort").getAsString();
          s.sort = "name".equals(by) ? 1 : "type".equals(by) ? 2 : 0;
        }
        if (o.has("upgraded")) {
          String u = o.get("upgraded").getAsString();
          s.upgraded = "bold".equals(u) ? 3 : "name".equals(u) ? 2 : "plus".equals(u) ? 1 : 0;
        }
        if (o.has("title")) {
          s.title = o.get("title").isJsonNull() ? null : clip(o.get("title").getAsString(), 24);
          if (s.title != null && s.title.isEmpty()) {
            s.title = null;
          }
        }
        if (o.has("rows")) {
          s.rows = Math.max(0, Math.min(60, o.get("rows").getAsInt()));
        }
        if (o.has("rare") && hex(o.get("rare").getAsString())) {
          s.rare = o.get("rare").getAsString().toLowerCase();
        }
        if (o.has("uncommon") && hex(o.get("uncommon").getAsString())) {
          s.uncommon = o.get("uncommon").getAsString().toLowerCase();
        }
        if (o.has("intents")) {
          String when = o.get("intents").getAsString();
          s.intents = "always".equals(when) ? 2 : "playing".equals(when) ? 1 : 0;
        }
        return s;
      } catch (Exception ex) {
        return null;
      }
    }

    /** The style as text (the check). */
    public String describe() {
      return "scale=" + scale + (minScale < scale ? ".." + minScale : "") + " sort=" + (sort == 1 ? "name" : sort == 2 ? "type" : "rarity")
          + " upgraded=" + (upgraded == 3 ? "bold" : upgraded == 2 ? "name" : upgraded == 1 ? "plus" : "none") + " title=" + title
          + " rows=" + rows
          + " rare=" + rare + " uncommon=" + uncommon + " intents=" + (intents == 2 ? "always" : intents == 1 ? "playing" : "never");
    }
  }

  private static boolean hex(String s) {
    return s.matches("[0-9a-fA-F]{6}");
  }

  private static String clip(String s, int n) {
    return s.length() > n ? s.substring(0, n) : s;
  }

  /** One name of the list. */
  public static final class Entry {
    public String name;
    public int count;
    /** The card's type, in the game's order: attack, skill, power, status, curse. */
    public int type;
    public int upgrades;
    /** 0 rare, 1 uncommon, 2 common, 3 any other (the starter's cards, the special ones). */
    public int rarity;
    public String base;
  }

  /** The cards counted by name, in the order they were added. */
  public static final class Tally {
    private final LinkedHashMap<String, Entry> seen = new LinkedHashMap<>();
    public int cards;

    public void add(String name, int type, int upgrades, int rarity) {
      if (name == null || name.isEmpty()) {
        return;
      }
      cards++;
      Entry e = seen.get(name);
      if (e == null) {
        e = new Entry();
        e.name = clip(name, MAX_NAME);
        e.type = type;
        e.upgrades = upgrades;
        e.rarity = rarity;
        // An upgraded card's name ends in + (Searing Blow's in +N): it sorts with its plain card, after it.
        e.base = name.replaceAll("\\+\\d*$", "").toLowerCase();
        seen.put(name, e);
      }
      e.count++;
    }

    /** The names in the panel's order ({@link Style#sort}). */
    public List<Entry> entries(final Style st) {
      List<Entry> out = new ArrayList<>(seen.values());
      Collections.sort(out, (a, b) -> {
        int ga = group(a, st);
        int gb = group(b, st);
        if (ga != gb) {
          return Integer.compare(ga, gb);
        }
        int c = a.base.compareTo(b.base);
        if (c != 0) {
          return c;
        }
        return a.upgrades != b.upgrades ? Integer.compare(a.upgrades, b.upgrades) : a.name.compareTo(b.name);
      });
      return out;
    }

    /** A status or a curse card is of the last group in every order (a status card's own rarity is common). */
    private static int group(Entry e, Style st) {
      if (st.sort == 2) {
        return e.type;
      }
      return e.type >= 3 ? 9 : st.sort == 1 ? 0 : e.rarity;
    }
  }

  /**
   * One cell of the grid: a text in a colour, an upgraded card's plus sign in green when the style sets it apart, then
   * a dim tail (a name's count, the title's number of cards).
   */
  public static final class Cell {
    public String text;
    /** The overlay's colour name, or {@code rare} / {@code uncommon} (the style's tints). */
    public String color = "text";
    public String plus;
    public String tail;
    /** Whether the text is drawn in the bold face: the title's, as the other panels' titles are, and an upgraded card's. */
    public boolean bold;
    /** Where the plus and the tail start (the widths before them) and the cell's width, measured. */
    public float textW;
    public float plusW;
    public float w;
    /** How much narrower than its own width the cell is drawn (1: as it is). */
    public float squeeze = 1.0F;
    public int col;
    public int row;
  }

  /** How a string measures in the panel's font, and in its bold face. */
  public interface Measure {
    float width(String text);

    default float boldWidth(String text) {
      return width(text);
    }
  }

  /** The fonts of the panel: one a text size. */
  public interface Fonts {
    /** Takes the font for text at {@code scale} of the panels' size; returns the scale it draws at (another, when that font cannot be had). */
    float use(float scale);

    /** How a string measures in the font taken last. */
    float width(String text);

    /** How a string measures in the bold face of the size taken last. */
    default float boldWidth(String text) {
      return width(text);
    }
  }

  /** A box of the window in libGDX's coordinates (y its bottom). */
  public static final class Box {
    public final float x;
    public final float y;
    public final float w;
    public final float h;

    public Box(float x, float y, float w, float h) {
      this.x = x;
      this.y = y;
      this.w = w;
      this.h = h;
    }
  }

  /** The panel's measures, in pixels. */
  public static final class Metrics {
    public float padX;
    public float padTop;
    public float padBot;
    public float lineH;
    public float colGap;
    /** The clear space kept to a box the panel must not cover. */
    public float gap;
  }

  /**
   * The overlay's measures: {@code s} the window's scale ({@code Settings.scale}), {@code k} the panels' text scale,
   * {@code kk} this panel's.
   */
  public static Metrics metrics(float s, float k, float kk) {
    Metrics m = new Metrics();
    m.padX = 18.0F * k;
    m.padTop = 12.0F * k;
    m.padBot = 8.0F * k;
    m.lineH = 24.0F * kk;
    m.colGap = 14.0F * kk;
    m.gap = 8.0F * s;
    return m;
  }

  /**
   * The right column's width: two cells, each 15% wider than the reference name in the bold face ({@code refW}), so
   * the long names of an ordinary deck stand in it as they are ({@code Feel No Pain+ x2}, {@code Ghostly Armor+}) and
   * the column covers no more of a fight than the list needs.
   */
  public static float columnWidth(float refW, Metrics k) {
    return 2.0F * k.padX + 2.0F * 1.15F * refW + k.colGap;
  }

  /** The panel as placed: its box, its grid and the cells drawn (the last one the count of names left out, if any). */
  public static final class Layout {
    public float x;
    public float y;
    public float w;
    public float h;
    public int rows;
    public int cols;
    public int hidden;
    public float cellW;
    public float[] colX;
    public final List<Cell> cells = new ArrayList<>();
  }

  /** A layout with the text size and the span it was made for. */
  public static final class Fitted {
    public Layout layout;
    /** The step taken ({@link #fit}), the size asked of the fonts for it, and the size they draw at. */
    public int step;
    public float asked;
    public float scale;
    public Metrics metrics;
    /** Whether the span is the whole band, and the span. */
    public boolean full;
    public float xl;
    public float xr;
  }

  /** The cells of a list: the title's (with the number of cards), then one a name. */
  public static List<Cell> cells(List<Entry> entries, int cards, Style st, Measure m) {
    List<Cell> out = new ArrayList<>();
    if (st.title != null) {
      Cell c = new Cell();
      c.text = Words.now().title(st.title).replace("[", "[[");
      c.color = "gold";
      c.bold = true;
      c.tail = " " + cards;
      out.add(c);
    }
    for (Entry e : entries) {
      if (out.size() >= MAX_CELLS) {
        break;
      }
      Cell c = new Cell();
      // The fonts read libGDX colour markup: a bracket must be doubled to print.
      c.text = e.name.replace("[", "[[");
      c.color = e.type >= 3 ? "dim" : e.upgrades > 0 && st.upgraded >= 2 ? "good"
          : e.rarity == 0 ? "rare" : e.rarity == 1 ? "uncommon" : "text";
      c.bold = e.type < 3 && e.upgrades > 0 && st.upgraded == 3;
      int at = e.name.lastIndexOf('+');
      if (e.upgrades > 0 && st.upgraded == 1 && e.type < 3 && at > 0) {
        c.text = e.name.substring(0, at).replace("[", "[[");
        c.plus = e.name.substring(at);
      }
      c.tail = e.count > 1 ? " x" + e.count : null;
      out.add(c);
    }
    for (Cell c : out) {
      measure(c, m);
    }
    return out;
  }

  private static void measure(Cell c, Measure m) {
    c.textW = c.bold ? m.boldWidth(c.text) : m.width(c.text);
    c.plusW = c.textW + (c.plus == null ? 0.0F : m.width(c.plus));
    c.w = c.plusW + (c.tail == null ? 0.0F : m.width(c.tail));
  }

  /** The rows a panel from {@code xl} to {@code xr} may have: down to {@code floor}, or to the highest box under it. */
  static int rows(float xl, float xr, float top, float floor, List<Box> obstacles, Metrics k, int cap) {
    float bottom = floor;
    for (Box o : obstacles) {
      if (o.x < xr && o.x + o.w > xl) {
        bottom = Math.max(bottom, o.y + o.h + k.gap);
      }
    }
    int rows = (int) Math.floor((top - bottom - k.padTop - k.padBot) / k.lineH);
    return cap > 0 ? Math.min(rows, cap) : rows;
  }

  /**
   * The cells in the span from {@code xl} to {@code xr}, its top at {@code top}, in at most {@code rows} rows (class
   * docs): columns as wide as each other, at least {@code refW} each and at most {@code maxCols} of them (0: as many
   * as fit), filled across, or down each column ({@code down}). A cell that would stand on one of {@code holes} (a
   * monster's intent under the panel, which is drawn over it) is left empty and the list goes on after it. Null when
   * the span holds no column, or no more than the title.
   */
  static Layout grid(List<Cell> cells, Measure m, float xl, float xr, float top, int rows, Metrics k, float refW, int maxCols,
      boolean down, List<Box> holes) {
    float inner = xr - xl - 2.0F * k.padX;
    int cols = (int) Math.floor((inner + k.colGap) / (refW + k.colGap));
    if (maxCols > 0) {
      cols = Math.min(cols, maxCols);
    }
    int n = cells.size();
    if (cols < 1 || rows < 1 || n == 0) {
      return null;
    }
    float cellW = (inner - (cols - 1) * k.colGap) / cols;
    // The fewest rows whose free cells hold the list (all of them free without holes).
    int need = (n + cols - 1) / cols;
    boolean[][] taken = null;
    int free = Math.min(need, rows) * cols;
    if (!holes.isEmpty()) {
      taken = new boolean[cols][rows];
      for (int c = 0; c < cols; c++) {
        float x0 = xl + k.padX + c * (cellW + k.colGap) - 0.5F * k.colGap;
        for (int r = 0; r < rows; r++) {
          float y1 = top - k.padTop - r * k.lineH;
          for (Box o : holes) {
            taken[c][r] |= o.x < x0 + cellW + k.colGap && o.x + o.w > x0 && o.y < y1 && o.y + o.h > y1 - k.lineH;
          }
        }
      }
      for (need = Math.min(need, rows); ; need++) {
        free = 0;
        for (int c = 0; c < cols; c++) {
          for (int r = 0; r < Math.min(need, rows); r++) {
            free += taken[c][r] ? 0 : 1;
          }
        }
        if (free >= n || need >= rows) {
          break;
        }
      }
    }
    Layout l = new Layout();
    l.cols = cols;
    l.rows = Math.min(need, rows);
    int shown = free >= n ? n : free - 1;
    if (shown < Math.min(n, 2)) {
      return null;
    }
    l.hidden = n - shown;
    l.cells.addAll(cells.subList(0, shown));
    if (l.hidden > 0) {
      Cell more = new Cell();
      more.text = "+" + l.hidden + Words.now().moreNames;
      more.color = "dim";
      measure(more, m);
      l.cells.add(more);
    }
    // A name wider than its cell: into half of the gap beside it, then narrower, then shorter.
    float room = cellW + 0.5F * k.colGap;
    int slot = 0;
    for (Cell c : l.cells) {
      while (taken != null && taken[down ? slot / l.rows : slot % cols][down ? slot % l.rows : slot / cols]) {
        slot++;
      }
      c.col = down ? slot / l.rows : slot % cols;
      c.row = down ? slot % l.rows : slot / cols;
      slot++;
      while (c.w * MIN_SQUEEZE > room && c.text.length() > 4) {
        c.text = c.text.substring(0, c.text.endsWith("..") ? c.text.length() - 3 : c.text.length() - 1).trim() + "..";
        measure(c, m);
      }
      c.squeeze = c.w <= room ? 1.0F : Math.max(MIN_SQUEEZE, room / c.w);
    }
    l.cellW = cellW;
    l.x = xl;
    l.w = xr - xl;
    l.h = k.padTop + l.rows * k.lineH + k.padBot;
    l.y = top - l.h;
    l.colX = new float[cols];
    for (int c = 0; c < cols; c++) {
      l.colX[c] = xl + k.padX + c * (cellW + k.colGap);
    }
    return l;
  }

  private static Fitted at(List<Entry> entries, int cards, Style st, Fonts fonts, Measure m, float s, float k, float[] steps, int i,
      float xl, float xr, float top, float floor, List<Box> obstacles, int maxCols, boolean down, List<Box> holes, boolean full) {
    float scale = fonts.use(steps[i]);
    Metrics mt = metrics(s, k, k * scale);
    Layout l = grid(cells(entries, cards, st, m), m, xl, xr, top, rows(xl, xr, top, floor, obstacles, mt, st.rows), mt,
        m.boldWidth(REF), maxCols, down, holes);
    if (l == null) {
      return null;
    }
    Fitted f = new Fitted();
    f.layout = l;
    f.step = i;
    f.asked = steps[i];
    f.scale = scale;
    f.metrics = mt;
    f.full = full;
    f.xl = xl;
    f.xr = xr;
    return f;
  }

  /**
   * The list placed in the band from {@code left} to {@code right}, its top at {@code top} and its bottom no lower
   * than {@code floor} nor than the top of an obstacle under it (class docs). The text's size goes from the style's
   * {@code scale} to its {@code min_scale} in three steps. In order: the choice of {@code last} (this room's layout
   * of before, or null), a part of the band, while it still shows every attack, skill and power; the whole band at the
   * largest size that shows them, never larger than {@code last}'s; else whatever part and size shows the most names
   * (the wider part, then the larger text). {@code maxCols}: the most columns (0: as many as fit; the right column's
   * list is two names wide); {@code down}: filled down each column, not across; {@code holes}: the boxes under the
   * panel that are drawn over it (the monsters' intents under the column in a fight), whose cells stay empty. {@code s}: the window's scale, {@code k}: the panels' text scale. Null when the list has
   * no place at all.
   */
  public static Fitted fit(List<Entry> entries, int cards, Style st, final Fonts fonts, float s, float k, float left, float right,
      float top, float floor, List<Box> obstacles, int maxCols, boolean down, List<Box> holes, Fitted last) {
    int junk = 0;
    for (Entry e : entries) {
      junk += e.type >= 3 ? 1 : 0;
    }
    float lo = Math.min(st.minScale, st.scale);
    float[] steps = lo < st.scale - 0.005F ? new float[] {st.scale, 0.5F * (st.scale + lo), lo} : new float[] {st.scale};
    int first = last == null ? 0 : Math.max(0, Math.min(last.step, steps.length - 1));
    Measure m = new Measure() {
      @Override
      public float width(String t) {
        return fonts.width(t);
      }

      @Override
      public float boldWidth(String t) {
        return fonts.boldWidth(t);
      }
    };
    if (last != null && !last.full && last.xl >= left - 0.5F && last.xr <= right + 0.5F) {
      Fitted f = at(entries, cards, st, fonts, m, s, k, steps, first, last.xl, last.xr, top, floor, obstacles, maxCols, down, holes, false);
      if (f != null && f.layout.hidden <= junk) {
        return f;
      }
    }
    for (int i = first; i < steps.length; i++) {
      Fitted f = at(entries, cards, st, fonts, m, s, k, steps, i, left, right, top, floor, obstacles, maxCols, down, holes, true);
      if (f != null && f.layout.hidden <= junk) {
        return f;
      }
    }
    // No size shows them all in the whole band: every part of it the obstacles leave, at every size.
    Metrics mt = metrics(s, k, k);
    List<Float> lefts = new ArrayList<>();
    List<Float> rights = new ArrayList<>();
    lefts.add(left);
    rights.add(right);
    for (Box o : obstacles) {
      if (o.x + o.w + mt.gap > left && o.x + o.w + mt.gap < right) {
        lefts.add(o.x + o.w + mt.gap);
      }
      if (o.x - mt.gap < right && o.x - mt.gap > left) {
        rights.add(o.x - mt.gap);
      }
    }
    Fitted best = null;
    for (float xl : lefts) {
      for (float xr : rights) {
        for (int i = first; i < steps.length && xr > xl; i++) {
          Fitted f = at(entries, cards, st, fonts, m, s, k, steps, i, xl, xr, top, floor, obstacles, maxCols, down, holes, xl == left && xr == right);
          if (f == null) {
            continue;
          }
          if (best == null || f.layout.hidden < best.layout.hidden
              || (f.layout.hidden == best.layout.hidden && (xr - xl > best.xr - best.xl + 0.5F
                  || (Math.abs((xr - xl) - (best.xr - best.xl)) <= 0.5F && (i < best.step || (i == best.step && xl < best.xl)))))) {
            best = f;
          }
        }
      }
    }
    return best;
  }

  /** The layout as text (the check): {@code rows x cols at x,y w x h | cell; cell; ...}, a narrowed cell with its factor. */
  public static String describe(Layout l) {
    if (l == null) {
      return "none";
    }
    StringBuilder b = new StringBuilder();
    b.append(l.rows).append('x').append(l.cols).append(" at ").append(Math.round(l.x)).append(',').append(Math.round(l.y))
        .append(' ').append(Math.round(l.w)).append('x').append(Math.round(l.h)).append(" |");
    for (Cell c : l.cells) {
      b.append(' ').append(c.text).append(c.plus == null ? "" : c.plus).append(c.tail == null ? "" : c.tail)
          .append(c.squeeze < 1.0F ? "~" + Math.round(100.0F * c.squeeze) : "").append(';');
    }
    return b.toString();
  }

  /**
   * A deck for the check and the preview: {@code name:type:upgrades:count:rarity} items, comma-separated (type 0
   * attack, 1 skill, 2 power, 3 status, 4 curse; rarity 0 rare, 1 uncommon, 2 common, 3 other; a field left out is 0,
   * 0, 1 and 2).
   */
  public static Tally tally(String spec) {
    Tally t = new Tally();
    for (String item : spec.split(",")) {
      String[] f = item.trim().split(":");
      if (f[0].isEmpty()) {
        continue;
      }
      int type = f.length > 1 && !f[1].isEmpty() ? Integer.parseInt(f[1]) : 0;
      int up = f.length > 2 && !f[2].isEmpty() ? Integer.parseInt(f[2]) : 0;
      int count = f.length > 3 && !f[3].isEmpty() ? Integer.parseInt(f[3]) : 1;
      int rarity = f.length > 4 && !f[4].isEmpty() ? Integer.parseInt(f[4]) : 2;
      for (int i = 0; i < count; i++) {
        t.add(f[0], type, up, rarity);
      }
    }
    return t;
  }

  private DeckPanel() {}
}
