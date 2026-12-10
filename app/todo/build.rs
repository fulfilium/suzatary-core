//! Names the typesetter by what it is made of: typst's version and the sources of the Prodrome's
//! `prodrome-typst-wasm`. A pin that leaves that crate as it was names the same typesetter.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use prodrome_memo as memo;

fn main() {
    let cargo = std::env::var_os("CARGO").expect("cargo runs its build scripts");
    let host = std::env::var("HOST").expect("cargo names the host");
    let output = Command::new(cargo)
        .args(["metadata", "--format-version", "1", "--locked", "--offline"])
        .args(["--filter-platform", &host])
        .output()
        .expect("cargo metadata runs");
    let metadata: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("cargo metadata prints JSON");
    let package = |name: &str| {
        metadata["packages"]
            .as_array()
            .and_then(|all| all.iter().find(|p| p["name"] == name))
            .unwrap_or_else(|| panic!("the workspace links {name}"))
    };
    let typst = package("typst")["version"].as_str().expect("a version");
    let manifest = package("prodrome-typst-wasm")["manifest_path"]
        .as_str()
        .expect("a manifest path");
    let src = Path::new(manifest)
        .parent()
        .expect("a manifest has a directory")
        .join("src");

    let mut files = Vec::new();
    collect(&src, &mut files);
    files.sort();
    let mut namer = memo::Namer::new(b"prodrome-typst-wasm sources");
    for file in &files {
        let relative = file
            .strip_prefix(&src)
            .expect("under src")
            .to_string_lossy();
        let bytes = fs::read(file).expect("a source file reads");
        let mut own = format!("{relative}\n").into_bytes();
        own.extend(bytes);
        namer.child(&memo::name(&own, []));
    }
    println!("cargo:rerun-if-changed={}", src.display());
    println!("cargo:rerun-if-changed=../Cargo.lock");
    println!(
        "cargo:rustc-env=SUZATARY_TYPESETTER=typst {typst}, prodrome-typst-wasm sources {}",
        namer.finish().to_hex()
    );
}

fn collect(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("a source directory reads") {
        let path = entry.expect("a directory entry").path();
        if path.is_dir() {
            collect(&path, files);
        } else {
            files.push(path);
        }
    }
}
