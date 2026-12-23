//! `download_queue.json`: version 2, and the plain list of the v0.2.0 betas that is still read.
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::{QueueEntry, QueuedGame};
use crate::error::Result;
use crate::fsutil::write_atomic_unsynced;
use crate::model::Rom;

const VERSION: u64 = 2;

/// The queue as it is kept on disk.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct QueueFile {
    pub paused: bool,
    pub entries: Vec<QueueEntry>,
}

/// One element of `items`. `R` is `&Rom` when writing and the raw fields when reading, see [`read_rom`].
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Item<R> {
    Game {
        server: String,
        rom: R,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        needs_lookup: bool,
    },
    Update {
        version: Option<String>,
    },
}

#[derive(Serialize)]
struct Document<'a> {
    version: u64,
    paused: bool,
    items: Vec<Item<&'a Rom>>,
}

/// One element of the beta format.
#[derive(Deserialize)]
enum BetaItem {
    Rom { rom_id: i64, name: String },
    UpdateBarrier,
}

impl QueueFile {
    /// MUST NOT fail: a missing or unreadable file is an empty queue, an unreadable item is dropped.
    /// `current_server` and `library` (the last rom list) fill in what the beta format did not store.
    pub fn load(path: &Path, current_server: &str, library: Option<&[Rom]>) -> QueueFile {
        let json = std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok());
        match json {
            Some(Value::Array(items)) => QueueFile {
                paused: false,
                entries: items
                    .into_iter()
                    .filter_map(|item| read_beta_item(item, current_server, library))
                    .collect(),
            },
            Some(Value::Object(document)) => read_document(document).unwrap_or_default(),
            _ => QueueFile::default(),
        }
    }

    /// Written atomically: a kill mid-write MUST NOT lose the queue. Not synced: commands save on the UI thread,
    /// and a queue lost to a power loss is just empty.
    pub fn save(&self, path: &Path) -> Result<()> {
        let items = self.entries.iter().map(|entry| match entry {
            QueueEntry::Game(game) => Item::Game {
                server: game.server.clone(),
                rom: &game.rom,
                needs_lookup: game.needs_lookup,
            },
            QueueEntry::Update { version } => Item::Update {
                version: version.clone(),
            },
        });
        let document = Document {
            version: VERSION,
            paused: self.paused,
            items: items.collect(),
        };
        write_atomic_unsynced(path, &serde_json::to_vec_pretty(&document)?)
    }
}

/// `None` for any other version: a newer file may mean something else by the same keys.
fn read_document(mut document: Map<String, Value>) -> Option<QueueFile> {
    if document.get("version")?.as_u64()? != VERSION {
        return None;
    }
    let Value::Array(items) = document.remove("items")? else {
        return None;
    };
    Some(QueueFile {
        paused: document.get("paused").and_then(Value::as_bool).unwrap_or(false),
        entries: items.into_iter().filter_map(read_item).collect(),
    })
}

fn read_item(item: Value) -> Option<QueueEntry> {
    Some(match serde_json::from_value::<Item<Map<String, Value>>>(item).ok()? {
        Item::Game {
            server,
            rom,
            needs_lookup,
        } => QueueEntry::Game(QueuedGame {
            server,
            rom: read_rom(rom)?,
            needs_lookup,
        }),
        Item::Update { version } => QueueEntry::Update { version },
    })
}

/// Only the id is required; a field that is absent or null gets its default. `Rom` itself stays strict, so the
/// library cache is read as before.
fn read_rom(fields: Map<String, Value>) -> Option<Rom> {
    fields.get("id")?.as_i64()?;
    let Value::Object(mut rom) = serde_json::to_value(Rom::default()).ok()? else {
        return None;
    };
    rom.extend(fields.into_iter().filter(|(_, value)| !value.is_null()));
    serde_json::from_value(Value::Object(rom)).ok()
}

fn read_beta_item(item: Value, current_server: &str, library: Option<&[Rom]>) -> Option<QueueEntry> {
    Some(match serde_json::from_value(item).ok()? {
        BetaItem::Rom { rom_id, name } => {
            let known = library.and_then(|roms| roms.iter().find(|r| r.id == rom_id));
            QueueEntry::Game(QueuedGame {
                server: current_server.to_owned(),
                needs_lookup: known.is_none(),
                rom: known.cloned().unwrap_or_else(|| Rom {
                    id: rom_id,
                    name,
                    ..Default::default()
                }),
            })
        }
        BetaItem::UpdateBarrier => QueueEntry::Update { version: None },
    })
}
