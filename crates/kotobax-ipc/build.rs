//! Compile `proto/kotobax.proto` into Rust types at build time.
//!
//! Trade-off: we generate into `OUT_DIR` (the default) rather than checking the
//! generated file into git. This keeps the source of truth in the `.proto`
//! file and avoids drift, at the cost of requiring `protoc` (or the vendored
//! `protoc` feature) on the build machine. CI installs protobuf-compiler.
fn main() {
    let proto = "../../proto/kotobax.proto";
    println!("cargo:rerun-if-changed={proto}");
    let mut cfg = prost_build::Config::new();
    // Derive nothing extra; prost's defaults (Clone, PartialEq, Message) suffice.
    cfg.compile_protos(&[proto], &["../../proto"])
        .expect("failed to compile kotobax.proto");
}
