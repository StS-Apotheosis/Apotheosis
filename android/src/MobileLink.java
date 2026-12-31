package communicationmod;

import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.*;
import java.util.concurrent.atomic.AtomicBoolean;

/** One worker connection, including the wait at the menu during a save and load. */
final class MobileLink implements AutoCloseable {
    private final BlockingQueue<String> states = new ArrayBlockingQueue<>(16);
    private final BlockingQueue<String> commands = new ArrayBlockingQueue<>(16);
    private final AtomicBoolean open = new AtomicBoolean(true);
    private volatile Socket socket = new Socket();
    private ServerSocket listener;
    private final Thread reader;
    private final Thread writer;
    volatile boolean ready;
    private volatile boolean awaitingPause;

    MobileLink(int port) {
        this(port, ignored -> {});
    }

    MobileLink(int port, java.util.function.Consumer<String> overlay) {
        writer = daemon("Apo-state", this::write);
        reader = daemon("Apo-command", () -> read(port, overlay));
        reader.start();
    }

    MobileLink(ServerSocket listener, java.util.function.Consumer<String> overlay) {
        this.listener = listener;
        writer = daemon("Apo-state", this::write);
        reader = daemon("Apo-command", () -> read(0, overlay));
        reader.start();
    }

    private static Thread daemon(String name, Runnable task) {
        Thread thread = new Thread(task, name);
        thread.setDaemon(true);
        return thread;
    }

    private void read(int port, java.util.function.Consumer<String> overlay) {
        try {
            if (listener == null) {
                socket.connect(new InetSocketAddress("127.0.0.1", port), 5000);
            } else {
                listener.setSoTimeout(0);
                socket = listener.accept();
                listener.close();
                if (!open.get()) {
                    socket.close();
                    return;
                }
            }
            socket.setTcpNoDelay(true);
            socket.setSoTimeout(60000);
            BufferedReader in = new BufferedReader(new InputStreamReader(
                    socket.getInputStream(), StandardCharsets.UTF_8));
            if (!"ready".equalsIgnoreCase(in.readLine())) {
                throw new IOException("Expected agent ready");
            }
            socket.setSoTimeout(0);
            writer.start();
            ready = true;
            System.out.println("[Apotheosis] Agent connected");
            String command;
            while (open.get() && (command = in.readLine()) != null) {
                receive(command, overlay);
            }
        } catch (IOException e) {
            if (open.get()) System.err.println("[Apotheosis] " + e);
        } finally {
            close();
        }
    }

    private synchronized void receive(String command, java.util.function.Consumer<String> overlay) throws IOException {
        if (!open.get()) return;
        if (awaitingPause) {
            // The worker acknowledges after its old search and panel senders have stopped.
            if ("@paused".equals(command)) awaitingPause = false;
            return;
        }
        if (command.startsWith("@hud ") && command.length() <= 65540) {
            overlay.accept(command.substring(5));
        } else if (command.isEmpty() || command.length() > 4096 || !commands.offer(command)) {
            throw new IOException("Invalid or excessive commands");
        }
    }

    synchronized void pauseRun() {
        if (!ready || awaitingPause) return;
        awaitingPause = true;
        commands.clear();
        states.clear();
        states.add("{\"apotheosis_pause\":true}");
    }

    boolean canAttach() {
        return ready && !awaitingPause;
    }

    private void write() {
        try {
            BufferedWriter out = new BufferedWriter(new OutputStreamWriter(
                    socket.getOutputStream(), StandardCharsets.UTF_8));
            while (open.get()) {
                String frame=states.take();
                if (listener != null) {
                    StringBuilder ascii = new StringBuilder(frame.length());
                    for (int i=0; i<frame.length(); i++) {
                        char c=frame.charAt(i);
                        if (c<128) ascii.append(c);
                        else {
                            ascii.append("\\u");
                            for (int shift=12;shift>=0;shift-=4) ascii.append(Character.forDigit((c>>shift)&15,16));
                        }
                    }
                    byte[] bytes = ascii.toString().getBytes(StandardCharsets.US_ASCII);
                    java.util.zip.CRC32 crc = new java.util.zip.CRC32();
                    crc.update(bytes);
                    frame = Long.toHexString(crc.getValue()) + " " +
                            java.util.Base64.getEncoder().encodeToString(bytes);
                }
                out.write(frame);
                out.write('\n');
                out.flush();
            }
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        } catch (IOException e) {
            if (open.get()) System.err.println("[Apotheosis] " + e);
        } finally {
            close();
        }
    }

    void send(String state) {
        if (ready && !states.offer(state)) close();
    }

    boolean isClosed() { return !open.get(); }

    String poll() {
        return open.get() ? commands.poll() : null;
    }

    @Override public synchronized void close() {
        if (!open.getAndSet(false)) return;
        ready = false;
        try { socket.close(); } catch (IOException ignored) {}
        try { if (listener != null) listener.close(); } catch (IOException ignored) {}
        reader.interrupt();
        writer.interrupt();
        commands.clear();
        states.clear();
    }
}
