use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{
    library::{Error, available_folder, id, title},
    pdf::{self, PdfInfo},
    storage::hex_digest,
};

const MAX_PAGE: u32 = 1_000_000;
const MAX_ANCHORS_PER_PAGE: u32 = 32;
const MAX_PAGES_PER_SELECTION: usize = 16;
const MAX_SELECTION_QUADS: usize = 64;
const MAX_SELECTION_BYTES: usize = 4096;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct UpdateMetadata {
    document_id: String,
    title: String,
    folder_id: Option<String>,
}

pub(crate) fn update_metadata(
    db: &mut Connection,
    input: UpdateMetadata,
) -> Result<PdfInfo, Error> {
    id(&input.document_id)?;
    let title = title(&input.title)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    available_folder(&tx, input.folder_id.as_deref())?;
    let changed = tx.execute(
        "UPDATE documents SET folder_id = ?1, title = ?2,
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?3 AND (folder_id IS NOT ?1 OR title <> ?2)",
        params![input.folder_id, title, input.document_id],
    )?;
    let result = pdf::info(&tx, &input.document_id)?;
    if changed != 0 {
        tx.execute(
            "DELETE FROM document_search WHERE rowid = (SELECT rowid FROM documents WHERE id = ?1)",
            [&input.document_id],
        )?;
        tx.execute(
            "INSERT INTO document_search (rowid, title) SELECT rowid, title FROM documents WHERE id = ?1",
            [&input.document_id],
        )?;
    }
    tx.commit()?;
    Ok(result)
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Position {
    page: u32,
    zoom: u16,
    rotation: u16,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct SavePosition {
    document_id: String,
    position: Position,
}

pub(crate) fn get_position(db: &Connection, document_id: &str) -> Result<Option<Position>, Error> {
    pdf::info(db, document_id)?;
    Ok(db
        .query_row(
            "SELECT page, zoom, rotation FROM pdf_positions WHERE document_id = ?1",
            [document_id],
            |row| {
                Ok(Position {
                    page: row.get(0)?,
                    zoom: row.get(1)?,
                    rotation: row.get(2)?,
                })
            },
        )
        .optional()?)
}

pub(crate) fn save_position(db: &Connection, input: SavePosition) -> Result<(), Error> {
    let Position {
        page,
        zoom,
        rotation,
    } = input.position;
    if !(50..=250).contains(&zoom) || !matches!(rotation, 0 | 90 | 180 | 270) {
        return Err(Error::InvalidInput);
    }
    pdf::info(db, &input.document_id)?;
    check_page(page, page_limit(db, &input.document_id)?)?;
    db.execute(
        "INSERT INTO pdf_positions (document_id, page, zoom, rotation) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(document_id) DO UPDATE SET page = excluded.page, zoom = excluded.zoom,
              rotation = excluded.rotation
         WHERE page <> excluded.page OR zoom <> excluded.zoom OR rotation <> excluded.rotation",
        params![input.document_id, page, zoom, rotation],
    )?;
    Ok(())
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct AnchorDraft {
    page: u32,
    quote: String,
    quads: Vec<[f64; 8]>,
}

#[derive(Debug, PartialEq, Serialize)]
pub(crate) struct Anchor {
    id: String,
    #[serde(flatten)]
    draft: AnchorDraft,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct SaveAnchors {
    document_id: String,
    document_version: String,
    operation_id: String,
    anchors: Vec<AnchorDraft>,
}

fn page_limit(db: &Connection, document_id: &str) -> Result<u32, Error> {
    Ok(db
        .query_row(
            "SELECT page_count FROM pdf_index WHERE document_id = ?1",
            [document_id],
            |row| row.get(0),
        )
        .optional()?
        .unwrap_or(MAX_PAGE))
}

fn check_page(page: u32, limit: u32) -> Result<(), Error> {
    if !(1..=limit).contains(&page) {
        return Err(Error::InvalidInput);
    }
    Ok(())
}

fn valid_quad(quad: &[f64; 8]) -> bool {
    let (points, _) = quad.as_chunks::<2>();
    quad.iter()
        .all(|coordinate| (0.0..=1.0).contains(coordinate))
        && points.iter().any(|point| point[0] != quad[0])
        && points.iter().any(|point| point[1] != quad[1])
}

fn prepare_selection(anchors: &mut [AnchorDraft], max_page: u32) -> Result<String, Error> {
    if !(1..=MAX_PAGES_PER_SELECTION).contains(&anchors.len()) {
        return Err(Error::InvalidInput);
    }
    anchors.sort_unstable_by_key(|anchor| anchor.page);
    let mut previous_page = 0;
    let mut quads = 0;
    let mut bytes = 0;
    for anchor in anchors.iter() {
        check_page(anchor.page, max_page)?;
        quads += anchor.quads.len();
        bytes += anchor.quote.len();
        if anchor.page == previous_page
            || quads > MAX_SELECTION_QUADS
            || bytes > MAX_SELECTION_BYTES
            || anchor.quads.is_empty()
            || anchor.quote.trim().is_empty()
            || anchor.quote.contains('\0')
            || !anchor.quads.iter().all(valid_quad)
        {
            return Err(Error::InvalidInput);
        }
        previous_page = anchor.page;
    }
    let payload = serde_json::to_vec(anchors).map_err(|_| Error::InvalidInput)?;
    Ok(hex_digest(&Sha256::digest(payload)))
}

fn read_anchor(row: &rusqlite::Row<'_>) -> rusqlite::Result<Anchor> {
    let coordinates: String = row.get(3)?;
    let quads = serde_json::from_str(&coordinates).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(3, rusqlite::types::Type::Text, Box::new(error))
    })?;
    Ok(Anchor {
        id: row.get(0)?,
        draft: AnchorDraft {
            page: row.get(1)?,
            quote: row.get(2)?,
            quads,
        },
    })
}

pub(crate) fn list_anchors(
    db: &Connection,
    document_id: &str,
    page: u32,
) -> Result<Vec<Anchor>, Error> {
    let (_, hash) = pdf::locate(db, document_id)?;
    check_page(page, page_limit(db, document_id)?)?;
    Ok(db
        .prepare(
            "SELECT a.id, a.page, a.quote, a.quads FROM pdf_anchors a
             JOIN pdf_anchor_groups g ON a.group_id = g.operation_id
             WHERE g.document_id = ?1 AND g.asset_hash = ?2 AND a.page = ?3
             ORDER BY a.rowid LIMIT ?4",
        )?
        .query_map(
            params![document_id, hash, page, MAX_ANCHORS_PER_PAGE],
            read_anchor,
        )?
        .collect::<Result<Vec<_>, _>>()?)
}

pub(crate) fn save_anchors(
    db: &mut Connection,
    mut input: SaveAnchors,
) -> Result<Vec<Anchor>, Error> {
    id(&input.operation_id)?;
    if input.document_version != input.document_id {
        return Err(Error::InvalidInput);
    }
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let (_, hash) = pdf::locate(&tx, &input.document_id)?;
    let payload_hash = prepare_selection(&mut input.anchors, page_limit(&tx, &input.document_id)?)?;
    let previous: Option<(String, String, String)> = tx
        .query_row(
            "SELECT document_id, asset_hash, payload_hash FROM pdf_anchor_groups WHERE operation_id = ?1",
            [&input.operation_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    if let Some((document_id, asset_hash, previous_payload)) = previous {
        if document_id != input.document_id
            || asset_hash != hash
            || previous_payload != payload_hash
        {
            return Err(Error::OperationReused);
        }
        return Ok(tx
            .prepare(
                "SELECT id, page, quote, quads FROM pdf_anchors WHERE group_id = ?1 ORDER BY page",
            )?
            .query_map([&input.operation_id], read_anchor)?
            .collect::<Result<Vec<_>, _>>()?);
    }

    tx.execute(
        "INSERT INTO pdf_anchor_groups (operation_id, document_id, asset_hash, payload_hash)
         VALUES (?1, ?2, ?3, ?4)",
        params![input.operation_id, input.document_id, hash, payload_hash],
    )?;
    let mut saved = Vec::with_capacity(input.anchors.len());
    for draft in input.anchors {
        let count: u32 = tx.query_row(
            "SELECT count(*) FROM pdf_anchors a JOIN pdf_anchor_groups g ON a.group_id = g.operation_id
             WHERE g.document_id = ?1 AND g.asset_hash = ?2 AND a.page = ?3",
            params![input.document_id, hash, draft.page],
            |row| row.get(0),
        )?;
        if count >= MAX_ANCHORS_PER_PAGE {
            return Err(Error::InvalidInput);
        }
        let id = Uuid::new_v4().to_string();
        let quads = serde_json::to_string(&draft.quads).map_err(|_| Error::InvalidInput)?;
        tx.execute(
            "INSERT INTO pdf_anchors (id, group_id, page, quote, quads) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, input.operation_id, draft.page, draft.quote, quads],
        )?;
        saved.push(Anchor { id, draft });
    }
    tx.commit()?;
    Ok(saved)
}

#[cfg(test)]
mod tests;
