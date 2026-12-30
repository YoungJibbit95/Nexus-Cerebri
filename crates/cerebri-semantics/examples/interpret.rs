//! Prints or rewrites the reproducible interpretation fixture.
//!
//! `cargo run -q -p cerebri-semantics --example interpret -- --write` rewrites
//! `examples/interpret/manifest.json`. Without arguments the same bytes are printed to stdout.

#[path = "../tests/common/mod.rs"]
mod common;

use std::path::PathBuf;

fn main() {
    let rendered = common::render();
    let mut arguments = std::env::args().skip(1);
    match arguments.next().as_deref() {
        Some("--write") => {
            let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../examples/interpret/manifest.json");
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).expect("fixture directory is creatable");
            }
            std::fs::write(&path, rendered.as_bytes()).expect("fixture file is writable");
            println!("wrote {}", path.display());
        }
        None => print!("{rendered}"),
        Some(other) => {
            eprintln!("unknown argument: {other}");
            std::process::exit(2);
        }
    }
}
