use std::path::{Path, PathBuf};
use std::{env, fs};

fn main() {
    println!("cargo::rerun-if-changed=database/migrations");
    println!("cargo::rerun-if-changed=database/schema");
    println!("cargo::rerun-if-changed=../engine");

    let engine = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("../engine");
    let mut modules = Vec::new();
    collect(&engine, &engine, &mut modules);
    modules.sort();
    assert!(!modules.is_empty(), "no JavaScript found in ../engine");

    let entries: String = modules
        .iter()
        .map(|(name, path)| format!("({name:?}, include_str!({path:?})),\n"))
        .collect();
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("engine_modules.rs");
    fs::write(out, format!("&[\n{entries}]")).unwrap();
}

fn collect(root: &Path, directory: &Path, modules: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();

        if path.is_dir() {
            collect(root, &path, modules);
        } else if path.extension().is_some_and(|extension| extension == "js") {
            let name = path.strip_prefix(root).unwrap().to_str().unwrap().replace('\\', "/");
            modules.push((name, path.canonicalize().unwrap().to_str().unwrap().into()));
        }
    }
}
