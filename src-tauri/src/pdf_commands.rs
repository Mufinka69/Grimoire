use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

use tauri::{AppHandle, State, WebviewWindow, ipc::Response};
use tokio::sync::Semaphore;

use crate::{
    CommandError,
    library::{Error, id},
    library_commands::{ProfileState, get_profile, with_profile},
    pdf::{self, ImportCancellation, ImportPdf, PdfInfo},
    pdf_reader::{self, Anchor, Position, SaveAnchors, SavePosition, UpdateMetadata},
};

type ActiveImport = Option<(String, Arc<ImportCancellation>)>;

#[derive(Default)]
pub(crate) struct PdfImports(Arc<Mutex<ActiveImport>>);

struct ImportGuard {
    active: Arc<Mutex<ActiveImport>>,
    cancellation: Arc<ImportCancellation>,
}

impl PdfImports {
    fn start(&self, operation_id: &str) -> Result<ImportGuard, Error> {
        id(operation_id)?;
        let mut active = self.0.lock().map_err(|_| Error::StorageUnavailable)?;
        if active.is_some() {
            return Err(Error::Busy);
        }
        let cancellation = Arc::new(ImportCancellation::default());
        *active = Some((operation_id.into(), Arc::clone(&cancellation)));
        Ok(ImportGuard {
            active: Arc::clone(&self.0),
            cancellation,
        })
    }

    fn cancellation(&self, operation_id: &str) -> Result<Option<Arc<ImportCancellation>>, Error> {
        id(operation_id)?;
        let active = self.0.lock().map_err(|_| Error::StorageUnavailable)?;
        Ok(active
            .as_ref()
            .filter(|(id, _)| id == operation_id)
            .map(|(_, cancellation)| Arc::clone(cancellation)))
    }
}

impl Drop for ImportGuard {
    fn drop(&mut self) {
        if let Ok(mut active) = self.active.lock() {
            *active = None;
        }
    }
}

#[cfg(target_os = "linux")]
async fn choose_pdf(
    window: WebviewWindow,
    cancellation: Arc<ImportCancellation>,
) -> Result<Option<PathBuf>, Error> {
    use std::{cell::RefCell, rc::Rc, time::Duration};

    use gtk::{FileChooserAction, FileChooserNative, FileFilter, ResponseType, glib, prelude::*};
    use tokio::sync::oneshot;

    let (send, receive) = oneshot::channel();
    let parent = window.clone();
    window
        .run_on_main_thread(move || {
            let result = cancellation
                .check()
                .and_then(|_| parent.gtk_window().map_err(|_| Error::StorageUnavailable));
            let parent = match result {
                Ok(parent) => parent,
                Err(error) => {
                    let _ = send.send(Err(error));
                    return;
                }
            };
            let dialog = FileChooserNative::new(
                Some("Importuj PDF"),
                Some(&parent),
                FileChooserAction::Open,
                Some("Importuj"),
                Some("Anuluj"),
            );
            let filter = FileFilter::new();
            filter.set_name(Some("Dokumenty PDF"));
            filter.add_mime_type("application/pdf");
            filter.add_pattern("*.[pP][dD][fF]");
            dialog.add_filter(filter);
            dialog.set_modal(true);
            dialog.set_local_only(true);
            dialog.set_select_multiple(false);
            let send = Rc::new(RefCell::new(Some(send)));
            let response = Rc::clone(&send);
            dialog.connect_response(move |dialog, choice| {
                if let Some(send) = response.borrow_mut().take() {
                    let selected = match choice {
                        ResponseType::Accept => {
                            dialog.filename().map(Some).ok_or(Error::InvalidPdf)
                        }
                        _ => Ok(None),
                    };
                    let _ = send.send(selected);
                }
            });
            dialog.show();
            glib::timeout_add_local(Duration::from_millis(50), move || {
                // Keep the dialog alive until it responds or the import is cancelled.
                if let Some(send) = send.borrow().as_ref()
                    && cancellation.check().is_ok()
                    && !send.is_closed()
                {
                    return glib::ControlFlow::Continue;
                }
                if let Some(send) = send.borrow_mut().take() {
                    let _ = send.send(Err(Error::Cancelled));
                }
                dialog.hide();
                glib::ControlFlow::Break
            });
        })
        .map_err(|_| Error::StorageUnavailable)?;
    receive.await.map_err(|_| Error::StorageUnavailable)?
}

#[cfg(not(target_os = "linux"))]
async fn choose_pdf(
    _: WebviewWindow,
    _: Arc<ImportCancellation>,
) -> Result<Option<PathBuf>, Error> {
    Err(Error::StorageUnavailable)
}

#[tauri::command]
pub(crate) async fn pdf_import(
    app: AppHandle,
    window: WebviewWindow,
    profile: State<'_, ProfileState>,
    imports: State<'_, PdfImports>,
    input: ImportPdf,
) -> Result<Option<PdfInfo>, CommandError> {
    let guard = imports.start(&input.operation_id)?;
    let profile = get_profile(&app, &profile).await?;
    let (input, previous) = {
        let profile = Arc::clone(&profile);
        tauri::async_runtime::spawn_blocking(move || {
            let db = profile
                .writer
                .lock()
                .map_err(|_| Error::StorageUnavailable)?;
            let previous = pdf::existing_import(&db, &input)?;
            Ok::<_, Error>((input, previous))
        })
        .await
        .map_err(|_| CommandError::profile_unavailable())??
    };
    if previous.is_some() {
        return Ok(previous);
    }
    let source = choose_pdf(window, Arc::clone(&guard.cancellation)).await?;
    guard.cancellation.check()?;
    let Some(source) = source else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || {
        // Keep the import slot until disk work finishes, even if the caller disconnects.
        let result = pdf::import(&profile, &input, &source, &guard.cancellation);
        drop(guard);
        result.map(Some).map_err(CommandError::from)
    })
    .await
    .map_err(|_| CommandError::profile_unavailable())?
}

#[tauri::command]
pub(crate) async fn pdf_cancel_import(
    imports: State<'_, PdfImports>,
    operation_id: String,
) -> Result<(), CommandError> {
    if let Some(cancellation) = imports.cancellation(&operation_id)? {
        tauri::async_runtime::spawn_blocking(move || cancellation.cancel())
            .await
            .map_err(|_| CommandError::profile_unavailable())??;
    }
    Ok(())
}

#[tauri::command]
pub(crate) async fn pdf_open(
    app: AppHandle,
    profile: State<'_, ProfileState>,
    document_id: String,
) -> Result<PdfInfo, CommandError> {
    with_profile(app, profile, move |db| pdf::info(db, &document_id)).await
}

#[tauri::command]
pub(crate) async fn pdf_update_metadata(
    app: AppHandle,
    profile: State<'_, ProfileState>,
    input: UpdateMetadata,
) -> Result<PdfInfo, CommandError> {
    with_profile(app, profile, move |db| {
        pdf_reader::update_metadata(db, input)
    })
    .await
}

#[tauri::command]
pub(crate) async fn pdf_get_position(
    app: AppHandle,
    profile: State<'_, ProfileState>,
    document_id: String,
) -> Result<Option<Position>, CommandError> {
    with_profile(app, profile, move |db| {
        pdf_reader::get_position(db, &document_id)
    })
    .await
}

#[tauri::command]
pub(crate) async fn pdf_save_position(
    app: AppHandle,
    profile: State<'_, ProfileState>,
    input: SavePosition,
) -> Result<(), CommandError> {
    with_profile(app, profile, move |db| pdf_reader::save_position(db, input)).await
}

#[tauri::command]
pub(crate) async fn pdf_list_anchors(
    app: AppHandle,
    profile: State<'_, ProfileState>,
    document_id: String,
    page: u32,
) -> Result<Vec<Anchor>, CommandError> {
    with_profile(app, profile, move |db| {
        pdf_reader::list_anchors(db, &document_id, page)
    })
    .await
}

#[tauri::command]
pub(crate) async fn pdf_save_anchors(
    app: AppHandle,
    profile: State<'_, ProfileState>,
    input: SaveAnchors,
) -> Result<Vec<Anchor>, CommandError> {
    with_profile(app, profile, move |db| pdf_reader::save_anchors(db, input)).await
}

static RANGE_READERS: Semaphore = Semaphore::const_new(4);

#[tauri::command]
pub(crate) async fn pdf_read_range(
    app: AppHandle,
    profile: State<'_, ProfileState>,
    document_version: String,
    begin: Option<serde_json::Value>,
    end: Option<serde_json::Value>,
) -> Result<Response, CommandError> {
    let begin = begin
        .and_then(|number| number.as_u64())
        .ok_or(Error::InvalidInput)?;
    let end = end
        .and_then(|number| number.as_u64())
        .ok_or(Error::InvalidInput)?;
    let profile = get_profile(&app, &profile).await?;
    let permit = RANGE_READERS
        .acquire()
        .await
        .map_err(|_| Error::StorageUnavailable)?;
    tauri::async_runtime::spawn_blocking(move || {
        let _permit = permit;
        pdf::read_range(&profile, &document_version, begin, end).map(Response::new)
    })
    .await
    .map_err(|_| CommandError::profile_unavailable())?
    .map_err(CommandError::from)
}
