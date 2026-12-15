//! The notices of everything oyez ships that is not ours (decisions.md §2 About): every crate the
//! app and `oyez` are built from, and the app's font, each notice once with what it covers. The
//! bundle writes them to `Contents/Resources/licences.txt`, which About's `licences` opens.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use oyez_core::json::Json;

/// What the bundle is built from: the app and the command beside it.
pub const ROOTS: [&str; 2] = crate::bundle::PACKAGES;
/// The Macs a bundle runs on: a release is universal, built for each.
pub const PLATFORMS: [&str; 2] = crate::release::TARGETS;
/// Where the bundle keeps them, in its `Contents/Resources/`.
pub const FILE: &str = oyez_core::updates::LICENCES_FILE;

const APACHE: &str = include_str!("../licences/Apache-2.0.txt");
const MIT: &str = include_str!("../licences/MIT.txt");

/// A crate oyez is built from that is not ours.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    pub name: String,
    pub version: String,
    /// Its SPDX expression, as its manifest says it.
    pub licence: Option<String>,
    pub authors: Vec<String>,
    /// Its folder, where its licence files are.
    pub folder: PathBuf,
}

impl Package {
    fn said(&self) -> String {
        format!("{} {}", self.name, self.version)
    }
}

/// The crates `roots` are built from, from `cargo metadata`'s JSON: each one reached from them
/// through a normal dependency (not a build script's or a test's), the workspace's own left out,
/// in the order of their names.
pub fn shipped(metadata: &Json, roots: &[&str]) -> Result<Vec<Package>, String> {
    let text = |value: &Json, key: &str| value.get(key).and_then(Json::as_str).map(String::from);
    let packages = list(metadata.get("packages"), "packages")?;
    let members: BTreeSet<&str> =
        list(metadata.get("workspace_members"), "workspace_members")?.iter().filter_map(Json::as_str).collect();
    let resolve = metadata.get("resolve").ok_or("cargo metadata: no resolve")?;
    let nodes: BTreeMap<&str, &Json> = list(resolve.get("nodes"), "nodes")?
        .iter()
        .filter_map(|node| Some((node.get("id")?.as_str()?, node)))
        .collect();
    let by_id: BTreeMap<&str, &Json> =
        packages.iter().filter_map(|package| Some((package.get("id")?.as_str()?, package))).collect();
    let mut reached = BTreeSet::new();
    let mut next: Vec<&str> = by_id
        .iter()
        .filter(|(id, package)| members.contains(**id) && text(package, "name").is_some_and(|n| roots.contains(&&*n)))
        .map(|(id, _)| *id)
        .collect();
    if next.len() != roots.len() {
        return Err(format!("cargo metadata: {} not all in the workspace", roots.join(", ")));
    }
    while let Some(id) = next.pop() {
        if !reached.insert(id) {
            continue;
        }
        let deps = nodes.get(id).and_then(|node| node.get("deps")).and_then(Json::as_array).unwrap_or_default();
        for dep in deps {
            let kinds = dep.get("dep_kinds").and_then(Json::as_array).unwrap_or_default();
            let normal = kinds.iter().any(|kind| matches!(kind.get("kind"), Some(Json::Null) | None));
            if let (true, Some(pkg)) = (normal, dep.get("pkg").and_then(Json::as_str)) {
                next.push(pkg);
            }
        }
    }
    let mut shipped: Vec<Package> = reached
        .into_iter()
        .filter(|id| !members.contains(id))
        .filter_map(|id| by_id.get(id))
        .map(|package| {
            let manifest = text(package, "manifest_path").unwrap_or_default();
            Package {
                name: text(package, "name").unwrap_or_default(),
                version: text(package, "version").unwrap_or_default(),
                licence: text(package, "license"),
                authors: package
                    .get("authors")
                    .and_then(Json::as_array)
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|author| author.as_str().map(String::from))
                    .collect(),
                folder: Path::new(&manifest).parent().map(Path::to_path_buf).unwrap_or_default(),
            }
        })
        .collect();
    shipped.sort_by(|a, b| (&a.name, &a.version).cmp(&(&b.name, &b.version)));
    Ok(shipped)
}

/// An array of `cargo metadata`'s, or what it lacks.
fn list<'a>(value: Option<&'a Json>, what: &str) -> Result<&'a [Json], String> {
    value.and_then(Json::as_array).ok_or_else(|| format!("cargo metadata: no {what}"))
}

/// Whether a file in a crate's folder is one of its notices, by its name: `LICENSE-MIT`,
/// `LICENCE.txt`, `COPYING`, `NOTICE`, `COPYRIGHT`, `UNLICENSE`.
pub fn is_notice(name: &str) -> bool {
    let name = name.to_ascii_uppercase();
    ["LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT", "UNLICENSE"].iter().any(|start| name.starts_with(start))
}

/// The text a crate with no notice of its own is shipped under, from its SPDX expression: the
/// Apache License where it is one of the choices (it names no one, so it is whole as it is), else
/// MIT's, its authors as the holders. `None` when it is neither.
pub fn standard(package: &Package) -> Option<String> {
    let expression = package.licence.as_deref()?;
    let choices: Vec<&str> =
        expression.split(|c: char| c == '/' || c == '(' || c == ')' || c.is_whitespace()).collect();
    if choices.contains(&"Apache-2.0") {
        return Some(APACHE.to_string());
    }
    if choices.contains(&"MIT") {
        let holders = match package.authors.is_empty() {
            true => format!("the {} authors", package.name),
            false => package.authors.join(", "),
        };
        return Some(MIT.replace("{holders}", &holders));
    }
    None
}

/// One notice and what it covers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub covers: Vec<String>,
    pub text: String,
}

/// Each crate's notices, `files` giving those of its folder (their names and texts): one notice
/// for each text however many crates carry it (the same text spaced otherwise is the same), each
/// with the crates it covers, in the order of the first. A crate with no file of its own gets its
/// licence's standard text; one with neither is an error, so nothing ships without its notice.
pub fn notices(packages: &[Package], files: impl Fn(&Package) -> Vec<(String, String)>) -> Result<Vec<Notice>, String> {
    let mut notices: Vec<Notice> = Vec::new();
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    let mut missing = Vec::new();
    for package in packages {
        let mut texts: Vec<String> = files(package).into_iter().map(|(_, text)| text).collect();
        if texts.is_empty() {
            match standard(package) {
                Some(text) => texts.push(text),
                None => {
                    missing.push(format!("{} ({})", package.said(), package.licence.as_deref().unwrap_or("no licence")))
                }
            }
        }
        for text in texts {
            let key = text.split_whitespace().collect::<Vec<_>>().join(" ");
            match seen.get(&key) {
                Some(&at) => notices[at].covers.push(package.said()),
                None => {
                    seen.insert(key, notices.len());
                    notices.push(Notice { covers: vec![package.said()], text: text.trim_end().to_string() });
                }
            }
        }
    }
    match missing.is_empty() {
        true => Ok(notices),
        false => Err(format!("no notice to ship for {}", missing.join(", "))),
    }
}

/// The file, `fonts` first (each its name and notice), then the crates' notices: each between
/// two rules what it covers, one a line, then its text.
pub fn render(fonts: &[(&str, &str)], notices: &[Notice]) -> String {
    let rule = "-".repeat(80);
    let mut out =
        String::from("oyez is built with the open source software below: each notice under what it covers.\n");
    let fonts = fonts.iter().map(|(name, text)| Notice { covers: vec![name.to_string()], text: text.to_string() });
    for notice in fonts.chain(notices.iter().cloned()) {
        out.push_str(&format!("\n{rule}\n{}\n{rule}\n\n{}\n", notice.covers.join("\n"), notice.text.trim_end()));
    }
    out
}

/// The notices of what the bundle at `root`'s workspace ships, read from the crates' folders as
/// `cargo metadata` finds them, written to `to`.
pub fn write(root: &Path, to: &Path) -> Result<(), String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let mut metadata = Command::new(cargo);
    metadata.current_dir(root).args(["metadata", "--locked", "--format-version", "1"]);
    for platform in PLATFORMS {
        metadata.args(["--filter-platform", platform]);
    }
    let out = metadata.output().map_err(|e| format!("cargo metadata: {e}"))?;
    if !out.status.success() {
        return Err(format!("cargo metadata: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    let json = Json::parse(&String::from_utf8_lossy(&out.stdout)).map_err(|e| format!("cargo metadata: {e}"))?;
    let packages = shipped(&json, &ROOTS)?;
    let notices = notices(&packages, |package| read_notices(&package.folder))?;
    let font = root.join("crates/app/assets/fonts/OFL.txt");
    let font = std::fs::read_to_string(&font).map_err(|e| format!("{}: {e}", font.display()))?;
    let text = render(&[("JetBrains Mono", &font)], &notices);
    std::fs::write(to, text).map_err(|e| format!("{}: {e}", to.display()))
}

/// The notices in a crate's folder, by name.
fn read_notices(folder: &Path) -> Vec<(String, String)> {
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
    let mut found: Vec<(String, String)> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let bytes = is_notice(&name).then(|| std::fs::read(entry.path()).ok()).flatten()?;
            Some((name, String::from_utf8_lossy(&bytes).into_owned()))
        })
        .collect();
    found.sort();
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(name: &str, licence: Option<&str>, authors: &[&str]) -> Package {
        Package {
            name: name.into(),
            version: "1.0.0".into(),
            licence: licence.map(String::from),
            authors: authors.iter().map(|a| a.to_string()).collect(),
            folder: PathBuf::from(format!("/registry/{name}")),
        }
    }

    /// A dependency, by name, and its kinds: `None` is a normal dependency's `null`.
    type Dep<'a> = (&'a str, &'a [Option<&'a str>]);

    /// `cargo metadata`'s shape, what `shipped` reads of it: each package and its dependencies.
    fn metadata(members: &[&str], packages: &[(&str, &[Dep])]) -> Json {
        let id = |name: &str| format!("registry#{name}@1.0.0");
        Json::object([
            (
                "packages",
                Json::Array(
                    packages
                        .iter()
                        .map(|(name, _)| {
                            Json::object([
                                ("id", Json::str(id(name))),
                                ("name", Json::str(*name)),
                                ("version", Json::str("1.0.0")),
                                ("license", Json::str("MIT")),
                                ("authors", Json::strs(["A <a@example.com>"])),
                                ("manifest_path", Json::str(format!("/registry/{name}/Cargo.toml"))),
                            ])
                        })
                        .collect(),
                ),
            ),
            ("workspace_members", Json::Array(members.iter().map(|name| Json::str(id(name))).collect())),
            (
                "resolve",
                Json::object([(
                    "nodes",
                    Json::Array(
                        packages
                            .iter()
                            .map(|(name, deps)| {
                                let deps = deps.iter().map(|(dep, kinds)| {
                                    let kinds = kinds.iter().map(|kind| Json::object([("kind", Json::opt_str(*kind))]));
                                    Json::object([
                                        ("pkg", Json::str(id(dep))),
                                        ("dep_kinds", Json::Array(kinds.collect())),
                                    ])
                                });
                                Json::object([("id", Json::str(id(name))), ("deps", Json::Array(deps.collect()))])
                            })
                            .collect(),
                    ),
                )]),
            ),
        ])
    }

    #[test]
    fn what_ships_is_what_the_roots_reach_through_normal_dependencies_without_the_workspace() {
        let json = metadata(
            &["oyez-app", "oyez-cli", "oyez-core", "xtask"],
            &[
                ("oyez-app", &[("oyez-core", &[None]), ("gpui", &[None]), ("cc", &[Some("build")])]),
                ("oyez-cli", &[("oyez-core", &[None])]),
                ("oyez-core", &[("tempfile", &[Some("dev")])]),
                ("xtask", &[("serde", &[None])]),
                // Both a build script's and a normal dependency: it ships.
                ("gpui", &[("taffy", &[None]), ("bindgen", &[Some("build"), None])]),
                ("taffy", &[("gpui", &[None])]),
                ("bindgen", &[]),
                ("cc", &[]),
                ("tempfile", &[]),
                ("serde", &[]),
            ],
        );
        let shipped = shipped(&json, &ROOTS).unwrap();
        let names: Vec<&str> = shipped.iter().map(|package| package.name.as_str()).collect();
        assert_eq!(names, ["bindgen", "gpui", "taffy"]);
        assert_eq!(shipped[1].folder, Path::new("/registry/gpui"));
        assert_eq!(
            (shipped[1].licence.as_deref(), &shipped[1].authors[..]),
            (Some("MIT"), &["A <a@example.com>".to_string()][..])
        );
    }

    #[test]
    fn a_root_not_in_the_workspace_is_said() {
        let json = metadata(&["oyez-app"], &[("oyez-app", &[])]);
        assert!(shipped(&json, &ROOTS).unwrap_err().contains("oyez-cli"));
    }

    #[test]
    fn a_notice_is_known_by_its_file_s_name() {
        for name in [
            "LICENSE",
            "LICENSE-MIT",
            "LICENSE-APACHE.md",
            "licence.txt",
            "COPYING",
            "NOTICE",
            "COPYRIGHT",
            "UNLICENSE",
        ] {
            assert!(is_notice(name), "{name}");
        }
        for name in ["README.md", "Cargo.toml", "src", "build.rs"] {
            assert!(!is_notice(name), "{name}");
        }
    }

    #[test]
    fn a_crate_with_no_notice_ships_apache_s_where_it_may_else_mit_s_with_its_authors() {
        let apache = standard(&package("a", Some("MIT OR Apache-2.0"), &[])).unwrap();
        assert!(apache.contains("Apache License") && apache.contains("Version 2.0"));
        assert_eq!(standard(&package("b", Some("MIT/Apache-2.0"), &[])), Some(apache.clone()));
        assert_eq!(standard(&package("c", Some("Zlib OR Apache-2.0 OR MIT"), &[])), Some(apache));
        let mit = standard(&package("d", Some("MIT"), &["Ana <ana@example.com>", "Bo"])).unwrap();
        assert!(mit.starts_with("MIT License\n\nCopyright (c) Ana <ana@example.com>, Bo\n"));
        assert!(standard(&package("e", Some("MIT"), &[])).unwrap().contains("Copyright (c) the e authors\n"));
        assert_eq!(standard(&package("f", Some("MPL-2.0"), &[])), None);
        assert_eq!(standard(&package("g", None, &[])), None);
    }

    #[test]
    fn each_text_is_said_once_with_every_crate_it_covers() {
        let packages = [package("a", Some("MIT"), &[]), package("b", Some("MIT"), &[]), package("c", Some("MIT"), &[])];
        let files = |package: &Package| match package.name.as_str() {
            "a" => {
                vec![("LICENSE-APACHE".into(), "Apache\ntext\n".into()), ("LICENSE-MIT".into(), "MIT by A\n".into())]
            }
            // The same text, wrapped and spaced otherwise.
            "b" => vec![("LICENSE".into(), "Apache   text".into())],
            _ => vec![("COPYING".into(), "MIT by C".into())],
        };
        let notices = notices(&packages, files).unwrap();
        assert_eq!(
            notices,
            [
                Notice { covers: vec!["a 1.0.0".into(), "b 1.0.0".into()], text: "Apache\ntext".into() },
                Notice { covers: vec!["a 1.0.0".into()], text: "MIT by A".into() },
                Notice { covers: vec!["c 1.0.0".into()], text: "MIT by C".into() },
            ]
        );
    }

    #[test]
    fn a_crate_with_no_notice_and_no_standard_text_stops_the_bundle_naming_it() {
        let packages =
            [package("a", Some("MIT"), &[]), package("odd", Some("MPL-2.0"), &[]), package("none", None, &[])];
        let why = notices(&packages, |_| Vec::new()).unwrap_err();
        assert_eq!(why, "no notice to ship for odd 1.0.0 (MPL-2.0), none 1.0.0 (no licence)");
    }

    #[test]
    fn the_file_says_the_font_first_then_each_notice_under_what_it_covers() {
        let notices = [Notice { covers: vec!["a 1.0.0".into(), "b 2.0.0".into()], text: "Text\n".into() }];
        let rule = "-".repeat(80);
        assert_eq!(
            render(&[("JetBrains Mono", "OFL\n")], &notices),
            format!(
                "oyez is built with the open source software below: each notice under what it covers.\n\
                 \n{rule}\nJetBrains Mono\n{rule}\n\nOFL\n\
                 \n{rule}\na 1.0.0\nb 2.0.0\n{rule}\n\nText\n"
            )
        );
    }
}
