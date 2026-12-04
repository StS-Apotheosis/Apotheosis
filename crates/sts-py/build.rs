//! macOS needs `-undefined dynamic_lookup` to link an extension module without libpython
//! (maturin passes it too; this makes plain `cargo build --workspace` link as well).
fn main() {
    pyo3_build_config::add_extension_module_link_args();
}
