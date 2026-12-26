#[cfg(test)]
mod tests;
mod view;

use glide_ipc::keychain::{
    AppLink, CardDraft, Detail, Draft, FieldDraft, Hidden, ItemKind, ItemRef, Matching, Request, Site,
};
use glide_sdk::Shell;
use iced::Task;
use iced::widget::text_editor;

use crate::app::{App, Generating, Message, ask};
use crate::i18n::Key;

pub use view::view;

#[allow(clippy::struct_excessive_bools)] // Independent flags of one open form
pub struct Editor {
    pub item: Option<ItemRef>,
    pub vault: String,
    pub kind: ItemKind,
    pub name: String,
    pub username: String,
    pub password: String,
    pub original_password: String,
    pub shown: bool,
    pub totp: String,
    pub original_totp: String,
    pub folder: String,
    pub sites: Vec<Site>,
    pub apps: Vec<AppLink>,
    pub fields: Vec<(String, String, bool)>,
    pub notes: text_editor::Content,
    pub favorite: bool,
    pub holder: String,
    pub number: String,
    pub code: String,
    pub expiry: String,
    pub brand: String,
    pub invalid: bool,
    pub saving: bool,
}

impl std::fmt::Debug for Editor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Editor").field("item", &self.item).field("kind", &self.kind).finish_non_exhaustive()
    }
}

impl Clone for Editor {
    fn clone(&self) -> Self {
        Self {
            item: self.item.clone(),
            vault: self.vault.clone(),
            kind: self.kind,
            name: self.name.clone(),
            username: self.username.clone(),
            password: self.password.clone(),
            original_password: self.original_password.clone(),
            shown: self.shown,
            totp: self.totp.clone(),
            original_totp: self.original_totp.clone(),
            folder: self.folder.clone(),
            sites: self.sites.clone(),
            apps: self.apps.clone(),
            fields: self.fields.clone(),
            notes: text_editor::Content::with_text(&self.notes.text()),
            favorite: self.favorite,
            holder: self.holder.clone(),
            number: self.number.clone(),
            code: self.code.clone(),
            expiry: self.expiry.clone(),
            brand: self.brand.clone(),
            invalid: self.invalid,
            saving: self.saving,
        }
    }
}

impl Editor {
    pub fn take_scan(&mut self, scanned: crate::scan::Scanned) {
        self.totp = grouped_key(&scanned.key);
        if self.name.trim().is_empty() && !scanned.issuer.is_empty() {
            self.name = scanned.issuer;
            self.invalid = false;
        }
        if self.username.trim().is_empty() {
            self.username = scanned.account;
        }
    }

    #[must_use]
    pub fn blank(kind: ItemKind, vault: String) -> Self {
        Self {
            item: None,
            vault,
            kind,
            name: String::new(),
            username: String::new(),
            password: String::new(),
            original_password: String::new(),
            shown: true,
            totp: String::new(),
            original_totp: String::new(),
            folder: String::new(),
            sites: if kind == ItemKind::Login { vec![Site::default()] } else { Vec::new() },
            apps: Vec::new(),
            fields: Vec::new(),
            notes: text_editor::Content::new(),
            favorite: false,
            holder: String::new(),
            number: String::new(),
            code: String::new(),
            expiry: String::new(),
            brand: String::new(),
            invalid: false,
            saving: false,
        }
    }

    #[must_use]
    pub fn from_detail(detail: &Detail, password: &Hidden, totp: &Hidden, hidden: &[(usize, Hidden)]) -> Self {
        let summary = &detail.summary;
        let card = detail.card.clone().unwrap_or_default();
        let value_of = |index: usize, field: &glide_ipc::keychain::Field| {
            hidden
                .iter()
                .find(|(at, _)| field.hidden && *at == index)
                .map_or_else(|| field.value.clone(), |(_, value)| value.expose().to_string())
        };
        Self {
            item: Some(summary.item.clone()),
            vault: summary.item.vault.clone(),
            kind: summary.kind,
            name: summary.name.clone(),
            username: summary.username.clone(),
            password: password.expose().to_string(),
            original_password: password.expose().to_string(),
            shown: true,
            totp: grouped_key(totp.expose()),
            original_totp: totp.expose().to_string(),
            folder: summary.folder.clone(),
            sites: detail.sites.clone(),
            apps: detail.apps.clone(),
            fields: detail
                .fields
                .iter()
                .enumerate()
                .map(|(index, field)| (field.name.clone(), value_of(index, field), field.hidden))
                .collect(),
            notes: text_editor::Content::with_text(&detail.notes),
            favorite: summary.favorite,
            holder: card.holder,
            number: String::new(),
            code: String::new(),
            expiry: card.expiry,
            brand: card.brand,
            invalid: false,
            saving: false,
        }
    }

    #[must_use]
    pub fn draft(&self) -> Draft {
        let card = (self.kind == ItemKind::Card).then(|| CardDraft {
            holder: self.holder.trim().to_string(),
            brand: self.brand.trim().to_string(),
            number: Hidden::new(self.number.trim().to_string()),
            code: Hidden::new(self.code.trim().to_string()),
            expiry: self.expiry.trim().to_string(),
        });
        Draft {
            item: self.item.clone(),
            vault: self.vault.clone(),
            kind: self.kind,
            name: self.name.trim().to_string(),
            username: self.username.clone(),
            password: (self.password != self.original_password).then(|| Hidden::new(self.password.clone())),
            totp: (compact_key(&self.totp) != compact_key(&self.original_totp))
                .then(|| Hidden::new(compact_key(&self.totp))),
            folder: self.folder.clone(),
            sites: self.sites.clone(),
            apps: self.apps.clone(),
            fields: self
                .fields
                .iter()
                .map(|(name, value, hidden)| FieldDraft {
                    name: name.clone(),
                    value: Hidden::new(value.clone()),
                    hidden: *hidden,
                })
                .collect(),
            notes: self.notes.text().trim_end().to_string(),
            favorite: self.favorite,
            card,
            history: Vec::new(),
        }
    }

    #[must_use]
    pub fn valid(&self) -> bool {
        !self.name.trim().is_empty()
    }
}

#[derive(Debug, Clone)]
pub enum Event {
    Name(String),
    Username(String),
    Password(String),
    TogglePassword,
    Totp(String),
    ScanQr,
    Scanned(Result<Vec<Hidden>, String>),
    Vault(String),
    Folder(String),
    SiteUri(usize, String),
    SiteMatch(usize, Matching),
    RemoveSite(usize),
    AddSite,
    AppId(usize, String),
    AppName(usize, String),
    RemoveApp(usize),
    AddApp,
    FieldName(usize, String),
    FieldValue(usize, String),
    RemoveField(usize),
    AddField,
    Notes(text_editor::Action),
    Holder(String),
    Number(String),
    Code(String),
    Expiry(String),
    Brand(String),
    Generate,
    Save,
    Cancel,
}

pub fn update(app: &mut App, event: Event, shell: &mut Shell<Message>) -> Task<Message> {
    let lang = app.lang;
    let Some(editor) = app.editor.as_mut() else {
        return Task::none();
    };
    if editor.saving && !matches!(event, Event::Cancel) {
        return Task::none();
    }
    match event {
        Event::ScanQr => return crate::scan::screen(|result| Message::Editor(Event::Scanned(result))),
        Event::Scanned(Ok(codes)) => match crate::scan::first_totp(&codes) {
            Some(scanned) => editor.take_scan(scanned),
            None => shell.toast(Key::NoQrOnScreen.text(lang)),
        },
        Event::Scanned(Err(message)) => shell.toast(message),
        Event::Name(value) => {
            editor.name = value;
            editor.invalid = false;
        }
        Event::Username(value) => editor.username = value,
        Event::Password(value) => editor.password = value,
        Event::TogglePassword => editor.shown = !editor.shown,
        Event::Totp(value) => editor.totp = value,
        Event::Vault(value) => editor.vault = value,
        Event::Folder(value) => editor.folder = value,
        Event::SiteUri(index, value) => {
            if let Some(site) = editor.sites.get_mut(index) {
                site.uri = value;
            }
        }
        Event::SiteMatch(index, value) => {
            if let Some(site) = editor.sites.get_mut(index) {
                site.matching = value;
            }
        }
        Event::RemoveSite(index) => {
            if index < editor.sites.len() {
                editor.sites.remove(index);
            }
        }
        Event::AddSite => editor.sites.push(Site::default()),
        Event::AppId(index, value) => {
            if let Some(link) = editor.apps.get_mut(index) {
                link.app_id = value;
            }
        }
        Event::AppName(index, value) => {
            if let Some(link) = editor.apps.get_mut(index) {
                link.name = value;
            }
        }
        Event::RemoveApp(index) => {
            if index < editor.apps.len() {
                editor.apps.remove(index);
            }
        }
        Event::AddApp => editor.apps.push(AppLink::default()),
        Event::FieldName(index, value) => {
            if let Some(field) = editor.fields.get_mut(index) {
                field.0 = value;
            }
        }
        Event::FieldValue(index, value) => {
            if let Some(field) = editor.fields.get_mut(index) {
                field.1 = value;
            }
        }
        Event::RemoveField(index) => {
            if index < editor.fields.len() {
                editor.fields.remove(index);
            }
        }
        Event::AddField => editor.fields.push((String::new(), String::new(), false)),
        Event::Notes(action) => editor.notes.perform(action),
        Event::Holder(value) => editor.holder = value,
        Event::Number(value) => editor.number = value,
        Event::Code(value) => editor.code = value,
        Event::Expiry(value) => editor.expiry = value,
        Event::Brand(value) => editor.brand = value,
        Event::Generate => app.generator = app.generator.is_none().then(Generating::fresh),
        Event::Save => {
            if !editor.valid() {
                editor.invalid = true;
                return Task::none();
            }
            editor.saving = true;
            app.generator = None;
            let draft = editor.draft();
            return ask(Request::Save { draft: Box::new(draft) }, Message::Saved);
        }
        Event::Cancel => {
            app.editor = None;
            app.generator = None;
        }
    }
    Task::none()
}

fn grouped_key(key: &str) -> String {
    if key.contains("://") {
        return key.to_string();
    }
    let compact: Vec<char> = key.chars().filter(|ch| !ch.is_whitespace()).collect();
    compact.chunks(4).map(|chunk| chunk.iter().collect::<String>()).collect::<Vec<_>>().join(" ")
}

fn compact_key(key: &str) -> String {
    key.chars().filter(|ch| !ch.is_whitespace()).collect()
}
