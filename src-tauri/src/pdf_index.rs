use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub(crate) const EXTRACTION_VERSION: u32 = 1;
const MAX_PAGES: u32 = 10_000;
const MAX_BATCH_PAGES: usize = 8;
const MAX_PAGE_BYTES: usize = 64 * 1024;
const MAX_BATCH_BYTES: usize = 256 * 1024;
const SEARCH_PAGE: u32 = 100;

#[derive(Debug)]
pub(crate) enum Error {
    InvalidInput,
    NotFound,
    StaleRun,
    BatchConflict,
    Busy,
    Database(rusqlite::Error),
}

impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Self {
        Self::Database(error)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct IndexState {
    document_id: String,
    extraction_version: u32,
    page_count: u32,
    completed_pages: u32,
    run_id: String,
    #[serde(skip)]
    claim_id: String,
    status: String,
    has_text: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct BeginInput {
    document_id: String,
    page_count: u32,
    operation_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PageText {
    text: String,
    #[serde(default)]
    truncated: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct AppendInput {
    document_id: String,
    run_id: String,
    first_page: u32,
    pages: Vec<PageText>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SearchHit {
    document_id: String,
    page: u32,
    title: String,
    snippet: String,
}

fn validate_id(value: &str) -> Result<(), Error> {
    if value.len() != 36 || Uuid::parse_str(value).is_err() {
        return Err(Error::InvalidInput);
    }
    Ok(())
}

pub(crate) fn interrupt_runs(db: &Connection) -> rusqlite::Result<usize> {
    db.execute(
        "UPDATE pdf_index SET status = 'cancelled' WHERE status = 'running'",
        [],
    )
}

fn read_state(db: &Connection, document_id: &str) -> Result<Option<IndexState>, Error> {
    Ok(db
        .query_row(
            "SELECT document_id, extraction_version, page_count, completed_pages, run_id, claim_id, status,
                    has_text FROM pdf_index WHERE document_id = ?1",
            [document_id],
            |row| {
                Ok(IndexState {
                    document_id: row.get(0)?,
                    extraction_version: row.get(1)?,
                    page_count: row.get(2)?,
                    completed_pages: row.get(3)?,
                    run_id: row.get(4)?,
                    claim_id: row.get(5)?,
                    status: row.get(6)?,
                    has_text: row.get(7)?,
                })
            },
        )
        .optional()?)
}

pub(crate) fn status(db: &Connection, document_id: &str) -> Result<Option<IndexState>, Error> {
    validate_id(document_id)?;
    let document_exists: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM documents WHERE id = ?1 AND trashed=0)",
        [document_id],
        |row| row.get(0),
    )?;
    if !document_exists {
        return Err(Error::NotFound);
    }
    read_state(db, document_id)
}

pub(crate) fn begin(db: &mut Connection, input: BeginInput) -> Result<IndexState, Error> {
    if !(1..=MAX_PAGES).contains(&input.page_count) {
        return Err(Error::InvalidInput);
    }
    validate_id(&input.operation_id)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let state = status(&tx, &input.document_id)?
        .filter(|state| state.extraction_version == EXTRACTION_VERSION);
    if let Some(state) = state.as_ref() {
        if state.page_count != input.page_count {
            return Err(Error::BatchConflict);
        }
        if state.status == "complete" || state.claim_id == input.operation_id {
            return Ok(state.clone());
        }
    }

    let busy: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM pdf_index WHERE status = 'running')",
        [],
        |row| row.get(0),
    )?;
    if busy {
        return Err(Error::Busy);
    }
    let run_id = Uuid::new_v4().to_string();
    if state.is_some() {
        tx.execute(
            "UPDATE pdf_index SET status = 'running', run_id = ?2, claim_id = ?3
             WHERE document_id = ?1",
            params![input.document_id, run_id, input.operation_id],
        )?;
    } else {
        tx.execute(
            "DELETE FROM pdf_page_search WHERE rowid IN
                (SELECT rowid FROM pdf_pages WHERE document_id = ?1)",
            [&input.document_id],
        )?;
        tx.execute(
            "DELETE FROM pdf_index WHERE document_id = ?1",
            [&input.document_id],
        )?;
        tx.execute(
            "INSERT INTO pdf_index
                (document_id, extraction_version, page_count, completed_pages, run_id, claim_id, status, has_text)
             VALUES (?1, ?2, ?3, 0, ?4, ?5, 'running', 0)",
            params![input.document_id, EXTRACTION_VERSION, input.page_count, run_id, input.operation_id],
        )?;
    }
    let state = read_state(&tx, &input.document_id)?.ok_or(Error::NotFound)?;
    tx.commit()?;
    Ok(state)
}

fn current_run(db: &Connection, document_id: &str, run_id: &str) -> Result<IndexState, Error> {
    validate_id(run_id)?;
    let state = status(db, document_id)?.ok_or(Error::StaleRun)?;
    if state.run_id != run_id || state.extraction_version != EXTRACTION_VERSION {
        return Err(Error::StaleRun);
    }
    Ok(state)
}

pub(crate) fn cancel(
    db: &mut Connection,
    document_id: &str,
    run_id: &str,
) -> Result<IndexState, Error> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let mut state = current_run(&tx, document_id, run_id)?;
    if state.status == "running" {
        tx.execute(
            "UPDATE pdf_index SET status = 'cancelled' WHERE document_id = ?1",
            [document_id],
        )?;
        state.status = "cancelled".into();
    }
    tx.commit()?;
    Ok(state)
}

pub(crate) fn append(db: &mut Connection, input: AppendInput) -> Result<IndexState, Error> {
    if !(1..=MAX_BATCH_PAGES).contains(&input.pages.len())
        || !(1..=MAX_PAGES).contains(&input.first_page)
        || input
            .pages
            .iter()
            .any(|page| page.text.len() > MAX_PAGE_BYTES || page.text.contains('\0'))
        || input
            .pages
            .iter()
            .map(|page| page.text.len())
            .sum::<usize>()
            > MAX_BATCH_BYTES
    {
        return Err(Error::InvalidInput);
    }
    let last_page = input.first_page + input.pages.len() as u32 - 1;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let mut state = current_run(&tx, &input.document_id, &input.run_id)?;
    if state.status == "cancelled" {
        return Err(Error::StaleRun);
    }
    if last_page > state.page_count {
        return Err(Error::InvalidInput);
    }

    if last_page <= state.completed_pages {
        let mut existing = tx.prepare(
            "SELECT text, truncated FROM pdf_pages WHERE document_id = ?1 AND page = ?2",
        )?;
        for (page, number) in input.pages.iter().zip(input.first_page..=last_page) {
            let previous = existing.query_row(params![input.document_id, number], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, bool>(1)?))
            })?;
            if previous.0 != page.text || previous.1 != page.truncated {
                return Err(Error::BatchConflict);
            }
        }
        return Ok(state);
    }
    if input.first_page != state.completed_pages + 1 || state.status != "running" {
        return Err(Error::BatchConflict);
    }

    for (page, number) in input.pages.iter().zip(input.first_page..=last_page) {
        tx.execute(
            "INSERT INTO pdf_pages(document_id, page, text, truncated) VALUES (?1, ?2, ?3, ?4)",
            params![input.document_id, number, page.text, page.truncated],
        )?;
        if !page.text.trim().is_empty() {
            tx.execute(
                "INSERT INTO pdf_page_search(rowid, text) VALUES (?1, ?2)",
                params![tx.last_insert_rowid(), page.text],
            )?;
            state.has_text = true;
        }
    }

    state.completed_pages = last_page;
    if last_page == state.page_count {
        state.status = "complete".into();
    }
    tx.execute(
        "UPDATE pdf_index SET completed_pages = ?2, status = ?3, has_text = ?4
         WHERE document_id = ?1",
        params![input.document_id, last_page, state.status, state.has_text],
    )?;
    tx.commit()?;
    Ok(state)
}

pub(crate) fn search(
    db: &Connection,
    query: &str,
    offset: Option<u32>,
    document_id: Option<&str>,
) -> Result<Vec<SearchHit>, Error> {
    let offset = offset.unwrap_or_default();
    if query.len() > 240 || query.contains('\0') || offset > 1_000_000 {
        return Err(Error::InvalidInput);
    }
    if let Some(id) = document_id {
        status(db, id)?;
    }
    let query = query.trim();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let phrase = format!("\"{}\"", query.replace('"', "\"\""));
    Ok(db
        .prepare(
            "SELECT d.id, p.page, d.title, p.text FROM pdf_page_search
             JOIN pdf_pages p ON p.rowid = pdf_page_search.rowid
             JOIN pdf_index i ON i.document_id = p.document_id
             JOIN documents d ON d.id = p.document_id
             WHERE d.trashed=0 AND pdf_page_search MATCH ?1 AND i.extraction_version = ?2
               AND (?3 IS NULL OR d.id = ?3)
             ORDER BY rank, d.title, d.id, p.page LIMIT ?4 OFFSET ?5",
        )?
        .query_map(
            params![phrase, EXTRACTION_VERSION, document_id, SEARCH_PAGE, offset],
            |row| {
                let page: String = row.get(3)?;
                Ok(SearchHit {
                    document_id: row.get(0)?,
                    page: row.get(1)?,
                    title: row.get(2)?,
                    snippet: excerpt(&page, query),
                })
            },
        )?
        .collect::<Result<Vec<_>, _>>()?)
}

fn excerpt(text: &str, query: &str) -> String {
    let word = query
        .split(|ch: char| !ch.is_alphanumeric())
        .find(|word| !word.is_empty());
    let mut match_offset = 0;
    if let Some(word) = word {
        for token in text.split_inclusive(|ch: char| !ch.is_alphanumeric()) {
            let token_word = token.trim_end_matches(|ch: char| !ch.is_alphanumeric());
            if token_word
                .chars()
                .flat_map(char::to_lowercase)
                .map(polish_fold)
                .eq(word.chars().flat_map(char::to_lowercase).map(polish_fold))
            {
                break;
            }
            match_offset += token.len();
        }
    }
    let start = if match_offset == text.len() {
        0
    } else {
        text[..match_offset]
            .char_indices()
            .rev()
            .nth(47)
            .map_or(0, |(index, _)| index)
    };
    let end = text[start..]
        .char_indices()
        .nth(180)
        .map_or(text.len(), |(index, _)| start + index);
    let prefix = if start == 0 { "" } else { "…" };
    let suffix = if end == text.len() { "" } else { "…" };
    format!("{prefix}{}{suffix}", text[start..end].trim())
}

fn polish_fold(ch: char) -> char {
    match ch {
        'ą' => 'a',
        'ć' => 'c',
        'ę' => 'e',
        'ń' => 'n',
        'ó' => 'o',
        'ś' => 's',
        'ź' | 'ż' => 'z',
        _ => ch,
    }
}

#[cfg(test)]
mod tests;
