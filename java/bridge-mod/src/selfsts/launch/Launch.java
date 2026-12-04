package selfsts.launch;

import com.evacipated.cardcrawl.modthespire.Loader;
import com.evacipated.cardcrawl.modthespire.steam.SteamSearch;

import java.io.File;
import java.lang.reflect.Field;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/**
 * Starts ModTheSpire with the game's jar and the mods' folder where they are, so that the bridge links nothing into
 * the folder the game runs from (python/sts_bridge/launch.py jvm_command; the user, 2026-12-02: Windows has no links
 * an ordinary account may make).
 *
 * <pre>java -cp ModTheSpire.jar:SelfStsLaunch.jar selfsts.launch.Launch --sts-jar JAR --mod-dir DIR [--java-home DIR]
 *     -- [ModTheSpire's own arguments]</pre>
 *
 * It only sets where ModTheSpire looks, then calls {@code Loader.main} with the arguments after {@code --}; nothing
 * of the game's or the mods' behaviour changes:
 * <ul>
 * <li>{@code Loader.STS_JAR} (public; "desktop-1.0.jar" in the working folder by default): the game's jar.</li>
 * <li>{@code Loader.MOD_DIR} (public; "mods/" in the working folder by default): the mods' folder.</li>
 * <li>{@code SteamSearch.installDir} (private, set by reflection): the folder holding this JVM's {@code jre}.
 * ModTheSpire starts a helper process that asks Steam for the Workshop's items with {@code SteamSearch.findJRE()}:
 * {@code jre/bin/java} in the working folder (the bridge's folder has none), else in {@code installDir}, which it
 * otherwise looks for under Steam's default folders and, finding no Steam install (GOG; another drive), leaves
 * null: {@code ProcessBuilder} then throws a NullPointerException that {@code Loader.main} does not catch, and the
 * game never starts. With {@code installDir} set the helper runs on the game's own Java wherever it is installed.
 * (It finds no Workshop item: the bridge's folder holds no steam_appid.txt and launch.py removes SteamAppId from the
 * environment, so the mods are the copies in the mods' folder.)</li>
 * </ul>
 * This class lives in a jar of its own, not the bridge mod's: ModTheSpire's class loader asks its parent (the JVM's
 * class path) first, and a mod's classes must be loaded by ModTheSpire's loader, which sees the game's.
 */
public final class Launch {
    private Launch() {
    }

    /** The parsed command line. */
    public static final class Args {
        public String stsJar;
        public String modDir;
        public String javaHome;
        public String[] rest = new String[0];
    }

    /** Parses the command line; throws IllegalArgumentException naming what is wrong. */
    public static Args parse(String[] argv) {
        Args a = new Args();
        int i = 0;
        for (; i < argv.length; i++) {
            String k = argv[i];
            if (k.equals("--")) {
                i++;
                break;
            }
            if (!k.equals("--sts-jar") && !k.equals("--mod-dir") && !k.equals("--java-home")) {
                throw new IllegalArgumentException("unknown option " + k + " (ModTheSpire's own arguments go after --)");
            }
            if (i + 1 >= argv.length || argv[i + 1].equals("--")) {
                throw new IllegalArgumentException(k + " needs a path");
            }
            String v = argv[++i];
            if (k.equals("--sts-jar")) {
                a.stsJar = v;
            } else if (k.equals("--mod-dir")) {
                a.modDir = v;
            } else {
                a.javaHome = v;
            }
        }
        if (a.stsJar == null || a.modDir == null) {
            throw new IllegalArgumentException("--sts-jar and --mod-dir are required");
        }
        List<String> rest = new ArrayList<>(Arrays.asList(argv).subList(Math.min(i, argv.length), argv.length));
        a.rest = rest.toArray(new String[0]);
        return a;
    }

    /** The folder whose {@code jre/bin/java} is {@code javaHome}'s Java, or null when {@code javaHome} is not a {@code jre}. */
    public static File installDir(String javaHome) {
        if (javaHome == null) {
            return null;
        }
        File home = new File(javaHome).getAbsoluteFile();
        File parent = home.getParentFile();
        if (parent == null || !home.getName().equals("jre")) {
            return null;
        }
        String exe = System.getProperty("os.name", "").toLowerCase().contains("win") ? "java.exe" : "java";
        return new File(new File(home, "bin"), exe).exists() ? parent : null;
    }

    /** Points ModTheSpire at the game's jar, the mods' folder and this JVM's Java (the class docs). */
    public static void configure(Args a) {
        File jar = new File(a.stsJar).getAbsoluteFile();
        if (!jar.isFile()) {
            throw new IllegalArgumentException("--sts-jar " + jar + ": no such file");
        }
        File mods = new File(a.modDir).getAbsoluteFile();
        if (!mods.isDirectory()) {
            throw new IllegalArgumentException("--mod-dir " + mods + ": no such folder");
        }
        Loader.STS_JAR = jar.getPath();
        Loader.MOD_DIR = mods.getPath() + File.separator;  // (ModTheSpire appends a sub-folder's name to it)
        File install = installDir(a.javaHome != null ? a.javaHome : System.getProperty("java.home"));
        if (install != null) {
            try {
                Field f = SteamSearch.class.getDeclaredField("installDir");
                f.setAccessible(true);
                f.set(null, install.getPath());
            } catch (ReflectiveOperationException | RuntimeException e) {
                // Another ModTheSpire: it looks for the game's Java as it always did (the check in main says if it finds none).
                System.out.println("[selfsts.launch] cannot set SteamSearch.installDir (" + e + ")");
            }
        }
    }

    public static void main(String[] argv) {
        Args a;
        try {
            a = parse(argv);
            configure(a);
        } catch (IllegalArgumentException e) {
            System.out.println("[selfsts.launch] " + e.getMessage());
            System.exit(2);
            return;
        }
        if (SteamSearch.findJRE() == null) {
            // (Loader.main would die of a NullPointerException in its Workshop search.)
            System.out.println("[selfsts.launch] ModTheSpire finds no Java for its helper process: run the game with its own "
                + "Java, the java in the jre folder of the game's install (game.json's \"java\"), not " + System.getProperty("java.home"));
            System.exit(2);
            return;
        }
        System.out.println("[selfsts.launch] the game's jar " + Loader.STS_JAR + ", the mods' folder " + Loader.MOD_DIR);
        Loader.main(a.rest);
    }
}
