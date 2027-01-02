package communicationmod;

import java.net.InetAddress;
import java.net.ServerSocket;
import java.nio.charset.StandardCharsets;
import java.io.IOException;
import java.io.InputStream;
import java.nio.file.*;
import java.util.zip.ZipEntry;
import java.security.MessageDigest;
import java.security.DigestInputStream;
import java.util.zip.ZipInputStream;

public final class LocalAI {
    private static native int run(String root, String mode);
    private static Path control;
    private static String controlMode;
    private static long modeRevision;

    private static synchronized void initSearchMode(Path root) throws IOException {
        control = root.resolve("search-mode");
        controlMode = null;
        if (!setSearchMode("balanced", false)) throw new IOException("Search control initialization failed");
    }

    public static synchronized boolean setSearchMode(String mode, boolean paused) {
        if (control == null) return false;
        String next = paused ? "paused-" + mode : mode;
        if (next.equals(controlMode)) return true;
        try {
            Path temp = control.resolveSibling("search-mode.tmp");
            Files.write(temp, (next + " " + (modeRevision + 1)).getBytes(StandardCharsets.US_ASCII));
            Files.move(temp, control, StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING);
            modeRevision++;
            controlMode = next;
            return true;
        } catch (IOException e) {
            System.err.println("[Apotheosis] Could not update search mode " + e);
            return false;
        }
    }

    public static synchronized boolean currentSearchRevision(String revision) {
        return controlMode != null && !controlMode.startsWith("paused-")
                && Long.toString(modeRevision).equals(revision);
    }

    public static void main(String[] args) throws Exception {
        load(Paths.get(args[0]),args[1]);
    }

    static MobileLink start(java.util.function.Consumer<String> overlay) throws IOException {
        ServerSocket listener = new ServerSocket(0, 1, InetAddress.getByName("127.0.0.1"));
        MobileLink link = new MobileLink(listener, overlay);
        Thread runner = new Thread(null, () -> {
            try {
                System.out.println("[Apotheosis] Installing local runtime");
                Path root = install();
                initSearchMode(root);
                System.out.println("[Apotheosis] Runtime ready "+root);
                Thread monitor = new Thread(() -> {
                    Path log=root.resolve("python.log");
                    try {
                        while (!link.isClosed() && !link.ready) Thread.sleep(1000);
                        if (link.isClosed()) return;
                        try (java.io.BufferedReader lines = Files.newBufferedReader(log, StandardCharsets.UTF_8)) {
                            while (!link.isClosed()) {
                                String line;
                                while ((line = lines.readLine()) != null) System.out.println("[Apotheosis] " + line);
                                Thread.sleep(3000);
                            }
                        }
                    } catch(Exception ignored) {}
                });
                monitor.setDaemon(true);
                monitor.start();
                System.setProperty("selfsts.canon.fields",root.resolve("canonical_fields.json").toString());
                Files.write(root.resolve("port"),Integer.toString(listener.getLocalPort()).getBytes(StandardCharsets.US_ASCII));
                try {
                    if (Files.isRegularFile(root.resolve("worker.dex"))) {
                        for (int attempt = 1; ; attempt++) {
                            int code = runWorker(root);
                            if (code == 0 || link.isClosed()) break;
                            // Only retry startup. Never replay an active session.
                            if (link.ready || link.isClosed() || attempt >= 3)
                                throw new IOException("AI worker exited " + code);
                            System.err.println("[Apotheosis] Worker startup failed " + code + ", retrying");
                            Thread.sleep(1500);
                        }
                    } else {
                        load(root, "local");
                    }
                } finally {
                    for (String file : new String[]{"python.log","latest/agent.log","latest/result.json"}) {
                        Path path=root.resolve(file);
                        if (Files.exists(path)) {
                            java.util.List<String> lines=Files.readAllLines(path,StandardCharsets.UTF_8);
                            for (int i=Math.max(0,lines.size()-18);i<lines.size();i++)
                                System.out.println("[Apotheosis] "+lines.get(i));
                        }
                    }
                }
            } catch (Throwable e) {
                System.err.println("[Apotheosis] Local initialization failed: "+e);
                e.printStackTrace();
            } finally {
                link.close();
            }
        }, "Apotheosis-LocalAI", 8388608L);
        runner.setDaemon(true);
        runner.start();
        return link;
    }

    private static int runWorker(Path root) throws IOException, InterruptedException {
        Path dex = root.resolve("worker.dex");
        if (!dex.toFile().setReadOnly()) throw new IOException("Cannot mark AI worker read-only");
        Files.deleteIfExists(root.resolve("python.log"));
        ProcessBuilder builder = new ProcessBuilder("/system/bin/app_process64", "/system/bin",
                "communicationmod.LocalAI", root.toString(), "local");
        builder.directory(root.toFile());
        builder.environment().put("CLASSPATH", dex.toString());
        builder.environment().remove("LD_PRELOAD");
        builder.environment().remove("LD_LIBRARY_PATH");
        builder.redirectErrorStream(true);
        System.out.println("[Apotheosis] Starting isolated AI");
        Process worker = builder.start();
        try (java.io.BufferedReader lines = new java.io.BufferedReader(
                new java.io.InputStreamReader(worker.getInputStream(), StandardCharsets.UTF_8))) {
            String line;
            while ((line = lines.readLine()) != null) System.out.println("[Apotheosis worker] " + line);
            return worker.waitFor();
        } finally {
            worker.destroy();
        }
    }

    static Path install() throws IOException {
        Path base=Paths.get(System.getProperty("java.io.tmpdir")).toAbsolutePath();
        // Amethyst can place java.io.tmpdir on non-executable external storage.
        // Its embedded JVM lives in the launcher's internal files/runtimes tree.
        for (Path dir=Paths.get(System.getProperty("java.home")).toAbsolutePath();
             dir!=null && dir.getParent()!=null; dir=dir.getParent()) {
            if ("runtimes".equals(dir.getFileName().toString())
                    && "files".equals(dir.getParent().getFileName().toString())) {
                base=dir.getParent().resolve("apotheosis");
                break;
            }
        }
        String key;
        try (InputStream hash=LocalAI.class.getResourceAsStream("/apo-runtime.sha256")) {
            if (hash==null) throw new IOException("Missing payload digest");
            java.util.Scanner scanner = new java.util.Scanner(hash,"US-ASCII");
            key = scanner.next();
            if (!key.matches("[0-9a-f]{64}")) throw new IOException("Invalid payload digest");
        }
        Path root=base.resolve("apo-"+key.substring(0,16));
        if (Files.isRegularFile(root.resolve("complete"))
                && Files.isRegularFile(root.resolve("models/rd9/agent.npz"))
                && Files.isRegularFile(root.resolve("models/silent_sbc3/agent.npz"))) return root;
        Files.createDirectories(root);
        try (InputStream payload=LocalAI.class.getResourceAsStream("/apo-runtime.zip")) {
            if (payload==null) throw new IOException("Missing Android runtime");
            MessageDigest hash;
            try { hash=MessageDigest.getInstance("SHA-256"); }
            catch (java.security.NoSuchAlgorithmException e) { throw new IOException(e); }
            DigestInputStream input=new DigestInputStream(new java.io.BufferedInputStream(payload,65536),hash);
            try (ZipInputStream zip=new ZipInputStream(input)) {
                for (ZipEntry entry; (entry=zip.getNextEntry())!=null;) {
                    Path file=root.resolve(entry.getName()).normalize();
                    if (!file.startsWith(root)) throw new IOException("Invalid asset path");
                    if (entry.isDirectory()) continue;
                    Files.createDirectories(file.getParent());
                    Path tmp=Files.createTempFile(file.getParent(),"apo",".tmp");
                    try {
                        Files.copy(zip,tmp,StandardCopyOption.REPLACE_EXISTING);
                        Files.move(tmp,file,StandardCopyOption.REPLACE_EXISTING);
                    } finally {
                        Files.deleteIfExists(tmp);
                    }
                }
                byte[] buffer = new byte[65536];
                while (input.read(buffer) != -1) {}
                StringBuilder actual = new StringBuilder();
                for (byte b: hash.digest()) actual.append(String.format("%02x",b & 255));
                if (!key.equals(actual.toString())) throw new IOException("Damaged runtime archive");
                Files.write(root.resolve("complete"),key.getBytes(StandardCharsets.US_ASCII));
            }
        }
        return root;
    }

    static void load(Path root, String mode) throws IOException {
        Path lib=root.resolve("lib");
        for (String name : new String[]{"libcrypto_python.so","libssl_python.so","libsqlite3_python.so","libpython3.14.so","libapo.so"}) {
            System.out.println("[Apotheosis] Loading "+name);
            System.load(lib.resolve(name).toAbsolutePath().toString());
        }
        System.out.println("[Apotheosis] Starting Python");
        int result=run(root.toAbsolutePath().toString(),mode);
        if (result!=0) throw new IOException("Embedded agent returned "+result);
    }
}
