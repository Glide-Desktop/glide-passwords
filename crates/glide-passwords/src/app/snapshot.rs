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
        let before = self.selected.as_ref().and_then(|item| self.summary(item)).cloned();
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
        if let Some(created) = self.send.created.as_mut()
            && let Some(fresh) =
                self.data.sends.iter().find(|send| send.vault == created.vault && send.id == created.id)
        {
            created.clone_from(fresh);
        }
        let kept = self.keep_selection();
        match self.selected.clone().filter(|item| self.shows(item)) {
            Some(item) if before.is_some() && before.as_ref() == self.summary(&item) => self.fetch(item),
            Some(item) => self.select(item),
            None => kept,
        }
    }
}
