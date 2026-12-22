use glide_ipc::keychain::{SyncState, VaultKind};
use glide_sdk::widget::Tone;

use super::{Event, remove_dialog};
use crate::app::{App, Message};
use crate::i18n::{Key, plural};

use glide_ipc::keychain::Vault;

use crate::app::Snapshot;

fn vault(id: &str, kind: VaultKind, sync: SyncState) -> Vault {
    Vault {
        id: id.into(),
        name: format!("Name of {id}"),
        kind,
        account: "me@example.com".into(),
        server: String::new(),
        exists: true,
        unlocked: true,
        sync,
        count: 3,
    }
}

fn harness(vaults: Vec<Vault>) -> glide_sdk::Harness<App> {
    let mut harness =
        glide_sdk::Harness::<App>::new(crate::APP_ID, glide_sdk::Look::default(), iced::Size::new(1100.0, 720.0));
    harness.message(Message::Loaded(Ok(Snapshot { vaults, ..Snapshot::default() })));
    harness
}

#[test]
fn removing_an_account_asks_first_and_the_request_waits_for_the_danger_choice() {
    let harness = harness(vec![vault("bw-1", VaultKind::Bitwarden, SyncState::Synced { at: 0 })]);
    let dialog = remove_dialog(harness.app(), "bw-1").expect("a Bitwarden account asks before it goes");
    let danger = dialog.choices.first().expect("a danger choice");
    assert_eq!(danger.tone, Tone::Danger);
    assert!(matches!(
        &danger.message,
        Some(Message::Settings(Event::ConfirmRemove(vault))) if vault == "bw-1"
    ));
    assert!(dialog.choices.get(1).is_some_and(|cancel| cancel.message.is_none()));
    assert!(dialog.title.contains("Name of bw-1"));
}

#[test]
fn the_remove_menu_item_opens_the_dialog_and_does_not_remove_by_itself() {
    let mut harness = harness(vec![vault("bw-1", VaultKind::Bitwarden, SyncState::Synced { at: 0 })]);
    assert!(!harness.shell().has_dialog());
    harness.message(Message::Settings(Event::Remove("bw-1".into())));
    assert!(harness.shell().has_dialog());
}

#[test]
fn changes_still_queued_offline_are_named_in_the_warning() {
    let harness = harness(vec![vault("bw-1", VaultKind::Bitwarden, SyncState::Offline { pending: 3 })]);
    let app = harness.app();
    let dialog = remove_dialog(app, "bw-1").expect("dialog");
    let queued = plural(app.lang, 3, [Key::QueuedOne, Key::QueuedFew, Key::QueuedMany]);
    assert!(dialog.body.contains(&queued), "{} should mention {queued}", dialog.body);
}

#[test]
fn an_account_with_nothing_queued_does_not_claim_to_lose_changes() {
    let harness = harness(vec![
        vault("bw-1", VaultKind::Bitwarden, SyncState::Offline { pending: 0 }),
        vault("bw-2", VaultKind::Bitwarden, SyncState::Synced { at: 0 }),
    ]);
    let app = harness.app();
    for id in ["bw-1", "bw-2"] {
        let dialog = remove_dialog(app, id).expect("dialog");
        assert_eq!(dialog.body, app.t(Key::RemoveVaultBody));
    }
}

#[test]
fn a_keepass_file_is_dropped_from_the_list_without_asking_because_the_file_stays() {
    let mut harness = harness(vec![vault("keepass-1", VaultKind::KeePass, SyncState::Local)]);
    assert!(remove_dialog(harness.app(), "keepass-1").is_none());
    harness.message(Message::Settings(Event::Remove("keepass-1".into())));
    assert!(!harness.shell().has_dialog());
}
