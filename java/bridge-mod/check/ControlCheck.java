import com.badlogic.gdx.Gdx;
import com.badlogic.gdx.Input;
import com.megacrit.cardcrawl.core.CardCrawlGame;
import com.megacrit.cardcrawl.core.GameCursor;
import com.megacrit.cardcrawl.core.Settings;
import com.megacrit.cardcrawl.helpers.input.InputHelper;
import java.awt.Font;
import java.awt.FontMetrics;
import java.awt.Graphics2D;
import java.awt.RenderingHints;
import java.awt.geom.AffineTransform;
import java.awt.image.BufferedImage;
import java.io.File;
import java.lang.reflect.Field;
import java.lang.reflect.Proxy;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import javax.imageio.ImageIO;
import selfsts.bridge.Advisor;
import selfsts.bridge.AnimationSpeed;
import selfsts.bridge.ControlPanel;
import selfsts.bridge.HudOverlay;
import selfsts.bridge.Words;

/**
 * The control panel without the game ({@code selfsts.bridge.ControlPanel}, {@code ControlClicks}).
 *
 * <p>{@code java ControlCheck} (build.sh's): the layout and what a press means, by hand; then the clicks through the
 * game's own {@code InputHelper.updateFirst}, patched as in the game (AnchorCheck writes the patched class, which build.sh
 * puts before the game's jar on the class path), under a mouse moved here frame by frame: what the game reads while the
 * panel holds a press, and CommunicationMod's own clicks in the same frames.
 *
 * <p>{@code java ControlCheck render OUT.png [key=value ...]}: the panel drawn where the overlay puts it, with the game's
 * textures and fonts out of its jar through java.awt (as {@code HudCheck render}). Keys: {@code size=WxH} (1280x720),
 * {@code bg=FILE} (a screenshot), {@code auto=0}, {@code search=1|0|no}, {@code hints=0}, {@code log=0}, {@code deck=1},
 * {@code combat=S}, {@code macro=S}, {@code speed=X}, {@code ban=A;B}, {@code crop=1} (the corner alone), {@code lit=0..1} (1: the cursor on
 * it), {@code intent=1} (it stands over one), {@code lang=zhs|zht}.
 */
public class ControlCheck {
  static final float[] STOPS = Advisor.DELAYS;

  static void need(boolean ok, String what) {
    if (!ok) {
      throw new IllegalStateException(what);
    }
  }

  static ControlPanel.Item item(ControlPanel.Layout l, ControlPanel.Id id) {
    for (ControlPanel.Item i : l.items) {
      if (i.id == id) {
        return i;
      }
    }
    throw new IllegalStateException("no " + id);
  }

  /** The layout of the default state in a 1920 x 1080 window, a letter 10 pixels wide. */
  static ControlPanel.Layout plain(ControlPanel.State st) {
    return ControlPanel.layout(st, 1896.0F, 918.0F, 1.0F, HudOverlay.FONT_SCALE * ControlPanel.TEXT, STOPS, (t, b) -> 10.0F * t.length());
  }

  static void layout() {
    ControlPanel.State st = new ControlPanel.State();
    st.setup.search = true;
    st.combat = 0.25F;
    st.macro = 1.5F;
    ControlPanel.Layout l = plain(st);
    // (The Collector's and the others' intents stand centred at x 1540 at most, their art and damage 46 wide of it.)
    need(l.x >= 1540.0F + 46.0F, "the panel's left edge " + l.x + " is under a large enemy's intent");
    need(l.y >= 530.0F, "the panel's bottom " + l.y);  // (three sliders; the deck panel below takes what is left)
    need(l.items.size() == 8, "items " + l.items.size());
    for (ControlPanel.Item i : l.items) {
      need(l.over(i.x, i.y) && l.over(i.x + i.w, i.y + i.h), i.id + " reaches out of the panel");
      need(ControlPanel.at(l, i.x + i.w / 2, i.y + i.h / 2) == i, i.id + " is not what its middle hits");
      for (ControlPanel.Item j : l.items) {
        need(i == j || i.x + i.w <= j.x || j.x + j.w <= i.x || i.y + i.h <= j.y + 0.01F || j.y + j.h <= i.y + 0.01F,
            i.id + " overlaps " + j.id);
      }
    }
    for (ControlPanel.Text t : l.texts) {
      float w = 10.0F * t.text.length() * t.squeeze;
      need((t.right ? t.x - w : t.x) >= l.x && (t.right ? t.x : t.x + w) <= l.x + l.w, "the text " + t.text + " reaches out of the panel");
    }
    need(ControlPanel.at(l, l.x + 40, l.y + l.h - 12) == null, "the title is something to press");
    // The sliders: evenly spaced stops, a delay between two stops between them, one past the ladder at its end.
    ControlPanel.Item c = item(l, ControlPanel.Id.COMBAT);
    need(Math.abs(c.knob - (c.x0 + 0.25F * (c.x1 - c.x0))) < 0.01F, "0.25 s stands at " + c.knob);
    need(Math.abs(ControlPanel.place(1.5F, STOPS) - 0.875F) < 1e-5F && ControlPanel.place(0.0F, STOPS) == 0.0F
        && ControlPanel.place(2.0F, STOPS) == 1.0F && ControlPanel.place(60.0F, STOPS) == 1.0F && ControlPanel.place(-1.0F, STOPS) == 0.0F, "place");
    for (int n = 0; n < STOPS.length; n++) {
      float x = c.x0 + n * (c.x1 - c.x0) / (STOPS.length - 1);
      need(ControlPanel.stopAt(c, x + 9) == STOPS[n] && ControlPanel.stopAt(c, x - 9) == STOPS[n], "stop " + n);
    }
    need(ControlPanel.stopAt(c, -500) == 0.0F && ControlPanel.stopAt(c, 5000) == 2.0F, "past the ends");
    need(ControlPanel.follows(c, c.cy + 60, 1.0F) && !ControlPanel.follows(c, 380.0F, 1.0F), "a slider follows a jump of the cursor");
    // The animations' speed: a slider of its own stops under the delays.
    st.speed = 1.25F;
    ControlPanel.Item v = item(plain(st), ControlPanel.Id.SPEED);
    need(v.live && v.cy < item(l, ControlPanel.Id.MACRO).cy && Math.abs(v.knob - (v.x0 + v.x1) / 2) < 0.01F, "1.25x stands at " + v.knob);
    need(ControlPanel.stopAt(v, -500) == 1.0F && ControlPanel.stopAt(v, 5000) == 2.0F && ControlPanel.stopAt(v, v.x0 + 0.25F * (v.x1 - v.x0)) == 1.15F,
        "the speed's stops");
    st.speed = 1.15F;
    need(plain(st).texts.stream().anyMatch(t -> t.text.equals("1.15x")), "the speed says 1.15x");
    st.speed = 1.0F;
    // A search this run cannot make is no box to press; the hints without effect (the network plays, no delay) are.
    st.setup.search = false;
    st.setup.note = "--search full";
    l = plain(st);
    need(!item(l, ControlPanel.Id.SEARCH).live && !item(l, ControlPanel.Id.SEARCH).on && item(l, ControlPanel.Id.HINTS).live
        && !item(l, ControlPanel.Id.HINTS).dim, "dim boxes");
    float combat = st.combat;
    float macro = st.macro;
    st.combat = st.macro = 0.0F;
    need(item(plain(st), ControlPanel.Id.HINTS).dim, "no delay, no hints while the network plays");
    st.combat = combat;
    st.macro = macro;
    st.autoplay = false;
    need(!item(plain(st), ControlPanel.Id.HINTS).dim && item(plain(st), ControlPanel.Id.ADVISOR).on, "the human's turn");
    // The banned cards: two lines at most, then a count; the panel grows by them alone.
    float bottom = l.y;
    for (String b : "Feel No Pain,Dark Embrace,Second Wind,Corruption,Reaper".split(",")) {
      st.setup.bans.add(b);
    }
    l = plain(st);
    List<String> last = new ArrayList<>();
    for (ControlPanel.Text t : l.texts.subList(l.texts.size() - 2, l.texts.size())) {
      last.add(t.text);
    }
    need(last.toString().equals("[Banned: Feel No Pain,, Dark Embrace  +3 more]") && l.y < bottom, last + " " + l.y);
    // The same panel in Chinese: no English word left in it, and every text fits its row (a character a square, a letter half).
    for (String lang : new String[] {"ZHS", "ZHT"}) {
      ControlPanel.State zh = new ControlPanel.State();
      zh.words = Words.of(lang);
      zh.setup.note = "none yet";
      zh.combat = 0.25F;
      zh.macro = 2.0F;
      zh.speed = 1.15F;
      ControlPanel.Layout z = ControlPanel.layout(zh, 1896.0F, 918.0F, 1.0F, HudOverlay.FONT_SCALE * ControlPanel.TEXT, STOPS,
          (x, b) -> (float) x.chars().mapToDouble(ch -> ch < 0x2E80 ? 12.6 : 25.2).sum());
      for (ControlPanel.Text x : z.texts) {
        need(!x.text.matches(".*[a-wyz].*"), lang + " says " + x.text);
        need(x.squeeze == 1.0F, lang + " has no room for " + x.text);
      }
    }
    need(Words.of("ENG") == Words.ENGLISH && Words.of("JPN") == Words.ENGLISH && Words.ENGLISH.title("My runs").equals("My runs")
        && Words.SIMPLIFIED.title("Deck").equals(Words.SIMPLIFIED.deck), "the panels' words by language");
    // Faint at rest, fainter over an intent, lit in LIGHT_SECONDS and back; what is on the panel always stands out of it.
    need(ControlPanel.light(0.0F, true, 0.075F) == 0.5F && ControlPanel.light(0.9F, true, 1.0F) == 1.0F && ControlPanel.light(0.2F, false, 1.0F) == 0.0F,
        "the panel lights up");
    need(ControlPanel.box(1.0F, true) == ControlPanel.box(1.0F, false) && ControlPanel.box(0.0F, true) < ControlPanel.box(0.0F, false)
        && ControlPanel.box(0.0F, false) < 0.4F && ControlPanel.ink(0.0F, true) > ControlPanel.box(0.0F, true), "the panel at rest");
  }

  /** The button alone: {@code down touched let over} a look, and whether the panel keeps it. */
  static void button() {
    String[][] cases = {
      // A press on the panel, dragged out, let go outside: the panel's to the end; the next one outside is the game's.
      {"1101 1000 1000 0010 0000 1100 1000 0010", "11110000"},
      // Without events (the polled state alone).
      {"1001 1000 0000 1000 0000", "11100"},
      // A press outside dragged over the panel and let go there: the game's.
      {"1100 1001 1001 0011 0001", "00000"},
      // A click within one frame; one whose release comes a frame later.
      {"0111 0001 0110", "100"},
      {"0101 0010 0000", "110"},
      // Let go and pressed again between two looks.
      {"1101 1111 1000 0010 0000", "11110"},
      // A release never seen (the window had lost the mouse): the next press is judged where it is, the game's or the panel's;
      // a click within a frame too.
      {"1101 1100 1000 0010 0000", "10000"},
      {"1101 1101 1000 0010 0000", "11110"},
      {"1101 0110 0000", "100"},
      {"1101 0111 0000", "110"},
      // The mouse resting on the panel, nothing pressed.
      {"0001 0001", "00"}};
    for (String[] c : cases) {
      ControlPanel.Button b = new ControlPanel.Button();
      StringBuilder got = new StringBuilder();
      int open = 0;
      for (String f : c[0].split(" ")) {
        got.append(b.step(f.charAt(0) == '1', f.charAt(1) == '1', f.charAt(2) == '1', f.charAt(3) == '1') ? '1' : '0');
        need(!b.ended || b.began || open == 1, "a release without a press in " + c[0]);
        open = b.ended ? 0 : b.began ? 1 : open;
      }
      need(got.toString().equals(c[1]) && open == 0, c[0] + " gave " + got + ", expected " + c[1] + " (open " + open + ")");
    }
  }

  // ---- the game's own InputHelper.updateFirst, patched ------------------------------------------------------------
  static boolean left;
  static boolean right;
  static int mouseX;
  static int mouseY;

  static void set(Class<?> c, String field, Object value) throws Exception {
    Field f = c.getDeclaredField(field);
    f.setAccessible(true);
    f.set(null, value);
  }

  static Object get(Class<?> c, String field) throws Exception {
    Field f = c.getDeclaredField(field);
    f.setAccessible(true);
    return f.get(null);
  }

  /** A {@code c} whose constructor did not run (it reads the game's files). */
  static <T> T bare(Class<T> c) throws Exception {
    Object unsafe = get(Class.forName("sun.misc.Unsafe"), "theUnsafe");
    return c.cast(unsafe.getClass().getMethod("allocateInstance", Class.class).invoke(unsafe, c));
  }

  /** What the game reads this frame: clicked, held, released (left), then the right button's three. */
  static String read() {
    return (InputHelper.justClickedLeft ? "C" : "-") + (InputHelper.isMouseDown ? "D" : "-") + (InputHelper.justReleasedClickLeft ? "R" : "-")
        + (InputHelper.justClickedRight ? "c" : "-") + (InputHelper.isMouseDown_R ? "d" : "-") + (InputHelper.justReleasedClickRight ? "r" : "-");
  }

  /** One frame as the game runs it (J:core/CardCrawlGame.java:588-732): the events, updateFirst, the updates, updateLast. */
  static String frame(int x, int y, boolean l, boolean r, String agent) throws Exception {
    mouseX = x;
    mouseY = y;
    if (l != left) {
      if (l) {
        InputHelper.touchDown = true;
      } else {
        InputHelper.touchUp = true;
      }
    }
    left = l;
    right = r;
    InputHelper.updateFirst();
    if (agent.equals("flag")) {  // (ChoiceScreenUtils.makeBossRewardChoice, the merchant, the boss's node)
      InputHelper.justClickedLeft = true;
    } else if (agent.equals("click")) {  // (CommandExecutor.executeClickCommand)
      InputHelper.updateFirst();
      InputHelper.justClickedLeft = true;
      InputHelper.isMouseDown = true;
      set(InputHelper.class, "isPrevMouseDown", true);
    }
    String got = read();
    InputHelper.updateLast();
    return got;
  }

  static void expect(String want, String got, String what) {
    need(want.equals(got), what + ": the game reads " + got + ", expected " + want);
  }

  static void clicks() throws Exception {
    Gdx.input = (Input) Proxy.newProxyInstance(ControlCheck.class.getClassLoader(), new Class<?>[] {Input.class}, (p, m, a) -> {
      switch (m.getName()) {
        case "getX":
          return mouseX;
        case "getY":
          return Settings.HEIGHT - mouseY;
        case "isButtonPressed":
          return ((Integer) a[0]) == 0 ? left : ((Integer) a[0]) == 1 && right;
        default:
          Class<?> r = m.getReturnType();
          return r == boolean.class ? (Object) false : r == int.class ? (Object) 0 : r == float.class ? (Object) 0.0F : r == long.class ? (Object) 0L : null;
      }
    });
    Settings.WIDTH = 1920;
    Settings.HEIGHT = 1080;
    Settings.scale = 1.0F;
    CardCrawlGame.cursor = bare(GameCursor.class);  // (a click tints it)
    CardCrawlGame.cursor.color = new com.badlogic.gdx.graphics.Color(1, 1, 1, 1);

    ControlPanel.State st = new ControlPanel.State();
    st.setup.search = true;
    ControlPanel.Layout l = plain(st);
    Advisor.delay = 0.0F;
    Advisor.macroDelay = 0.0F;
    Advisor.autoplay = true;
    hands();
    moves();
    int fx = 700;  // a place of the game's
    int fy = 400;
    String none = "------";
    // Without the panel on the screen a click where it would be is the game's, as ever.
    set(HudOverlay.class, "controls", null);
    ControlPanel.Item box = item(l, ControlPanel.Id.ADVISOR);
    int bx = Math.round(box.cx);
    int by = Math.round(box.cy);
    expect("CD----", frame(bx, by, true, false, ""), "no panel, press");
    expect("-D----", frame(bx, by, true, false, ""), "no panel, hold");
    expect("--R---", frame(bx, by, false, false, ""), "no panel, release");
    need(Advisor.autoplay, "a click without the panel flipped the autoplay");
    set(HudOverlay.class, "controls", l);
    // Off the panel: the game's.
    expect("CD----", frame(fx, fy, true, false, ""), "off the panel, press");
    expect("--R---", frame(fx, fy, false, false, ""), "off the panel, release");
    // A box: flipped once, at the press; the game reads nothing, nor at the release, wherever it is.
    expect(none, frame(bx, by, true, false, ""), "a box, press");
    need(!Advisor.autoplay, "the press did not flip the autoplay");
    expect(none, frame(bx, by, true, false, ""), "a box, hold");
    expect(none, frame(fx, fy, true, false, ""), "a box, the mouse gone off the panel");
    expect(none, frame(fx, fy, false, false, ""), "a box, release off the panel");
    expect(none, frame(fx, fy, false, false, ""), "the frame after");
    need(!Advisor.autoplay, "one press flipped the autoplay twice");
    expect("CD----", frame(fx, fy, true, false, ""), "the next press off the panel is the game's");
    expect("-D----", frame(bx, by, true, false, ""), "a card dragged over the panel is the game's");
    expect("--R---", frame(bx, by, false, false, ""), "and let go there");
    need(!Advisor.autoplay, "a drag of the game's flipped the autoplay");
    // The agent's clicks in the very frame of a press on the panel, of its hold and of its release (a boss relic).
    expect("C-----", frame(bx, by, true, false, "flag"), "the agent's click in the frame of a press");
    expect("C-----", frame(bx, by, true, false, "flag"), "... of the hold");
    expect("C-----", frame(bx, by, false, false, "flag"), "... of the release");
    need(Advisor.autoplay, "the press under the agent's click did not flip the autoplay");
    // CommunicationMod's click command, which calls the button down for a frame, alone and while the panel holds the mouse:
    // the game reads the same.
    String[] alone = {frame(fx, fy, false, false, "click"), frame(fx, fy, false, false, ""), frame(fx, fy, false, false, "")};
    String[] held = {frame(bx, by, true, false, "click"), frame(bx, by, true, false, ""), frame(bx, by, true, false, "")};
    for (int i = 0; i < alone.length; i++) {
      expect(alone[i], held[i], "the click command under a held press, frame " + i);
    }
    need(alone[0].equals("CD----") && alone[1].equals("--R---") && alone[2].equals(none), "the click command alone: " + String.join(" ", alone));
    expect(none, frame(bx, by, false, false, ""), "the release after it");
    // A slider: from stop to stop, out of the panel sideways, not after a jump of the cursor; let go anywhere.
    ControlPanel.Item sl = item(l, ControlPanel.Id.MACRO);
    int sy = Math.round(sl.cy);
    float gap = (sl.x1 - sl.x0) / (STOPS.length - 1);
    expect(none, frame(Math.round(sl.x0 + 2 * gap), sy, true, false, ""), "a slider, press");
    need(Advisor.macroDelay == 0.5F, "the press on the track: " + Advisor.macroDelay);
    frame(Math.round(sl.x0 + 3 * gap + 5), sy + 30, true, false, "");
    need(Advisor.macroDelay == 1.0F, "the drag: " + Advisor.macroDelay);
    expect(none, frame(1080, 380, true, false, "click").replace("CD", "--"), "the click command in a drag");
    need(Advisor.macroDelay == 1.0F, "the cursor's jump moved the slider: " + Advisor.macroDelay);
    expect("--R---", frame(1919, sy, true, false, ""), "the click command's own release");
    need(Advisor.macroDelay == 2.0F, "the drag past the end: " + Advisor.macroDelay);
    set(HudOverlay.class, "controls", null);  // (a screen came up over the panel in the middle of the drag)
    frame(Math.round(sl.x0), sy, true, false, "");
    need(Advisor.macroDelay == 0.0F, "the drag went on: " + Advisor.macroDelay);
    expect(none, frame(fx, fy, false, false, ""), "its release");
    need(Advisor.macroDelay == 0.0F && Advisor.delay == 0.0F, "the other slider moved, or the release did");
    set(HudOverlay.class, "controls", l);
    frame(Math.round(sl.x0 + 4 * gap), sy, false, false, "");
    need(Advisor.macroDelay == 0.0F, "the slider follows a mouse that let it go");
    // A slider held as the window loses the mouse: the next press off the panel is the game's, and moves no slider.
    frame(Math.round(sl.x0 + 2 * gap), sy, true, false, "");
    need(Advisor.macroDelay == 0.5F, "the press on the track again: " + Advisor.macroDelay);
    left = false;  // (no event of it)
    expect("CD----", frame(fx, sy, true, false, ""), "a press after a lost release");
    expect("-D----", frame(Math.round(sl.x0 + 4 * gap), sy, true, false, ""), "... held over the panel");
    expect("--R---", frame(fx, fy, false, false, ""), "... let go");
    need(Advisor.macroDelay == 0.5F, "the lost slider moved: " + Advisor.macroDelay);
    // The animations' speed by its slider: a frame of a fight lasts as many times as long, any other what it lasted.
    ControlPanel.Item v = item(l, ControlPanel.Id.SPEED);
    int vy = Math.round(v.cy);
    expect(none, frame(Math.round(v.x1), vy, true, false, ""), "the speed's slider, press");
    need(AnimationSpeed.now() == 2.0F && AnimationSpeed.frame(0.02F, true) == 0.04F && AnimationSpeed.frame(0.02F, false) == 0.02F, "2x");
    frame(Math.round(v.x0), vy, true, false, "");
    need(AnimationSpeed.now() == 1.0F && AnimationSpeed.frame(0.016F, true) == 0.016F, "1x is the game as it is");
    expect(none, frame(Math.round(v.x0), vy, false, false, ""), "... let go");
    need(Advisor.macroDelay == 0.5F && Advisor.delay == 0.0F, "a delay moved with the speed");
    AnimationSpeed.set(5.0F);  // (no frame of a fight is told to last longer than the engine's tick, and none shorter than it was)
    need(AnimationSpeed.frame(0.016F, true) == 0.016F * 5.0F && AnimationSpeed.frame(0.05F, true) == AnimationSpeed.LONGEST
        && AnimationSpeed.frame(0.12F, true) == 0.12F && AnimationSpeed.frame(0.05F, false) == 0.05F, "the longest frame");
    AnimationSpeed.set(1.0F);
    need(AnimationSpeed.given("1.5") == 1.5F && AnimationSpeed.given(null) == 1.0F && AnimationSpeed.given("x") == 1.0F && AnimationSpeed.given("0.5") == 1.0F
        && AnimationSpeed.given("99") == 1.0F && AnimationSpeed.given("NaN") == 1.0F, "a launch's speed");
    // The right button on the panel does nothing, to the game neither; elsewhere it is the game's.
    expect(none, frame(bx, by, false, true, ""), "the right button on the panel");
    expect(none, frame(bx, by, false, false, ""), "... let go");
    expect("---cd-", frame(fx, fy, false, true, ""), "the right button elsewhere");
    expect("-----r", frame(fx, fy, false, false, ""), "... let go");
    // Under a card's or a relic's close-up the panel takes nothing.
    CardCrawlGame.isPopupOpen = true;
    expect("CD----", frame(bx, by, true, false, ""), "a press under a close-up");
    expect("--R---", frame(bx, by, false, false, ""), "... let go");
    CardCrawlGame.isPopupOpen = false;
    // A failure lets every click through from then on.
    java.io.PrintStream err = System.err;
    System.setErr(new java.io.PrintStream(new java.io.ByteArrayOutputStream()));
    l.items.set(0, null);
    expect("CD----", frame(bx, by, true, false, ""), "a press the panel fails on");
    System.setErr(err);
    expect("--R---", frame(bx, by, false, false, ""), "... let go");
    set(HudOverlay.class, "controls", plain(st));
    expect("CD----", frame(bx, by, true, false, ""), "a press after a failure");
    frame(bx, by, false, false, "");
    need(get(HudOverlay.class, "controlsBroken").equals(true), "the panel stayed on after its clicks failed");
  }

  /** The network's own hands (OwnHands) at the game's {@code updateFirst}: the press lands where it aims, whoever else is there. */
  static void hands() throws Exception {
    Class<?> own = selfsts.bridge.OwnHands.class;
    ControlPanel.State st = new ControlPanel.State();
    ControlPanel.Layout l = plain(st);
    set(HudOverlay.class, "controls", l);
    set(HudOverlay.class, "controlsBroken", false);
    Advisor.autoplay = true;
    ControlPanel.Item box = item(l, ControlPanel.Id.ADVISOR);
    int bx = Math.round(box.cx);
    int by = Math.round(box.cy);
    expect("------", frame(300, 200, false, false, ""), "before a move");
    // What counts as the player's own: a press and its release, each (the game acts on the release of most), of either button; none on a panel.
    touched(0, () -> frame(300, 200, false, false, ""), "nothing");
    touched(1, () -> frame(300, 200, true, false, ""), "the player's press");
    touched(0, () -> frame(300, 200, true, false, ""), "the button held");
    touched(1, () -> frame(300, 200, false, false, ""), "the player's release");
    touched(1, () -> frame(300, 200, false, true, ""), "the right button's press");
    touched(1, () -> frame(300, 200, false, false, ""), "the right button's release");
    touched(0, () -> {
      frame(bx, by, true, false, "");
      frame(bx, by, false, false, "");
    }, "a click on our own panel");
    Advisor.autoplay = true;
    long before = (Long) get(own, "touches");
    set(own, "begun", true);
    set(own, "placed", true);
    set(own, "x", bx);
    set(own, "y", by);
    set(own, "down", true);
    expect("CD----", frame(300, 200, false, false, ""), "a move's press under the panel");
    need(InputHelper.mX == bx && InputHelper.mY == by, "the press is at " + InputHelper.mX + "," + InputHelper.mY + ", not at " + bx + "," + by);
    need(Advisor.autoplay, "a move's press under the panel flipped a box of it");
    set(own, "down", false);
    expect("--R---", frame(300, 200, false, false, ""), "a move's release");
    need(InputHelper.mX == bx && InputHelper.mY == by, "the release is somewhere else");
    set(own, "y", Settings.HEIGHT + 379);
    frame(300, 200, false, false, "");
    need(InputHelper.mY == Settings.HEIGHT + 379, "a place above the window, where a shop's cards slide in from, is cut to " + InputHelper.mY);
    set(own, "begun", false);
    set(own, "placed", false);
    expect("------", frame(300, 200, false, false, ""), "after the move");
    need(InputHelper.mX == 300 && InputHelper.mY == 200, "the player's mouse did not come back");
    need((Long) get(own, "touches") == before, "the network's own hands were counted for the player's");
    frame(bx, by, true, false, "");
    need(!Advisor.autoplay, "the player's press on the panel after a move is not the panel's");
    frame(bx, by, false, false, "");
    Advisor.autoplay = true;
  }

  interface Frames {
    void run() throws Exception;
  }

  static void touched(int want, Frames f, String what) throws Exception {
    long before = (Long) get(selfsts.bridge.OwnHands.class, "touches");
    f.run();
    long got = (Long) get(selfsts.bridge.OwnHands.class, "touches") - before;
    need(got == want, what + " counted " + got + " times, expected " + want);
  }

  static Object call(String method) throws Exception {
    java.lang.reflect.Method m = selfsts.bridge.OwnHands.class.getDeclaredMethod(method);
    m.setAccessible(true);
    return m.invoke(null);
  }

  /** One update of a move, as OwnHands.Frame has it: the step, the game's update ({@code frame}), the look at its end. */
  static String update(int x, int y, boolean l) throws Exception {
    call("step");
    String got = frame(x, y, l, false, "");
    call("stepped");  // (from CommunicationMod's look, then from Frame.Postfix)
    call("stepped");
    return got;
  }

  static void start(selfsts.decisions.Decisions.Act act) throws Exception {
    Class<?> own = selfsts.bridge.OwnHands.class;
    set(own, "act", act);
    set(own, "input", "MAP a move");
    set(own, "next", 0);
    set(own, "waits", 0);
    set(own, "begun", true);
    set(own, "failed", null);
  }

  static void over(String failed, String what) throws Exception {
    Class<?> own = selfsts.bridge.OwnHands.class;
    need(get(own, "act") == null && !(Boolean) get(own, "begun") && !(Boolean) get(own, "placed") && !(Boolean) get(own, "down"), what + ": the move is not over");
    Object why = get(own, "failed");
    need(failed == null ? why == null : why != null && why.toString().contains(failed), what + ": it says " + why + ", expected " + failed);
  }

  /** A move from its first step to its end, with made-up steps: taken, not taken, thrown; and the player's press in its middle. */
  static void moves() throws Exception {
    selfsts.decisions.Hands hands = (selfsts.decisions.Hands) get(selfsts.bridge.OwnHands.class, "HANDS");
    java.io.PrintStream err = System.err;
    System.setErr(new java.io.PrintStream(new java.io.ByteArrayOutputStream()));  // (the failures here are meant)
    try {
      int[] n = new int[3];
      // A move that breaks off with the button down: the release the game sees then is not the player's.
      touched(0, () -> {
        start(new selfsts.decisions.Decisions.Act().then(() -> {
          hands.moveTo(900, 500);
          hands.press();
        }));
        expect("CD----", update(300, 200, false), "a move that only presses");
        over(null, "a move that only presses");
        expect("--R---", update(300, 200, false), "the release after it");
      }, "a move's own release after its end");
      touched(2, () -> {
        update(300, 200, true);
        update(300, 200, false);
      }, "the player's click after that");
      // Press, release: an update each; over, and checked, with the last one's end.
      start(new selfsts.decisions.Decisions.Act().then(() -> {
        hands.moveTo(900, 500);
        hands.press();
      }).then(() -> hands.release()).verify("a click", () -> ++n[0] > 0));
      expect("CD----", update(300, 200, false), "a move's first update");
      need(n[0] == 0, "checked before its last step");
      expect("--R---", update(300, 200, false), "a move's second update");
      over(null, "a click taken");
      need(n[0] == 1, "checked " + n[0] + " times");
      expect("------", update(300, 200, false), "after it");
      // The player's own press in the release's update: the release is the move's, the press theirs, an update later.
      start(new selfsts.decisions.Decisions.Act().then(() -> {
        hands.moveTo(900, 500);
        hands.press();
      }).then(() -> hands.release()));
      update(300, 200, false);
      expect("--R---", update(300, 200, true), "the move's release as the player presses");
      need(InputHelper.mX == 900 && InputHelper.mY == 500, "the release went to the player's mouse");
      over(null, "with the player's press");
      expect("CD----", update(300, 200, true), "the player's press, an update later");
      need(InputHelper.mX == 300 && InputHelper.mY == 200, "the player's press is somewhere else");
      expect("--R---", update(300, 200, false), "and its release");
      // A press and a release of theirs within one update of a move: both come after it.
      start(new selfsts.decisions.Decisions.Act().then(() -> {}));
      InputHelper.touchDown = true;
      InputHelper.touchUp = true;
      expect("------", update(300, 200, false), "a whole click of the player's in a move's update");
      need(update(300, 200, false).charAt(0) == 'C' && update(300, 200, false).charAt(2) == 'R', "the player's click was lost");
      update(300, 200, false);
      // A click the game never takes: waited for, then taken back and told.
      boolean[] armed = new boolean[1];
      selfsts.decisions.Decisions.Act lost = new selfsts.decisions.Decisions.Act().then(() -> armed[0] = true);
      lost.taken = () -> !armed[0];
      lost.undo = () -> armed[0] = false;
      start(lost);
      for (int i = 0; i < 60; i++) {
        update(300, 200, false);
        need(get(selfsts.bridge.OwnHands.class, "act") != null && armed[0], "given up after " + i + " updates");
      }
      update(300, 200, false);
      over("still waited", "a click never taken");
      need(!armed[0], "a click given up is still armed");
      // Taken two updates later: no failure.
      int[] later = new int[1];
      selfsts.decisions.Decisions.Act slow = new selfsts.decisions.Decisions.Act().then(() -> {});
      slow.taken = () -> ++later[0] > 2;
      start(slow);
      for (int i = 0; i < 3; i++) {
        update(300, 200, false);
      }
      over(null, "a click taken late");
      // Not taken, by its check; a step that throws: told, taken back, over.
      start(new selfsts.decisions.Decisions.Act().then(() -> {}).verify("a check", () -> false));
      update(300, 200, false);
      over("not taken: a check", "a failed check");
      start(new selfsts.decisions.Decisions.Act().then(() -> {
        hands.press();
        throw new IllegalStateException("made up");
      }));
      update(300, 200, false);
      over("threw", "a step that throws");
      expect("------", update(300, 200, false), "after a step that threw");
    } finally {
      System.setErr(err);
    }
  }

  static void put(Object o, String field, Object value) throws Exception {
    Field f = o.getClass().getDeclaredField(field);
    f.setAccessible(true);
    f.set(o, value);
  }

  /** The log panel's scroll bar and the wheel over the panel (LogPanel.Scroll, ControlClicks), through the game's updateFirst. */
  static void logBar() throws Exception {
    Object box = bare(Class.forName("selfsts.bridge.DeckPanel$Box"));
    put(box, "x", 20.0F);
    put(box, "y", 300.0F);
    put(box, "w", 500.0F);
    put(box, "h", 200.0F);
    Object bar = bare(Class.forName("selfsts.bridge.HudOverlay$LogBar"));
    put(bar, "box", box);
    put(bar, "x0", 490.0F);
    put(bar, "x1", 510.0F);
    put(bar, "top", 480.0F);
    put(bar, "track", 160.0F);
    put(bar, "high", 24.0F);
    put(bar, "total", 40);
    put(bar, "shown", 10);
    set(Class.forName("selfsts.bridge.ControlClicks"), "broken", false);  // (the last check before this one broke it on purpose)
    set(HudOverlay.class, "logBar", bar);
    selfsts.bridge.LogPanel.Scroll at = (selfsts.bridge.LogPanel.Scroll) get(HudOverlay.class, "LOG_SCROLL");
    frame(5, 5, false, false, "");
    need(at.from(40, 10) == 30, "the log does not start at its newest lines");
    expect("------", frame(500, 470, true, false, ""), "a press on the log's bar");
    need(at.from(40, 10) == 0 && at.held(), "the bar pressed at its top: " + at.from(40, 10));
    expect("------", frame(300, 400, true, false, ""), "the bar dragged, the mouse off it");
    need(at.from(40, 10) > 5 && at.from(40, 10) < 25, "the bar does not follow: " + at.from(40, 10));
    expect("------", frame(300, 400, false, false, ""), "the bar let go");
    need(!at.held(), "the bar is still held");
    String there = frame(300, 400, true, false, "");
    need(there.startsWith("CD"), "a press on the log's text is the game's: " + there);
    frame(300, 400, false, false, "");
    int was = at.from(40, 10);
    InputHelper.scrolledUp = true;
    mouseX = 300;
    mouseY = 400;
    InputHelper.updateFirst();
    need(!InputHelper.scrolledUp && at.from(40, 10) < was, "the wheel over the log reaches the game");
    InputHelper.updateLast();
    was = at.from(40, 10);
    InputHelper.scrolledDown = true;
    mouseX = 900;
    InputHelper.updateFirst();
    need(InputHelper.scrolledDown && at.from(40, 10) == was, "the wheel elsewhere does not reach the game");
    InputHelper.updateLast();
    // The panel gone (the main menu, the overlay off): its bar goes with it, held or not.
    frame(500, 400, true, false, "");
    need(at.held(), "the bar is not taken");
    java.lang.reflect.Method gone = HudOverlay.class.getDeclaredMethod("controlsGone");
    gone.setAccessible(true);
    gone.invoke(null);
    need(!at.held() && get(HudOverlay.class, "logBar") == null, "the bar outlives its panel");
    frame(500, 400, false, false, "");
    need(frame(500, 400, true, false, "").startsWith("CD"), "a press where the bar was is the game's");
    frame(500, 400, false, false, "");
    mouseX = 300;
    InputHelper.scrolledUp = true;
    InputHelper.updateFirst();
    need(InputHelper.scrolledUp, "the wheel where no log scrolls does not reach the game");
    InputHelper.updateLast();
  }

  public static void main(String[] a) throws Exception {
    if (a.length > 0 && a[0].equals("render")) {
      render(a);
      return;
    }
    layout();
    button();
    clicks();
    logBar();
    System.out.println("log panel: its bar held and the wheel over it kept from the game, elsewhere the game's");
    System.out.println("own hands: a move's press lands where it aims, under the panel too, and the player's mouse comes back; a move taken, late, not at all, thrown, or under the player's own click");
    System.out.println("control panel: its layout, its boxes and sliders, and the game's own updateFirst under a press on it: "
        + "nothing reaches the game, CommunicationMod's clicks do");
    System.exit(0);
  }

  // ---- render -------------------------------------------------------------------------------------------------------
  static void render(String[] a) throws Exception {
    Map<String, String> arg = new HashMap<>();
    for (int i = 2; i < a.length; i++) {
      int eq = a[i].indexOf('=');
      arg.put(a[i].substring(0, eq), a[i].substring(eq + 1));
    }
    String[] size = arg.getOrDefault("size", "1280x720").split("x");
    int width = Integer.parseInt(size[0]);
    int height = Integer.parseInt(size[1]);
    float s = Math.min(width / 1920.0F, height / 1080.0F);
    float k = s * HudOverlay.FONT_SCALE * ControlPanel.TEXT;
    ControlPanel.State st = new ControlPanel.State();
    st.autoplay = !"0".equals(arg.get("auto"));
    String search = arg.getOrDefault("search", "1");
    st.setup.search = !search.equals("no");
    st.setup.note = arg.getOrDefault("note", "--search full");
    String lang = arg.getOrDefault("lang", "eng").toUpperCase();
    st.words = Words.of(lang);
    float lit = Float.parseFloat(arg.getOrDefault("lit", "1"));
    boolean intent = "1".equals(arg.get("intent"));
    float ba = ControlPanel.box(lit, intent);
    float ink = ControlPanel.ink(lit, intent);
    st.search = !search.equals("0");
    st.hints = !"0".equals(arg.get("hints"));
    st.log = !"0".equals(arg.get("log"));
    st.deck = "1".equals(arg.get("deck"));
    st.combat = Float.parseFloat(arg.getOrDefault("combat", "0.25"));
    st.macro = Float.parseFloat(arg.getOrDefault("macro", "1"));
    st.speed = Float.parseFloat(arg.getOrDefault("speed", "1"));
    for (String b : arg.getOrDefault("ban", "").split(";")) {
      if (!b.isEmpty()) {
        st.setup.bans.add(b);
      }
    }
    BufferedImage img = new BufferedImage(width, height, BufferedImage.TYPE_INT_ARGB);
    Graphics2D g = img.createGraphics();
    g.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON);
    g.setRenderingHint(RenderingHints.KEY_TEXT_ANTIALIASING, RenderingHints.VALUE_TEXT_ANTIALIAS_ON);
    g.setRenderingHint(RenderingHints.KEY_INTERPOLATION, RenderingHints.VALUE_INTERPOLATION_BICUBIC);
    if (arg.containsKey("bg")) {
      g.drawImage(ImageIO.read(new File(arg.get("bg"))), 0, 0, width, height, null);
    } else {
      g.setColor(new java.awt.Color(0.16F, 0.20F, 0.24F));
      g.fillRect(0, 0, width, height);
      g.setColor(new java.awt.Color(0.10F, 0.10F, 0.12F));
      g.fillRect(0, 0, width, Math.round(64 * s));
    }
    // (The faces of the tips' fonts in each language: J:helpers/FontHelper.java:33-43, 280-285.)
    Font plain = HudCheck.font(lang.equals("ZHS") ? "font/zhs/NotoSansMonoCJKsc-Regular.otf" : lang.equals("ZHT") ? "font/zht/NotoSansCJKtc-Regular.otf"
        : "font/Kreon-Regular.ttf", Math.round(22.0F * k));
    Font bold = HudCheck.font(lang.equals("ZHS") ? "font/zhs/SourceHanSerifSC-Bold.otf" : lang.equals("ZHT") ? "font/zht/NotoSansCJKtc-Bold.otf"
        : "font/Kreon-Bold.ttf", Math.round(23.0F * k));
    FontMetrics pm = g.getFontMetrics(plain);
    FontMetrics bm = g.getFontMetrics(bold);
    float top = Math.min(height * 0.85F, height - 160.0F * s);
    ControlPanel.Layout l = ControlPanel.layout(st, width - 24.0F * s, top, s, k, STOPS, (t, b) -> (b ? bm : pm).stringWidth(t));
    float edge = Math.min(32.0F * s, l.h / 2.0F);
    BufferedImage tt = HudCheck.image("images/ui/tip/tipTop.png");
    BufferedImage tm = HudCheck.image("images/ui/tip/tipMid.png");
    BufferedImage tb = HudCheck.image("images/ui/tip/tipBot.png");
    HudCheck.box(g, HudCheck.tint(tt, 0, 0, 0, ba / 2), HudCheck.tint(tm, 0, 0, 0, ba / 2), HudCheck.tint(tb, 0, 0, 0, ba / 2), l.x + 9 * s,
        l.y - 14 * s, l.w, l.h, edge, height);
    HudCheck.box(g, HudCheck.tint(tt, 1, 1, 1, ba), HudCheck.tint(tm, 1, 1, 1, ba), HudCheck.tint(tb, 1, 1, 1, ba), l.x, l.y, l.w, l.h,
        edge, height);
    BufferedImage box = HudCheck.image("images/ui/option/toggleButtonBase.png");
    BufferedImage tick = HudCheck.image("images/ui/option/toggleButtonOverlay2.png");
    BufferedImage line = HudCheck.image("images/ui/option/sliderBg.png");
    BufferedImage gem = HudCheck.image("images/ui/option/slider.png");
    for (ControlPanel.Item i : l.items) {
      float ia = i.dim ? 0.4F * ink : ink;
      if (i.slider) {
        float th = 24.0F * k;
        float o = 9.0F * (i.x1 - i.x0) / 232.0F;
        draw(g, HudCheck.tint(line, 1, 1, 1, ia), i.x0 - o, i.cy - th / 2, i.x1 - i.x0 + 2 * o, th, height);
        g.setColor(new java.awt.Color(0.62F, 0.58F, 0.45F, ia));
        float d = 5.0F * k;
        for (int n = 1; n < i.stops.length - 1; n++) {
          float x = i.x0 + n * (i.x1 - i.x0) / (i.stops.length - 1);
          g.fill(new java.awt.geom.Rectangle2D.Float(x - d / 2, height - i.cy - d / 2, d, d));
        }
        float kn = 40.0F * k;
        if (i.live) {
          draw(g, HudCheck.tint(gem, 1, 1, 1, ia), i.knob - kn / 2, i.cy - kn / 2, kn, kn, height);
        }
      } else {
        draw(g, HudCheck.tint(box, 1, 1, 1, ia), i.cx - i.side / 2, i.cy - i.side / 2, i.side, i.side, height);
        if (i.on) {
          draw(g, HudCheck.tint(tick, 1, 1, 1, ia), i.cx - i.side / 2, i.cy - i.side / 2, i.side, i.side, height);
        }
      }
    }
    for (ControlPanel.Text t : l.texts) {
      Font f = t.bold ? bold : plain;
      float w = (t.bold ? bm : pm).stringWidth(t.text) * t.squeeze;
      AffineTransform before = g.getTransform();
      g.translate(t.right ? t.x - w : t.x, height - t.y + HudCheck.capHeight(f, g));
      g.scale(t.squeeze, 1.0);
      g.setFont(f);
      g.setColor(new java.awt.Color(0, 0, 0, 0.3F * ink));
      g.drawString(t.text, Math.max(1, 2 * s), Math.max(1, 2 * s));
      g.setColor(HudCheck.awt(t.color.equals("gold") ? HudCheck.GOLD : t.color.equals("dim") ? HudCheck.DIM : HudCheck.CREAM, ink));
      g.drawString(t.text, 0, 0);
      g.setTransform(before);
    }
    g.dispose();
    if ("1".equals(arg.get("crop"))) {
      int cx = Math.max(0, Math.round(l.x - 30 * s));
      int cy = Math.round(height - (l.y + l.h) - 24 * s);
      img = img.getSubimage(cx, cy, width - cx, Math.min(height - cy, Math.round(l.h + 60 * s)));
    }
    ImageIO.write(img, "png", new File(a[1]));
    System.out.println("control render: " + a[1] + " (" + width + "x" + height + "): " + Math.round(l.w) + "x" + Math.round(l.h) + " at "
        + Math.round(l.x) + "," + Math.round(l.y));
  }

  static void draw(Graphics2D g, BufferedImage i, float x, float y, float w, float h, int height) {
    g.drawImage(i, new AffineTransform(w / i.getWidth(), 0, 0, h / i.getHeight(), x, height - y - h), null);
  }
}
