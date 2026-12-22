use glide_ipc::keychain::{Code, Detail, Hidden, ItemRef, LOCAL, Response};

use super::clipboard::ACCESS_DENIED;
use super::{App, Copied, Message, Placement, item_argument, placement, seconds_until, with_scheme};

#[test]
fn the_item_argument_names_a_vault_and_an_id() {
    let args = |list: &[&str]| list.iter().map(ToString::to_string).collect::<Vec<_>>().into_iter();
    assert_eq!(item_argument(args(&["--item", "bw-1/5f3c"])), Some(ItemRef::new("bw-1", "5f3c")));
    assert_eq!(item_argument(args(&["--item=local/a"])), Some(ItemRef::new("local", "a")));
    assert_eq!(item_argument(args(&["--item", "nothing"])), None);
    assert_eq!(item_argument(args(&["--item"])), None);
    assert_eq!(item_argument(args(&[])), None);
}

#[test]
fn delete_forever_purges_the_item_the_dialog_named_even_after_the_selection_moved() {
    use glide_sdk::app::Event;
    use glide_sdk::overlay::Answer;

    let mut harness =
        glide_sdk::Harness::<App>::new(crate::APP_ID, glide_sdk::Look::default(), iced::Size::new(1100.0, 720.0));
    let named = ItemRef::new(LOCAL, "named");
    let other = ItemRef::new(LOCAL, "other");
    let detail: Detail = serde_json::from_value(serde_json::json!({
        "summary": {
            "item": { "vault": LOCAL, "id": "named" }, "kind": "login", "name": "Named", "username": "",
            "folder": "", "sites": [], "apps": [], "has_password": false, "has_totp": false,
            "has_passkey": false, "favorite": false, "created": 0, "modified": 0, "deleted": true,
            "strength": 0, "reused": 0
        },
        "notes": "", "sites": [], "apps": [], "fields": [], "passkeys": [], "history": 0, "card": null,
        "password_length": 0
    }))
    .unwrap();

    harness.message(Message::Select(named.clone()));
    harness.message(Message::Detail(named, Ok(Response::Item { detail: Box::new(detail) })));
    harness.message(Message::AskPurge);
    assert!(harness.shell().has_dialog());

    harness.message(Message::Select(other.clone()));
    harness.send(Event::Dialog(Answer::Chose(0)));
    assert!(!harness.shell().has_dialog());
    assert_eq!(harness.app().selected, Some(other), "the purge was for the named item, so the moved selection stays");
}

fn harness() -> glide_sdk::Harness<App> {
    glide_sdk::Harness::<App>::new(crate::APP_ID, glide_sdk::Look::default(), iced::Size::new(1100.0, 720.0))
}

fn with_code(seconds_left: u32) -> (glide_sdk::Harness<App>, ItemRef) {
    let mut harness = harness();
    let item = ItemRef::new(LOCAL, "mail");
    harness.message(Message::Select(item.clone()));
    let code = Code { code: "123456".into(), seconds_left, period: 30 };
    harness.message(Message::CodeLoaded(item.clone(), Ok(Response::Code { code })));
    (harness, item)
}

#[test]
fn the_countdown_is_the_wall_clock_so_a_suspend_cannot_leave_it_behind() {
    assert_eq!(seconds_until(1_000 + 20, 1_000, 30), 20);
    assert_eq!(seconds_until(1_000 + 20, 1_000 + 19, 30), 1);
    assert_eq!(seconds_until(1_000 + 20, 1_000 + 20, 30), 0);
    assert_eq!(seconds_until(1_000 + 20, 1_000 + 600, 30), 0, "ten minutes asleep expire the code");
    assert_eq!(seconds_until(1_000 + 20, 400, 30), 30, "a clock set back never shows more than a period");
}

#[test]
fn ticks_follow_the_clock_not_their_own_count() {
    let (mut harness, _) = with_code(25);
    for _ in 0..5 {
        harness.message(Message::Tick);
    }
    let left = harness.app().code.as_ref().map(|code| code.seconds_left).expect("a code");
    assert!(left >= 24, "five ticks inside one second took {} seconds off", 25 - left);
}

#[test]
fn an_expired_code_is_fetched_again_instead_of_being_copied() {
    let (mut harness, _) = with_code(0);
    harness.message(Message::Copy(Copied::Code));
    assert!(harness.app().copied.is_none(), "the stale code must not reach the clipboard");

    let (mut harness, _) = with_code(25);
    harness.message(Message::Copy(Copied::Code));
    assert_eq!(harness.app().copied.as_ref().map(Hidden::expose), Some("123456"));
}

#[test]
fn the_fresh_code_that_replaces_an_expired_one_is_what_gets_copied() {
    let (mut harness, item) = with_code(0);
    let fresh = Code { code: "654321".into(), seconds_left: 25, period: 30 };
    harness.message(Message::CodeForCopy(item, Ok(Response::Code { code: fresh })));
    assert_eq!(harness.app().copied.as_ref().map(Hidden::expose), Some("654321"));
    assert_eq!(harness.app().code.as_ref().map(|code| code.code.as_str()), Some("654321"));
    assert!(harness.app().code_left() > 0);
}

#[test]
fn a_missing_shell_falls_back_to_the_clipboard_and_keeps_the_secret_to_clear_it_later() {
    let mut harness = harness();
    let secret = Hidden::new("hunter2".to_string());
    harness.message(Message::CopyText(Copied::Password, Ok(Response::Secret { secret })));
    let token = harness.app().clipboard;

    harness.message(Message::ShellCopied(token, Placement::Absent));
    assert_eq!(harness.app().copied.as_ref().map(Hidden::expose), Some("hunter2"));

    harness.message(Message::ShellCopied(token + 1, Placement::Refused));
    assert!(harness.app().copied.is_some(), "an answer for an older copy is ignored");

    harness.message(Message::ShellCopied(token, Placement::Refused));
    assert!(harness.app().copied.is_none(), "an explicit refusal drops the secret");
}

#[test]
fn only_an_explicit_access_denied_counts_as_a_refusal() {
    assert_eq!(placement(&Ok(())), Placement::Placed);
    let denied: zbus::Error = zbus::fdo::Error::AccessDenied("not focused".into()).into();
    assert_eq!(placement(&Err(denied)), Placement::Refused);
    let missing: zbus::Error = zbus::fdo::Error::ServiceUnknown("org.glide.Shell".into()).into();
    assert_eq!(placement(&Err(missing)), Placement::Absent);
    assert_eq!(placement(&Err(zbus::Error::Failure("no session bus".into()))), Placement::Absent);
}

#[test]
fn an_access_denied_reply_from_the_bus_counts_as_a_refusal() {
    let call = zbus::Message::method_call("/org/glide/Shell1", "CopySecret").unwrap().build(&()).unwrap();
    let reply = zbus::Message::error(&call.header(), ACCESS_DENIED).unwrap().build(&()).unwrap();
    let name = zbus::names::OwnedErrorName::try_from(ACCESS_DENIED).unwrap();
    assert_eq!(placement(&Err(zbus::Error::MethodError(name, None, reply))), Placement::Refused);
    let other = zbus::names::OwnedErrorName::try_from("org.freedesktop.DBus.Error.ServiceUnknown").unwrap();
    let reply =
        zbus::Message::error(&call.header(), "org.freedesktop.DBus.Error.ServiceUnknown").unwrap().build(&()).unwrap();
    assert_eq!(placement(&Err(zbus::Error::MethodError(other, None, reply))), Placement::Absent);
}

#[test]
fn revealing_a_password_in_one_form_leaves_every_other_form_masked() {
    use crate::{sends, settings, transfer, wizard};

    let mut harness = harness();
    harness.message(Message::Settings(settings::Event::ChangePassword("bw".into())));
    harness.message(Message::OpenWizard);
    harness.message(Message::Wizard(wizard::Event::TogglePassword));
    assert!(harness.app().wizard.as_ref().is_some_and(|wizard| wizard.shown));
    assert!(
        harness.app().password_change.as_ref().is_some_and(|change| !change.shown),
        "the wizard's eye must not reveal the vault password form"
    );

    harness.message(Message::Wizard(wizard::Event::Close));
    harness.message(Message::OpenWizard);
    assert!(harness.app().wizard.as_ref().is_some_and(|wizard| !wizard.shown), "a new wizard starts masked");

    harness.message(Message::CreateVault(wizard::CreateEvent::Open));
    harness.message(Message::CreateVault(wizard::CreateEvent::Reveal));
    harness.message(Message::CreateVault(wizard::CreateEvent::Close));
    harness.message(Message::CreateVault(wizard::CreateEvent::Open));
    assert!(harness.app().create.as_ref().is_some_and(|form| !form.shown));

    harness.message(Message::Transfer(transfer::Event::Export));
    harness.message(Message::Transfer(transfer::Event::ToggleSecrets));
    assert!(matches!(harness.app().transfer, Some(crate::transfer::Transfer::Export { shown: true, .. })));
    harness.message(Message::Transfer(transfer::Event::Close));
    harness.message(Message::Transfer(transfer::Event::Export));
    assert!(matches!(harness.app().transfer, Some(crate::transfer::Transfer::Export { shown: false, .. })));
    assert!(harness.app().create.as_ref().is_some_and(|form| !form.shown));

    harness.message(Message::Sends(sends::Event::Reveal));
    assert!(harness.app().send.shown);
    harness.message(Message::Sends(sends::Event::New));
    assert!(!harness.app().send.shown);
}

#[test]
fn sites_get_a_scheme_when_they_lack_one() {
    assert_eq!(with_scheme("github.com"), "https://github.com");
    assert_eq!(with_scheme("http://192.168.1.1"), "http://192.168.1.1");
}
