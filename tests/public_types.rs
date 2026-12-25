//! Every public type can grow without breaking callers.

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
