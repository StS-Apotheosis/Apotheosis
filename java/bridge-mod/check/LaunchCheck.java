import com.evacipated.cardcrawl.modthespire.Loader;
import com.evacipated.cardcrawl.modthespire.steam.SteamSearch;
import selfsts.launch.Kept;
import selfsts.launch.Launch;

import java.io.File;
import java.nio.file.Files;
import java.util.Arrays;

/**
 * The launcher's arguments and what it sets in ModTheSpire (java/bridge-mod/build.sh runs it against the real
 * ModTheSpire.jar; it never calls Loader.main, which opens ModTheSpire's window and the game).
 */
public class LaunchCheck {
    static void check(boolean ok, String what) {
        if (!ok) {
            throw new AssertionError(what);
        }
    }

    static void refused(String what, String... argv) {
        try {
            Launch.parse(argv);
        } catch (IllegalArgumentException e) {
            return;
        }
        throw new AssertionError("not refused: " + what);
    }

    public static void main(String[] args) throws Exception {
        Launch.Args a = Launch.parse(new String[]{"--sts-jar", "a b/desktop-1.0.jar", "--mod-dir", "m", "--", "--skip-intro", "--mods", "x,y"});
        check(a.stsJar.equals("a b/desktop-1.0.jar") && a.modDir.equals("m") && a.javaHome == null, "the paths");
        check(Arrays.equals(a.rest, new String[]{"--skip-intro", "--mods", "x,y"}), "ModTheSpire's arguments after --");
        check(Launch.parse(new String[]{"--mod-dir", "m", "--sts-jar", "j"}).rest.length == 0, "no -- and no rest");
        check(Launch.parse(new String[]{"--mod-dir", "m", "--sts-jar", "j", "--"}).rest.length == 0, "an empty rest");
        check(Arrays.equals(Launch.parse(new String[]{"--mod-dir", "m", "--sts-jar", "j", "--", "--", "--sts-jar"}).rest,
            new String[]{"--", "--sts-jar"}), "everything after the first -- is ModTheSpire's");
        refused("no --mod-dir", "--sts-jar", "j");
        refused("an unknown option", "--sts-jar", "j", "--mod-dir", "m", "--skip-intro");
        refused("a missing value", "--sts-jar", "j", "--mod-dir");
        refused("a missing value before --", "--sts-jar", "j", "--mod-dir", "--", "x");

        // What it sets: a made-up install (a jar, a mods folder, a jre with a java in it), in a folder with a space.
        File tmp = Files.createTempDirectory("launch check ").toFile();
        File jar = new File(tmp, "game/desktop-1.0.jar");
        File mods = new File(tmp, "work/mods");
        String exe = System.getProperty("os.name", "").toLowerCase().contains("win") ? "java.exe" : "java";
        File java = new File(tmp, "game/jre/bin/" + exe);
        check(jar.getParentFile().mkdirs() && jar.createNewFile() && mods.mkdirs() && java.getParentFile().mkdirs() && java.createNewFile(), "the tree");
        check(Launch.installDir(new File(tmp, "game/jre").getPath()).equals(new File(tmp, "game").getAbsoluteFile()), "installDir of a jre");
        check(Launch.installDir(new File(tmp, "game").getPath()) == null, "a folder not named jre");
        check(Launch.installDir(new File(tmp, "other/jre").getPath()) == null, "a jre without a java");
        Launch.Args b = Launch.parse(new String[]{"--sts-jar", jar.getPath(), "--mod-dir", mods.getPath(), "--java-home", new File(tmp, "game/jre").getPath()});
        Launch.configure(b);
        check(Loader.STS_JAR.equals(jar.getAbsolutePath()) && new File(Loader.STS_JAR).isFile(), "Loader.STS_JAR");
        check(Loader.MOD_DIR.equals(mods.getAbsolutePath() + File.separator) && new File(Loader.MOD_DIR + "x.jar").getParentFile().equals(mods.getAbsoluteFile()),
            "Loader.MOD_DIR ends with the separator");
        // ModTheSpire's own lookup now finds the game's Java (the working folder has no jre/): the Workshop helper's.
        check(!new File("jre").exists(), "run this check outside a folder holding jre/");
        String found = SteamSearch.findJRE();
        check(found != null && new File(found).getAbsoluteFile().equals(java.getAbsoluteFile()), "SteamSearch.findJRE: " + found);
        try {
            b.stsJar = new File(tmp, "none.jar").getPath();
            Launch.configure(b);
            throw new AssertionError("a missing jar is refused");
        } catch (IllegalArgumentException e) {
            // expected
        }
        for (File f : new File[]{java, java.getParentFile(), java.getParentFile().getParentFile(), jar, jar.getParentFile(), mods, mods.getParentFile(), tmp}) {
            f.delete();
        }
        check(Kept.missing().isEmpty(), "what the fast start needs of ModTheSpire's Loader is not there: " + Kept.missing());
        System.out.println("LaunchCheck: ok");
    }
}
