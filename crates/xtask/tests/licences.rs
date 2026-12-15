//! The licences file made from the real workspace, the crates in it checked against what `cargo
//! tree` says the app and `oyez` are built from: nothing ships without its notice.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use xtask::licences::{self, PLATFORMS, ROOTS};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).unwrap().to_path_buf()
}

/// Each crate `cargo tree` finds under the roots for a Mac, as `name version`, the workspace's
/// own (a path, not a registry or a git source) left out.
fn built_from() -> BTreeSet<String> {
    let mut tree = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()));
    tree.current_dir(root()).args(["tree", "--locked", "-e", "normal", "--prefix", "none", "-f", "{p}"]);
    for name in ROOTS {
        tree.args(["-p", name]);
    }
    for platform in PLATFORMS {
        tree.args(["--target", platform]);
    }
    let out = tree.output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|line| line.trim_end_matches(" (*)"))
        .filter(|line| !line.is_empty() && !line.contains(" (/"))
        .map(|line| {
            let mut words = line.split_whitespace();
            let (name, version) = (words.next().unwrap(), words.next().unwrap());
            format!("{name} {}", version.trim_start_matches('v'))
        })
        .collect()
}

#[test]
fn every_crate_the_app_is_built_from_is_covered_by_a_notice_and_the_font_too() {
    let file = std::env::temp_dir().join(format!("oyez-xtask-licences-{}.txt", std::process::id()));
    licences::write(&root(), &file).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    let _ = std::fs::remove_file(&file);
    let rule = "-".repeat(80);
    // What a notice covers is between two rules, one a line.
    let mut covered: BTreeSet<&str> = BTreeSet::new();
    let mut heading = false;
    for line in text.lines() {
        match line == rule {
            true => heading = !heading,
            false if heading => _ = covered.insert(line),
            false => {}
        }
    }
    assert!(covered.contains("JetBrains Mono"));
    let crates = built_from();
    assert!(crates.len() > 100, "{} crates: cargo tree read wrongly", crates.len());
    let missing: Vec<&String> = crates.iter().filter(|name| !covered.contains(name.as_str())).collect();
    assert!(missing.is_empty(), "no notice for {missing:?}");
    assert!(!covered.iter().any(|name| name.starts_with("oyez-") || name.starts_with("xtask ")), "ours are not listed");
}
