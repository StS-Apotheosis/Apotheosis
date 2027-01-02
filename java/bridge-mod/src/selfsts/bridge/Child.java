package selfsts.bridge;

import com.google.gson.JsonElement;
import com.google.gson.JsonParser;
import java.io.BufferedReader;
import java.io.File;
import java.io.IOException;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;

/**
 * The agent's process and the lines to and from it, UTF-8 whatever the JVM's default. Nothing of the game's in it, so that it can be run where
 * the game is not (check/ChildCheck.java; on Windows, at GitHub: tools/release/windows). {@link Pipe} says what the lines are.
 */
final class Child {
  private final LinkedBlockingQueue<String> in = new LinkedBlockingQueue<>();
  private final LinkedBlockingQueue<String> out = new LinkedBlockingQueue<>();
  private final Process process;

  /** Starts the command line in the file {@code argv}, a JSON list (UTF-8); what it says on stderr goes to {@code errors}. */
  Child(File argv, File errors) throws IOException {
    List<String> words = new ArrayList<>();
    for (JsonElement e : new JsonParser().parse(new String(Files.readAllBytes(argv.toPath()), StandardCharsets.UTF_8)).getAsJsonArray()) {
      words.add(e.getAsString());
    }
    process = new ProcessBuilder(words).redirectError(ProcessBuilder.Redirect.appendTo(errors)).start();
    BufferedReader from = new BufferedReader(new InputStreamReader(process.getInputStream(), StandardCharsets.UTF_8));
    OutputStream to = process.getOutputStream();
    thread("selfsts-agent-in", () -> {
      for (String line = from.readLine(); line != null; line = from.readLine()) {
        in.add(line);
      }
    });
    thread("selfsts-agent-out", () -> {
      while (true) {
        to.write((out.take() + "\n").getBytes(StandardCharsets.UTF_8));
        to.flush();
      }
    });
  }

  /** The next line it has sent, or null. */
  String next() {
    return in.poll();
  }

  void say(String line) {
    out.add(line);
  }

  boolean alive() {
    return process.isAlive();
  }

  int exit() {
    return process.exitValue();
  }

  /** It ends: its stdin is closed, which is its sign, and it is stopped where that is not enough. */
  void end() {
    if (!process.isAlive()) {
      return;
    }
    // (On a thread of its own: closing writes what is left first, and an agent that reads no more would hold the game here.)
    thread("selfsts-agent-close", () -> process.getOutputStream().close());
    try {
      if (!process.waitFor(2, TimeUnit.SECONDS)) {
        process.destroy();
      }
    } catch (InterruptedException e) {
      process.destroy();
    }
  }

  private interface Work {
    void run() throws Exception;
  }

  private static void thread(String name, Work w) {
    Thread t = new Thread(() -> {
      try {
        w.run();
      } catch (Throwable e) {
        System.err.println("selfsts pipe: " + name + " ended: " + e);
      }
    }, name);
    t.setDaemon(true);
    t.start();
  }
}
