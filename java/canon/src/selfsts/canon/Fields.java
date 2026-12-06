package selfsts.canon;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.megacrit.cardcrawl.actions.AbstractGameAction;
import com.megacrit.cardcrawl.cards.AbstractCard;
import com.megacrit.cardcrawl.cards.CardGroup;
import com.megacrit.cardcrawl.cards.DamageInfo;
import com.megacrit.cardcrawl.core.AbstractCreature;
import com.megacrit.cardcrawl.events.AbstractEvent;
import com.megacrit.cardcrawl.monsters.AbstractMonster;
import com.megacrit.cardcrawl.neow.NeowReward;
import com.megacrit.cardcrawl.monsters.EnemyMoveInfo;
import com.megacrit.cardcrawl.orbs.AbstractOrb;
import com.megacrit.cardcrawl.potions.AbstractPotion;
import com.megacrit.cardcrawl.powers.AbstractPower;
import com.megacrit.cardcrawl.relics.AbstractRelic;
import com.megacrit.cardcrawl.stances.AbstractStance;
import com.megacrit.cardcrawl.vfx.AbstractGameEffect;
import java.lang.reflect.Field;
import java.lang.reflect.Modifier;
import java.lang.reflect.ParameterizedType;
import java.lang.reflect.Type;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.HashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * {@code canonical_fields.json} (docs/contracts/canonical_state.md §13), as received by
 * {@code configure} (protocol.md §4.2): every entry validated by reflection, then resolved to
 * {@link Field}s for the reflective parts of the dump. The oracle's completeness and order reports
 * ({@code undeclared}, {@code misordered}) are its own, fed by {@link Check}. Java 8 source:
 * {@link Canon}.
 */
public final class Fields {
  public static final String PREFIX = "com.megacrit.cardcrawl.";

  /**
   * One field of a class entry. {@code countdown} and {@code fastDependent} fields are masked by the
   * canon-completeness gate (canonical_state.md §12); the dump itself always writes them.
   */
  public static final class F {
    private final String name;
    private final String type;
    private final boolean countdown;
    private final boolean fastDependent;
    private final Field field;

    F(String name, String type, boolean countdown, boolean fastDependent, Field field) {
      this.name = name;
      this.type = type;
      this.countdown = countdown;
      this.fastDependent = fastDependent;
      this.field = field;
    }

    public String name() {
      return name;
    }

    public String type() {
      return type;
    }

    public boolean countdown() {
      return countdown;
    }

    public boolean fastDependent() {
      return fastDependent;
    }

    public Field field() {
      return field;
    }
  }

  /** One class entry. */
  public static final class C {
    private final String name;
    private final String kind;
    private final boolean cosmetic;
    private final boolean fastDependent;
    private final String timing;
    private final List<F> fields;

    C(String name, String kind, boolean cosmetic, boolean fastDependent, String timing, List<F> fields) {
      this.name = name;
      this.kind = kind;
      this.cosmetic = cosmetic;
      this.fastDependent = fastDependent;
      this.timing = timing;
      this.fields = fields;
    }

    public String name() {
      return name;
    }

    public String kind() {
      return kind;
    }

    public boolean cosmetic() {
      return cosmetic;
    }

    public boolean fastDependent() {
      return fastDependent;
    }

    public String timing() {
      return timing;
    }

    public List<F> fields() {
      return fields;
    }
  }

  /**
   * What {@link #parse} hands each class entry it accepts, with the entry's class, as it accepts it
   * (the oracle's completeness and order reports, protocol.md §4.2 {@code undeclared} and
   * {@code misordered}).
   */
  public interface Check {
    void entry(C c, Class<?> cls);
  }

  /** The configuration in force: classes by protocol name, and its digest. */
  public final Map<String, C> classes;
  public final String digest;

  private Fields(Map<String, C> classes, String digest) {
    this.classes = java.util.Collections.unmodifiableMap(classes); // get() caches its lookups per class
    this.digest = digest;
  }

  /**
   * What the dump and the oracle's settle loop ask about a class for every object and every frame,
   * computed once per class. (A ClassValue, not a map keyed by the class: the JVM runs with
   * {@code -XX:hashCode=2}, run.sh, so every identity hash code is the same and such a map is a
   * list.)
   */
  public static final class Info {
    /** {@link Fields#name}. */
    public final String name;
    public final String simpleName;
    /** {@link Canon#LOGIC_EFFECTS} of the simple name: null for every class but a logic effect. */
    public final String timing;
    /** The class's entry in the last configuration that asked ({@link Fields#get}). */
    private Bound bound;

    Info(Class<?> c) {
      String n = c.getName();
      this.name = n.startsWith(PREFIX) ? n.substring(PREFIX.length()) : n;
      this.simpleName = c.getSimpleName();
      this.timing = Canon.LOGIC_EFFECTS.get(simpleName);
    }
  }

  private static final class Bound {
    final Fields owner;
    final C c;

    Bound(Fields owner, C c) {
      this.owner = owner;
      this.c = c;
    }
  }

  private static final ClassValue<Info> INFO =
      new ClassValue<Info>() {
        @Override
        protected Info computeValue(Class<?> type) {
          return new Info(type);
        }
      };

  public static Info info(Class<?> c) {
    return INFO.get(c);
  }

  /** The class's entry ({@code classes.get(name(c))}), or null. */
  public C get(Class<?> c) {
    Info i = INFO.get(c);
    Bound b = i.bound;
    if (b == null || b.owner != this) {
      b = new Bound(this, classes.get(i.name));
      i.bound = b;
    }
    return b.c;
  }

  /** protocol.md §8: the binary name without the {@code com.megacrit.cardcrawl.} prefix. */
  public static String name(Class<?> c) {
    return INFO.get(c).name;
  }

  // event: format 2 (M3); orb, stance: the multi-character port (their fixed records are
  // canonical_state.md §9.4 and §9.5).
  // Unmodifiable sets in declaration order (KINDS and TIMINGS are printed in problems).
  private static final Set<String> KINDS =
      setOf("action", "monster", "power", "relic", "effect", "card", "potion", "event", "orb", "stance");
  private static final Set<String> TIMINGS = setOf("CTOR", "IMMEDIATE", "DEFERRED", "PROCESS");
  private static final Set<String> TYPES =
      setOf(
          "bool", "int", "long", "float", "double", "string", "enum", "creature", "card", "cards", "int_list",
          "damage_info", "move_info", "power", "action", "string_list", "relic", "relics", "potion",
          "neow_rewards", "uuid", "creatures", "creature_map", "orb", "orbs", "stance");
  private static final Set<String> ROOT_KEYS = setOf("engine", "format", "classes");
  private static final Set<String> ENTRY_KEYS = setOf("kind", "fields", "cosmetic", "fast_dependent", "timing");
  private static final Set<String> FIELD_KEYS = setOf("name", "type", "countdown", "fast_dependent");

  private static Set<String> setOf(String... xs) {
    return Collections.unmodifiableSet(new LinkedHashSet<>(Arrays.asList(xs)));
  }

  static Class<?> base(String kind) {
    switch (kind) {
      case "action":
        return AbstractGameAction.class;
      case "monster":
        return AbstractMonster.class;
      case "power":
        return AbstractPower.class;
      case "relic":
        return AbstractRelic.class;
      case "effect":
        return AbstractGameEffect.class;
      case "card":
        return AbstractCard.class;
      case "potion":
        return AbstractPotion.class;
      case "event":
        return AbstractEvent.class;
      case "orb":
        return AbstractOrb.class;
      case "stance":
        return AbstractStance.class;
      default:
        throw new IllegalArgumentException(kind);
    }
  }

  /** The base classes whose own fields the fixed records already dump (§13 "Fixed fields"). */
  public static boolean fixedDeclarer(String kind, Class<?> declarer) {
    switch (kind) {
      case "action":
        return declarer == AbstractGameAction.class;
      case "monster":
        return declarer == AbstractMonster.class || declarer == AbstractCreature.class;
      case "power":
        return declarer == AbstractPower.class;
      case "relic":
        return declarer == AbstractRelic.class;
      case "card":
        return declarer == AbstractCard.class;
      case "potion":
        return declarer == AbstractPotion.class;
      case "event":
        return declarer == AbstractEvent.class; // canonical_state.md §6: the event record
      case "orb":
        return declarer == AbstractOrb.class; // §9.4: the orb record
      case "stance":
        return declarer == AbstractStance.class; // §9.5: the stance record
      default:
        return false; // effects: the fixed record is only "class"
    }
  }

  /** {@link #parse(JsonElement, Check)} without a check. */
  public static Fields parse(JsonElement v) {
    return parse(v, null);
  }

  /**
   * Parses and validates. On any problem throws a {@code bad_request} whose detail lists every
   * problem found (protocol.md §4.2). {@code check}, if not null, is handed each class entry as it
   * is accepted.
   */
  public static Fields parse(JsonElement v, Check check) {
    List<String> problems = new ArrayList<>();
    if (v == null || !v.isJsonObject()) {
      throw CanonError.badRequest("canonical_fields must be an object");
    }
    JsonObject root = v.getAsJsonObject();
    for (String k : Json.keys(root)) {
      if (!ROOT_KEYS.contains(k)) {
        problems.add("unknown top-level key " + k);
      }
    }
    if (!root.has("format") || !root.get("format").isJsonPrimitive() || root.get("format").getAsLong() != 1) {
      problems.add("format must be 1");
    }
    if (!root.has("classes") || !root.get("classes").isJsonObject()) {
      problems.add("classes must be an object");
      throw problems(problems);
    }
    Map<String, C> out = new HashMap<>();
    ClassLoader loader = Fields.class.getClassLoader();
    for (Map.Entry<String, JsonElement> e : root.getAsJsonObject("classes").entrySet()) {
      String cname = e.getKey();
      if (!e.getValue().isJsonObject()) {
        problems.add(cname + ": entry must be an object");
        continue;
      }
      JsonObject entry = e.getValue().getAsJsonObject();
      for (String k : Json.keys(entry)) {
        if (!ENTRY_KEYS.contains(k)) {
          problems.add(cname + ": unknown key " + k);
        }
      }
      Class<?> cls = null;
      for (String candidate : new String[] {PREFIX + cname, cname}) {
        try {
          cls = Class.forName(candidate, false, loader);
          break;
        } catch (ClassNotFoundException | LinkageError ex) {
          // next
        }
      }
      if (cls == null) {
        problems.add(cname + ": no such class in the jar");
        continue;
      }
      String kind = entry.has("kind") && entry.get("kind").isJsonPrimitive() ? entry.get("kind").getAsString() : null;
      if (kind == null || !KINDS.contains(kind)) {
        problems.add(cname + ": kind must be one of " + KINDS);
        continue;
      }
      if (!base(kind).isAssignableFrom(cls)) {
        problems.add(cname + ": kind " + kind + " but the class is not a " + base(kind).getSimpleName());
      }
      boolean cosmetic = bool(entry, "cosmetic", cname, problems);
      boolean fastDep = bool(entry, "fast_dependent", cname, problems);
      if ((cosmetic || fastDep) && !kind.equals("action")) {
        problems.add(cname + ": cosmetic/fast_dependent apply to actions only");
      }
      String timing = null;
      if (kind.equals("effect")) {
        timing = entry.has("timing") && entry.get("timing").isJsonPrimitive() ? entry.get("timing").getAsString() : null;
        if (timing == null || !TIMINGS.contains(timing)) {
          problems.add(cname + ": effects need timing in " + TIMINGS);
        }
      } else if (entry.has("timing")) {
        problems.add(cname + ": timing applies to effects only");
      }
      List<F> fs = new ArrayList<>();
      if (!entry.has("fields") || !entry.get("fields").isJsonArray()) {
        problems.add(cname + ": fields must be an array");
      } else {
        JsonArray arr = entry.getAsJsonArray("fields");
        for (JsonElement fe : arr) {
          if (!fe.isJsonObject()) {
            problems.add(cname + ": field entries must be objects");
            continue;
          }
          JsonObject fo = fe.getAsJsonObject();
          for (String k : Json.keys(fo)) {
            if (!FIELD_KEYS.contains(k)) {
              problems.add(cname + ": field entry has unknown key " + k);
            }
          }
          String fname = fo.has("name") ? fo.get("name").getAsString() : null;
          String ftype = fo.has("type") ? fo.get("type").getAsString() : null;
          boolean countdown = bool(fo, "countdown", cname, problems);
          boolean fieldFast = bool(fo, "fast_dependent", cname, problems);
          if (fname == null || ftype == null) {
            problems.add(cname + ": field entries need name and type");
            continue;
          }
          if (!TYPES.contains(ftype)) {
            problems.add(cname + "." + fname + ": unknown type " + ftype);
            continue;
          }
          Field f = R.find(cls, fname);
          if (f == null) {
            problems.add(cname + ": no field " + fname + " (in the class or a superclass)");
            continue;
          }
          if (Modifier.isStatic(f.getModifiers())) {
            problems.add(cname + "." + fname + ": is static");
            continue;
          }
          if (fixedDeclarer(kind, f.getDeclaringClass())) {
            problems.add(
                cname + "." + fname + ": declared by " + f.getDeclaringClass().getSimpleName()
                    + ", whose fields the fixed record already dumps");
            continue;
          }
          String bad = typeProblem(f, ftype);
          if (bad != null) {
            problems.add(cname + "." + fname + ": " + bad);
            continue;
          }
          fs.add(new F(fname, ftype, countdown, fieldFast, f));
        }
      }
      C decl = new C(cname, kind, cosmetic, fastDep, timing, Collections.unmodifiableList(new ArrayList<>(fs)));
      out.put(cname, decl);
      if (check != null) {
        check.entry(decl, cls);
      }
    }
    if (!problems.isEmpty()) {
      throw problems(problems);
    }
    String digest = Json.hex64(Json.fnv1a64(Json.write(Json.plain(v))));
    return new Fields(out, digest);
  }

  private static CanonError problems(List<String> problems) {
    Map<String, Object> d = Json.obj();
    d.put("problems", problems);
    return new CanonError(
        "bad_request", "canonical_fields: " + problems.size() + " problem" + (problems.size() == 1 ? "" : "s"), false, d);
  }

  private static boolean bool(JsonObject o, String key, String cname, List<String> problems) {
    if (!o.has(key)) {
      return false;
    }
    JsonElement b = o.get(key);
    if (!b.isJsonPrimitive() || !b.getAsJsonPrimitive().isBoolean()) {
      problems.add(cname + ": " + key + " must be a boolean");
      return false;
    }
    return b.getAsBoolean();
  }

  /** Null if the Java field type is compatible with the canonical type (§13 table), else why not. */
  static String typeProblem(Field f, String type) {
    Class<?> t = f.getType();
    boolean ok;
    switch (type) {
      case "bool":
        ok = t == boolean.class;
        break;
      case "int":
        ok = t == byte.class || t == short.class || t == int.class || t == char.class;
        break;
      case "long":
        ok = t == long.class;
        break;
      case "float":
        ok = t == float.class;
        break;
      case "double":
        ok = t == double.class;
        break;
      case "string":
        ok = t == String.class;
        break;
      case "enum":
        ok = t.isEnum();
        break;
      case "creature":
        ok = AbstractCreature.class.isAssignableFrom(t);
        break;
      case "card":
        ok = AbstractCard.class.isAssignableFrom(t);
        break;
      case "cards":
        ok = t == CardGroup.class || (List.class.isAssignableFrom(t) && elementIs(f, AbstractCard.class));
        break;
      case "int_list":
        ok =
            t == int[].class
                || t == byte[].class
                || (List.class.isAssignableFrom(t) && (elementIs(f, Integer.class) || elementIs(f, Byte.class)));
        break;
      case "damage_info":
        ok = t == DamageInfo.class;
        break;
      case "move_info":
        ok = t == EnemyMoveInfo.class;
        break;
      case "power":
        ok = AbstractPower.class.isAssignableFrom(t);
        break;
      case "action":
        ok = AbstractGameAction.class.isAssignableFrom(t);
        break;
      // Format 2 (canonical_state.md §13).
      case "string_list":
        ok = List.class.isAssignableFrom(t) && elementIs(f, String.class);
        break;
      case "relic":
        ok = AbstractRelic.class.isAssignableFrom(t);
        break;
      case "relics":
        ok = List.class.isAssignableFrom(t) && elementIs(f, AbstractRelic.class);
        break;
      case "potion":
        ok = AbstractPotion.class.isAssignableFrom(t);
        break;
      case "neow_rewards":
        ok = List.class.isAssignableFrom(t) && elementIs(f, NeowReward.class);
        break;
      // M3 track X (canonical_state.md §13): a card uuid, as its uuid class.
      case "uuid":
        ok = t == java.util.UUID.class;
        break;
      // M5 (canonical_state.md §13): an array of creatures (GremlinLeader.gremlins).
      case "creatures":
        ok = t.isArray() && AbstractCreature.class.isAssignableFrom(t.getComponentType());
        break;
      // M5 (canonical_state.md §13): a map from Integer to creatures (TheCollector.enemySlots).
      case "creature_map":
        ok = Map.class.isAssignableFrom(t) && mapIs(f, Integer.class, AbstractCreature.class);
        break;
      // The multi-character port (canonical_state.md §13).
      case "orb":
        ok = AbstractOrb.class.isAssignableFrom(t);
        break;
      case "orbs":
        ok = List.class.isAssignableFrom(t) && elementIs(f, AbstractOrb.class);
        break;
      case "stance":
        ok = AbstractStance.class.isAssignableFrom(t);
        break;
      default:
        ok = false;
    }
    return ok ? null : "Java type " + f.getGenericType().getTypeName() + " is not compatible with " + type;
  }

  /** Whether a {@code Map} field's declared key and value types are {@code key} and {@code value} (or subclasses). */
  private static boolean mapIs(Field f, Class<?> key, Class<?> value) {
    Type g = f.getGenericType();
    if (g instanceof ParameterizedType && ((ParameterizedType) g).getActualTypeArguments().length == 2) {
      ParameterizedType p = (ParameterizedType) g;
      Type k = p.getActualTypeArguments()[0];
      Type v = p.getActualTypeArguments()[1];
      return k instanceof Class<?> && key.isAssignableFrom((Class<?>) k)
          && v instanceof Class<?> && value.isAssignableFrom((Class<?>) v);
    }
    return false;
  }

  private static boolean elementIs(Field f, Class<?> elem) {
    Type g = f.getGenericType();
    if (g instanceof ParameterizedType && ((ParameterizedType) g).getActualTypeArguments().length == 1) {
      Type a = ((ParameterizedType) g).getActualTypeArguments()[0];
      return a instanceof Class<?> && elem.isAssignableFrom((Class<?>) a);
    }
    return false;
  }
}
