package selfsts.bridge;

import com.google.gson.JsonParser;
import java.util.ArrayList;
import java.util.List;

/**
 * The log panel without the game ({@link LogPanel}): the rows kept over the payloads, the lines shown, the scrolling ({@code
 * java selfsts.bridge.LogCheck}, build.sh's). The mouse on its bar and the wheel over it are {@code ControlCheck}'s.
 */
public final class LogCheck {
  static void need(boolean ok, String what) {
    if (!ok) {
      throw new AssertionError("log check: " + what);
    }
  }

  /** A payload of the rooms {@code a} to {@code b}, two a floor, each of two lines; the last floor's are new. */
  static LogPanel told(int a, int b, String mark) {
    StringBuilder s = new StringBuilder("{\"max_lines\":9,\"rows\":[");
    for (int n = a; n <= b; n++) {
      s.append(n == a ? "" : ",").append("{\"n\":").append(n).append(",\"f\":\"").append(n / 2).append("\",\"room\":[\"r").append(n).append(mark)
          .append("\",\"text\"],\"new\":").append(n / 2 == b / 2).append(",\"w\":[\"9").append(n / 2 % 10).append("%\"],\"lines\":[[[\"one\",\"text\"]],[[\"two\",\"dim\"]]]}");
    }
    return LogPanel.join(LogPanel.parse(new JsonParser().parse(s.append("]}").toString())));
  }

  static LogPanel laid(LogPanel p) {
    p.layout(t -> t.length(), 400.0F, 2.0F, 1.0F, 1.0F, true);
    return p;
  }

  static String rooms(LogPanel p) {
    StringBuilder b = new StringBuilder();
    for (LogPanel.Row r : p.rows) {
      b.append(r.room).append(r.fresh ? "* " : " ");
    }
    return b.toString().trim();
  }

  /** The lines shown from {@code from}: {@code floor:room} on a row's first line, {@code .} on another. */
  static String shown(LogPanel p, int from) {
    StringBuilder b = new StringBuilder();
    for (LogPanel.Drawn d : p.view(from)) {
      need((d.floor == null) == (d.win == null), "a floor without its win probability, or the other way round");
      b.append(d.room == null ? "." : (d.floor == null ? "" : d.floor) + ":" + d.room).append(' ');
    }
    return b.toString().trim();
  }

  static void eq(String want, String got, String what) {
    need(want.equals(got), what + ": " + got + ", expected " + want);
  }

  static void rows() {
    eq("r0 r1 r2* r3*", rooms(told(0, 3, "")), "the first payload");
    LogPanel p = told(2, 5, "b");
    eq("r0 r1 r2b r3b r4b* r5b*", rooms(p), "the second payload: the old rows kept, those told again new, the last floor's alone fresh");
    LogPanel lone = LogPanel.parse(new JsonParser().parse("{\"rows\":[{\"f\":\"1\",\"room\":[\"x\"],\"lines\":[[[\"a\"]]]}]}"));
    need(LogPanel.join(lone).rows.size() == 1 && LogPanel.join(null) == null, "a payload without numbers is its own");
    eq("r0c* r1c*", rooms(told(0, 1, "c")), "another run: what is past its newest row goes");
    told(0, 30, "");
    need(told(900, 1400, "").rows.size() <= LogPanel.MAX_KEPT, "more rows kept than a run has");
    told(0, 0, "");
  }

  static void view() {
    LogPanel p = laid(told(0, 1, ""));
    eq("0:r0 . :r1 .", shown(p, p.rest()), "a short log");
    p = laid(told(0, 9, ""));
    need(p.drawn.size() == 20 && p.rest() == 11, "ten rooms of two lines: " + p.drawn.size());
    eq(". 3:r6 . :r7 . 4:r8 . :r9 .", shown(p, p.rest()), "the newest nine lines");
    eq("0:r0 . :r1 . 1:r2 . :r3 . 2:r4", shown(p, 0), "the first nine");
    eq(":r1 . 1:r2 . :r3 . 2:r4 . :r5".replaceFirst(":", "0:"), shown(p, 2), "a floor is named on the first of its rows that is shown");
    eq(shown(p, 11), shown(p, 99), "past the end");
    eq(shown(p, 0), shown(p, -4), "before the start");
    List<LogPanel.Drawn> was = new ArrayList<>(p.drawn);
    LogPanel q = laid(told(8, 9, ""));
    need(q.drawn.get(0) == was.get(0) && q.drawn.size() == 20, "an old room is wrapped again with every payload");
    q = laid(told(8, 10, ""));
    need(q.drawn.get(0) != was.get(0) && q.drawn.size() == 22, "a wider room's name, and the old rows keep their old wrapping");
  }

  /** What the network would have chosen goes with the hints, on every floor, also where the payloads no longer reach. */
  static void notes() {
    told(0, 0, "");
    LogPanel p = LogPanel.join(LogPanel.parse(new JsonParser().parse("{\"rows\":[{\"n\":1,\"w\":[\"9%\"],\"notes\":1,\"f\":\"1\",\"room\":[\"a\"],\"lines\":[[[\"x\"]],[[\"AI\"]]]},"
        + "{\"n\":2,\"w\":[\"9%\"],\"notes\":1,\"f\":\"2\",\"room\":[\"map\"],\"lines\":[[[\"AI\"]]]},{\"n\":3,\"w\":[\"9%\"],\"f\":\"3\",\"room\":[\"b\"],\"lines\":[[[\"y\"]]]}]}")));
    p = told(4, 5, "");
    p.layout(t -> t.length(), 400.0F, 2.0F, 1.0F, 1.0F, true);
    eq("0:r0 . 1:a . 2:map 3:b 2:r4 . :r5 .", shown(p, 0) + " .", "with the hints");
    p.layout(t -> t.length(), 400.0F, 2.0F, 1.0F, 1.0F, false);
    eq("0:r0 . 1:a 3:b 2:r4 . :r5 .", shown(p, 0), "without the hints");
    told(0, 0, "");
  }

  static void scroll() {
    LogPanel.Scroll s = new LogPanel.Scroll();
    need(s.from(5, 9) == 0 && s.from(20, 9) == 11 && s.from(22, 9) == 13, "at rest the newest lines");
    s.wheel(true, 20, 9);
    need(s.from(20, 9) == 9 && s.from(24, 9) == 9, "scrolled up, it stays while lines are added");
    s.wheel(false, 20, 9);
    need(s.from(20, 9) == 11 && s.from(24, 9) == 15, "back at the end it follows again");
    for (int i = 0; i < 30; i++) {
      s.wheel(true, 20, 9);
    }
    need(s.from(20, 9) == 0, "past the top");
    s.tick(true, 60.0F);
    s.tick(false, 9.0F);
    need(s.from(20, 9) == 0, "it went back too soon");
    s.tick(false, 1.5F);
    need(s.from(20, 9) == 11, "it did not go back by itself");
    s.wheel(true, 5, 9);
    need(s.from(5, 9) == 0, "nothing to scroll");
    // The bar: a track of 100 with a thumb of 12, for 100 lines, 10 shown: 88 to move in.
    s = new LogPanel.Scroll();
    need(s.thumbAt(100.0F, 12.0F, 100, 10) == 88.0F, "the thumb");
    s.take(90.0F, 100.0F, 12.0F, 100, 10);
    need(s.held() && s.from(100, 10) == 90, "taken where it stands it does not move");
    s.drag(46.0F, 100.0F, 12.0F, 100, 10);
    need(s.from(100, 10) == 45, "dragged to the middle: " + s.from(100, 10));
    s.tick(false, 60.0F);
    need(s.from(100, 10) == 45, "held, it stays");
    s.drag(500.0F, 100.0F, 12.0F, 100, 10);
    need(s.from(100, 10) == 90 && s.from(104, 10) == 90, "held at the end it does not run on");
    s.letGo();
    need(!s.held() && s.from(104, 10) == 90, "let go above the new end it stays");
    s.take(6.0F, 100.0F, 12.0F, 104, 10);
    s.letGo();
    need(s.from(104, 10) == 0, "the track pressed at its top");
  }

  public static void main(String[] a) {
    rows();
    view();
    notes();
    scroll();
    System.out.println("log panel: the run's rows kept over the payloads, the lines shown, the wheel and the bar");
  }
}
