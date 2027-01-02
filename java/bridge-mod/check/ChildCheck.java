package selfsts.bridge;

import java.io.BufferedReader;
import java.io.File;
import java.io.InputStreamReader;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;

/**
 * The agent's process without the game ({@link Child}): what goes to it comes back letter for letter, from a folder with a space and Chinese
 * letters in its name; it ends as its stdin is closed, and is stopped where it does not. With {@code relay} ({@link #relay}) it stands for the
 * game: tools/release/windows plays whole runs so at GitHub, where there is a Windows and no game.
 */
public final class ChildCheck {
  private ChildCheck() {}

  public static void main(String[] args) throws Exception {
    if (args.length > 0 && args[0].equals("echo")) {
      echo(args.length > 1);
      return;
    }
    File dir = new File(Files.createTempDirectory("child").toFile(), "a b \u6d4b\u8bd5");
    need(dir.mkdir(), "no folder " + dir);
    File errors = new File(dir, "errors.log");
    Child c = new Child(argv(dir, "one.json"), errors);
    StringBuilder big = new StringBuilder();
    for (int i = 0; i < 300_000; i++) {
      big.append("\u6b7b\u4ea1 ");
    }
    String[] lines = {"state", "{\"name\": \"\u6b7b\u4ea1\u5f8b\u52a8 \u00fc \\\\ \\\"\"}", big.toString(), ""};
    for (String line : lines) {
      c.say(line);
    }
    for (String line : lines) {
      String got = next(c);
      need(("<" + line + ">").equals(got), "a line of " + line.length() + " letters came back as " + (got == null ? "nothing" : got.length() + " letters"));
    }
    need(c.alive(), "it ended by itself");
    long t = System.nanoTime();
    c.end();
    need(!c.alive() && System.nanoTime() - t < 2_000_000_000L, "it did not end as its stdin was closed");
    need(c.exit() == 0 && new String(Files.readAllBytes(errors.toPath()), StandardCharsets.UTF_8).contains("\u518d\u89c1"), "its last words are not in " + errors);
    c = new Child(argv(dir, "deaf.json", "deaf"), errors);
    need("<up>".equals(next(c)), "the second did not start");
    c.end();
    for (int i = 0; i < 100 && c.alive(); i++) {
      Thread.sleep(50);
    }
    need(!c.alive(), "one that does not listen was not stopped");
    System.out.println("the agent's process: its lines both ways, its end, from " + dir);
  }

  /** The command line of an {@link #echo}, as the launcher writes one ({@code launch.agent_argv}). */
  private static File argv(File dir, String name, String... more) throws Exception {
    String java = new File(System.getProperty("java.home"), "bin/java").getPath();
    StringBuilder b = new StringBuilder("[");
    String[] words = {java, "-Dfile.encoding=UTF-8", "-cp", System.getProperty("java.class.path"), "selfsts.bridge.ChildCheck", "echo"};
    for (String[] some : new String[][] {words, more}) {
      for (String w : some) {
        b.append(b.length() > 1 ? ", " : "").append('"').append(w.replace("\\", "\\\\").replace("\"", "\\\"")).append('"');
      }
    }
    File f = new File(dir, name);
    Files.write(f.toPath(), b.append("]\n").toString().getBytes(StandardCharsets.UTF_8));
    return f;
  }

  private static void echo(boolean deaf) throws Exception {
    PrintStream out = new PrintStream(System.out, true, "UTF-8");
    if (deaf) {
      out.println("<up>");
      Thread.sleep(60_000);
    }
    BufferedReader in = new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8));
    for (String line = in.readLine(); line != null; line = in.readLine()) {
      out.println("<" + line + ">");
    }
    new PrintStream(System.err, true, "UTF-8").println("\u518d\u89c1");
  }

  private static String next(Child c) throws Exception {
    for (int i = 0; i < 2000; i++) {
      String s = c.next();
      if (s != null) {
        return s;
      }
      Thread.sleep(10);
    }
    return null;
  }

  /**
   * In the game's place: the agent as {@link Pipe} starts it ({@code -Dselfsts.agent}), and a stand-in for the game, started the same way from
   * the file {@code game} (python/sts_bridge/tests/line_game.py), each given the other's lines; ends with either.
   */
  public static void relay(File game) throws Exception {
    Child agent = new Child(new File(System.getProperty("selfsts.agent")), new File("agent_errors.log"));
    Child stand = new Child(game, new File("stand_in_errors.log"));
    long n = 0;
    File close = new File("close");  // (a test's: the game's window closed)
    while (agent.alive() && stand.alive() && !close.exists()) {
      String a = agent.next();
      String s = stand.next();
      if (a != null) {
        stand.say(a);
      }
      if (s != null) {
        agent.say(s);
      }
      if (a == null && s == null) {
        Thread.sleep(1);
      } else {
        n++;
      }
    }
    System.out.println("relay: " + n + " looks with a line in them; the agent " + (agent.alive() ? "lives" : "ended") + ", the stand-in " + (stand.alive() ? "lives" : "ended"));
    agent.end();
    stand.end();
  }

  private static void need(boolean ok, String what) {
    if (!ok) {
      System.err.println("ChildCheck: " + what);
      System.exit(1);
    }
  }
}
