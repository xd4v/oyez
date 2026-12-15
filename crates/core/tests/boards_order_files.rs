//! This Mac's order of the boards, saved under a vault's `.oyez/` and read with the vault.

mod common;

use std::fs;

use common::TempDir;
use oyez_core::boards_order;
use oyez_core::state::StateFileError;
use oyez_core::vault::Vault;

fn order(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

fn vault_with(boards: &[&str]) -> TempDir {
    let vault = TempDir::new();
    for board in boards {
        vault.file(&format!("boards/{board}/board.yml"), "columns: [todo, done]\n");
    }
    vault
}

fn shown(vault: &TempDir) -> Vec<String> {
    Vault::load(&vault.0).unwrap().board_order()
}

#[test]
fn an_order_saved_is_how_the_vault_reads_its_boards() {
    let vault = vault_with(&["a", "b", "c"]);
    assert_eq!(boards_order::load(&vault.0).unwrap(), Vec::<String>::new(), "nothing saved yet");
    assert_eq!(shown(&vault), ["a", "b", "c"]);
    boards_order::save(&vault.0, &order(&["c", "a"])).unwrap();
    assert_eq!(fs::read_to_string(vault.0.join(".oyez/.gitignore")).unwrap(), "*\n", "never in git");
    assert_eq!(boards_order::load(&vault.0).unwrap(), ["c", "a"]);
    assert_eq!(shown(&vault), ["c", "a", "b"]);
}

#[test]
fn an_order_that_cannot_be_read_leaves_the_boards_alphabetical_and_a_newer_one_is_kept() {
    let vault = vault_with(&["a", "b"]);
    vault.file(".oyez/boards-order.json", "{\"schema\":");
    assert_eq!(shown(&vault), ["a", "b"], "garbled: as none, never an error");
    boards_order::save(&vault.0, &order(&["b", "a"])).unwrap();
    assert_eq!(shown(&vault), ["b", "a"], "and the next drag starts it fresh");

    let newer = r#"{"schema":9,"boards":["a"]}"#;
    vault.file(".oyez/boards-order.json", newer);
    assert_eq!(shown(&vault), ["a", "b"]);
    assert!(matches!(boards_order::save(&vault.0, &order(&["b", "a"])), Err(StateFileError::Newer(9))));
    assert_eq!(fs::read_to_string(vault.0.join(".oyez/boards-order.json")).unwrap(), newer, "never written over");
}

#[test]
fn a_board_renamed_keeps_its_place_on_disk_and_one_deleted_leaves_it() {
    let vault = TempDir::new();
    boards_order::rename_board(&vault.0, "a", "z").unwrap();
    assert!(!vault.0.join(".oyez").exists(), "nothing ordered: nothing written");
    boards_order::save(&vault.0, &order(&["c", "a", "b"])).unwrap();
    boards_order::rename_board(&vault.0, "a", "z").unwrap();
    assert_eq!(boards_order::load(&vault.0).unwrap(), ["c", "z", "b"]);
    boards_order::forget_board(&vault.0, "c").unwrap();
    assert_eq!(boards_order::load(&vault.0).unwrap(), ["z", "b"]);
}

#[test]
fn the_order_is_read_however_the_boards_read_ends() {
    // No `boards/` yet: the read ends early, as one cut short does, and still has the order.
    let vault = TempDir::new();
    boards_order::save(&vault.0, &order(&["b", "a"])).unwrap();
    assert_eq!(Vault::load(&vault.0).unwrap().order(), ["b", "a"]);
}
