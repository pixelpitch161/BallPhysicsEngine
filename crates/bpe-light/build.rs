//! Joins the light engine's WGSL files, in order, into one program (`OUT_DIR/light.wgsl`), and copies the resolve
//! program (`OUT_DIR/resolve.wgsl`).

use std::path::PathBuf;

/// The tracing program's files, in the order they are joined.
const TRACE: &[&str] = &[
    "src/trace/params.wgsl",
    "src/trace/rng.wgsl",
    "src/trace/geom.wgsl",
    "src/trace/optics.wgsl",
    "src/trace/deposit.wgsl",
    "src/trace/path.wgsl",
    "src/trace/strips.wgsl",
    "src/trace/probe.wgsl",
    "src/trace/fill.wgsl",
];

fn main() {
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    let mut text = String::new();
    for file in TRACE {
        println!("cargo:rerun-if-changed={file}");
        text.push_str(&format!("// ---- {file}\n"));
        text.push_str(&std::fs::read_to_string(file).expect("a trace file"));
        text.push('\n');
    }
    std::fs::write(out.join("light.wgsl"), text).expect("OUT_DIR can be written");
    println!("cargo:rerun-if-changed=src/trace/resolve.wgsl");
    std::fs::copy("src/trace/resolve.wgsl", out.join("resolve.wgsl")).expect("resolve.wgsl");
}
