//! Everything in oyez that is not UI: boards, tasks, frontmatter, git, logs and the socket
//! protocol. `cli`, `mcp` and `app` are thin layers over this crate.

/// A message a person or an agent reads (decisions.md §16 "Messages"): `format!`, marked so
/// `docs/messages.md` lists it, and a test holds the two together. Defined before the modules, so
/// each says it as `say!`; the other crates, as `oyez_core::say!`.
#[macro_export]
macro_rules! say {
    ($($words:tt)+) => {
        ::std::format!($($words)+)
    };
}

pub mod actions;
pub mod agents;
pub mod autocommit;
pub mod avatars;
pub mod banner;
pub mod base64;
pub mod blocks;
pub mod board;
pub mod board_view;
pub mod boards_order;
pub mod burst;
pub mod callers;
pub mod changes;
pub mod checks;
pub mod code_state;
pub mod connect;
pub mod crashes;
pub mod date;
pub mod delete;
pub mod diff;
pub mod drafts;
pub mod earlier;
pub mod first_task;
pub mod fs;
pub mod fuzzy;
pub mod git;
pub mod goto;
pub mod highlight;
pub mod histories;
pub mod history;
pub mod hook_run;
pub mod hook_trust;
pub mod hooks;
pub mod ink;
pub mod install;
pub mod json;
pub mod kept;
pub mod lighten;
pub mod limits;
pub mod live;
pub mod looked;
pub mod machine;
pub mod markdown;
pub mod merge;
pub mod moving;
pub mod news;
pub mod notify;
pub mod ops;
pub mod output;
pub mod pane_handles;
pub mod pasted;
pub mod paths;
pub mod process;
pub mod protocol;
pub mod quote;
pub mod renamed;
pub mod repos_file;
pub mod results;
pub mod review;
pub mod runs;
pub mod samples;
pub mod search;
pub mod selection;
pub mod settings;
pub mod setup;
pub mod socket;
pub mod space;
pub mod space_file;
pub mod state;
pub mod sync;
pub mod task;
pub mod task_folder;
pub mod task_names;
pub mod template;
pub mod timeline;
pub mod updates;
pub mod vault;
#[cfg(feature = "watch")]
pub mod watch;
pub mod welcome;
pub mod windows;
pub mod words;
pub mod you;

mod text;
mod yaml;

pub use yaml::ParseError;
