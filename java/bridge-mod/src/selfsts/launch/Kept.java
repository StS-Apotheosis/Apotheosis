package selfsts.launch;

import com.evacipated.cardcrawl.modthespire.Loader;
import com.evacipated.cardcrawl.modthespire.MTSClassLoader;
import com.evacipated.cardcrawl.modthespire.MTSClassPool;
import com.evacipated.cardcrawl.modthespire.ModInfo;
import com.evacipated.cardcrawl.modthespire.Patcher;
import com.evacipated.cardcrawl.modthespire.lib.SpireConfig;

import javassist.CannotCompileException;
import javassist.ClassPath;
import javassist.expr.ExprEditor;
import javassist.expr.MethodCall;

import java.io.File;
import java.io.InputStream;
import java.lang.reflect.Field;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.net.URL;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.Properties;
import java.util.jar.JarEntry;
import java.util.jar.JarFile;

/**
 * The fast start (launch --fast-start; python/sts_bridge/startup.py, which knows when a kept file still fits): ModTheSpire works every
 * mod's patches into the game's classes at each start, with the same outcome while the game and the mods are the same. Here that is
 * done once, in a process of its own, and its outcome (the patched classes, some 1.4 MB) is kept:
 *
 * <pre>java -cp ModTheSpire.jar:SelfStsLaunch.jar selfsts.launch.Kept build --kept FILE [{@link Launch}'s options] -- [ModTheSpire's arguments]
 * java -cp ModTheSpire.jar:SelfStsLaunch.jar selfsts.launch.Kept start --kept FILE [the same]</pre>
 *
 * <p><b>build</b> runs ModTheSpire's own {@code Loader.runMods} under its own {@code --out-jar}, which writes the patched classes
 * and returns before the game: no game, no window. Exit 0 and FILE is whole, or FILE is not there (moved into place last).
 *
 * <p><b>start</b> does what {@code Loader.runMods} does, in its order, but for finding and working in the patches: the kept classes go into its
 * class pool, and its own {@code Patcher.compilePatches} defines them in its own class loader ({@code MTSClassLoader}: also what keeps
 * log4j's JndiLookup out). So a patched class is to every mod what it is after a full start: no code source, its package, and in the
 * pool ({@code Loader.getClassPool}) the jar it came from, by which BaseMod names the mod a power is of. ModTheSpire's window is not
 * opened; where it would close or come back (the game's end, {@code HandleCrash}), this JVM ends ({@code endWithTheGame}).
 *
 * <p>Exit codes: {@link #NOT_STARTED} where anything failed before the game's thread ran, {@link #CRASHED} where the game crashed, else 0: a
 * start that was never proven and ends by one of the two is begun again ModTheSpire's way (python/sts_bridge/launch.py).
 *
 * <p>The kept file holds classes of the game: it is made on the player's own computer and is no part of anything we give out.
 * Whether it still fits is the caller's to know. Much of this follows ModTheSpire's Loader (MIT License, Copyright (c) 2018 Anthony
 * Moore); its members that are not public are reached by reflection, and another ModTheSpire that lacks one fails here at once.
 */
public final class Kept {
    private Kept() {
    }

    /** The game never began: the caller starts it ModTheSpire's way (python/sts_bridge/startup.py). */
    static final int NOT_STARTED = 7;
    /** The game crashed (its own report is in the log). */
    static final int CRASHED = 8;

    private static Object call(String name, Class<?>[] types, Object... args) throws Exception {
        Method m = Loader.class.getDeclaredMethod(name, types);
        m.setAccessible(true);
        try {
            return m.invoke(null, args);
        } catch (InvocationTargetException e) {
            throw e.getCause() instanceof Exception ? (Exception) e.getCause() : e;
        }
    }

    private static Field field(String name) throws NoSuchFieldException {
        Field f = Loader.class.getDeclaredField(name);
        f.setAccessible(true);
        return f;
    }

    /** What {@code Loader.main} sets before its window opens, for {@code rest} with {@code --mods}; the chosen mods, ordered. */
    private static ModInfo[] settings(String[] rest) throws Exception {
        List<String> args = Arrays.asList(rest);
        int k = args.indexOf("--mods");
        if (k < 0 || k + 1 >= args.size() || args.get(k + 1).isEmpty()) {
            throw new IllegalArgumentException("no --mods");
        }
        for (String s : args) {
            if (s.equals("--imgui") || s.equals("--package") || s.equals("--out-jar") || s.equals("--profile")) {
                throw new IllegalArgumentException(s + " needs the full start");
            }
        }
        Loader.ARGS = rest;
        Properties d = new Properties();
        for (String s : new String[]{"debug", "out-jar", "package", "close-when-finished", "skip-launcher", "skip-intro", "imgui"}) {
            d.setProperty(s, "false");
        }
        d.setProperty("allow-beta", "true");
        d.setProperty("mods", "");
        Loader.MTS_CONFIG = new SpireConfig(null, "ModTheSpire", d);
        if (Loader.LWJGL3_ENABLED || Loader.MTS_CONFIG.getBool("imgui")) {
            throw new IllegalArgumentException("imgui needs the full start");
        }
        Loader.DEBUG = args.contains("--debug") || Loader.MTS_CONFIG.getBool("debug");
        Loader.SKIP_INTRO = args.contains("--skip-intro") || Loader.MTS_CONFIG.getBool("skip-intro");
        Loader.allowBeta = true;
        Loader.manualModIds = Arrays.asList(args.get(k + 1).split(","));
        call("loadMTSVersion", new Class<?>[0]);
        call("findGameVersion", new Class<?>[0]);
        field("WORKSHOP_INFOS").set(null, new ArrayList<>());
        field("ALLMODINFOS").set(null, call("getAllMods", new Class<?>[]{List.class}, new ArrayList<>()));
        ModInfo[] mods = (ModInfo[]) call("buildInfoArray", new Class<?>[]{File[].class, List.class}, jars(), Loader.manualModIds);
        call("checkDependencies", new Class<?>[]{ModInfo[].class}, (Object) mods);
        return (ModInfo[]) call("orderDependencies", new Class<?>[]{ModInfo[].class}, (Object) mods);
    }

    /** What this class reaches by reflection and this ModTheSpire does not have (the build's check, LaunchCheck). */
    public static List<String> missing() {
        List<String> out = new ArrayList<>();
        for (String f : new String[]{"WORKSHOP_INFOS", "ALLMODINFOS", "KOTLIN_JAR", "POOL"}) {
            try {
                field(f);
            } catch (NoSuchFieldException e) {
                out.add(f);
            }
        }
        List<String> names = new ArrayList<>();
        for (Method m : Loader.class.getDeclaredMethods()) {
            names.add(m.getName() + m.getParameterCount());
        }
        for (String m : new String[]{"loadMTSVersion0", "findGameVersion0", "getAllMods1", "buildInfoArray2", "checkDependencies1", "orderDependencies1",
            "unpackJar1", "buildUrlArray1"}) {
            if (!names.contains(m)) {
                out.add(m);
            }
        }
        return out;
    }

    /** The mods' jars as ModTheSpire's window has them: where a mod is there twice, the one it would take. */
    private static File[] jars() throws Exception {
        ModInfo[] all = (ModInfo[]) field("ALLMODINFOS").get(null);
        File[] jars = new File[all.length];
        for (int i = 0; i < all.length; i++) {
            jars[i] = new File(all[i].jarURL.toURI());
        }
        return jars;
    }

    private static List<String> ids(ModInfo[] mods) {
        List<String> ids = new ArrayList<>();
        for (ModInfo m : mods) {
            ids.add(m.ID);
        }
        return ids;
    }

    private static void build(File kept, String[] rest) throws Exception {
        List<String> chosen = ids(settings(rest));
        File part = new File(kept.getPath() + ".part");
        Files.deleteIfExists(part.toPath());
        Loader.OUT_JAR = true;
        Loader.STS_PATCHED_JAR = part.getPath();
        Loader.runMods(jars()); // (it prints what it throws; what counts is the file)
        if (!ids(Loader.MODINFOS).equals(chosen)) {
            Files.deleteIfExists(part.toPath());
            throw new IllegalStateException("ModTheSpire added mods of its own accord: " + ids(Loader.MODINFOS));
        }
        int n = 0;
        try (JarFile j = new JarFile(part)) {
            for (JarEntry e : Collections.list(j.entries())) {
                if (e.getName().equals("stub")) { // (its writer's mark of an error)
                    throw new IllegalStateException("the patched classes were not written whole");
                }
                n++;
            }
        }
        if (n == 0) {
            throw new IllegalStateException("no patched class was written");
        }
        Files.move(part.toPath(), kept.toPath(), StandardCopyOption.REPLACE_EXISTING);
        System.out.println("[selfsts.launch] kept " + n + " patched classes of " + chosen);
    }

    private static void start(File kept, String[] rest) throws Exception {
        if (!kept.isFile()) {
            throw new IllegalArgumentException("--kept " + kept + ": no such file");
        }
        ModInfo[] mods = settings(rest);
        Loader.MODINFOS = mods;
        Loader.printMTSInfo(System.out);
        call("unpackJar", new Class<?>[]{String.class}, (String) field("KOTLIN_JAR").get(null));
        MTSClassLoader loader = new MTSClassLoader(Loader.class.getResourceAsStream(Loader.COREPATCHES_JAR),
            (URL[]) call("buildUrlArray", new Class<?>[]{ModInfo[].class}, (Object) mods), Loader.class.getClassLoader());
        // (For the index of their annotations, which mods and the initializers below are found by.)
        Patcher.findPatches(new URL[]{Loader.class.getResource(Loader.COREPATCHES_JAR)});
        Patcher.findPatches(mods);
        MTSClassPool pool = new MTSClassPool(loader);
        try (JarFile j = new JarFile(kept)) {
            for (JarEntry e : Collections.list(j.entries())) {
                try (InputStream in = j.getInputStream(e)) {
                    pool.makeClass(in);
                }
            }
        }
        endWithTheGame(pool);
        ClassPath patched = Patcher.compilePatches(loader, pool);
        pool.resetClassLoader(loader);
        pool.insertClassPath(patched);
        pool.childFirstLookup = true;
        field("POOL").set(null, pool);
        Patcher.bustEnums(loader, Loader.class.getResource(Loader.COREPATCHES_JAR));
        Patcher.bustEnums(loader, mods);

        Class<?> settings = loader.loadClass("com.megacrit.cardcrawl.core.Settings");
        settings.getDeclaredField("isModded").set(null, true);
        settings.getDeclaredField("isDev").set(null, false);
        Field version = loader.loadClass("com.megacrit.cardcrawl.core.CardCrawlGame").getDeclaredField("VERSION_NUM");
        version.set(null, version.get(null) + " [ModTheSpire " + Loader.MTS_VERSION + "]");
        System.out.println("Initializing mods...");
        Patcher.initializeMods(loader, mods);
        System.out.println("Done.");
        System.out.println("Starting game...");
        try {
            java.awt.Toolkit.getDefaultToolkit(); // (ModTheSpire's window did: on Windows the display's scaling is settled by them)
            java.awt.GraphicsEnvironment.getLocalGraphicsEnvironment();
        } catch (Throwable t) {
            System.out.println("[selfsts.launch] no AWT: " + t);
        }
        Method main = loader.loadClass("com.megacrit.cardcrawl.desktop.DesktopLauncher").getDeclaredMethod("main", String[].class);
        main.invoke(null, (Object) Loader.ARGS);
        for (Thread t : Thread.getAllStackTraces().keySet()) {
            if (t.getName().equals("LWJGL Application")) {
                // (The game's own end is this JVM's, `endWithTheGame`. Its thread ends alone where a mod throws an Error, one made for another
                // version: the game catches exceptions only, and CommunicationMod's threads would keep the JVM standing.)
                t.join();
                Thread.sleep(500);
                System.exit(CRASHED);
            }
        }
    }

    /**
     * ModTheSpire's two calls for its window at the game's end ({@code HandleCrash.maybeExit}: close it, which ends the JVM; bring it
     * back with the crash's report) end this JVM instead. Not by what they would throw without a window: libGDX then puts the sound
     * away a second time, and ModTheSpire takes the throw for a crash.
     */
    private static void endWithTheGame(MTSClassPool pool) throws Exception {
        int[] n = new int[1];
        pool.get("com.evacipated.cardcrawl.modthespire.patches.HandleCrash").getDeclaredMethod("maybeExit").instrument(new ExprEditor() {
            @Override
            public void edit(MethodCall m) throws CannotCompileException {
                if (m.getMethodName().equals("closeWindow")) {
                    m.replace("System.exit(0);");
                    n[0]++;
                } else if (m.getMethodName().equals("restoreWindowOnCrash")) {
                    m.replace("System.exit(" + CRASHED + ");");
                    n[0]++;
                }
            }
        });
        if (n[0] != 2) {
            throw new IllegalStateException("another ModTheSpire: the game's end calls for its window " + n[0] + " times, not 2");
        }
    }

    public static void main(String[] argv) {
        boolean build = argv.length > 0 && argv[0].equals("build");
        if (argv.length < 3 || !(build || argv[0].equals("start")) || !argv[1].equals("--kept")) {
            System.out.println("[selfsts.launch] Kept build|start --kept FILE [Launch's options]");
            System.exit(2);
        }
        File kept = new File(argv[2]).getAbsoluteFile();
        // (Not the main thread, as ModTheSpire's own button has it.)
        new Thread(() -> {
            try {
                Launch.Args a = Launch.parse(Arrays.copyOfRange(argv, 3, argv.length));
                Launch.configure(a);
                if (build) {
                    build(kept, a.rest);
                    System.exit(0);
                }
                start(kept, a.rest);
            } catch (Throwable t) {
                System.out.println("[selfsts.launch] the " + (build ? "patched classes were not kept: " : "fast start failed: ") + t);
                t.printStackTrace(System.out);
                System.exit(build ? 1 : NOT_STARTED);
            }
        }, "selfsts start").start();
    }
}
