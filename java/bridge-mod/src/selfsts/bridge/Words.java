package selfsts.bridge;

import com.megacrit.cardcrawl.core.Settings;

/**
 * The panels' own words in the game's language (version 29; the user, 2026-12-29: "for people who play in Chinese"):
 * English, and Chinese as the game has it, simplified ({@code ZHS}) and traditional ({@code ZHT}). Every other language
 * reads English. The panels' fonts are made from the game's own font files, which hold the language's characters.
 *
 * <p>These are the words the mod itself writes: the control panel, the advisor panel's title, the log's and the deck panel's
 * few of their own, and the other panels' titles where they are the defaults the agent sends ({@link #title}: a title the player chose in advisor_style.json stays).
 * What the agent writes inside the panels (the log's rows, the options' lines) is still English around the game's own names.
 */
public final class Words {
  public static final Words ENGLISH = new Words(
      "Controls", ": hide", "Advisor mode", "Search", "Show hints", "Log", "Deck", "Combat delay", "Macro delay", "none yet",
      "Banned: ", ", ", " more", " s", "Autoplay", "You play", ": take over", ": autoplay", ": hide hints", ": show hints", "delay",
      "Last rooms", "Win", " more", "Animation speed");
  public static final Words SIMPLIFIED = new Words(
      "控制面板", "：隐藏", "顾问模式", "搜索", "显示提示", "日志", "牌组", "战斗延迟", "非战斗延迟", "暂无",
      "禁用：", "、", " 张", "秒", "自动游玩", "手动游玩", "：接管", "：自动游玩", "：隐藏提示", "：显示提示", "延迟",
      "最近几层", "胜率", " 种", "动画速度");
  public static final Words TRADITIONAL = new Words(
      "控制面板", "：隱藏", "顧問模式", "搜尋", "顯示提示", "日誌", "牌組", "戰鬥延遲", "非戰鬥延遲", "暫無",
      "禁用：", "、", " 張", "秒", "自動遊玩", "手動遊玩", "：接管", "：自動遊玩", "：隱藏提示", "：顯示提示", "延遲",
      "最近幾層", "勝率", " 種", "動畫速度");

  public final String controls;
  /** After a key's name. */
  public final String hide;
  public final String advisor;
  public final String search;
  public final String hints;
  public final String log;
  public final String deck;
  public final String combat;
  /** The delay out of fights. */
  public final String macro;
  /** Beside a search this class has none of (the agent's "none yet"). */
  public final String none;
  public final String banned;
  public final String comma;
  /** After "+3": more banned cards than fit. */
  public final String more;
  public final String seconds;
  public final String autoplay;
  public final String youPlay;
  public final String takeOver;
  public final String toAutoplay;
  public final String hideHints;
  public final String showHints;
  public final String delay;
  public final String lastRooms;
  public final String win;
  /** After "+3": more names than the deck panel has room for. */
  public final String moreNames;
  /** How fast the fights go. */
  public final String speed;

  private Words(String... w) {
    if (w.length != 25) {
      throw new IllegalArgumentException(w.length + " words");
    }
    controls = w[0];
    hide = w[1];
    advisor = w[2];
    search = w[3];
    hints = w[4];
    log = w[5];
    deck = w[6];
    combat = w[7];
    macro = w[8];
    none = w[9];
    banned = w[10];
    comma = w[11];
    more = w[12];
    seconds = w[13];
    autoplay = w[14];
    youPlay = w[15];
    takeOver = w[16];
    toAutoplay = w[17];
    hideHints = w[18];
    showHints = w[19];
    delay = w[20];
    lastRooms = w[21];
    win = w[22];
    moreNames = w[23];
    speed = w[24];
  }

  /** The words of a language by the game's name for it ({@code ENG}, {@code ZHS}, ...). */
  public static Words of(String language) {
    return "ZHS".equals(language) ? SIMPLIFIED : "ZHT".equals(language) ? TRADITIONAL : ENGLISH;
  }

  /** The words of the language the game runs in. */
  public static Words now() {
    try {
      return Settings.language == null ? ENGLISH : of(Settings.language.name());
    } catch (Throwable e) {
      return ENGLISH;
    }
  }

  /** A panel's title or label as the agent sent it, in this language where it is one of the agent's defaults. */
  public String title(String sent) {
    return "Last rooms".equals(sent) ? lastRooms : "Deck".equals(sent) ? deck : "Win".equals(sent) ? win : sent;
  }

  /** A delay: {@code 0.25 s}. */
  public String seconds(float d) {
    return (d == (float) Math.rint(d) ? String.valueOf((int) d) : String.valueOf(d)) + seconds;
  }
}
