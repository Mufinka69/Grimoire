use std::io;

use serde::{Deserialize, Serialize};
use tauri::WebviewWindow;
use tokio::sync::Semaphore;

use crate::{CommandError, library};

#[cfg(target_os = "linux")]
mod linux;

const MAX_SOURCE_BYTES: usize = 1024 * 1024 + 4096;
static EXPORT_SLOT: Semaphore = Semaphore::const_new(1);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ExportInput {
    title: String,
    source: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Outcome {
    Saved,
    Cancelled,
}

#[derive(Debug, Eq, PartialEq)]
enum Error {
    InvalidInput,
    Busy,
    Unavailable,
    UnsafeDestination,
    DestinationChanged,
    #[cfg(target_os = "linux")]
    RecoveryAvailable,
    #[cfg(target_os = "linux")]
    RecoveryUncertain,
    #[cfg(target_os = "linux")]
    PublicationMoved,
    StorageFull,
    WriteFailed,
    SyncUncertain,
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::StorageFull => Self::StorageFull,
            io::ErrorKind::AlreadyExists => Self::DestinationChanged,
            _ => Self::WriteFailed,
        }
    }
}

impl From<Error> for CommandError {
    fn from(error: Error) -> Self {
        let (code, message) = match error {
            Error::InvalidInput => ("invalidInput", "Nieprawidłowy tytuł lub źródło LaTeX."),
            Error::Busy => ("busy", "Okno eksportu jest już otwarte."),
            Error::Unavailable => ("exportUnavailable", "Eksport .tex jest niedostępny."),
            Error::UnsafeDestination => (
                "unsafeDestination",
                "Wybierz zwykły plik w lokalnym katalogu.",
            ),
            Error::DestinationChanged => (
                "destinationChanged",
                "Plik lub jego katalog zmienił się po wyborze. Sprawdź cel i wybierz ponownie.",
            ),
            #[cfg(target_os = "linux")]
            Error::RecoveryAvailable => (
                "exportRecoveryAvailable",
                "Po drodze zmienił się cel eksportu. Poprzedni plik zachowano w tym samym katalogu pod nazwą .mathnotes-recovery-…",
            ),
            #[cfg(target_os = "linux")]
            Error::RecoveryUncertain => (
                "exportRecoveryAvailable",
                "Nie udało się potwierdzić trwałości podmiany. Przed ponowieniem sprawdź plik docelowy oraz ukryty plik .mathnotes-recovery-… w katalogu eksportu.",
            ),
            #[cfg(target_os = "linux")]
            Error::PublicationMoved => (
                "exportDestinationMoved",
                "Po zapisie zmieniła się ścieżka katalogu eksportu. Przed ponowieniem odszukaj przeniesiony katalog i sprawdź plik .tex oraz ewentualny ukryty plik .mathnotes-recovery-…",
            ),
            Error::StorageFull => ("storageFull", "Za mało miejsca na plik .tex."),
            Error::WriteFailed => ("exportFailed", "Nie udało się zapisać pliku .tex."),
            Error::SyncUncertain => (
                "exportUncertain",
                "Plik zapisano, ale nie udało się potwierdzić jego trwałości.",
            ),
        };
        Self {
            code,
            message: std::borrow::Cow::Borrowed(message),
            current: None,
        }
    }
}

fn suggested_name(title: &str) -> Result<String, Error> {
    let title = library::title(title).map_err(|_| Error::InvalidInput)?;
    let stem: String = title
        .chars()
        .map(|ch| {
            if matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                ch
            }
        })
        .collect();
    let stem = stem.trim_matches(['.', ' ']);
    let stem = if stem.is_empty() { "notatka" } else { stem };
    Ok(if stem.to_ascii_lowercase().ends_with(".tex") {
        stem.to_owned()
    } else {
        format!("{stem}.tex")
    })
}

#[tauri::command]
pub(crate) async fn tex_export(
    window: WebviewWindow,
    input: ExportInput,
) -> Result<Outcome, CommandError> {
    if input.source.len() > MAX_SOURCE_BYTES || input.source.contains('\0') {
        return Err(Error::InvalidInput.into());
    }
    let filename = suggested_name(&input.title)?;
    let _slot = EXPORT_SLOT.try_acquire().map_err(|_| Error::Busy)?;
    #[cfg(target_os = "linux")]
    let result = linux::export(window, filename, input.source).await;
    #[cfg(not(target_os = "linux"))]
    let result = {
        let _ = (window, filename);
        Err(Error::Unavailable)
    };
    Ok(result?)
}
