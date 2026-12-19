pub mod ai;
mod job_commands;
mod jobs;
mod latex;
mod latex_commands;
mod library;
mod library_commands;
mod pdf;
mod pdf_commands;
mod pdf_index;
mod pdf_index_commands;
mod pdf_reader;
mod storage;
mod tex_export;

use std::borrow::Cow;

use library_commands::ProfileState;
use serde::Serialize;

/// Compile-time build marker kept in `.rodata` so local launchers can distinguish
/// a real MathNotes binary from a test probe build (`tests/desktop`) statically.
pub const BUILD_MARKER: &str = env!("MATHNOTES_BUILD_MARKER");

#[derive(Clone, Serialize)]
struct CommandError {
    code: &'static str,
    message: Cow<'static, str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    current: Option<Box<library::Note>>,
}

impl From<storage::ProfileError> for CommandError {
    fn from(error: storage::ProfileError) -> Self {
        match error {
            storage::ProfileError::NewerSchema => Self {
                code: "newerSchema",
                message: Cow::Borrowed("Profil wymaga nowszej wersji MathNotes."),
                current: None,
            },
            storage::ProfileError::Locked => Self {
                code: "profileLocked",
                message: Cow::Borrowed(
                    "Użyj wcześniej otwartego okna MathNotes i spróbuj ponownie.",
                ),
                current: None,
            },
            storage::ProfileError::InvalidSchema => {
                eprintln!("[mathnotes] profile error: {error}");
                Self {
                    code: "invalidSchema",
                    message: Cow::Borrowed(
                        "Schemat lokalnego profilu MathNotes jest niezgodny lub uszkodzony (błąd weryfikacji historii migracji SQLite).",
                    ),
                    current: None,
                }
            }
            storage::ProfileError::UnsafePath => {
                eprintln!("[mathnotes] profile error: {error}");
                Self {
                    code: "unsafePath",
                    message: Cow::Borrowed(
                        "Katalog lub plik lokalnego profilu MathNotes ma nieprawidłowe uprawnienia albo nie jest zwykłym plikiem.",
                    ),
                    current: None,
                }
            }
            storage::ProfileError::Io(ref io_err) => {
                eprintln!("[mathnotes] profile error: {error}");
                Self {
                    code: "profileUnavailable",
                    message: Cow::Owned(format!(
                        "Nie można otworzyć lokalnego profilu MathNotes (błąd I/O: {:?}).",
                        io_err.kind()
                    )),
                    current: None,
                }
            }
            storage::ProfileError::Sqlite(ref sql_err) => {
                eprintln!("[mathnotes] profile error: {error}");
                let detail = sql_err
                    .sqlite_error_code()
                    .map(|code| format!("{code:?}"))
                    .unwrap_or_else(|| "błąd bazy".to_owned());
                Self {
                    code: "profileUnavailable",
                    message: Cow::Owned(format!(
                        "Nie można otworzyć lokalnego profilu MathNotes (SQLite: {detail})."
                    )),
                    current: None,
                }
            }
        }
    }
}

impl CommandError {
    fn profile_unavailable() -> Self {
        Self {
            code: "profileUnavailable",
            message: Cow::Borrowed("Nie można otworzyć lokalnego profilu MathNotes."),
            current: None,
        }
    }
}

#[tauri::command]
fn ipc_probe_denied() {}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(ProfileState::new())
        .manage(jobs::Jobs::default())
        .manage(pdf_commands::PdfImports::default())
        .manage(latex::Compiler::default())
        .manage(std::sync::Arc::new(
            ai::secrets::SystemCredentialStore::default(),
        ))
        .manage(std::sync::Arc::new(
            ai::ocr_commands::CloudOcrState::default(),
        ))
        .manage(std::sync::Arc::new(
            ai::ocr_commands::LocalOllamaOcrState::default(),
        ))
        .invoke_handler(tauri::generate_handler![
            library_commands::library_list,
            library_commands::library_list_folders,
            library_commands::library_create_folder,
            library_commands::library_move_folder,
            library_commands::library_set_trashed,
            library_commands::library_list_trash,
            library_commands::library_rename_folder,
            library_commands::library_create_note,
            library_commands::library_open_note,
            library_commands::library_save_note,
            library_commands::library_list_revisions,
            library_commands::library_restore_note,
            library_commands::library_search,
            pdf_commands::pdf_import,
            pdf_commands::pdf_cancel_import,
            pdf_commands::pdf_open,
            pdf_commands::pdf_read_range,
            pdf_commands::pdf_update_metadata,
            pdf_commands::pdf_get_position,
            pdf_commands::pdf_save_position,
            pdf_commands::pdf_list_anchors,
            pdf_commands::pdf_save_anchors,
            tex_export::tex_export,
            latex_commands::tex_compile_available,
            latex_commands::tex_compile_note,
            latex_commands::tex_cancel_compile,
            latex_commands::tex_read_artifact,
            pdf_index_commands::pdf_index_begin,
            pdf_index_commands::pdf_index_append,
            pdf_index_commands::pdf_index_cancel,
            pdf_index_commands::pdf_index_status,
            pdf_index_commands::pdf_search,
            ipc_probe_denied,
            job_commands::job_start_demo,
            job_commands::job_attach,
            job_commands::job_cancel,
            ai::secrets_commands::ai_credential_status,
            ai::secrets_commands::ai_credential_set,
            ai::secrets_commands::ai_credential_remove,
            ai::ocr_commands::ai_ocr_catalog,
            ai::ocr_commands::ai_ollama_status,
            ai::ocr_commands::ai_ocr_prepare,
            ai::ocr_commands::ai_ocr_estimate,
            ai::ocr_commands::ai_ollama_discover,
            ai::ocr_commands::ai_ocr_ollama_prepare_manifest,
            ai::ocr_commands::ai_ocr_ollama_run,
            ai::ocr_commands::ai_ocr_ollama_cancel,
            ai::ocr_commands::ai_ocr_cloud_budget,
            ai::ocr_commands::ai_ocr_cloud_prepare_manifest,
            ai::ocr_commands::ai_ocr_cloud_run,
            ai::ocr_commands::ai_ocr_cloud_cancel,
        ])
        .run(tauri::generate_context!())
        .expect("error while running MathNotes");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_errors_map_to_distinct_typed_command_errors() {
        let invalid = CommandError::from(storage::ProfileError::InvalidSchema);
        assert_eq!(invalid.code, "invalidSchema");
        assert!(invalid.message.contains("migracji SQLite"));

        let unsafe_path = CommandError::from(storage::ProfileError::UnsafePath);
        assert_eq!(unsafe_path.code, "unsafePath");
        assert!(unsafe_path.message.contains("uprawnienia"));

        let newer = CommandError::from(storage::ProfileError::NewerSchema);
        assert_eq!(newer.code, "newerSchema");

        let locked = CommandError::from(storage::ProfileError::Locked);
        assert_eq!(locked.code, "profileLocked");

        let io_err = CommandError::from(storage::ProfileError::Io(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "denied",
        )));
        assert_eq!(io_err.code, "profileUnavailable");
        assert!(io_err.message.contains("PermissionDenied"));

        assert!(BUILD_MARKER.contains(&format!("SCHEMA_VERSION={};", storage::SCHEMA_VERSION)));
        assert!(BUILD_MARKER.contains("IPC_OLLAMA_STATUS=1"));
    }
}
