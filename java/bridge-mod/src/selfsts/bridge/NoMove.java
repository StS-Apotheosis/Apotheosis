package selfsts.bridge;

/** A move the game does not stand at, or a line this mod does not know: told to the agent, and nothing is touched. */
final class NoMove extends Exception {
  private static final long serialVersionUID = 1L;

  NoMove(String why) {
    super(why);
  }
}
