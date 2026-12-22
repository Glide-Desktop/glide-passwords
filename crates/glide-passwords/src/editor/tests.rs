use glide_ipc::keychain::{Detail, Hidden, ItemKind, ItemRef};

use super::Editor;
use super::view::{totp_shown, totp_typed};
use crate::app::{App, Message};

use glide_ipc::keychain::{Field, LOCAL, Summary};
use glide_sdk::{Harness, Look};

fn detail(fields: Vec<Field>) -> Detail {
    Detail {
        summary: Summary {
            item: ItemRef::new(LOCAL, "bank"),
            kind: ItemKind::Login,
            name: "Bank".into(),
            username: String::new(),
            folder: String::new(),
            sites: Vec::new(),
            apps: Vec::new(),
            has_password: false,
            has_totp: false,
            has_passkey: false,
            favorite: false,
            created: 0,
            modified: 0,
            deleted: false,
            strength: 0,
            reused: 0,
        },
        notes: String::new(),
        sites: Vec::new(),
        apps: Vec::new(),
        fields,
        passkeys: Vec::new(),
        history: 0,
        card: None,
        password_length: 0,
    }
}

fn hidden_field(name: &str) -> Field {
    Field { name: name.into(), value: String::new(), hidden: true }
}

fn type_totp_like_iced(harness: &mut Harness<App>, keys: &str) {
    let mut cursor = 0;
    for key in keys.chars() {
        let shown = totp_shown(harness.app().editor.as_ref().unwrap()).to_string();
        let mut typed: Vec<char> = shown.chars().collect();
        let at = cursor.min(typed.len());
        typed.insert(at, key);
        cursor = at + 1;
        harness.message(totp_typed(typed.into_iter().collect()));
    }
}

#[test]
fn a_totp_key_typed_by_hand_keeps_its_order() {
    let mut harness = Harness::<App>::new(crate::APP_ID, Look::default(), iced::Size::new(1100.0, 720.0));
    harness.message(Message::EditorLoaded(Box::new(Editor::blank(ItemKind::Login, LOCAL.into()))));
    type_totp_like_iced(&mut harness, "ABCDEFGHJK");
    let editor = harness.app().editor.as_ref().unwrap();
    assert_eq!(editor.totp, "ABCDEFGHJK");
    assert_eq!(editor.draft().totp.map(|key| key.expose().to_string()).as_deref(), Some("ABCDEFGHJK"));
}

#[test]
fn a_stored_totp_key_opens_grouped_and_saves_compact_only_when_changed() {
    let none = Hidden::new(String::new());
    let key = Hidden::new("JBSWY3DPEHPK3PXP".into());
    let mut editor = Editor::from_detail(&detail(Vec::new()), &none, &key, &[]);
    assert_eq!(editor.totp, "JBSW Y3DP EHPK 3PXP");
    assert!(editor.draft().totp.is_none(), "an untouched key is not sent back");
    editor.totp = "jbsw y3dp ehpk 3pxq".into();
    assert_eq!(editor.draft().totp.map(|key| key.expose().to_string()).as_deref(), Some("jbswy3dpehpk3pxq"));
}

#[test]
fn hidden_fields_with_the_same_name_keep_their_own_values() {
    let none = Hidden::new(String::new());
    let fields = vec![
        hidden_field("Security answer"),
        Field { name: "Note".into(), value: "plain".into(), hidden: false },
        hidden_field("Security answer"),
    ];
    let read = [(0, Hidden::new("Kyiv".into())), (2, Hidden::new("Rex".into()))];
    let editor = Editor::from_detail(&detail(fields), &none, &none, &read);
    let values: Vec<_> = editor.fields.iter().map(|(_, value, _)| value.as_str()).collect();
    assert_eq!(values, ["Kyiv", "plain", "Rex"]);
    let sent: Vec<_> = editor.draft().fields.iter().map(|field| field.value.expose().to_string()).collect();
    assert_eq!(sent, ["Kyiv", "plain", "Rex"]);
}
