package selfsts.canon;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonPrimitive;
import java.math.BigDecimal;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

/**
 * The canonical JSON writer (docs/contracts/canonical_state.md §2), used for every protocol line.
 *
 * <p>Object keys are sorted ({@code String.compareTo}, which is byte order for the ASCII keys we
 * write), there is no whitespace, every UTF-16 code unit below 0x20 or at or above 0x7f is escaped
 * as {@code \\u} plus four lowercase hex digits, and floating-point values are refused: a
 * {@code float} goes through {@link #f32(float)} ({@code "0x%08x"} of {@code Float.floatToIntBits},
 * so every NaN is canonical) and a {@code double} through {@link #f64(double)}.
 *
 * <p>The per-call audit writes the whole canonical state four times per frame, so the writer avoids
 * {@code String.format} and per-character appends, and the dump builds its objects as {@link Rec}s
 * (2026-10-01; notes/design.md "Oracle performance"). The bytes written are the same as before.
 *
 * <p>Shared by the oracle and the bridge's mod (Java 8 source: {@link Canon}).
 */
public final class Json {
  private Json() {}

  /** Already-serialised canonical JSON, embedded verbatim (the state string of a step result). */
  public static final class Raw {
    private final String json;

    public Raw(String json) {
      this.json = json;
    }

    public String json() {
      return json;
    }

    // As the record it was: equal by its string.
    @Override
    public boolean equals(Object o) {
      return o instanceof Raw && java.util.Objects.equals(json, ((Raw) o).json);
    }

    @Override
    public int hashCode() {
      return java.util.Objects.hashCode(json);
    }

    @Override
    public String toString() {
      return "Raw[json=" + json + "]";
    }
  }

  /** A new JSON object; keys are sorted on output whatever the map type. */
  public static Map<String, Object> obj() {
    return new TreeMap<>();
  }

  /**
   * A write-only JSON object for the hot path (the canonical dump): {@code put} appends, and the
   * writer sorts the keys as a {@code TreeMap} would (a key put twice keeps its last value). The
   * sorted order and the encoded keys are computed once per distinct sequence of keys
   * ({@link Shape}), so a record costs no tree and no per-key comparison. Only for records whose
   * key sequences are a bounded set (the dump's fixed records and per-class field lists): every
   * new sequence is kept for the life of the JVM.
   */
  public static final class Rec {
    private String[] keys;
    private Object[] vals;
    private int n;
    /** The hash of the key sequence, as {@code List.hashCode} would give it. */
    private int hash;

    private Rec(int capacity) {
      keys = new String[capacity];
      vals = new Object[capacity];
    }

    public void put(String key, Object value) {
      if (n == keys.length) {
        keys = Arrays.copyOf(keys, 2 * n);
        vals = Arrays.copyOf(vals, 2 * n);
      }
      hash = 31 * hash + key.hashCode();
      keys[n] = key;
      vals[n] = value;
      n++;
    }

    /** How many puts the record holds (for the oracle's audit, which compares states put by put). */
    public int size() {
      return n;
    }

    /** The key of put {@code i}, in put order. */
    public String key(int i) {
      return keys[i];
    }

    /** The value of put {@code i}, in put order. */
    public Object value(int i) {
      return vals[i];
    }
  }

  /** A new {@link Rec}. */
  public static Rec rec() {
    return new Rec(8);
  }

  /** A new {@link Rec} with room for {@code capacity} keys. */
  public static Rec rec(int capacity) {
    return new Rec(Math.max(1, capacity));
  }

  /** What the writer needs to know about one sequence of {@link Rec} keys. */
  private static final class Shape {
    final String[] keys;
    final int hash;
    /** The puts to write, in output order: sorted by key, only the last put of a repeated key. */
    final int[] order;
    /** Before each written value: <code>{"key":</code> for the first, <code>,"key":</code> after it. */
    final String[] heads;
    final Shape next;

    Shape(Rec r, Shape next) {
      this.keys = Arrays.copyOf(r.keys, r.n);
      this.hash = r.hash;
      this.next = next;
      Integer[] sorted = new Integer[keys.length];
      for (int i = 0; i < sorted.length; i++) {
        sorted[i] = i;
      }
      Arrays.sort(sorted, (a, b) -> keys[a].compareTo(keys[b])); // stable: equal keys stay in put order
      int[] o = new int[sorted.length];
      int m = 0;
      for (int i = 0; i < sorted.length; i++) {
        if (i + 1 < sorted.length && keys[sorted[i]].equals(keys[sorted[i + 1]])) {
          continue; // a later put of the same key replaces this one
        }
        o[m++] = sorted[i];
      }
      this.order = Arrays.copyOf(o, m);
      this.heads = new String[m];
      for (int i = 0; i < m; i++) {
        StringBuilder sb = new StringBuilder();
        sb.append(i == 0 ? '{' : ',');
        string(sb, keys[order[i]]);
        sb.append(':');
        heads[i] = sb.toString();
      }
    }

    boolean matches(Rec r) {
      if (r.n != keys.length) {
        return false;
      }
      for (int i = 0; i < keys.length; i++) {
        if (keys[i] != r.keys[i] && !keys[i].equals(r.keys[i])) {
          return false;
        }
      }
      return true;
    }
  }

  /**
   * The shapes seen so far, chained by hash. The array is replaced, never written in place, so
   * readers need no lock; there are a few hundred shapes at most (the fixed records and one per
   * distinct list of per-class fields).
   */
  private static volatile Shape[] shapes = new Shape[1024];

  private static Shape shape(Rec r) {
    Shape[] t = shapes;
    for (Shape s = t[r.hash & (t.length - 1)]; s != null; s = s.next) {
      if (s.hash == r.hash && s.matches(r)) {
        return s;
      }
    }
    return addShape(r);
  }

  private static synchronized Shape addShape(Rec r) {
    Shape[] t = shapes;
    int i = r.hash & (t.length - 1);
    for (Shape s = t[i]; s != null; s = s.next) {
      if (s.hash == r.hash && s.matches(r)) {
        return s;
      }
    }
    Shape s = new Shape(r, t[i]);
    Shape[] u = t.clone();
    u[i] = s;
    shapes = u;
    return s;
  }

  /** A new JSON array. */
  public static List<Object> arr() {
    return new ArrayList<>();
  }

  /** A float as {@code "0x3f800000"}: {@code Float.floatToIntBits}, so every NaN is 0x7fc00000. */
  public static String f32(float f) {
    return hex(Float.floatToIntBits(f) & 0xffffffffL, 8);
  }

  /** A double as {@code "0x%016x"} of {@code Double.doubleToLongBits}. */
  public static String f64(double d) {
    return hex(Double.doubleToLongBits(d), 16);
  }

  /** FNV-1a-64 of the ASCII bytes of a canonical string (canonical_state.md §3). */
  public static long fnv1a64(String canonical) {
    long h = 0xcbf29ce484222325L;
    for (byte b : canonical.getBytes(StandardCharsets.US_ASCII)) {
      h ^= (b & 0xff);
      h *= 0x100000001b3L;
    }
    return h;
  }

  public static String hex64(long h) {
    return hex(h, 16);
  }

  private static final char[] HEX = "0123456789abcdef".toCharArray();

  /** {@code "0x"} and the low {@code digits} hex digits of {@code v}: {@code String.format("0x%0<digits>x")}. */
  private static String hex(long v, int digits) {
    char[] c = new char[2 + digits];
    c[0] = '0';
    c[1] = 'x';
    for (int i = digits + 1; i >= 2; i--) {
      c[i] = HEX[(int) (v & 15)];
      v >>>= 4;
    }
    return new String(c);
  }

  public static String write(Object v) {
    StringBuilder sb = new StringBuilder(256);
    append(sb, v);
    return sb.toString();
  }

  /** {@link #write(Object)} through a builder the caller keeps (emptied first), so it is not regrown. */
  public static String write(Object v, StringBuilder sb) {
    sb.setLength(0);
    append(sb, v);
    return sb.toString();
  }

  private static void append(StringBuilder sb, Object v) {
    if (v == null) {
      sb.append("null");
    } else if (v instanceof String) {
      string(sb, (String) v);
    } else if (v instanceof Boolean) {
      sb.append((Boolean) v ? "true" : "false");
    } else if (v instanceof Integer) {
      sb.append(((Integer) v).intValue());
    } else if (v instanceof Rec) {
      Rec r = (Rec) v;
      Shape s = shape(r);
      int[] order = s.order;
      if (order.length == 0) {
        sb.append('{');
      }
      for (int k = 0; k < order.length; k++) {
        sb.append(s.heads[k]);
        append(sb, r.vals[order[k]]);
      }
      sb.append('}');
    } else if (v instanceof Long || v instanceof Short || v instanceof Byte) {
      sb.append(((Number) v).longValue());
    } else if (v instanceof Character) {
      sb.append((int) (Character) v);
    } else if (v instanceof Float || v instanceof Double) {
      throw new IllegalArgumentException("floats must be written with Json.f32()/f64(): " + v);
    } else if (v instanceof Raw) {
      sb.append(((Raw) v).json());
    } else if (v instanceof Enum<?>) {
      string(sb, ((Enum<?>) v).name());
    } else if (v instanceof Map<?, ?>) {
      Map<?, ?> m = (Map<?, ?>) v;
      TreeMap<String, Object> sorted;
      if (m instanceof TreeMap<?, ?> && ((TreeMap<?, ?>) m).comparator() == null) {
        @SuppressWarnings("unchecked")
        TreeMap<String, Object> tt = (TreeMap<String, Object>) m;
        sorted = tt;
      } else {
        sorted = new TreeMap<>();
        for (Map.Entry<?, ?> e : m.entrySet()) {
          if (!(e.getKey() instanceof String)) {
            throw new IllegalArgumentException("JSON object keys must be strings: " + e.getKey());
          }
          sorted.put((String) e.getKey(), e.getValue());
        }
      }
      sb.append('{');
      boolean first = true;
      for (Map.Entry<String, Object> e : sorted.entrySet()) {
        if (!first) sb.append(',');
        first = false;
        string(sb, e.getKey());
        sb.append(':');
        append(sb, e.getValue());
      }
      sb.append('}');
    } else if (v instanceof Collection<?>) {
      sb.append('[');
      boolean first = true;
      for (Object o : (Collection<?>) v) {
        if (!first) sb.append(',');
        first = false;
        append(sb, o);
      }
      sb.append(']');
    } else if (v instanceof int[]) {
      int[] a = (int[]) v;
      sb.append('[');
      for (int i = 0; i < a.length; i++) {
        if (i > 0) sb.append(',');
        sb.append(a[i]);
      }
      sb.append(']');
    } else {
      throw new IllegalArgumentException("cannot write " + v.getClass().getName() + " as JSON");
    }
  }

  private static void string(StringBuilder sb, String s) {
    int n = s.length();
    int plain = 0;
    while (plain < n) {
      char c = s.charAt(plain);
      if (c < 0x20 || c > 0x7e || c == '"' || c == '\\') {
        break;
      }
      plain++;
    }
    sb.append('"');
    sb.append(s, 0, plain); // nearly every string is plain to its end
    for (int i = plain; i < n; i++) {
      char c = s.charAt(i);
      switch (c) {
        case '"':
          sb.append("\\\"");
          break;
        case '\\':
          sb.append("\\\\");
          break;
        case '\n':
          sb.append("\\n");
          break;
        case '\r':
          sb.append("\\r");
          break;
        case '\t':
          sb.append("\\t");
          break;
        default:
          if (c < 0x20 || c > 0x7e) {
            sb.append('\\').append('u').append(HEX[c >> 12]).append(HEX[(c >> 8) & 15]).append(HEX[(c >> 4) & 15]).append(HEX[c & 15]);
          } else {
            sb.append(c);
          }
      }
    }
    sb.append('"');
  }

  /**
   * A Gson tree as plain values (TreeMap, ArrayList, String, Boolean, Long, null) for the canonical
   * writer. Numbers must be integers in the signed 64-bit range: canonical JSON has no floats.
   */
  static Object plain(JsonElement e) {
    if (e == null || e.isJsonNull()) {
      return null;
    }
    if (e.isJsonObject()) {
      Map<String, Object> m = obj();
      for (Map.Entry<String, JsonElement> en : ((JsonObject) e).entrySet()) {
        m.put(en.getKey(), plain(en.getValue()));
      }
      return m;
    }
    if (e.isJsonArray()) {
      List<Object> l = arr();
      for (JsonElement x : (JsonArray) e) {
        l.add(plain(x));
      }
      return l;
    }
    JsonPrimitive p = e.getAsJsonPrimitive();
    if (p.isBoolean()) {
      return p.getAsBoolean();
    }
    if (p.isString()) {
      return p.getAsString();
    }
    BigDecimal d = p.getAsBigDecimal();
    try {
      return d.longValueExact();
    } catch (ArithmeticException ex) {
      throw CanonError.badRequest("not a 64-bit integer (canonical JSON has no floats): " + p);
    }
  }

  /** The keys of a Gson object, in its order (the jar's Gson 2.4 has no JsonObject.keySet()). */
  public static List<String> keys(JsonObject o) {
    List<String> out = new ArrayList<>();
    for (Map.Entry<String, JsonElement> e : o.entrySet()) {
      out.add(e.getKey());
    }
    return out;
  }
}
