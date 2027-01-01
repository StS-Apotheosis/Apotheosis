import com.evacipated.cardcrawl.modthespire.Loader;
import com.evacipated.cardcrawl.modthespire.ModInfo;
import com.evacipated.cardcrawl.modthespire.lib.SpireInsertLocator;
import java.io.File;
import java.lang.reflect.Constructor;
import java.util.Arrays;
import javassist.ClassPool;
import javassist.CtClass;
import javassist.CtMethod;

/**
 * build.sh's check of SurroundedFacingPatch against the CommunicationMod.jar it builds with: the
 * locators (javassist, as ModTheSpire runs them) refuse a missing or unpinned CommunicationMod, find
 * their anchors in the pinned one (CommandExecutor.java lines 236 and 303 in 1.2.1), and the inserts
 * compile there; and PortalGatePatch's editor against the game jar: getShrine's read of playtime
 * (the Secret Portal gate) is routed through PortalGatePatch.gate, exactly one edit; and SoulsReport's three
 * reflected fields exist in the game jar with their types; and version 20's shared classes' (selfsts.canon.Dumpable,
 * Extras) reflected fields and the effect classes Dumpable names ({@link #canon}); and version 24's RewardCancelPatch
 * against ChoiceScreenUtils ({@link #rewardCancel}); and version 27's ControlClicks: InputHelper.updateFirst's two reads of
 * the mouse buttons routed through ControlClicks.button, exactly two edits; and version 32's Watch: its hook on
 * CommandExecutor.executeCommand. Usage: java
 * AnchorCheck GAME_JAR PATCH_CLASSES COMMUNICATION_MOD_JAR [DIR: InputHelper as patched goes there]. Exit 1 on any failure.
 */
public class AnchorCheck {
  static int[] locate(String cls, CtMethod m) throws Exception {
    Constructor<?> c = Class.forName(cls).getDeclaredConstructor();
    c.setAccessible(true);
    return ((SpireInsertLocator) c.newInstance()).Locate(m);
  }

  static boolean refuses(String cls, CtMethod m) {
    try {
      locate(cls, m);
      return false;
    } catch (Exception e) {
      return true;
    }
  }

  public static void main(String[] a) throws Exception {
    ClassPool pool = new ClassPool(true);
    for (String jar : Arrays.copyOf(a, 3)) {
      pool.appendClassPath(jar);
    }
    CtClass ce = pool.get("communicationmod.CommandExecutor");
    CtMethod play = ce.getDeclaredMethod("executePlayCommand");
    CtMethod potion = ce.getDeclaredMethod("executePotionCommand");
    String p = "selfsts.bridge.SurroundedFacingPatch$Play$Locator";
    String q = "selfsts.bridge.SurroundedFacingPatch$Potion$Locator";
    Loader.MODINFOS = new ModInfo[0];
    boolean ok = refuses(p, play) && refuses(q, potion);
    ModInfo info = ModInfo.ReadModInfo(new File(a[2]));
    Loader.MODINFOS = new ModInfo[] {info};
    int[] pl = locate(p, play);
    int[] po = locate(q, potion);
    play.insertAt(pl[0], "{ selfsts.bridge.SurroundedFacingPatch.Play.Insert($1); }");
    potion.insertAt(po[0], "{ selfsts.bridge.SurroundedFacingPatch.Potion.Insert($1); }");
    System.out.println("facing patch: CommunicationMod " + info.ModVersion + ", play anchored at line "
        + Arrays.toString(pl) + ", potion use at " + Arrays.toString(po)
        + (ok ? "; refused without CommunicationMod" : "; NOT refused without CommunicationMod"));
    CtMethod shrine = pool.get("com.megacrit.cardcrawl.dungeons.AbstractDungeon").getDeclaredMethod("getShrine");
    selfsts.bridge.PortalGatePatch.Editor gate = new selfsts.bridge.PortalGatePatch.Editor();
    shrine.instrument(gate);
    boolean portal = gate.edits == 1;
    System.out.println("portal gate: getShrine's playtime reads routed through PortalGatePatch.gate: " + gate.edits
        + (portal ? "" : " (expected 1)"));
    CtMethod mouse = pool.get("com.megacrit.cardcrawl.helpers.input.InputHelper").getDeclaredMethod("updateFirst");
    selfsts.bridge.ControlClicks.Editor buttons = new selfsts.bridge.ControlClicks.Editor();
    mouse.instrument(buttons);
    boolean clicks = buttons.edits == 2;
    System.out.println("control panel: updateFirst's reads of the mouse buttons routed through ControlClicks.button: " + buttons.edits
        + (clicks ? "" : " (expected 2)"));
    // OwnHands (version 33): the mouse's place there, and the two methods of CommunicationMod's it stands before.
    mouse.insertBefore("{ selfsts.bridge.OwnHands.Mouse.Prefix(); }");
    mouse.insertAfter("{ selfsts.bridge.OwnHands.Mouse.Postfix(); }");
    boolean hands = true;
    try {
      CtMethod look = pool.get("communicationmod.GameStateListener").getDeclaredMethod("hasDungeonStateChanged", new CtClass[0]);
      hands &= look.getSignature().equals("()Z") && javassist.Modifier.isStatic(look.getModifiers());
      pool.get("com.megacrit.cardcrawl.helpers.input.InputAction").getDeclaredMethod("isJustPressed", new CtClass[0]);
      javassist.CtField queue = pool.get("communicationmod.CommunicationMod").getDeclaredField("readQueue");
      hands &= javassist.Modifier.isStatic(queue.getModifiers()) && queue.getType().getName().equals("java.util.concurrent.BlockingQueue");
    } catch (Exception e) {
      hands = false;
      System.out.println("own hands: " + e);
    }
    System.out.println("own hands: updateFirst, CommunicationMod's look and the keys' " + (hands ? "found" : "FAILED"));
    if (a.length > 3) {
      // The patched class, for ControlCheck to run without the game: its last read, of the Escape key, needs the game's
      // key set, which reads the player's files as it loads, and is answered "no" there.
      mouse.instrument(new javassist.expr.ExprEditor() {
        @Override
        public void edit(javassist.expr.FieldAccess f) throws javassist.CannotCompileException {
          if (f.getClassName().endsWith(".InputActionSet")) {
            f.replace("$_ = null;");
          }
        }

        @Override
        public void edit(javassist.expr.MethodCall m) throws javassist.CannotCompileException {
          if (m.getClassName().endsWith(".InputAction")) {
            m.replace("$_ = false;");
          }
        }
      });
      mouse.getDeclaringClass().writeFile(a[3]);
    }
    // SoulsReport's reflection: the three private fields it reads, with their types, in this game jar.
    String[][] fields = {
      {"com.megacrit.cardcrawl.cards.SoulGroup", "souls", "java.util.ArrayList"},
      {"com.megacrit.cardcrawl.vfx.cardManip.ShowCardAndAddToDiscardEffect", "card", "com.megacrit.cardcrawl.cards.AbstractCard"},
      {"com.megacrit.cardcrawl.vfx.cardManip.ShowCardAndAddToDrawPileEffect", "card", "com.megacrit.cardcrawl.cards.AbstractCard"},
      {"com.megacrit.cardcrawl.vfx.cardManip.ExhaustCardEffect", "c", "com.megacrit.cardcrawl.cards.AbstractCard"}};
    boolean souls = true;
    for (String[] f : fields) {
      try {
        String type = pool.get(f[0]).getDeclaredField(f[1]).getType().getName();
        if (!type.equals(f[2])) {
          souls = false;
          System.out.println("souls report: " + f[0] + "." + f[1] + " is " + type + ", expected " + f[2]);
        }
      } catch (Exception e) {
        souls = false;
        System.out.println("souls report: no field " + f[0] + "." + f[1] + ": " + e);
      }
    }
    // TipPatch (version 26): the tip's button by reflection, and its prefix on CommunicationMod's click, compiled there as
    // the patcher would (the arguments by name: the method's one String[]).
    boolean tip = true;
    try {
      String type = pool.get("com.megacrit.cardcrawl.ui.FtueTip").getDeclaredField("button").getType().getName();
      com.evacipated.cardcrawl.modthespire.lib.SpirePatch sp =
          selfsts.bridge.TipPatch.Click.class.getAnnotation(com.evacipated.cardcrawl.modthespire.lib.SpirePatch.class);
      CtMethod click = pool.get(sp.cls()).getDeclaredMethod(sp.method(), new CtClass[] {pool.get("java.lang.String[]")});
      tip = type.equals("com.megacrit.cardcrawl.ui.buttons.GotItButton") && sp.paramtypez().length == 1
          && sp.paramtypez()[0] == String[].class && click.getSignature().equals("([Ljava/lang/String;)V")
          && javassist.Modifier.isStatic(click.getModifiers());
      click.insertBefore("{ com.evacipated.cardcrawl.modthespire.lib.SpireReturn r = selfsts.bridge.TipPatch.Click.Prefix($1);"
          + " if (r.isPresent()) { return; } }");
    } catch (Exception e) {
      tip = false;
      System.out.println("tip: " + e);
    }
    // Watch (version 32): its prefix on the one entry of CommunicationMod's commands, compiled there.
    boolean watch = true;
    try {
      com.evacipated.cardcrawl.modthespire.lib.SpirePatch sp =
          selfsts.bridge.Watch.Command.class.getAnnotation(com.evacipated.cardcrawl.modthespire.lib.SpirePatch.class);
      CtMethod run = pool.get(sp.cls()).getDeclaredMethod(sp.method(), new CtClass[] {pool.get("java.lang.String")});
      watch = sp.paramtypez().length == 1 && sp.paramtypez()[0] == String.class
          && run.getSignature().equals("(Ljava/lang/String;)Z") && javassist.Modifier.isStatic(run.getModifiers());
      run.insertBefore("{ selfsts.bridge.Watch.Command.Prefix($1); }");
    } catch (Exception e) {
      watch = false;
      System.out.println("watch: " + e);
    }
    System.out.println("watch: " + (watch ? "CommunicationMod's executeCommand found and hooked" : "FAILED"));
    System.out.println("tip: " + (tip ? "FtueTip.button and CommunicationMod's click found and patched" : "FAILED"));
    System.out.println("souls report: " + (souls ? "SoulGroup.souls and the three effects' card fields found" : "FAILED"));
    // The deck panel's reflection (HudOverlay.redrawIntents): AbstractMonster's four private methods that draw an
    // intent, each taking the batch alone.
    boolean intents = true;
    for (String name : selfsts.bridge.HudOverlay.intentMethods()) {
      try {
        CtMethod draw = pool.get("com.megacrit.cardcrawl.monsters.AbstractMonster").getDeclaredMethod(name);
        String sig = draw.getSignature();
        if (!sig.equals("(Lcom/badlogic/gdx/graphics/g2d/SpriteBatch;)V")) {
          intents = false;
          System.out.println("deck panel: AbstractMonster." + name + " is " + sig);
        }
      } catch (Exception e) {
        intents = false;
        System.out.println("deck panel: no AbstractMonster." + name + ": " + e);
      }
    }
    try {
      String type = pool.get("com.megacrit.cardcrawl.monsters.AbstractMonster")
          .getDeclaredField(selfsts.bridge.HudOverlay.intentAngleField()).getType().getName();
      if (!type.equals("float")) {
        intents = false;
        System.out.println("deck panel: AbstractMonster.intentAngle is " + type + ", expected float");
      }
    } catch (Exception e) {
      intents = false;
      System.out.println("deck panel: no AbstractMonster.intentAngle: " + e);
    }
    System.out.println("deck panel: " + (intents ? "AbstractMonster's four intent-drawing methods and intentAngle found" : "FAILED"));
    boolean canon = canon(pool, a[0]);
    boolean cancel = rewardCancel(pool);
    System.exit(ok && portal && clicks && souls && tip && watch && hands && intents && canon && cancel ? 0 : 1);
  }

  /**
   * Version 24's RewardCancelPatch: each of its three prefixes' {@code @SpirePatch} resolves as ModTheSpire resolves it
   * (the class by name, the method, {@code paramtypez = {}}: the overload without parameters) to a public static method
   * of this CommunicationMod.jar with the descriptor the prefix's {@code SpireReturn} answers for, and the prefix's
   * call compiles there (javassist, inserted before the method as the patcher does). The patched methods are the same in
   * CommunicationMod 1.2.1 as released and in a build of its later source.
   */
  static boolean rewardCancel(ClassPool pool) {
    String[][] want = {
      {"selfsts.bridge.RewardCancelPatch$Available", "isCancelButtonAvailable", "()Z",
        "return ((Boolean) r.get()).booleanValue();"},
      {"selfsts.bridge.RewardCancelPatch$Text", "getCancelButtonText", "()Ljava/lang/String;", "return (String) r.get();"},
      {"selfsts.bridge.RewardCancelPatch$Press", "pressCancelButton", "()V", "return;"}};
    boolean ok = true;
    for (String[] w : want) {
      try {
        Class<?> patch = Class.forName(w[0]);
        com.evacipated.cardcrawl.modthespire.lib.SpirePatch sp =
            patch.getAnnotation(com.evacipated.cardcrawl.modthespire.lib.SpirePatch.class);
        if (sp == null || !sp.cls().equals("communicationmod.ChoiceScreenUtils") || !sp.method().equals(w[1])
            || sp.paramtypez().length != 0) {
          ok = false;
          System.out.println("reward cancel: " + w[0] + "'s @SpirePatch is not ChoiceScreenUtils." + w[1] + " without parameters");
          continue;
        }
        CtMethod m = pool.get(sp.cls()).getDeclaredMethod(sp.method(), new CtClass[0]);
        int mod = m.getModifiers();
        if (!javassist.Modifier.isPublic(mod) || !javassist.Modifier.isStatic(mod) || !m.getSignature().equals(w[2])) {
          ok = false;
          System.out.println("reward cancel: ChoiceScreenUtils." + w[1] + " is " + javassist.Modifier.toString(mod) + " "
              + m.getSignature() + ", expected public static " + w[2]);
          continue;
        }
        m.insertBefore("{ com.evacipated.cardcrawl.modthespire.lib.SpireReturn r = " + w[0].replace('$', '.')
            + ".Prefix(); if (r.isPresent()) { " + w[3] + " } }");
      } catch (Exception e) {
        ok = false;
        System.out.println("reward cancel: " + w[0] + ": " + e);
      }
    }
    System.out.println("reward cancel: " + (ok ? "ChoiceScreenUtils' three cancel methods found and patched" : "FAILED"));
    return ok;
  }

  /**
   * Version 20's shared classes (java/canon/src/selfsts/canon): every game field Dumpable and Extras read by reflection
   * ({@code reflectedFields()}: the declared class, the field there or in a superclass, its type) and every effect
   * class Dumpable matches by simple name ({@code Dumpable.effectNames()}: exactly one class of that name in the game
   * jar, an AbstractGameEffect).
   */
  static boolean canon(ClassPool pool, String gameJar) throws Exception {
    boolean ok = true;
    int n = 0;
    for (String[][] table : new String[][][] {selfsts.canon.Dumpable.reflectedFields(), selfsts.canon.Extras.reflectedFields()}) {
      for (String[] f : table) {
        n++;
        try {
          String type = pool.get(f[0]).getField(f[1]).getType().getName();
          if (!type.equals(f[2])) {
            ok = false;
            System.out.println("canon: " + f[0] + "." + f[1] + " is " + type + ", expected " + f[2]);
          }
        } catch (Exception e) {
          ok = false;
          System.out.println("canon: no field " + f[0] + "." + f[1] + ": " + e);
        }
      }
    }
    java.util.Map<String, java.util.List<String>> bySimple = new java.util.HashMap<>();
    try (java.util.zip.ZipFile z = new java.util.zip.ZipFile(gameJar)) {
      for (java.util.Enumeration<? extends java.util.zip.ZipEntry> en = z.entries(); en.hasMoreElements(); ) {
        String e = en.nextElement().getName();
        if (e.startsWith("com/megacrit/cardcrawl/") && e.endsWith(".class") && !e.contains("$")) {
          String cls = e.substring(0, e.length() - ".class".length()).replace('/', '.');
          bySimple.computeIfAbsent(cls.substring(cls.lastIndexOf('.') + 1), k -> new java.util.ArrayList<>()).add(cls);
        }
      }
    }
    CtClass effect = pool.get("com.megacrit.cardcrawl.vfx.AbstractGameEffect");
    java.util.List<String> names = selfsts.canon.Dumpable.effectNames();
    for (String name : names) {
      java.util.List<String> found = bySimple.getOrDefault(name, java.util.Collections.emptyList());
      if (found.size() != 1 || !pool.get(found.get(0)).subclassOf(effect)) {
        ok = false;
        System.out.println("canon: the effect " + name + " is " + found + " in the game jar (expected one AbstractGameEffect)");
      }
    }
    System.out.println("canon: " + (ok ? n + " reflected fields and " + names.size() + " effect names found" : "FAILED"));
    return ok;
  }
}
