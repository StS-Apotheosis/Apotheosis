//! Java: (none; the shared contract of docs/contracts/canonical_state.md) — the canonical
//! combat state both engines dump at every decision, its canonical bytes and FNV-1a-64 state
//! hash, and the `canonical_fields.json` export.

pub mod dump;
pub mod fields;
pub mod json;
pub mod load;

pub use dump::{OrphanRegistry, dump, dump_fresh};
pub use fields::{fields_digest, fields_json};
pub use json::{Value, fnv1a64, hash_hex};

/// The state hash of a canonical state value: FNV-1a-64 of its canonical bytes (§3).
pub fn state_hash(state: &Value) -> u64 {
    fnv1a64(state.to_canonical().as_bytes())
}
