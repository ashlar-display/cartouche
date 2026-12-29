//! Every public type, and every variant that only cartouche builds, can grow without breaking
//! callers.

use std::fs;
use std::path::Path;

/// Structs with public fields that are not `#[non_exhaustive]`, and why: see
/// `doc/architecture.md`, "Types that can grow".
const CLOSED: [&str; 2] = ["RgbPrimaries", "Decoded"];

/// The name of the type a line declares, after `keyword`.
fn declared<'a>(line: &'a str, keyword: &str) -> Option<&'a str> {
    let rest = line.strip_prefix(keyword)?;
    rest.split(|c: char| !c.is_alphanumeric()).next()
}

fn check(dir: &Path, checked: &mut usize, open: &mut Vec<String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            check(&path, checked, open);
            continue;
        }
        let text = fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        for (i, line) in lines.iter().enumerate() {
            let name = if let Some(name) = declared(line, "pub enum ") {
                name
            } else if let Some(name) = declared(line, "pub struct ") {
                let mut body = lines[i..].iter().take_while(|l| **l != "}");
                if !line.ends_with('{') || !body.any(|l| l.starts_with("    pub ")) {
                    continue;
                }
                name
            } else {
                continue;
            };
            *checked += 1;
            let mut attributes = lines[..i].iter().rev().take_while(|l| l.starts_with('#'));
            if !attributes.any(|l| *l == "#[non_exhaustive]") && !CLOSED.contains(&name) {
                open.push(format!("{}: {name}", path.display()));
            }
        }
    }
}

#[test]
fn public_types_are_non_exhaustive() {
    let (mut checked, mut open) = (0, Vec::new());
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    check(&src, &mut checked, &mut open);
    assert!(checked > 50, "only {checked} types found");
    assert!(open.is_empty(), "not #[non_exhaustive]: {open:#?}");
}

/// Whether only cartouche builds this enum's struct variants: see `doc/architecture.md`,
/// "Variants that can grow, and closed ones".
fn built_here(name: &str) -> bool {
    name.ends_with("Warning") || ["DecodeError", "EmpAssemblyError"].contains(&name)
}

/// The struct variants of such enums in `text`: how many, and those not `#[non_exhaustive]`.
fn check_variants(text: &str) -> (usize, Vec<String>) {
    let (mut checked, mut open) = (0, Vec::new());
    let (mut current, mut previous) = (None, "");
    for line in text.lines() {
        if let Some(name) = declared(line, "pub enum ") {
            current = Some(name).filter(|name| built_here(name));
        } else if line == "}" {
            current = None;
        }
        let variant = line
            .strip_prefix("    ")
            .filter(|l| l.starts_with(char::is_uppercase))
            .and_then(|l| l.strip_suffix(" {"));
        if let (Some(name), Some(variant)) = (current, variant) {
            checked += 1;
            if previous != "    #[non_exhaustive]" {
                open.push(format!("{name}::{variant}"));
            }
        }
        previous = line;
    }
    (checked, open)
}

#[test]
fn variants_built_here_are_non_exhaustive() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let (mut checked, mut open) = (0, Vec::new());
    for file in ["warn.rs", "error.rs"] {
        let (n, found) = check_variants(&fs::read_to_string(src.join(file)).unwrap());
        checked += n;
        open.extend(found);
    }
    assert!(checked > 60, "only {checked} variants found");
    assert!(open.is_empty(), "not #[non_exhaustive]: {open:#?}");
}
