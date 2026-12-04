package selfsts.bridge;

import com.evacipated.cardcrawl.modthespire.lib.SpireInstrumentPatch;
import com.evacipated.cardcrawl.modthespire.lib.SpirePatch;
import com.megacrit.cardcrawl.dungeons.AbstractDungeon;
import javassist.CannotCompileException;
import javassist.expr.ExprEditor;
import javassist.expr.FieldAccess;

/**
 * Secret Portal's playtime gate, open (version 8; the user, 2026-10-08: the bridge's hold on the
 * Act-3 map until 800 s of playtime was cumbersome). The game offers Secret Portal among TheBeyond's
 * shrines only once {@code CardCrawlGame.playtime >= 800} (J:dungeons/AbstractDungeon.java:2062-2064,
 * in {@code getShrine}); the simulator treats the gate as always true (docs/DEVIATIONS.md
 * R-PORTAL; the lockstep oracle pins playtime at 1e6), and the bridge so far held the run on the map
 * until the game's clock passed it.
 *
 * <p>An instrument patch routes {@code getShrine}'s one read of {@code playtime} (the gate) through
 * {@link #gate}: under the JVM property {@code selfsts.portal=open} (launch passes it unless {@code
 * --no-open-portal}) the gate reads at least 800, else the clock itself. Nothing is written: the
 * clock the game shows and saves, the metrics and Speed Climber see the real time, and without the
 * property nothing changes. This is the mod's one change to the game's rules: a condition nearly
 * every human Act 3 meets, made to hold as the simulator assumes it does; the agent reads {@code
 * portal_open} in the mod's state and skips its hold. The edit fails loudly if {@code getShrine}
 * ever reads {@code playtime} twice, and java/bridge-mod/build.sh applies it to the pinned jar and
 * requires exactly one edit (check/AnchorCheck.java).
 */
public class PortalGatePatch {
  public static final String PROPERTY = "selfsts.portal";
  /** The gate's threshold (J:dungeons/AbstractDungeon.java:2063). */
  static final float GATE = 800.0F;
  public static final boolean OPEN = "open".equals(System.getProperty(PROPERTY));

  /** The playtime the gate reads: at least {@link #GATE} when open, else the clock's. */
  public static float gate(float playtime) {
    return OPEN ? Math.max(playtime, GATE) : playtime;
  }

  /** Routes reads of {@code CardCrawlGame.playtime} through {@link #gate}; counts its edits. */
  public static final class Editor extends ExprEditor {
    public int edits;

    @Override
    public void edit(FieldAccess f) throws CannotCompileException {
      if (f.isReader() && "com.megacrit.cardcrawl.core.CardCrawlGame".equals(f.getClassName())
          && "playtime".equals(f.getFieldName())) {
        if (++edits > 1) {
          throw new CannotCompileException(
              "self-sts bridge: getShrine reads playtime more than once: update PortalGatePatch");
        }
        f.replace("$_ = selfsts.bridge.PortalGatePatch.gate($proceed());");
      }
    }
  }

  @SpirePatch(clz = AbstractDungeon.class, method = "getShrine")
  public static class Shrine {
    @SpireInstrumentPatch
    public static ExprEditor Instrument() {
      return new Editor();
    }
  }
}
