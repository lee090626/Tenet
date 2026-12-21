//! Facts the READMEs state are checked against their sources, so a README
//! cannot claim a version, crate, file or measurement the repository lacks.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

const READMES: &[&str] = &["README.md", "README.ko.md"];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root exists")
}

fn read(path: &str) -> String {
    fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("read {path}: {e}"))
}

/// Digits and commas starting at `s`, as a number (`34,662` -> 34662).
fn number_at(s: &str) -> Option<u64> {
    let digits: String = s
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == ',')
        .filter(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

#[test]
fn readme_version_is_latest_changelog_release() {
    let changelog = read("CHANGELOG.md");
    let latest = changelog
        .lines()
        .find_map(|l| l.strip_prefix("## "))
        .and_then(|l| l.split_whitespace().next())
        .expect("CHANGELOG.md has a `## <version>` heading");
    for readme in READMES {
        let text = read(readme);
        assert!(
            text.contains(&format!("({latest})")),
            "{readme}: status line must name the latest release ({latest}) from CHANGELOG.md"
        );
    }
}

#[test]
fn readme_links_point_to_tracked_files() {
    // A git-ignored file exists only locally, so a link to it is broken on GitHub.
    let out = std::process::Command::new("git")
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ])
        .current_dir(root())
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git ls-files failed");
    let tracked: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .split('\0')
        .filter(|f| !f.is_empty())
        .map(str::to_owned)
        .collect();
    for readme in READMES {
        let text = read(readme);
        let mut rest = text.as_str();
        while let Some(i) = rest.find("](") {
            rest = &rest[i + 2..];
            let target = &rest[..rest.find(')').expect("link is closed")];
            let path = target.split('#').next().unwrap_or_default();
            if path.is_empty() || path.contains("://") {
                continue;
            }
            let path = path.trim_end_matches('/');
            let dir = format!("{path}/");
            assert!(
                tracked.iter().any(|f| f == path || f.starts_with(&dir)),
                "{readme}: link target `{target}` is not a tracked file; fix the link or commit the file"
            );
        }
    }
}

#[test]
fn readme_crate_list_matches_crates_dir() {
    let on_disk: BTreeSet<String> = fs::read_dir(root().join("crates"))
        .expect("crates/ exists")
        .filter_map(Result::ok)
        .filter(|e| e.path().join("Cargo.toml").exists())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    for readme in READMES {
        let listed: BTreeSet<String> = read(readme)
            .lines()
            .filter_map(|l| l.trim_start().strip_prefix("axiom-"))
            .filter_map(|l| l.split_once('/').map(|(name, _)| name))
            .filter(|name| name.chars().all(|c| c.is_ascii_lowercase() || c == '-'))
            .map(|name| format!("axiom-{name}"))
            .collect();
        assert_eq!(
            listed, on_disk,
            "{readme}: the Repository block must list exactly the crates in crates/"
        );
    }
}

#[test]
fn readme_case_count_matches_benchmark() {
    // The benchmark write-up states each round's hidden case count as `숨은 테스트 N개`.
    let bench = read("benchmarks/agent-eval/README.md");
    let total: u64 = bench
        .split("숨은 테스트 ")
        .skip(1)
        .filter_map(number_at)
        .sum();
    assert!(
        total > 0,
        "benchmarks/agent-eval/README.md states no case counts"
    );
    let markers = [
        ("README.md", "Scored against "),
        ("README.ko.md", "케이스 "),
    ];
    for (readme, marker) in markers {
        let text = read(readme);
        let stated = text
            .split(marker)
            .skip(1)
            .find_map(number_at)
            .unwrap_or_else(|| panic!("{readme}: no case count after `{marker}`"));
        assert_eq!(
            stated, total,
            "{readme}: case count must equal the sum in benchmarks/agent-eval/README.md"
        );
    }
}
