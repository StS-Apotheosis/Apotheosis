package selfsts.bridge;

import com.badlogic.gdx.backends.lwjgl.LwjglGraphics;
import com.evacipated.cardcrawl.modthespire.lib.SpireInstrumentPatch;
import com.evacipated.cardcrawl.modthespire.lib.SpirePatch;
import com.megacrit.cardcrawl.core.CardCrawlGame;
import com.megacrit.cardcrawl.dungeons.AbstractDungeon;
import com.megacrit.cardcrawl.map.MapRoomNode;
import com.megacrit.cardcrawl.rooms.AbstractRoom;
import javassist.CannotCompileException;
import javassist.expr.ExprEditor;
import javassist.expr.MethodCall;

/**
 * How fast a fight goes (version 31; the user, 2026-12-30: the control panel's third slider, {@code launch
 * --animation-speed}, {@code selfsts.animation_speed}). In a fight, with no screen open over it, the time a frame took is
 * told to everything in it {@link #now} times as long, so its actions, its cards and its animations all go faster
 * together, as a film does. (The mod SuperFastMode hurries the actions, leaves most animations at their pace and puts
 * cards at their places at once: "jarring" to the user at 2x, where this was not.)
 *
 * <p>A frame of 1/60 s at 1.5x is the game's frame at 40 a second, and no frame is told to last longer than {@link #LONGEST}:
 * nothing the game does not meet by itself. Maps, rewards and shops keep their pace, the run's playtime counts real seconds,
 * and at 1 every frame is as it was.
 */
public final class AnimationSpeed {
  private AnimationSpeed() {}

  /** The slider's stops (2x: "probably the fastest that I personally find comfortable", the user). */
  public static final float[] STOPS = {1.0F, 1.15F, 1.25F, 1.5F, 2.0F};
  /** The fastest that can be asked for (python/sts_bridge/gamedir.py's ANIMATION_SPEED_MAX). */
  static final float MAX = 5.0F;
  /**
   * The longest frame a fight is told of, in seconds: the engine's tick, the longest it was checked with. (The game itself
   * skips a real frame above 0.1 s, J:core/CardCrawlGame.java:344, but not one we stretch. Discovery deals a new set at every
   * call for 0.25 s: with longer frames than this it would deal two where the engine deals three, and the run would be lost.)
   */
  public static final float LONGEST = 0.099999994F;
  public static final String PROPERTY = "selfsts.animation.speed";
  private static float speed = given(System.getProperty(PROPERTY));

  /** A launch's speed: 1 where there is none, or none that can be. */
  public static float given(String text) {
    try {
      float x = Float.parseFloat(text);
      return x >= 1.0F && x <= MAX ? x : 1.0F;
    } catch (NumberFormatException | NullPointerException e) {
      return 1.0F;
    }
  }

  public static float now() {
    return speed;
  }

  public static void set(float x) {
    speed = x;
  }

  /** As the panel says it: {@code 2x}, {@code 1.15x}. */
  static String text(float x) {
    return (x == Math.rint(x) ? String.valueOf((int) x) : String.valueOf(Math.round(x * 100.0F) / 100.0F)) + "x";
  }

  /** What a frame of {@code seconds} is told to last; {@code fight}: one is on, with nothing open over it. */
  public static float frame(float seconds, boolean fight) {
    return fight ? Math.max(seconds, Math.min(seconds * speed, LONGEST)) : seconds;
  }

  private static boolean fighting() {
    if (CardCrawlGame.mode != CardCrawlGame.GameMode.GAMEPLAY) {
      return false;
    }
    MapRoomNode at = AbstractDungeon.currMapNode;
    return at != null && at.room != null && at.room.phase == AbstractRoom.RoomPhase.COMBAT && !AbstractDungeon.isScreenUp;
  }

  /** The clock everything in the game reads ({@code getRawDeltaTime} stays the real one); on a Steam Deck ModTheSpire's own LWJGL 3. */
  @SpirePatch(clz = LwjglGraphics.class, method = "getDeltaTime")
  @SpirePatch(cls = "com.badlogic.gdx.backends.lwjgl3.Lwjgl3Graphics", method = "getDeltaTime", optional = true)
  public static class Clock {
    public static float Postfix(float __result) {
      return speed == 1.0F ? __result : frame(__result, fighting());
    }
  }

  /** The run's playtime goes by the real one (J:dungeons/AbstractDungeon.java:2137, the method's one reading). */
  @SpirePatch(clz = AbstractDungeon.class, method = "update")
  public static class Playtime {
    @SpireInstrumentPatch
    public static ExprEditor Instrument() {
      return new ExprEditor() {
        @Override
        public void edit(MethodCall m) throws CannotCompileException {
          if ("getDeltaTime".equals(m.getMethodName())) {
            m.replace("$_ = $0.getRawDeltaTime();");
          }
        }
      };
    }
  }
}
