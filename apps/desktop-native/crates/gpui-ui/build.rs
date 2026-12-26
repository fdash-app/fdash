//! Puts the shared icons into the program.

use std::fmt::Write as _;
use std::path::Path;
use std::{env, fs};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let icons = Path::new(&env::var("CARGO_MANIFEST_DIR")?).join("../../shared/icons");
    println!("cargo::rerun-if-changed={}", icons.display());
    let mut names = Vec::new();
    for entry in fs::read_dir(&icons)? {
        names.push(entry?.file_name().to_string_lossy().into_owned());
    }
    names.sort();
    let mut table = String::from("&[\n");
    for name in names.iter().filter(|name| name.ends_with(".svg")) {
        let path = icons.join(name).display().to_string();
        writeln!(table, "    ({name:?}, include_bytes!({path:?})),")?;
    }
    table.push(']');
    fs::write(Path::new(&env::var("OUT_DIR")?).join("icons.rs"), table)?;
    Ok(())
}
