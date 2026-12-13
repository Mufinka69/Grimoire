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

use library_commands::ProfileState;
use serde::Serialize;

#[derive(Clone, Serialize)]
struct CommandError {
    code: &'static str,
    message: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    current: Option<Box<library::Note>>,
}

impl From<storage::ProfileError> for CommandError {
    fn from(error: storage::ProfileError) -> Self {
        match error {
            storage::ProfileError::NewerSchema => Self {
                code: "newerSchema",
                message: "Profil wymaga nowszej wersji MathNotes.",
                current: None,
            },
            storage::ProfileError::Locked => Self {
                code: "profileLocked",
                message: "Użyj wcześniej otwartego okna MathNotes i spróbuj ponownie.",
                current: None,
            },
            _ => Self::profile_unavailable(),
        }
    }
}

impl CommandError {
    fn profile_unavailable() -> Self {
        Self {
            code: "profileUnavailable",
            message: "Nie można otworzyć lokalnego profilu MathNotes.",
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
        .manage(ai::secrets::SystemCredentialStore::default())
        .manage(std::sync::Arc::new(
            ai::ocr_commands::LocalOllamaOcrState::default(),
        ))
        .invoke_handler(tauri::generate_handler![
            library_commands::library_list,
            library_commands::library_list_folders,
            library_commands::library_create_folder,
            library_commands::library_move_folder,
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
        ])
        .run(tauri::generate_context!())
        .expect("error while running MathNotes");
}
