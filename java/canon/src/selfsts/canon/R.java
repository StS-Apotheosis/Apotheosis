package selfsts.canon;

import java.lang.reflect.Field;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.util.concurrent.ConcurrentHashMap;

/**
 * Reflection helpers for private game fields and methods (grown from the T4 spike's {@code R}).
 * Fields are looked up most-derived first and cached per (class, name). Code that runs every frame
 * or for every dumped object keeps its {@link Field} in a constant and reads it through the
 * {@code Field} overloads. Shared by the oracle and the bridge's mod (Java 8 source: {@link Canon}).
 */
public final class R {
  private R() {}

  /** Per class, its fields found so far by name (a ClassValue: no key string is built per lookup). */
  private static final ClassValue<ConcurrentHashMap<String, Field>> FIELDS =
      new ClassValue<ConcurrentHashMap<String, Field>>() {
        @Override
        protected ConcurrentHashMap<String, Field> computeValue(Class<?> type) {
          return new ConcurrentHashMap<>();
        }
      };

  /** The field {@code name} on {@code c} or its nearest superclass, accessible; null if none. */
  public static Field find(Class<?> c, String name) {
    ConcurrentHashMap<String, Field> fields = FIELDS.get(c);
    Field f = fields.get(name);
    if (f != null) {
      return f;
    }
    for (Class<?> k = c; k != null; k = k.getSuperclass()) {
      try {
        f = k.getDeclaredField(name);
        f.setAccessible(true);
        fields.put(name, f);
        return f;
      } catch (NoSuchFieldException e) {
        // up
      }
    }
    return null;
  }

  public static Field field(Class<?> c, String name) {
    Field f = find(c, name);
    if (f == null) {
      throw new IllegalStateException("no field " + name + " in " + c.getName());
    }
    return f;
  }

  public static Object get(Object o, String name) {
    try {
      return field(o.getClass(), name).get(o);
    } catch (IllegalAccessException e) {
      throw new IllegalStateException(e);
    }
  }

  public static Object get(Object o, Class<?> declaring, String name) {
    try {
      return field(declaring, name).get(o);
    } catch (IllegalAccessException e) {
      throw new IllegalStateException(e);
    }
  }

  /** {@code f.get(o)} for a field from {@link #field}. */
  public static Object get(Field f, Object o) {
    try {
      return f.get(o);
    } catch (IllegalAccessException e) {
      throw new IllegalStateException(e);
    }
  }

  /** {@code f.getFloat(o)} for a field from {@link #field}. */
  public static float getFloat(Field f, Object o) {
    try {
      return f.getFloat(o);
    } catch (IllegalAccessException e) {
      throw new IllegalStateException(e);
    }
  }

  public static float getFloat(Object o, Class<?> declaring, String name) {
    try {
      return field(declaring, name).getFloat(o);
    } catch (IllegalAccessException e) {
      throw new IllegalStateException(e);
    }
  }

  public static void setFloat(Object o, Class<?> declaring, String name, float v) {
    try {
      field(declaring, name).setFloat(o, v);
    } catch (IllegalAccessException e) {
      throw new IllegalStateException(e);
    }
  }

  public static void set(Object o, String name, Object v) {
    try {
      field(o.getClass(), name).set(o, v);
    } catch (IllegalAccessException e) {
      throw new IllegalStateException(e);
    }
  }

  public static Object getStatic(Class<?> c, String name) {
    try {
      return field(c, name).get(null);
    } catch (IllegalAccessException e) {
      throw new IllegalStateException(e);
    }
  }

  public static float getFloatStatic(Class<?> c, String name) {
    return (Float) getStatic(c, name);
  }

  public static void setStatic(Class<?> c, String name, Object v) {
    try {
      field(c, name).set(null, v);
    } catch (IllegalAccessException e) {
      throw new IllegalStateException(e);
    }
  }

  public static Object call(Object o, String name, Class<?>[] types, Object... args) {
    Class<?> c = o instanceof Class<?> ? (Class<?>) o : o.getClass();
    Object target = o instanceof Class<?> ? null : o;
    for (Class<?> k = c; k != null; k = k.getSuperclass()) {
      try {
        Method m = k.getDeclaredMethod(name, types);
        m.setAccessible(true);
        return m.invoke(target, args);
      } catch (NoSuchMethodException e) {
        // up
      } catch (InvocationTargetException e) {
        Throwable t = e.getCause();
        if (t instanceof RuntimeException) throw (RuntimeException) t;
        if (t instanceof Error) throw (Error) t;
        throw new IllegalStateException(t);
      } catch (IllegalAccessException e) {
        throw new IllegalStateException(e);
      }
    }
    throw new IllegalStateException("no method " + name + " in " + c.getName());
  }
}
