package selfsts.canon;

import java.util.Map;

/**
 * An error of the canonical state writer, as the oracle's protocol reports it (docs/contracts/
 * protocol.md §9): a {@code kind} from that taxonomy ({@code bad_request} for a
 * {@code canonical_fields} the writer refuses, {@code internal} for a state it cannot write), a
 * message, whether it taints the JVM, and optional structured detail. The oracle reports it as its
 * own {@code OracleError} with the same four (its {@code OracleError.of}); the bridge's mod, which
 * has no protocol, treats it as any other exception of a dump.
 */
public final class CanonError extends RuntimeException {
  private static final long serialVersionUID = 1L;
  public final String kind;
  public final boolean tainted;
  public final transient Map<String, Object> detail;

  CanonError(String kind, String message, boolean tainted, Map<String, Object> detail) {
    super(message);
    this.kind = kind;
    this.tainted = tainted;
    this.detail = detail;
  }

  static CanonError badRequest(String message) {
    return new CanonError("bad_request", message, false, null);
  }

  static CanonError internal(String message) {
    return new CanonError("internal", message, true, null);
  }
}
