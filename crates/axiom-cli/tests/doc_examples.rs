//! The docs are checked like code: every Axiom example in `docs/writing-specs.md`
//! passes `axiom check`, and every repository path a tracked Markdown file names
//! exists.
//!
//! An example that is only part of a file is marked on the line before its
//! fence: `<!-- fragment -->` skips it, `<!-- continues -->` checks it appended
//! to the example before it.

mod support;
use std::path::{Path, PathBuf};
use std::process::Command;
use support::{axiom, temp_project};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Untagged code blocks of `markdown` as (line of the fence, source), with
/// `<!-- continues -->` blocks already appended to the block before them.
fn axiom_examples(markdown: &str) -> Vec<(usize, String)> {
    let lines: Vec<&str> = markdown.lines().collect();
    let mut examples: Vec<(usize, String)> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let fence = lines[i].trim_start();
        if !fence.starts_with("```") {
            i += 1;
            continue;
        }
        let indent = lines[i].len() - fence.len();
        let start = i;
        i += 1;
        let mut body = String::new();
        while !lines[i].trim_start().starts_with("```") {
            body.push_str(lines[i].get(indent..).unwrap_or("").trim_end());
            body.push('\n');
            i += 1;
        }
        i += 1;
        if fence != "```" {
            continue; // tagged as text, bash, js, ...
        }
        let marker = start.checked_sub(1).map(|p| lines[p].trim()).unwrap_or("");
        match marker {
            "<!-- fragment -->" => {}
            "<!-- continues -->" => {
                let last = examples
                    .last_mut()
                    .unwrap_or_else(|| panic!("line {}: nothing to continue", start + 1));
                last.1.push('\n');
                last.1.push_str(&body);
            }
            _ => examples.push((start + 1, body)),
        }
    }
    examples
}

#[test]
fn writing_specs_examples_pass_axiom_check() {
    let doc = repo().join("docs/writing-specs.md");
    let examples = axiom_examples(&std::fs::read_to_string(&doc).unwrap());
    assert!(
        examples.len() >= 10,
        "found only {} examples",
        examples.len()
    );
    let mut failures = Vec::new();
    for (line, source) in &examples {
        let dir = temp_project(
            &format!("doc-example-{line}"),
            &[
                ("synthetix.toml", "[project]\nentry = \"main.ax\"\n"),
                ("main.ax", source),
            ],
        );
        let (ok, out) = axiom(&dir, &["check"]);
        let _ = std::fs::remove_dir_all(&dir);
        if !ok {
            failures.push(format!("docs/writing-specs.md:{line}: {}", out.trim()));
        }
    }
    assert!(
        failures.is_empty(),
        "these examples fail `axiom check`; fix the example, or mark a partial one \
         `<!-- fragment -->` / `<!-- continues -->` on the line before its fence:\n{}",
        failures.join("\n")
    );
}

/// Repository paths like `docs/x.md` or `crates/y/src/z.rs` named in `text`.
fn named_paths(text: &str) -> Vec<String> {
    const ROOTS: &[&str] = &[
        "docs/",
        "crates/",
        "examples/",
        "scripts/",
        "editors/",
        "proofs/",
        "tests/",
        "benchmarks/",
        "npm/",
        ".github/",
    ];
    let path_char = |c: char| c.is_ascii_alphanumeric() || "_./-".contains(c);
    let mut found = Vec::new();
    for (at, _) in text.char_indices() {
        let before = text[..at].chars().next_back();
        if before.is_some_and(path_char) || !ROOTS.iter().any(|r| text[at..].starts_with(r)) {
            continue;
        }
        let path: String = text[at..].chars().take_while(|&c| path_char(c)).collect();
        let next = text[at + path.len()..].chars().next();
        if next.is_some_and(|c| "*<{".contains(c)) {
            continue; // a pattern or placeholder, not a path
        }
        found.push(path.trim_end_matches(['.', '-']).to_string());
    }
    found
}

#[test]
fn paths_named_in_docs_exist() {
    let root = repo();
    let listed = Command::new("git")
        .args(["ls-files", "*.md"])
        .current_dir(&root)
        .output()
        .expect("git ls-files");
    let mut missing = Vec::new();
    for file in String::from_utf8(listed.stdout).unwrap().lines() {
        if file.ends_with("CHANGELOG.md") {
            continue; // records history, including paths that are gone
        }
        let text = std::fs::read_to_string(root.join(file)).unwrap();
        for path in named_paths(&text) {
            if !root.join(&path).exists() {
                missing.push(format!("{file} names {path}"));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "docs name paths that do not exist:\n{}",
        missing.join("\n")
    );
}

#[test]
fn named_paths_reads_paths_and_skips_patterns() {
    assert_eq!(
        named_paths("see `docs/setup.md`, then crates/axiom-cli/src/web.rs."),
        ["docs/setup.md", "crates/axiom-cli/src/web.rs"]
    );
    assert!(named_paths("examples/*/synthetix.toml and examples/<name>").is_empty());
    assert!(named_paths("mydocs/x.md").is_empty());
}
