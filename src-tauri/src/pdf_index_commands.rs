use rusqlite::{Connection, ErrorCode};
use tauri::{AppHandle, State};

use crate::{
    CommandError,
    library_commands::{ProfileState, get_profile},
    pdf_index::{self, AppendInput, BeginInput, Error, IndexState, SearchHit},
};

impl From<Error> for CommandError {
    fn from(error: Error) -> Self {
        let (code, message) = match error {
            Error::Busy => ("busy", "Trwa indeksowanie dokumentu PDF."),
            Error::InvalidInput => (
                "invalidInput",
                "Nieprawidłowy zakres lub rozmiar ekstrakcji PDF.",
            ),
            Error::NotFound => ("notFound", "Nie znaleziono dokumentu PDF."),
            Error::StaleRun => ("staleRun", "Ta próba indeksowania nie jest już aktywna."),
            Error::BatchConflict => (
                "batchConflict",
                "Partia PDF nie odpowiada zapisanemu postępowi.",
            ),
            Error::Database(rusqlite::Error::SqliteFailure(error, _))
                if error.code == ErrorCode::DiskFull =>
            {
                ("storageFull", "Za mało miejsca na dysku.")
            }
            Error::Database(_) => (
                "storageUnavailable",
                "Nie udało się odczytać lub zapisać indeksu PDF.",
            ),
        };
        Self {
            code,
            message: std::borrow::Cow::Borrowed(message),
            current: None,
        }
    }
}

async fn with_index<T: Send + 'static>(
    app: AppHandle,
    state: State<'_, ProfileState>,
    operation: impl FnOnce(&mut Connection) -> Result<T, Error> + Send + 'static,
) -> Result<T, CommandError> {
    let profile = get_profile(&app, &state).await?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut writer = profile
            .writer
            .lock()
            .map_err(|_| CommandError::profile_unavailable())?;
        operation(&mut writer).map_err(CommandError::from)
    })
    .await
    .map_err(|_| CommandError::profile_unavailable())?
}

#[tauri::command]
pub(crate) async fn pdf_index_begin(
    app: AppHandle,
    profile: State<'_, ProfileState>,
    input: BeginInput,
) -> Result<IndexState, CommandError> {
    with_index(app, profile, move |db| pdf_index::begin(db, input)).await
}

#[tauri::command]
pub(crate) async fn pdf_index_append(
    app: AppHandle,
    profile: State<'_, ProfileState>,
    input: AppendInput,
) -> Result<IndexState, CommandError> {
    with_index(app, profile, move |db| pdf_index::append(db, input)).await
}

#[tauri::command]
pub(crate) async fn pdf_index_cancel(
    app: AppHandle,
    profile: State<'_, ProfileState>,
    document_id: String,
    run_id: String,
) -> Result<IndexState, CommandError> {
    with_index(app, profile, move |db| {
        pdf_index::cancel(db, &document_id, &run_id)
    })
    .await
}

#[tauri::command]
pub(crate) async fn pdf_index_status(
    app: AppHandle,
    profile: State<'_, ProfileState>,
    document_id: String,
) -> Result<Option<IndexState>, CommandError> {
    with_index(app, profile, move |db| pdf_index::status(db, &document_id)).await
}

#[tauri::command]
pub(crate) async fn pdf_search(
    app: AppHandle,
    profile: State<'_, ProfileState>,
    query: String,
    offset: Option<u32>,
    document_id: Option<String>,
) -> Result<Vec<SearchHit>, CommandError> {
    with_index(app, profile, move |db| {
        pdf_index::search(db, &query, offset, document_id.as_deref())
    })
    .await
}
