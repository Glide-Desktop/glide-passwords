use glide_ipc::keychain::{Conflict, Folder, Report, Request, Response, Send, Summary, Vault};
use iced::Task;

use super::{App, Message, unix_now};
use crate::client;

#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    pub vaults: Vec<Vault>,
    pub default: String,
    pub items: Vec<Summary>,
    pub folders: Vec<Folder>,
    pub report: Report,
    pub sends: Vec<Send>,
    pub conflicts: Vec<Conflict>,
}

pub async fn load() -> Result<Snapshot, String> {
    let mut snapshot = Snapshot::default();
    if let Response::Vaults { list, default } = client::call(Request::Vaults).await? {
        snapshot.vaults = list;
        snapshot.default = default;
    }
    if let Response::Items { list } = client::call(Request::Items).await? {
        snapshot.items = list;
    }
    if let Response::Folders { list } = client::call(Request::Folders).await? {
        snapshot.folders = list;
    }
    if let Response::Report { report } = client::call(Request::Report).await? {
        snapshot.report = report;
    }
    if let Response::Sends { list } = client::call(Request::Sends).await? {
        snapshot.sends = list;
    }
    if let Response::Conflicts { list } = client::call(Request::Conflicts).await? {
        snapshot.conflicts = list;
    }
    Ok(snapshot)
}

impl App {
    pub fn reload(&self) -> Task<Message> {
        Task::perform(load(), Message::Loaded)
    }

    pub(super) fn loaded(&mut self, snapshot: Snapshot) -> Task<Message> {
        let first = !self.loaded;
        self.data = snapshot;
        self.loaded = true;
        self.failure = None;
        self.now = unix_now();
        if self.vault.as_ref().is_some_and(|vault| !self.data.vaults.iter().any(|known| &known.id == vault)) {
            self.vault = None;
        }
        if first && !self.data.conflicts.is_empty() {
            self.conflict_open = true;
        }
        if self.data.conflicts.is_empty() {
            self.conflict_open = false;
        }
        self.keep_selection()
    }
}
