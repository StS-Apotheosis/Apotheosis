package selfsts.decisions;

/**
 * The mouse and the keys an input's steps use ({@link Decisions}): the oracle's are its virtual
 * device; in the live game they must never be the player's own.
 *
 * <p><b>How long each holds:</b> the position until the next {@link #moveTo}, the button until
 * {@link #release}, both over the frames in between (a shop card is bought on the release's frame,
 * and only with the mouse still on it: J:helpers/Hitbox.java's {@code clickStarted}, then
 * {@code hovered}); a key for one frame. Once the input is over, its check included or not, the
 * caller lets go of everything and takes the mouse away.
 */
public interface Hands {
  /**
   * The mouse at game coordinates (x right, y up), each cut to an int, as {@code InputHelper.mX} and
   * {@code mY} must read on the next frame ({@code Decisions.cardClickLands} computes with those).
   * A {@code live} game's hands must reach places outside the window too.
   */
  void moveTo(float x, float y);

  /** The left button goes down, and stays down until {@link #release}. */
  void press();

  void release();

  /** The key (libGDX's {@code Input.Keys}) is just pressed, for one frame. */
  void key(int key);

  /**
   * A step's wait lets one more frame pass for this reason (the {@code readiness.*} counters of
   * protocol.md §5). Only a count: nothing may change by it.
   */
  void waited(String why);
}
