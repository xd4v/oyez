//! The order of a vault's boards in the sidebar, this Mac's (decisions.md §6 Sidebar): a board
//! dragged among the others keeps its place, its ⌘ key with it. Saved in
//! `.oyez/boards-order.json`, so a teammate's sidebar is theirs and a clone starts alphabetical.

use std::io;
use std::path::Path;

use crate::json::Json;
use crate::state::{self, STATE_DIR, StateFileError};
use crate::task::is_slug;

/// The version this oyez writes, and the newest it reads.
pub const SCHEMA: i64 = 1;

const FILE: &str = "boards-order.json";

/// The boards' names, in order.
pub fn to_json(order: &[String]) -> Json {
    let boards = order.iter().map(Json::str).collect();
    Json::object([("schema", Json::Int(SCHEMA)), ("boards", Json::Array(boards))])
}

/// The names read back; one this version cannot read (not a board's name) is skipped.
pub fn from_json(json: &Json) -> Result<Vec<String>, StateFileError> {
    let schema = json
        .get("schema")
        .and_then(Json::as_i64)
        .ok_or_else(|| StateFileError::Invalid(say!("not an order of boards: no schema version")))?;
    if schema > SCHEMA {
        return Err(StateFileError::Newer(schema));
    }
    let boards = json.get("boards").and_then(Json::as_array).unwrap_or_default();
    Ok(boards.iter().filter_map(Json::as_str).filter(|name| is_slug(name)).map(String::from).collect())
}

/// This Mac's order of the vault's boards; none when no board was ever dragged.
pub fn load(vault: &Path) -> Result<Vec<String>, StateFileError> {
    let text = match std::fs::read_to_string(vault.join(STATE_DIR).join(FILE)) {
        Ok(text) => text,
        Err(e) if matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory) => return Ok(Vec::new()),
        Err(e) => return Err(StateFileError::Io(e)),
    };
    from_json(&Json::parse(&text).map_err(StateFileError::Json)?)
}

/// Keeps `order`, atomically; never over one a newer oyez wrote.
pub fn save(vault: &Path, order: &[String]) -> Result<(), StateFileError> {
    state::fresh_if_garbled(load(vault))?;
    write(vault, order)
}

/// Board `from` renamed `to`: it keeps its place.
pub fn rename_board(vault: &Path, from: &str, to: &str) -> Result<(), StateFileError> {
    rewrite(vault, |order| order.iter_mut().filter(|name| *name == from).for_each(|name| *name = to.to_string()))
}

/// Board `board` deleted: it leaves the order, so a new board of its name comes last.
pub fn forget_board(vault: &Path, board: &str) -> Result<(), StateFileError> {
    rewrite(vault, |order| order.retain(|name| name != board))
}

/// The order as `edit` leaves it, written only if it changed.
fn rewrite(vault: &Path, edit: impl FnOnce(&mut Vec<String>)) -> Result<(), StateFileError> {
    let mut order = state::fresh_if_garbled(load(vault))?;
    let before = order.clone();
    edit(&mut order);
    match order == before {
        true => Ok(()),
        false => write(vault, &order),
    }
}

fn write(vault: &Path, order: &[String]) -> Result<(), StateFileError> {
    let path = state::prepare(vault, Path::new(FILE)).map_err(StateFileError::Io)?;
    crate::fs::write_atomic(&path, format!("{}\n", to_json(order)).as_bytes()).map_err(StateFileError::Io)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Result<Vec<String>, StateFileError> {
        from_json(&Json::parse(text).unwrap())
    }

    #[test]
    fn an_order_round_trips() {
        let order = vec!["web".to_string(), "core".to_string()];
        let text = to_json(&order).to_string();
        assert_eq!(text, r#"{"schema":1,"boards":["web","core"]}"#);
        assert_eq!(read(&text).unwrap(), order);
    }

    #[test]
    fn what_names_no_board_is_skipped_and_a_newer_file_refused() {
        assert_eq!(read(r#"{"schema":1,"boards":["web",7,"../x","Core","core"]}"#).unwrap(), ["web", "core"]);
        assert!(matches!(read(r#"{"schema":2,"boards":[]}"#), Err(StateFileError::Newer(2))));
        assert!(matches!(read(r#"{"boards":[]}"#), Err(StateFileError::Invalid(_))));
    }
}
