//! Workspace crates depend only on the crates allowed below, so dependencies point one way.
//! Adding a path dependency means updating this table on purpose.

use std::collections::BTreeSet;
use std::path::Path;

/// (crate, allowed normal dependencies, allowed dev-dependencies)
const ALLOWED: &[(&str, &[&str], &[&str])] = &[
    ("axiom-ami", &[], &[]),
    ("axiom-parser", &[], &[]),
    ("axiom-wasm", &["axiom-ami"], &[]),
    (
        "axiom-verify",
        &["axiom-ami", "axiom-parser"],
        &["axiom-wasm"],
    ),
    (
        "axiom-synth",
        &["axiom-ami", "axiom-parser", "axiom-verify", "axiom-wasm"],
        &[],
    ),
    (
        "axiom-project",
        &["axiom-ami", "axiom-parser", "axiom-verify"],
        &[],
    ),
    (
        "axiom-application",
        &["axiom-parser", "axiom-synth", "axiom-verify", "axiom-wasm"],
        &[],
    ),
    ("axiom-prove", &["axiom-parser", "axiom-verify"], &[]),
    ("axiom-ts", &["axiom-prove"], &[]),
    (
        "axiom-cli",
        &[
            "axiom-application",
            "axiom-ami",
            "axiom-parser",
            "axiom-project",
            "axiom-synth",
            "axiom-ts",
            "axiom-verify",
            "axiom-wasm",
        ],
        &[],
    ),
];

/// Workspace crates named in `[*dependencies]` sections, split into (normal, dev).
fn workspace_deps(manifest: &str) -> (BTreeSet<String>, BTreeSet<String>) {
    let (mut normal, mut dev) = (BTreeSet::new(), BTreeSet::new());
    let mut section = String::new();
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            section = line.to_string();
            continue;
        }
        let Some(name) = line.split('=').next().map(str::trim) else {
            continue;
        };
        if !name.starts_with("axiom-") || !section.ends_with("dependencies]") {
            continue;
        }
        if section.ends_with("dev-dependencies]") {
            dev.insert(name.to_string());
        } else {
            normal.insert(name.to_string());
        }
    }
    (normal, dev)
}

#[test]
fn crate_dependencies_follow_the_boundary_table() {
    let crates_dir = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut seen = BTreeSet::new();
    for entry in std::fs::read_dir(crates_dir).unwrap() {
        let dir = entry.unwrap().path();
        let manifest = dir.join("Cargo.toml");
        let name = dir.file_name().unwrap().to_string_lossy().to_string();
        if !manifest.is_file() || !name.starts_with("axiom-") {
            continue;
        }
        let (_, allowed, allowed_dev) = ALLOWED
            .iter()
            .find(|(c, _, _)| *c == name)
            .unwrap_or_else(|| panic!("{name} is not in the boundary table in {}", file!()));
        let (normal, dev) = workspace_deps(&std::fs::read_to_string(&manifest).unwrap());
        for d in &normal {
            assert!(
                allowed.contains(&d.as_str()),
                "{name} must not depend on {d} (see {})",
                file!()
            );
        }
        for d in &dev {
            assert!(
                allowed.contains(&d.as_str()) || allowed_dev.contains(&d.as_str()),
                "{name} must not dev-depend on {d} (see {})",
                file!()
            );
        }
        seen.insert(name);
    }
    assert_eq!(
        seen.len(),
        ALLOWED.len(),
        "boundary table lists a crate that no longer exists"
    );
}
