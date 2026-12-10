mod job_commands;
mod jobs;
mod library;
mod library_commands;
mod storage;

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
            ipc_probe_denied,
            job_commands::job_start_demo,
            job_commands::job_attach,
            job_commands::job_cancel,
        ])
        .run(tauri::generate_context!())
        .expect("error while running MathNotes");
}
