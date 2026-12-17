use std::sync::Arc;

use rusqlite::Connection;
use tauri::{AppHandle, Manager, State};
use tokio::sync::OnceCell;

use crate::{CommandError, library, storage};

pub(crate) type ProfileState = OnceCell<Arc<storage::Profile>>;

impl From<library::Error> for CommandError {
    fn from(error: library::Error) -> Self {
        use library::Error::*;
        let (code, message, current) = match error {
            InvalidInput => ("invalidInput", "Nieprawidłowe dane operacji.", None),
            NotFound => ("notFound", "Nie znaleziono elementu biblioteki.", None),
            NotEmpty => (
                "notEmpty",
                "Najpierw przenieś lub usuń zawartość folderu.",
                None,
            ),
            ParentTrashed => ("parentTrashed", "Najpierw przywróć folder nadrzędny.", None),
            FolderCycle => (
                "folderCycle",
                "Folder nie może zawierać samego siebie.",
                None,
            ),
            GenerationConflict(note) => (
                "generationConflict",
                "Notatka ma już inną zapisaną wersję.",
                Some(note),
            ),
            OperationReused => (
                "operationReused",
                "Identyfikator operacji był już użyty.",
                None,
            ),
            InvalidPdf => ("invalidPdf", "Wybierz zwykły plik PDF.", None),
            PdfTooLarge => ("pdfTooLarge", "Plik PDF przekracza limit 512 MiB.", None),
            Cancelled => ("cancelled", "Import PDF został anulowany.", None),
            Busy => ("busy", "Import PDF jest już uruchomiony.", None),
            StorageFull => ("storageFull", "Za mało miejsca na dysku.", None),
            StorageUnavailable => (
                "storageUnavailable",
                "Nie udało się wykonać operacji na profilu.",
                None,
            ),
        };
        Self {
            code,
            message: std::borrow::Cow::Borrowed(message),
            current,
        }
    }
}

pub(crate) async fn get_profile(
    app: &AppHandle,
    state: &State<'_, ProfileState>,
) -> Result<Arc<storage::Profile>, CommandError> {
    Ok(state
        .get_or_try_init(|| async {
            let path = app
                .path()
                .app_data_dir()
                .map_err(|_| CommandError::profile_unavailable())?
                .join("profile");
            tauri::async_runtime::spawn_blocking(move || {
                storage::Profile::open(&path).map(Arc::new)
            })
            .await
            .map_err(|_| CommandError::profile_unavailable())?
            .map_err(CommandError::from)
        })
        .await?
        .clone())
}

pub(crate) async fn with_profile<T, F>(
    app: AppHandle,
    state: State<'_, ProfileState>,
    work: F,
) -> Result<T, CommandError>
where
    T: Send + 'static,
    F: FnOnce(&mut Connection) -> Result<T, library::Error> + Send + 'static,
{
    let profile = get_profile(&app, &state).await?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut writer = profile
            .writer
            .lock()
            .map_err(|_| CommandError::profile_unavailable())?;
        work(&mut writer).map_err(CommandError::from)
    })
    .await
    .map_err(|_| CommandError::profile_unavailable())?
}

#[tauri::command]
pub(crate) async fn library_list(
    app: AppHandle,
    profile: State<'_, ProfileState>,
    offset: Option<u32>,
) -> Result<Vec<library::Item>, CommandError> {
    with_profile(app, profile, move |db| library::list(db, offset)).await
}

#[tauri::command]
pub(crate) async fn library_list_folders(
    app: AppHandle,
    profile: State<'_, ProfileState>,
    offset: Option<u32>,
) -> Result<Vec<library::Folder>, CommandError> {
    with_profile(app, profile, move |db| library::list_folders(db, offset)).await
}

#[tauri::command]
pub(crate) async fn library_create_folder(
    app: AppHandle,
    profile: State<'_, ProfileState>,
    input: library::NewFolder,
) -> Result<library::Folder, CommandError> {
    with_profile(app, profile, move |db| library::create_folder(db, input)).await
}

#[tauri::command]
pub(crate) async fn library_move_folder(
    app: AppHandle,
    profile: State<'_, ProfileState>,
    input: library::MoveFolder,
) -> Result<library::Folder, CommandError> {
    with_profile(app, profile, move |db| library::move_folder(db, input)).await
}

#[tauri::command]
pub(crate) async fn library_create_note(
    app: AppHandle,
    profile: State<'_, ProfileState>,
    input: library::NewNote,
) -> Result<library::Note, CommandError> {
    with_profile(app, profile, move |db| library::create_note(db, input)).await
}

#[tauri::command]
pub(crate) async fn library_open_note(
    app: AppHandle,
    profile: State<'_, ProfileState>,
    note_id: String,
) -> Result<library::Note, CommandError> {
    with_profile(app, profile, move |db| library::open_note(db, &note_id)).await
}

#[tauri::command]
pub(crate) async fn library_save_note(
    app: AppHandle,
    profile: State<'_, ProfileState>,
    input: library::SaveNote,
) -> Result<library::Note, CommandError> {
    with_profile(app, profile, move |db| library::save_note(db, input)).await
}

#[tauri::command]
pub(crate) async fn library_list_revisions(
    app: AppHandle,
    profile: State<'_, ProfileState>,
    note_id: String,
    offset: Option<u32>,
) -> Result<Vec<library::Revision>, CommandError> {
    with_profile(app, profile, move |db| {
        library::list_revisions(db, &note_id, offset)
    })
    .await
}

#[tauri::command]
pub(crate) async fn library_restore_note(
    app: AppHandle,
    profile: State<'_, ProfileState>,
    input: library::RestoreNote,
) -> Result<library::Note, CommandError> {
    with_profile(app, profile, move |db| library::restore_note(db, input)).await
}

#[tauri::command]
pub(crate) async fn library_search(
    app: AppHandle,
    profile: State<'_, ProfileState>,
    query: String,
    offset: Option<u32>,
) -> Result<Vec<library::Item>, CommandError> {
    with_profile(app, profile, move |db| library::search(db, &query, offset)).await
}

#[tauri::command]
pub(crate) async fn library_set_trashed(
    app: AppHandle,
    profile: State<'_, ProfileState>,
    input: library::TrashChange,
) -> Result<(), CommandError> {
    with_profile(app, profile, move |db| library::set_trashed(db, input)).await
}

#[tauri::command]
pub(crate) async fn library_list_trash(
    app: AppHandle,
    profile: State<'_, ProfileState>,
    offset: Option<u32>,
) -> Result<Vec<library::Item>, CommandError> {
    with_profile(app, profile, move |db| library::list_trash(db, offset)).await
}

#[tauri::command]
pub(crate) async fn library_rename_folder(
    app: AppHandle,
    profile: State<'_, ProfileState>,
    folder_id: String,
    title: String,
) -> Result<(), CommandError> {
    with_profile(app, profile, move |db| {
        library::rename_folder(db, &folder_id, &title)
    })
    .await
}
