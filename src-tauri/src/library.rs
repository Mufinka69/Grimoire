use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params};
use serde::{Deserialize, Deserializer, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

const PAGE: u32 = 100;
const HISTORY_PAGE: u32 = 10;
const MAX_OFFSET: u32 = 1_000_000;
const MAX_TITLE_BYTES: usize = 240;
const MAX_SOURCE_BYTES: usize = 1024 * 1024;
const MAX_GENERATION: i64 = 9_007_199_254_740_991;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Item {
    id: String,
    title: String,
    kind: &'static str,
    folder_id: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Folder {
    id: String,
    title: String,
    parent_id: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Note {
    #[serde(flatten)]
    item: Item,
    pub(crate) source: String,
    pub(crate) generation: i64,
    #[serde(skip)]
    template_version: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Revision {
    id: String,
    note_id: String,
    generation: i64,
    source: String,
    created_at: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct NewFolder {
    title: String,
    parent_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct MoveFolder {
    folder_id: String,
    parent_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct NewNote {
    title: String,
    folder_id: Option<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct SaveNote {
    note_id: String,
    expected_generation: i64,
    operation_id: String,
    source: String,
    #[serde(default)]
    checkpoint: bool,
    title: Option<String>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    folder_id: Option<Option<String>>,
}

fn present<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Option<String>>, D::Error> {
    Option::<String>::deserialize(d).map(Some)
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct RestoreNote {
    note_id: String,
    revision_id: String,
    expected_generation: i64,
    operation_id: String,
}

#[derive(Debug)]
pub(crate) enum Error {
    InvalidInput,
    NotFound,
    FolderCycle,
    NotEmpty,
    ParentTrashed,
    GenerationConflict(Box<Note>),
    OperationReused,
    StorageFull,
    InvalidPdf,
    PdfTooLarge,
    Cancelled,
    Busy,
    StorageUnavailable,
}

impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Self {
        match error.sqlite_error_code() {
            Some(rusqlite::ErrorCode::DiskFull) => Self::StorageFull,
            _ => Self::StorageUnavailable,
        }
    }
}

pub(crate) fn id(value: &str) -> Result<(), Error> {
    let parsed = Uuid::try_parse(value).map_err(|_| Error::InvalidInput)?;
    if parsed.is_nil() || parsed.to_string() != value {
        return Err(Error::InvalidInput);
    }
    Ok(())
}

pub(crate) fn title(value: &str) -> Result<&str, Error> {
    let value = value.trim();
    if value.is_empty() || value.len() > MAX_TITLE_BYTES || value.chars().any(char::is_control) {
        return Err(Error::InvalidInput);
    }
    Ok(value)
}

fn page(offset: Option<u32>) -> Result<u32, Error> {
    let value = offset.unwrap_or_default();
    if value > MAX_OFFSET {
        return Err(Error::InvalidInput);
    }
    Ok(value)
}

fn item(row: &Row<'_>, kind: &'static str) -> rusqlite::Result<Item> {
    Ok(Item {
        id: row.get(0)?,
        title: row.get(1)?,
        kind,
        folder_id: row.get(2)?,
    })
}

fn listed_item(row: &Row<'_>) -> rusqlite::Result<Item> {
    let is_pdf: bool = row.get(3)?;
    item(row, if is_pdf { "pdf" } else { "note" })
}

fn folder(row: &Row<'_>) -> rusqlite::Result<Folder> {
    Ok(Folder {
        id: row.get(0)?,
        title: row.get(1)?,
        parent_id: row.get(2)?,
    })
}

pub(crate) fn available_folder(db: &Connection, folder_id: Option<&str>) -> Result<(), Error> {
    if let Some(folder_id) = folder_id {
        id(folder_id)?;
        if !db.query_row(
            "SELECT EXISTS(SELECT 1 FROM folders WHERE id = ?1 AND trashed=0)",
            [folder_id],
            |r| r.get(0),
        )? {
            return Err(Error::NotFound);
        }
    }
    Ok(())
}

pub(crate) fn list(db: &Connection, offset: Option<u32>) -> Result<Vec<Item>, Error> {
    Ok(db
        .prepare(
            "SELECT id, title, folder_id, 0 AS is_pdf FROM notes WHERE trashed=0
             UNION ALL
             SELECT id, title, folder_id, 1 FROM documents WHERE trashed=0
             ORDER BY title, id LIMIT ?1 OFFSET ?2",
        )?
        .query_map(params![PAGE, page(offset)?], listed_item)?
        .collect::<Result<Vec<_>, _>>()?)
}

pub(crate) fn list_folders(db: &Connection, offset: Option<u32>) -> Result<Vec<Folder>, Error> {
    Ok(db
        .prepare("SELECT id, name, parent_id FROM folders WHERE trashed=0 ORDER BY name, id LIMIT ?1 OFFSET ?2")?
        .query_map(params![PAGE, page(offset)?], folder)?
        .collect::<Result<Vec<_>, _>>()?)
}

pub(crate) fn create_folder(db: &Connection, input: NewFolder) -> Result<Folder, Error> {
    let title = title(&input.title)?;
    available_folder(db, input.parent_id.as_deref())?;
    let id = Uuid::new_v4().to_string();
    db.execute(
        "INSERT INTO folders (id, name, parent_id) VALUES (?1, ?2, ?3)",
        params![id, title, input.parent_id],
    )?;
    Ok(Folder {
        id,
        title: title.to_owned(),
        parent_id: input.parent_id,
    })
}

pub(crate) fn move_folder(db: &mut Connection, input: MoveFolder) -> Result<Folder, Error> {
    id(&input.folder_id)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    available_folder(&tx, input.parent_id.as_deref())?;
    if let Some(parent_id) = &input.parent_id {
        let cycle: bool = tx.query_row(
            "WITH RECURSIVE ancestors(id) AS (
                VALUES (?1)
                UNION
                SELECT folders.parent_id FROM folders JOIN ancestors USING (id)
                WHERE folders.parent_id IS NOT NULL
            )
            SELECT EXISTS(SELECT 1 FROM ancestors WHERE id = ?2)",
            params![parent_id, input.folder_id],
            |r| r.get(0),
        )?;
        if cycle {
            return Err(Error::FolderCycle);
        }
    }
    let moved = tx
        .query_row(
            "UPDATE folders SET parent_id = ?1 WHERE id = ?2 AND trashed=0 RETURNING id, name, parent_id",
            params![input.parent_id, input.folder_id],
            folder,
        )
        .optional()?
        .ok_or(Error::NotFound)?;
    tx.commit()?;
    Ok(moved)
}

pub(crate) fn create_note(db: &mut Connection, input: NewNote) -> Result<Note, Error> {
    let title = title(&input.title)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    available_folder(&tx, input.folder_id.as_deref())?;
    let id = Uuid::new_v4().to_string();
    tx.execute(
        "INSERT INTO notes (id, title, folder_id) VALUES (?1, ?2, ?3)",
        params![id, title, input.folder_id],
    )?;
    tx.execute(
        "INSERT INTO note_working_copies (note_id) VALUES (?1)",
        [&id],
    )?;
    let note = open_note(&tx, &id)?;
    index_note(&tx, &note)?;
    tx.commit()?;
    Ok(note)
}

pub(crate) fn open_note(db: &Connection, note_id: &str) -> Result<Note, Error> {
    id(note_id)?;
    db.query_row(
        "SELECT id, title, folder_id, latex, generation, template_version
         FROM notes JOIN note_working_copies ON note_id = id WHERE id = ?1 AND trashed=0",
        [note_id],
        |r| {
            Ok(Note {
                item: item(r, "note")?,
                source: r.get(3)?,
                generation: r.get(4)?,
                template_version: r.get(5)?,
            })
        },
    )
    .optional()?
    .ok_or(Error::NotFound)
}

fn check_edit(
    db: &Connection,
    current: &Note,
    operation_id: &str,
    expected_generation: i64,
    input_hash: &[u8],
) -> Result<bool, Error> {
    id(operation_id)?;
    if !(0..=MAX_GENERATION).contains(&expected_generation) {
        return Err(Error::InvalidInput);
    }
    let (last_id, last_hash): (Option<String>, Option<Vec<u8>>) = db.query_row(
        "SELECT last_edit_id, last_input_hash FROM note_working_copies WHERE note_id = ?1",
        [&current.item.id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if last_id.as_deref() == Some(operation_id) {
        return if last_hash.as_deref() == Some(input_hash) {
            Ok(true)
        } else {
            Err(Error::OperationReused)
        };
    }
    if expected_generation != current.generation {
        return Err(Error::GenerationConflict(Box::new(current.clone())));
    }
    let already_checkpointed: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM note_revisions WHERE note_id = ?1 AND operation_id = ?2)",
        params![current.item.id, operation_id],
        |r| r.get(0),
    )?;
    if already_checkpointed {
        return Err(Error::OperationReused);
    }
    Ok(false)
}

fn edit_hash(kind: &[u8], input: &impl Serialize) -> Result<[u8; 32], Error> {
    let mut hash = Sha256::new();
    hash.update(kind);
    hash.update(serde_json::to_vec(input).map_err(|_| Error::InvalidInput)?);
    Ok(hash.finalize().into())
}

pub(crate) fn save_note(db: &mut Connection, input: SaveNote) -> Result<Note, Error> {
    if input.source.len() > MAX_SOURCE_BYTES {
        return Err(Error::InvalidInput);
    }
    let new_title = input.title.as_deref().map(title).transpose()?;
    let hash = edit_hash(b"save", &input)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let mut note = open_note(&tx, &input.note_id)?;
    if check_edit(
        &tx,
        &note,
        &input.operation_id,
        input.expected_generation,
        &hash,
    )? {
        return Ok(note);
    }
    let title_changed = new_title.is_some_and(|title| title != note.item.title);
    let folder_changed = input
        .folder_id
        .as_ref()
        .is_some_and(|folder| folder != &note.item.folder_id);
    let indexed_fields_changed = note.source != input.source || title_changed;
    if let Some(folder_id) = input.folder_id {
        available_folder(&tx, folder_id.as_deref())?;
        note.item.folder_id = folder_id;
    }
    if let Some(title) = new_title {
        note.item.title = title.to_owned();
    }
    note.source = input.source;
    if indexed_fields_changed || folder_changed {
        increment(&mut note)?;
    }
    write_edit(&tx, &note, &input.operation_id, &hash)?;
    if indexed_fields_changed {
        index_note(&tx, &note)?;
    }
    if input.checkpoint {
        checkpoint(&tx, &note, &input.operation_id, "save")?;
    }
    tx.commit()?;
    Ok(note)
}

pub(crate) fn list_revisions(
    db: &Connection,
    note_id: &str,
    offset: Option<u32>,
) -> Result<Vec<Revision>, Error> {
    id(note_id)?;
    let exists: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM notes WHERE id = ?1 AND trashed=0)",
        [note_id],
        |r| r.get(0),
    )?;
    if !exists {
        return Err(Error::NotFound);
    }
    Ok(db
        .prepare(
            "SELECT rev, note_id, generation, latex, created_at FROM note_revisions
                   WHERE note_id = ?1 ORDER BY ordinal DESC LIMIT ?2 OFFSET ?3",
        )?
        .query_map(params![note_id, HISTORY_PAGE, page(offset)?], |r| {
            Ok(Revision {
                id: r.get(0)?,
                note_id: r.get(1)?,
                generation: r.get(2)?,
                source: r.get(3)?,
                created_at: r.get(4)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?)
}

pub(crate) fn restore_note(db: &mut Connection, input: RestoreNote) -> Result<Note, Error> {
    id(&input.revision_id)?;
    let hash = edit_hash(b"restore", &input)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let mut note = open_note(&tx, &input.note_id)?;
    if check_edit(
        &tx,
        &note,
        &input.operation_id,
        input.expected_generation,
        &hash,
    )? {
        return Ok(note);
    }
    let (source, template_version): (String, i64) = tx
        .query_row(
            "SELECT latex, template_version FROM note_revisions WHERE note_id = ?1 AND rev = ?2",
            params![input.note_id, input.revision_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or(Error::NotFound)?;
    if note.source != source || note.template_version != template_version {
        checkpoint(&tx, &note, &input.operation_id, "beforeRestore")?;
        note.source = source;
        note.template_version = template_version;
        increment(&mut note)?;
        index_note(&tx, &note)?;
        checkpoint(&tx, &note, &input.operation_id, "restore")?;
    }
    write_edit(&tx, &note, &input.operation_id, &hash)?;
    tx.commit()?;
    Ok(note)
}

fn increment(note: &mut Note) -> Result<(), Error> {
    if note.generation >= MAX_GENERATION {
        return Err(Error::StorageUnavailable);
    }
    note.generation += 1;
    Ok(())
}

fn write_edit(
    db: &Connection,
    note: &Note,
    operation_id: &str,
    input_hash: &[u8],
) -> Result<(), Error> {
    db.execute(
        "UPDATE notes SET title = ?2, folder_id = ?3, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?1",
        params![note.item.id, note.item.title, note.item.folder_id],
    )?;
    db.execute(
        "UPDATE note_working_copies SET generation = ?2, latex = ?3, template_version = ?4,
         saved_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), last_edit_id = ?5, last_input_hash = ?6
         WHERE note_id = ?1",
        params![
            note.item.id,
            note.generation,
            note.source,
            note.template_version,
            operation_id,
            input_hash
        ],
    )?;
    Ok(())
}

fn checkpoint(db: &Connection, note: &Note, operation: &str, reason: &str) -> Result<(), Error> {
    let duplicate: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM notes n JOIN note_revisions r
          ON r.note_id = n.id AND r.rev = n.head_rev
          WHERE n.id = ?1 AND r.latex = ?2 AND r.template_version = ?3)",
        params![note.item.id, note.source, note.template_version],
        |r| r.get(0),
    )?;
    if duplicate {
        return Ok(());
    }

    let revision_id = Uuid::new_v4().to_string();
    db.execute(
        "INSERT INTO note_revisions
            (note_id, rev, ordinal, latex, template_version, generation, operation_id, reason)
         SELECT ?1, ?2, coalesce(max(ordinal), 0) + 1, ?3, ?4, ?5, ?6, ?7
         FROM note_revisions WHERE note_id = ?1",
        params![
            note.item.id,
            revision_id,
            note.source,
            note.template_version,
            note.generation,
            operation,
            reason
        ],
    )?;
    db.execute(
        "UPDATE notes SET head_rev = ?1 WHERE id = ?2",
        params![revision_id, note.item.id],
    )?;
    Ok(())
}

fn index_note(db: &Connection, note: &Note) -> Result<(), Error> {
    db.execute(
        "DELETE FROM note_search WHERE rowid = (SELECT rowid FROM notes WHERE id = ?1)",
        [&note.item.id],
    )?;
    db.execute(
        "INSERT INTO note_search (rowid, title, latex) SELECT rowid, ?2, ?3 FROM notes WHERE id = ?1",
        params![note.item.id, note.item.title, note.source],
    )?;
    Ok(())
}

pub(crate) fn search(
    db: &Connection,
    query: &str,
    offset: Option<u32>,
) -> Result<Vec<Item>, Error> {
    let offset = page(offset)?;
    if query.len() > MAX_TITLE_BYTES || query.contains('\0') {
        return Err(Error::InvalidInput);
    }
    let query = query.trim();
    if query.is_empty() {
        return list(db, Some(offset));
    }
    let phrase = format!("\"{}\"", query.replace('"', "\"\""));
    Ok(db
        .prepare(
            "SELECT notes.id AS id, notes.title AS title, folder_id, 0 AS is_pdf, rank AS score
             FROM note_search JOIN notes ON note_search.rowid = notes.rowid
             WHERE notes.trashed=0 AND note_search MATCH ?1
             UNION ALL
             SELECT documents.id, documents.title, folder_id, 1, rank
             FROM document_search JOIN documents ON document_search.rowid = documents.rowid
             WHERE documents.trashed=0 AND document_search MATCH ?1
             ORDER BY is_pdf, score, title, id LIMIT ?2 OFFSET ?3",
        )?
        .query_map(params![phrase, PAGE, offset], listed_item)?
        .collect::<Result<Vec<_>, _>>()?)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum EntryKind {
    Folder,
    Note,
    Pdf,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TrashChange {
    id: String,
    kind: EntryKind,
    trashed: bool,
}

pub(crate) fn list_trash(db: &Connection, offset: Option<u32>) -> Result<Vec<Item>, Error> {
    Ok(db
        .prepare(
            "SELECT id,name AS title,parent_id,'folder' FROM folders WHERE trashed=1
      UNION ALL SELECT id,title,folder_id,'note' FROM notes WHERE trashed=1
      UNION ALL SELECT id,title,folder_id,'pdf' FROM documents WHERE trashed=1
      ORDER BY title,id LIMIT ?1 OFFSET ?2",
        )?
        .query_map(params![PAGE, page(offset)?], |row| {
            item(
                row,
                match row.get::<_, String>(3)?.as_str() {
                    "folder" => "folder",
                    "note" => "note",
                    _ => "pdf",
                },
            )
        })?
        .collect::<Result<Vec<_>, _>>()?)
}

pub(crate) fn set_trashed(db: &mut Connection, input: TrashChange) -> Result<(), Error> {
    id(&input.id)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let sql = match input.kind {
        EntryKind::Folder => {
            if input.trashed
                && tx.query_row(
                    "SELECT EXISTS(
                SELECT 1 FROM folders WHERE parent_id=?1 AND trashed=0
                UNION ALL SELECT 1 FROM notes WHERE folder_id=?1 AND trashed=0
                UNION ALL SELECT 1 FROM documents WHERE folder_id=?1 AND trashed=0)",
                    [&input.id],
                    |r| r.get::<_, bool>(0),
                )?
            {
                return Err(Error::NotEmpty);
            }
            "UPDATE folders SET trashed=?1 WHERE id=?2 AND trashed<>?1 RETURNING parent_id"
        }
        EntryKind::Note => {
            "UPDATE notes SET trashed=?1 WHERE id=?2 AND trashed<>?1 RETURNING folder_id"
        }
        EntryKind::Pdf => {
            if input.trashed {
                tx.execute("UPDATE pdf_index SET status='cancelled' WHERE document_id=?1 AND status='running'",[&input.id])?;
            }
            "UPDATE documents SET trashed=?1 WHERE id=?2 AND trashed<>?1 RETURNING folder_id"
        }
    };
    let parent: Option<String> = tx
        .query_row(sql, params![input.trashed, input.id], |r| r.get(0))
        .optional()?
        .ok_or(Error::NotFound)?;
    available_folder(&tx, parent.as_deref()).map_err(|e| match e {
        Error::NotFound => Error::ParentTrashed,
        other => other,
    })?;
    tx.commit()?;
    Ok(())
}

pub(crate) fn rename_folder(db: &Connection, folder_id: &str, name: &str) -> Result<(), Error> {
    id(folder_id)?;
    if db.execute(
        "UPDATE folders SET name=?1 WHERE id=?2 AND trashed=0",
        params![title(name)?, folder_id],
    )? == 0
    {
        return Err(Error::NotFound);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
