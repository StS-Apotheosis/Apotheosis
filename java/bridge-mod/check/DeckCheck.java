import com.google.gson.JsonParser;
import java.awt.Font;
import java.awt.FontMetrics;
import java.awt.Graphics2D;
import java.awt.RenderingHints;
import java.awt.geom.AffineTransform;
import java.awt.image.BufferedImage;
import java.io.File;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import javax.imageio.ImageIO;
import selfsts.bridge.DeckPanel;
import selfsts.bridge.HudOverlay;

/**
 * The deck panel without the game ({@code selfsts.bridge.DeckPanel}: the list and the layout; the drawing and the piles
 * are {@code HudOverlay.renderDeck}'s).
 *
 * <p>{@link #check} (build.sh's, through {@code HudCheck}): the list's order and colours and the layout for decks
 * worked by hand (a text 10 pixels a character at the panels' size).
 *
 * <p>{@code java HudCheck deck OUT.png [key=value ...]}: the panel drawn where the overlay puts it, with the game's tip
 * textures and font out of its jar through java.awt (as {@code HudCheck render}: what the overlay draws, without the
 * game's renderer). Keys: {@code size=WxH} (1280x720); {@code bg=FILE} (a screenshot stretched over the frame; else a
 * plain stand-in); {@code cards=} a preset ({@code start}, {@code late}, {@code fight}, {@code big}) or {@code
 * name:type:upgrades:count:rarity,...} ({@code DeckPanel.tally}); {@code style=JSON} (the payload's {@code deck});
 * {@code place=band|side}; {@code left=X} and {@code right=X} (the band's edges: the log panel's right, the window's
 * right margin; the side column's left); {@code top=Y} (the side column's top); {@code boxes=x,y,w,h;...} (what the
 * panel must clear: monsters, intents); {@code show=1} outlines them; {@code move=x,y,w,h>X,Y;...} first moves parts
 * of the background (a screenshot's panels to where a change would put them; what they leave is filled from the
 * picture beside it). Positions are in a 1920 x 1080 window's pixels, y down from the top.
 */
public class DeckCheck {
  static final Map<String, String> PRESETS = new HashMap<>();

  static {
    PRESETS.put("start", "Strike:0:0:5:3,Defend:1:0:4:3,Bash:0:0:1:3,Ascender's Bane:4:0:1:3");
    // A recorded run's deck at the Heart (floor 57), 31 cards under 29 names.
    String late = "Anger:0:0:1:2,Bash:0:0:1:3,Body Slam+:0:1:1:2,Burning Pact:1:0:1:1,Clothesline:0:0:1:2,Corruption+:2:1:1:0,"
        + "Dark Embrace+:2:1:1:1,Demon Form:2:0:1:0,Disarm:1:0:1:1,Double Tap:1:0:1:0,Entrench:1:0:1:1,Exhume:1:0:1:0,"
        + "Feel No Pain:2:0:1:1,Feel No Pain+:2:1:2:1,Ghostly Armor:1:0:1:1,Ghostly Armor+:1:1:1:1,Headbutt+:0:1:1:2,"
        + "Intimidate:1:0:1:1,Iron Wave+:0:1:1:2,Limit Break:1:0:1:0,Metallicize:2:0:1:1,Power Through:1:0:1:1,Reaper:0:0:1:0,"
        + "Seeing Red+:1:1:1:1,Shockwave:1:0:1:1,Shockwave+:1:1:1:1,Shrug It Off:1:0:2:2,Whirlwind+:0:1:1:1,Ascender's Bane:4:0:1:3";
    PRESETS.put("late", late);
    PRESETS.put("fight", late + ",Dazed:3:0:3,Wound:3:0:2,Burn:3");
    PRESETS.put("big", late + ",Dazed:3:0:3,Wound:3:0:2,Burn:3,Master of Strategy+:1:1:1:0,Sword Boomerang+:0:1:2:2,Perfected Strike:0:0:1:2,"
        + "Jack of All Trades:1:0:1:1,Blood for Blood+:0:1:1:1,Reckless Charge+:0:1:1:1,Offering:1:0:1:0,Impervious:1:0:2:0,"
        + "Clumsy:4:0:1:3,Injury:4:0:1:3");
  }

  static String names(List<DeckPanel.Cell> cells) {
    StringBuilder b = new StringBuilder();
    for (DeckPanel.Cell c : cells) {
      b.append(c.text).append(c.plus == null ? "" : "(" + c.plus + ")").append(c.tail == null ? "" : c.tail).append('|').append(c.color)
          .append(c.bold ? "*" : "").append(' ');
    }
    return b.toString().trim();
  }

  static DeckPanel.Style style(String json) {
    return DeckPanel.Style.parse(new JsonParser().parse(json));
  }

  /** Where each cell stands: {@code text@column,row}. */
  static String where(DeckPanel.Fitted f) {
    StringBuilder b = new StringBuilder();
    for (DeckPanel.Cell c : f.layout.cells) {
      b.append(c.text).append(c.tail == null ? "" : c.tail).append('@').append(c.col).append(',').append(c.row).append(' ');
    }
    return b.toString().trim();
  }

  static String told(DeckPanel.Fitted f) {
    return f == null ? "none" : "step " + f.step + " at " + f.scale + (f.full ? "" : " part") + ": " + DeckPanel.describe(f.layout);
  }

  /** Null when the list and the layout are as worked by hand; else the first case that is not. */
  static String check() {
    // A text 10 pixels a character at the panels' size: a column holds the reference name's 13 characters, 130 pixels.
    final float[] at = new float[] {1.0F};
    DeckPanel.Fonts fonts = new DeckPanel.Fonts() {
      @Override
      public float use(float scale) {
        at[0] = scale;
        return scale;
      }

      @Override
      public float width(String t) {
        return 10.0F * at[0] * t.length();
      }
    };
    DeckPanel.Measure m = t -> 10.0F * t.length();
    List<DeckPanel.Box> none = new ArrayList<>();
    List<String[]> cases = new ArrayList<>();
    // The starter deck in a band of 600: four columns, each 130.5 wide, filled across; the box is the band's whole
    // width. The curse's 150 pixels run into half the gap (137.5) and are drawn 8% narrower.
    DeckPanel.Style one = style("{\"scale\":1.0,\"min_scale\":1.0}");
    DeckPanel.Tally start = DeckPanel.tally(PRESETS.get("start"));
    cases.add(new String[] {"step 0 at 1.0: 2x4 at 100,432 600x68 | Deck 11; Bash; Defend x4; Strike x5; Ascender's Bane~92;",
        told(DeckPanel.fit(start.entries(one), start.cards, one, fonts, 1.0F, 1.0F, 100, 700, 500, 300, none, 0, false, none, null))});
    // The fill. Two columns in a span of 330: across, row after row (the band's); down, column after column (the
    // right column's: the list's first half heads the first column).
    cases.add(new String[] {"Deck 11@0,0 Bash@1,0 Defend x4@0,1 Strike x5@1,1 Ascender's Bane@0,2",
        where(DeckPanel.fit(start.entries(one), start.cards, one, fonts, 1.0F, 1.0F, 0, 330, 500, 300, none, 2, false, none, null))});
    cases.add(new String[] {"Deck 11@0,0 Bash@0,1 Defend x4@0,2 Strike x5@1,0 Ascender's Bane@1,1",
        where(DeckPanel.fit(start.entries(one), start.cards, one, fonts, 1.0F, 1.0F, 0, 330, 500, 300, none, 2, true, none, null))});
    // The column over a monster's intent (a box 20 below the cells' top, 30 high, under the first column): the second
    // and third cells of that column stay empty, and the list goes on below them.
    List<DeckPanel.Box> intent = new ArrayList<>();
    intent.add(new DeckPanel.Box(50, 500 - 12 - 24 - 30, 60, 30));
    cases.add(new String[] {"Deck 11@0,0 Bash@0,3 Defend x4@1,0 Strike x5@1,1 Ascender's Bane@1,2",
        where(DeckPanel.fit(start.entries(one), start.cards, one, fonts, 1.0F, 1.0F, 0, 330, 500, 300, none, 2, true, intent, null))});
    // A box that reaches up into the band leaves the whole band no row: the wider of the two parts beside it.
    List<DeckPanel.Box> box = new ArrayList<>();
    box.add(new DeckPanel.Box(400, 400, 100, 60));
    DeckPanel.Fitted part = DeckPanel.fit(start.entries(one), start.cards, one, fonts, 1.0F, 1.0F, 100, 700, 500, 300, box, 0, false, none, null);
    cases.add(new String[] {"step 0 at 1.0 part: 5x1 at 100,360 292x140 | Deck 11; Bash; Defend x4; Strike x5; Ascender's Bane;", told(part)});
    // ... and that part is kept in the room once the box is gone (nothing moves when a monster dies).
    cases.add(new String[] {"step 0 at 1.0 part: 5x1 at 100,360 292x140 | Deck 11; Bash; Defend x4; Strike x5; Ascender's Bane;",
        told(DeckPanel.fit(start.entries(one), start.cards, one, fonts, 1.0F, 1.0F, 100, 700, 500, 300, none, 0, false, none, part))});
    // The text shrinks, in steps down to the style's smallest, until every attack, skill and power shows: six names
    // and a status card in a band that holds two of them at the full size and three at the middle one.
    DeckPanel.Style small = style("{\"title\":null,\"scale\":1.0,\"min_scale\":0.5}");
    DeckPanel.Tally six = DeckPanel.tally("Card01,Card02,Card03,Card04,Card05,Card06,Dazed:3");
    DeckPanel.Fitted shrunk = DeckPanel.fit(six.entries(small), six.cards, small, fonts, 1.0F, 1.0F, 0, 200, 100, 0, none, 0, false, none, null);
    cases.add(new String[] {"step 2 at 0.5: 4x2 at 0,32 200x68 | Card01; Card02; Card03; Card04; Card05; Card06; Dazed;", told(shrunk)});
    // ... and within the room it does not grow back when the list gets shorter.
    DeckPanel.Tally two = DeckPanel.tally("Card01,Card02");
    cases.add(new String[] {"step 2 at 0.5: 1x2 at 0,68 200x32 | Card01; Card02;",
        told(DeckPanel.fit(two.entries(small), two.cards, small, fonts, 1.0F, 1.0F, 0, 200, 100, 0, none, 0, false, none, shrunk))});
    // More names than the place holds at its smallest size: the last cell counts what is left out.
    DeckPanel.Style capped = style("{\"title\":null,\"scale\":0.5,\"min_scale\":0.5,\"rows\":3}");
    cases.add(new String[] {"step 0 at 0.5: 3x2 at 0,44 200x56 | Card01; Card02; Card03; Card04; Card05; +2 more;",
        told(DeckPanel.fit(six.entries(capped), six.cards, capped, fonts, 1.0F, 1.0F, 0, 200, 100, 0, none, 0, false, none, null))});
    // A name far wider than its cell is cut short, then drawn narrower.
    DeckPanel.Style bare = style("{\"title\":null,\"scale\":1.0,\"min_scale\":1.0}");
    DeckPanel.Tally wide = DeckPanel.tally("Abcdefghijklmnopqrstuvwxyz0123");
    cases.add(new String[] {"step 0 at 1.0: 1x1 at 0,56 180x44 | Abcdefghijklmnop..~84;",
        told(DeckPanel.fit(wide.entries(bare), wide.cards, bare, fonts, 1.0F, 1.0F, 0, 180, 100, 0, none, 0, false, none, null))});
    // The order and the colours. By rarity: rare, uncommon, common, the others, then status and curse cards; an
    // upgraded card after its plain one, its whole name green and bold over its rarity's tint (the title is bold
    // too), or its plus sign alone set apart. By name, an upgraded card's whole name in green.
    DeckPanel.Tally mix = DeckPanel.tally("Strike:0:0:2:3,Bash+:0:1:1:3,Bash:0:0:1:3,Defend:1:0:1:3,Inflame:2:0:1:1,Dazed:3,Anger:0:0:1:2,"
        + "Searing Blow+2:0:2:1:1,Reaper:0:0:1:0,Demon Form:2:0:1:0");
    DeckPanel.Style byName = style("{\"title\":null,\"sort\":\"name\",\"upgraded\":\"name\"}");
    DeckPanel.Style byRarity = new DeckPanel.Style();
    DeckPanel.Style plus = style("{\"upgraded\":\"plus\"}");
    cases.add(new String[] {
        "Deck 11|gold* Demon Form|rare Reaper|rare Inflame|uncommon Searing Blow+2|good* Anger|text Bash|text Bash+|good*"
            + " Defend|text Strike x2|text Dazed|dim"
            + " / Deck 11|gold* Demon Form|rare Reaper|rare Inflame|uncommon Searing Blow(+2)|uncommon Anger|text Bash|text"
            + " Bash(+)|text Defend|text Strike x2|text Dazed|dim"
            + " / Anger|text Bash|text Bash+|good Defend|text Demon Form|rare Inflame|uncommon Reaper|rare Searing Blow+2|good"
            + " Strike x2|text Dazed|dim",
        names(DeckPanel.cells(mix.entries(byRarity), mix.cards, byRarity, m)) + " / "
            + names(DeckPanel.cells(mix.entries(plus), mix.cards, plus, m)) + " / "
            + names(DeckPanel.cells(mix.entries(byName), mix.cards, byName, m))});
    for (String[] c : cases) {
      if (!c[0].equals(c[1])) {
        return "expected <" + c[0] + "> got <" + c[1] + ">";
      }
    }
    return null;
  }

  static final com.badlogic.gdx.graphics.Color GREEN = new com.badlogic.gdx.graphics.Color(2147418367);  // Settings.GREEN_TEXT_COLOR

  static com.badlogic.gdx.graphics.Color color(String name, DeckPanel.Style st) {
    return name.equals("gold") ? HudCheck.GOLD : name.equals("dim") ? HudCheck.DIM : name.equals("good") ? GREEN
        : name.equals("rare") ? com.badlogic.gdx.graphics.Color.valueOf(st.rare)
        : name.equals("uncommon") ? com.badlogic.gdx.graphics.Color.valueOf(st.uncommon) : HudCheck.CREAM;
  }

  static void render(String[] a) throws Exception {
    String out = a[1];
    Map<String, String> arg = new HashMap<>();
    for (int i = 2; i < a.length; i++) {
      int eq = a[i].indexOf('=');
      arg.put(a[i].substring(0, eq), a[i].substring(eq + 1));
    }
    String[] size = arg.getOrDefault("size", "1280x720").split("x");
    int width = Integer.parseInt(size[0]);
    int height = Integer.parseInt(size[1]);
    float s = Math.min(width / 1920.0F, height / 1080.0F);
    float k = s * HudOverlay.FONT_SCALE;
    DeckPanel.Style st = style(arg.getOrDefault("style", "{}"));
    String spec = arg.getOrDefault("cards", "late");
    DeckPanel.Tally tally = DeckPanel.tally(PRESETS.getOrDefault(spec, spec));
    boolean side = "side".equals(arg.get("place"));

    BufferedImage img = new BufferedImage(width, height, BufferedImage.TYPE_INT_ARGB);
    Graphics2D g = img.createGraphics();
    g.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON);
    g.setRenderingHint(RenderingHints.KEY_TEXT_ANTIALIASING, RenderingHints.VALUE_TEXT_ANTIALIAS_ON);
    g.setRenderingHint(RenderingHints.KEY_INTERPOLATION, RenderingHints.VALUE_INTERPOLATION_BICUBIC);
    if (arg.containsKey("bg")) {
      g.drawImage(ImageIO.read(new File(arg.get("bg"))), 0, 0, width, height, null);
      // Parts of the picture moved: each cut out, its place filled from the picture just left of it, then set down.
      List<Object[]> moved = new ArrayList<>();
      for (String mv : arg.getOrDefault("move", "").split(";")) {
        if (mv.trim().isEmpty()) {
          continue;
        }
        String[] f = mv.trim().split("[,>]");
        int x = Math.round(Float.parseFloat(f[0]) * s);
        int y = Math.round(Float.parseFloat(f[1]) * s);
        int w = Math.round(Float.parseFloat(f[2]) * s);
        int h = Math.round(Float.parseFloat(f[3]) * s);
        BufferedImage part = new BufferedImage(w, h, BufferedImage.TYPE_INT_ARGB);
        part.createGraphics().drawImage(img.getSubimage(x, y, w, h), 0, 0, null);
        moved.add(new Object[] {part, Math.round(Float.parseFloat(f[4]) * s), Math.round(Float.parseFloat(f[5]) * s)});
        BufferedImage fill = new BufferedImage(w, h, BufferedImage.TYPE_INT_ARGB);
        fill.createGraphics().drawImage(img.getSubimage(Math.max(0, x - w), y, w, h), 0, 0, null);
        g.drawImage(fill, x, y, null);
      }
      for (Object[] mv : moved) {
        g.drawImage((BufferedImage) mv[0], (Integer) mv[1], (Integer) mv[2], null);
      }
    } else {
      g.setColor(new java.awt.Color(0.16F, 0.20F, 0.24F));
      g.fillRect(0, 0, width, height);
      g.setColor(new java.awt.Color(0.10F, 0.10F, 0.12F));
      g.fillRect(0, 0, width, Math.round(64 * s));
    }
    // The fonts as the overlay has them: Kreon-Regular at the panel's size, one a text scale.
    final Graphics2D gg = g;
    final Font[] taken = new Font[2];
    final FontMetrics[] fm = new FontMetrics[2];
    final float kPanels = k;
    DeckPanel.Fonts fonts = new DeckPanel.Fonts() {
      @Override
      public float use(float scale) {
        try {
          taken[0] = HudCheck.font("font/Kreon-Regular.ttf", Math.round(22.0F * kPanels * scale));
          taken[1] = HudCheck.font("font/Kreon-Bold.ttf", Math.round(23.0F * kPanels * scale));
        } catch (Exception e) {
          throw new IllegalStateException(e);
        }
        fm[0] = gg.getFontMetrics(taken[0]);
        fm[1] = gg.getFontMetrics(taken[1]);
        return scale;
      }

      @Override
      public float width(String t) {
        return fm[0].stringWidth(t);
      }

      @Override
      public float boldWidth(String t) {
        return fm[1].stringWidth(t);
      }
    };
    List<DeckPanel.Box> boxes = new ArrayList<>();
    for (String b : arg.getOrDefault("boxes", "").split(";")) {
      if (b.trim().isEmpty()) {
        continue;
      }
      String[] f = b.trim().split(",");
      float bx = Float.parseFloat(f[0]) * s;
      float bw = Float.parseFloat(f[2]) * s;
      float bh = Float.parseFloat(f[3]) * s;
      boxes.add(new DeckPanel.Box(bx, height - Float.parseFloat(f[1]) * s - bh, bw, bh));
    }
    // The overlay's places (HudOverlay.renderDeck).
    float right = width - 24.0F * s;
    float left;
    float top;
    float floor;
    if (side) {
      top = arg.containsKey("top") ? height - Float.parseFloat(arg.get("top")) * s : Math.min(height * 0.85F, height - 160.0F * s);
      floor = height * 0.08F;
      fonts.use(st.scale);
      left = arg.containsKey("left") ? Float.parseFloat(arg.get("left")) * s
          : right - DeckPanel.columnWidth(fonts.boldWidth(DeckPanel.REF), DeckPanel.metrics(s, k, k * st.scale));
      if (!boxes.isEmpty()) {
        floor = height * 0.30F;  // (a fight: the boxes are the intents the column's cells leave free)
      }
    } else {
      top = Math.min(height * 0.85F, height - 160.0F * s);
      floor = height * 0.65F;
      left = Float.parseFloat(arg.getOrDefault("left", "24")) * s;
      right = arg.containsKey("right") ? Float.parseFloat(arg.get("right")) * s : right;
    }
    DeckPanel.Fitted fit = DeckPanel.fit(tally.entries(st), tally.cards, st, fonts, s, k, left, right, top, floor, side ? new ArrayList<DeckPanel.Box>() : boxes, side ? 2 : 0, side,
        side ? boxes : new ArrayList<DeckPanel.Box>(), null);
    DeckPanel.Layout l = fit == null ? null : fit.layout;
    if ("1".equals(arg.get("show"))) {
      g.setColor(new java.awt.Color(1.0F, 0.2F, 0.2F, 0.35F));
      for (DeckPanel.Box b : boxes) {
        g.fillRect(Math.round(b.x), Math.round(height - (b.y + b.h)), Math.round(b.w), Math.round(b.h));
      }
      g.setColor(new java.awt.Color(0.3F, 0.6F, 1.0F, 0.8F));
      g.drawRect(Math.round(left), Math.round(height - top), Math.round(right - left), Math.round(top - floor));
    }
    if (l != null) {
      BufferedImage tt = HudCheck.image("images/ui/tip/tipTop.png");
      BufferedImage tm = HudCheck.image("images/ui/tip/tipMid.png");
      BufferedImage tb = HudCheck.image("images/ui/tip/tipBot.png");
      float edge = Math.min(32.0F * s, l.h / 2.0F);
      HudCheck.box(g, HudCheck.tint(tt, 0, 0, 0, 0.425F), HudCheck.tint(tm, 0, 0, 0, 0.425F), HudCheck.tint(tb, 0, 0, 0, 0.425F),
          l.x + 9 * s, l.y - 14 * s, l.w, l.h, edge, height);
      HudCheck.box(g, HudCheck.tint(tt, 1, 1, 1, 0.85F), HudCheck.tint(tm, 1, 1, 1, 0.85F), HudCheck.tint(tb, 1, 1, 1, 0.85F),
          l.x, l.y, l.w, l.h, edge, height);
      fonts.use(fit.asked);
      DeckPanel.Metrics mt = fit.metrics;
      g.setFont(taken[0]);
      float cap = HudCheck.capHeight(taken[0], g);
      float shadow = Math.max(1.0F, (float) Math.floor(3.0F * s * fit.scale));
      float ty = l.y + l.h - mt.padTop;
      for (DeckPanel.Cell c : l.cells) {
        float x = l.colX[c.col];
        float base = height - (ty - c.row * mt.lineH) + cap;
        AffineTransform before = g.getTransform();
        g.translate(x, base);
        g.scale(c.squeeze, 1.0);  // (a name wider than its cell, drawn narrower)
        g.setColor(new java.awt.Color(0, 0, 0, 0.25F));
        g.setFont(c.bold ? taken[1] : taken[0]);
        g.drawString(c.text, shadow, shadow);
        g.setFont(taken[0]);
        g.drawString((c.plus == null ? "" : c.plus) + (c.tail == null ? "" : c.tail), c.textW + shadow, shadow);
        g.setColor(HudCheck.awt(color(c.color, st), 1));
        g.setFont(c.bold ? taken[1] : taken[0]);
        g.drawString(c.text, 0, 0);
        g.setFont(taken[0]);
        if (c.plus != null) {
          g.setColor(HudCheck.awt(GREEN, 1));
          g.drawString(c.plus, c.textW, 0);
        }
        if (c.tail != null) {
          g.setColor(HudCheck.awt(HudCheck.DIM, 1));
          g.drawString(c.tail, c.plusW, 0);
        }
        g.setTransform(before);
      }
    }
    g.dispose();
    ImageIO.write(img, "png", new File(out));
    System.out.println("deck render: " + out + " (" + width + "x" + height + ", scale " + s + "): " + told(fit));
  }
}
