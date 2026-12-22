use glide_ipc::keychain::{Request, Response, Vault, VaultKind};

use super::{SendForm, chosen_server, failure_notice, unlocked_servers};
use crate::app::App;
use crate::i18n::Key;

use glide_ipc::keychain::SyncState;

fn vault(id: &str, kind: VaultKind, unlocked: bool) -> Vault {
    Vault {
        id: id.into(),
        name: id.into(),
        kind,
        account: String::new(),
        server: String::new(),
        exists: true,
        unlocked,
        sync: SyncState::Local,
        count: 0,
    }
}

fn created_in(form: &SendForm, vaults: &[Vault]) -> String {
    let Request::CreateSend { draft } = form.request(vaults) else {
        panic!("a form that is not editing creates a send");
    };
    draft.vault
}

#[test]
fn a_new_send_goes_to_the_account_the_dropdown_shows_not_to_a_locked_one() {
    let vaults = [vault("a", VaultKind::Bitwarden, false), vault("b", VaultKind::Bitwarden, true)];
    let form = SendForm { vault: "a".into(), ..SendForm::default() };
    assert_eq!(created_in(&form, &vaults), "b");
}

#[test]
fn a_chosen_unlocked_account_is_kept_and_an_empty_choice_means_the_first_unlocked_one() {
    let vaults = [
        vault("local", VaultKind::Local, true),
        vault("a", VaultKind::Bitwarden, true),
        vault("b", VaultKind::Bitwarden, true),
    ];
    let chosen = SendForm { vault: "b".into(), ..SendForm::default() };
    assert_eq!(created_in(&chosen, &vaults), "b");
    assert_eq!(created_in(&SendForm::default(), &vaults), "a");
    let removed = SendForm { vault: "gone".into(), ..SendForm::default() };
    assert_eq!(created_in(&removed, &vaults), "a", "a vault that no longer exists is not a target");
}

#[test]
fn without_an_unlocked_server_there_is_no_target() {
    let vaults = [vault("local", VaultKind::Local, true), vault("a", VaultKind::Bitwarden, false)];
    assert_eq!(created_in(&SendForm { vault: "a".into(), ..SendForm::default() }, &vaults), "");
}

#[test]
fn editing_a_send_stays_on_the_account_that_owns_it() {
    let vaults = [vault("a", VaultKind::Bitwarden, false), vault("b", VaultKind::Bitwarden, true)];
    let form = SendForm { vault: "a".into(), editing: Some("send-1".into()), ..SendForm::default() };
    let Request::EditSend { draft, .. } = form.request(&vaults) else { panic!("an edit form edits") };
    assert_eq!(draft.vault, "a");
}

#[test]
fn the_target_is_what_the_dropdown_would_pick() {
    let vaults = [vault("a", VaultKind::Bitwarden, false), vault("b", VaultKind::Bitwarden, true)];
    let servers = unlocked_servers(&vaults);
    let shown = chosen_server(&servers, "a").map(|server| server.id.as_str());
    let form = SendForm { vault: "a".into(), ..SendForm::default() };
    assert_eq!(shown, Some(form.target(&vaults).as_str()));
}

#[test]
fn a_locked_reply_to_a_create_is_reported_and_not_swallowed() {
    let harness =
        glide_sdk::Harness::<App>::new(crate::APP_ID, glide_sdk::Look::default(), iced::Size::new(1100.0, 720.0));
    let app = harness.app();
    assert_eq!(failure_notice(app, &Ok(Response::Locked)).as_deref(), Some(app.t(Key::VaultIsLocked)));
    assert_eq!(failure_notice(app, &Ok(Response::Unsupported)).as_deref(), Some(app.t(Key::NeedsServer)));
    assert!(failure_notice(app, &Ok(Response::Error { message: "boom".into() })).is_some());
    assert!(failure_notice(app, &Err("no bus".into())).is_some());
    assert!(failure_notice(app, &Ok(Response::Done)).is_none());
}
