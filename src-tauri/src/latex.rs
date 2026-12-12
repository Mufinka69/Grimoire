use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[cfg(all(
    feature = "local-latex",
    target_os = "linux",
    target_arch = "x86_64",
    target_env = "gnu"
))]
mod arch;

const MAX_SOURCE: usize = 1024 * 1024;
const MAX_PDF: usize = 32 * 1024 * 1024;
const MAX_RANGE: usize = 1024 * 1024;
const PREAMBLE: &str = include_str!("../../src/features/editor/note-preamble.tex");

#[derive(Clone, Copy, Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Phase {
    Preparing,
    #[allow(dead_code, reason = "produced only by the optional Arch adapter")]
    Compiling,
    CheckingPdf,
}

#[derive(Debug)]
pub(crate) enum Error {
    Unavailable,
    InvalidInput,
    Busy,
    NotFound,
    Cancelled,
    #[allow(dead_code, reason = "produced only by the optional Arch adapter")]
    Timeout,
    Isolation,
    #[allow(dead_code, reason = "produced only by the optional Arch adapter")]
    Typesetting(String),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Request {
    pub(crate) operation_id: String,
    pub(crate) note_id: String,
    pub(crate) generation: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Artifact {
    id: String,
    note_id: String,
    generation: i64,
    byte_length: usize,
}

struct Work {
    id: Uuid,
    cancelled: Arc<AtomicBool>,
}

#[derive(Default)]
struct State {
    active: Option<Work>,
    artifact: Option<(Uuid, Vec<u8>)>,
    cleanup_uncertain: bool,
}

#[derive(Clone, Default)]
pub(crate) struct Compiler(Arc<Mutex<State>>);

impl Compiler {
    pub(crate) fn available() -> bool {
        #[cfg(all(
            feature = "local-latex",
            target_os = "linux",
            target_arch = "x86_64",
            target_env = "gnu"
        ))]
        {
            arch::profile().is_ok()
        }
        #[cfg(not(all(
            feature = "local-latex",
            target_os = "linux",
            target_arch = "x86_64",
            target_env = "gnu"
        )))]
        {
            false
        }
    }

    pub(crate) fn run(
        &self,
        request: Request,
        source: &str,
        report: impl Fn(Phase),
    ) -> Result<Artifact, Error> {
        if source.len() > MAX_SOURCE || request.generation < 0 {
            return Err(Error::InvalidInput);
        }
        let id = uuid(&request.operation_id)?;
        let cancelled = self.reserve(id)?;
        report(Phase::Preparing);
        let result = run_local(&standalone(source), &cancelled, &report);
        report(Phase::CheckingPdf);
        let mut state = self.0.lock().map_err(|_| Error::Unavailable)?;
        state.active = None;
        if matches!(result, Err(Error::Isolation)) {
            state.cleanup_uncertain = true;
            return Err(Error::Isolation);
        }
        if cancelled.load(Ordering::Acquire) {
            return Err(Error::Cancelled);
        }
        let bytes = result?;
        if !bytes.starts_with(b"%PDF-") || bytes.len() > MAX_PDF {
            return Err(Error::InvalidInput);
        }
        let artifact = Artifact {
            id: id.to_string(),
            note_id: request.note_id,
            generation: request.generation,
            byte_length: bytes.len(),
        };
        state.artifact = Some((id, bytes));
        Ok(artifact)
    }

    fn reserve(&self, id: Uuid) -> Result<Arc<AtomicBool>, Error> {
        let mut state = self.0.lock().map_err(|_| Error::Unavailable)?;
        if state.active.is_some() {
            return Err(Error::Busy);
        }
        if state.cleanup_uncertain {
            return Err(Error::Isolation);
        }
        if state
            .artifact
            .as_ref()
            .is_some_and(|(artifact_id, _)| *artifact_id == id)
        {
            return Err(Error::InvalidInput);
        }
        let cancelled = Arc::new(AtomicBool::new(false));
        state.active = Some(Work {
            id,
            cancelled: Arc::clone(&cancelled),
        });
        Ok(cancelled)
    }

    pub(crate) fn cancel(&self, operation_id: &str) -> Result<(), Error> {
        let id = uuid(operation_id)?;
        let state = self.0.lock().map_err(|_| Error::Unavailable)?;
        if let Some(active) = &state.active
            && active.id == id
        {
            active.cancelled.store(true, Ordering::Release);
        }
        Ok(())
    }

    pub(crate) fn read(
        &self,
        artifact_id: &str,
        begin: usize,
        end: usize,
    ) -> Result<Vec<u8>, Error> {
        let id = uuid(artifact_id)?;
        let state = self.0.lock().map_err(|_| Error::Unavailable)?;
        let (_, bytes) = state
            .artifact
            .as_ref()
            .filter(|(stored, _)| *stored == id)
            .ok_or(Error::NotFound)?;
        if end <= begin || end - begin > MAX_RANGE || end > bytes.len() {
            return Err(Error::InvalidInput);
        }
        Ok(bytes[begin..end].to_vec())
    }
}

fn uuid(raw: &str) -> Result<Uuid, Error> {
    let id = Uuid::try_parse(raw).map_err(|_| Error::InvalidInput)?;
    if raw.len() != 36 || id.get_version_num() != 4 || raw != id.to_string() {
        return Err(Error::InvalidInput);
    }
    Ok(id)
}

pub(crate) fn standalone(source: &str) -> String {
    let visible: String = source
        .lines()
        .map(|line| {
            let mut escaped = false;
            let end = line.bytes().position(|byte| {
                let comment = byte == b'%' && !escaped;
                escaped = byte == b'\\' && !escaped;
                comment
            });
            &line[..end.unwrap_or(line.len())]
        })
        .collect::<Vec<_>>()
        .join("\n");
    let line_starts = std::iter::once(visible.as_str()).chain(
        visible
            .match_indices('\n')
            .map(|(index, _)| &visible[index + 1..]),
    );
    let class = line_starts.clone().any(|line| {
        line.trim_start_matches([' ', '\t'])
            .strip_prefix("\\documentclass")
            .is_some_and(|rest| rest.trim_start().starts_with(['[', '{']))
    });
    let begin = line_starts.into_iter().any(|line| {
        line.trim_start_matches([' ', '\t'])
            .strip_prefix("\\begin")
            .is_some_and(|rest| rest.trim_start().starts_with("{document}"))
    });
    let end = visible.match_indices("\\end").any(|(index, command)| {
        visible[index + command.len()..]
            .trim_start()
            .starts_with("{document}")
    });
    if class || (begin && end) {
        return source.to_owned();
    }
    format!("{PREAMBLE}{source}\n\\end{{document}}\n")
}

fn run_local(
    source: &str,
    cancelled: &AtomicBool,
    report: &impl Fn(Phase),
) -> Result<Vec<u8>, Error> {
    #[cfg(all(
        feature = "local-latex",
        target_os = "linux",
        target_arch = "x86_64",
        target_env = "gnu"
    ))]
    {
        arch::compile(source, cancelled, report)
    }
    #[cfg(not(all(
        feature = "local-latex",
        target_os = "linux",
        target_arch = "x86_64",
        target_env = "gnu"
    )))]
    {
        let _ = (source, cancelled, report);
        Err(Error::Unavailable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_source_is_unchanged_and_a_commented_class_does_not_prevent_a_wrapper() {
        let complete = "\\documentclass{article}\n\\begin{document}\nŁódź\n\\end{document}";
        assert_eq!(standalone(complete), complete);
        let multiline = include_str!("../../tests/fixtures/latex/multiline.tex");
        assert_eq!(standalone(multiline), multiline);
        let custom_class = "\\begin % komentarz\n{document}\nŁódź\n\\end\n{document}";
        assert_eq!(standalone(custom_class), custom_class);
        let fragment = "% \\documentclass{article}\nZażółć $x^2$.";
        assert_eq!(
            standalone(fragment),
            format!("{PREAMBLE}{fragment}\n\\end{{document}}\n")
        );
        let example = "Przykład: \\verb|\\documentclass{article}|.";
        assert!(standalone(example).starts_with(PREAMBLE));
    }

    #[test]
    fn cancel_only_targets_the_active_operation_and_does_not_release_the_slot() {
        let compiler = Compiler::default();
        let id = Uuid::new_v4();
        let cancelled = compiler.reserve(id).unwrap();
        compiler.cancel(&Uuid::new_v4().to_string()).unwrap();
        assert!(!cancelled.load(Ordering::Acquire));
        compiler.cancel(&id.to_string()).unwrap();
        assert!(cancelled.load(Ordering::Acquire));
        assert!(matches!(compiler.reserve(Uuid::new_v4()), Err(Error::Busy)));
    }

    #[test]
    fn read_matches_one_result_and_a_bounded_range() {
        let compiler = Compiler::default();
        let id = Uuid::new_v4();
        compiler.0.lock().unwrap().artifact = Some((id, b"%PDF-".to_vec()));
        assert_eq!(compiler.read(&id.to_string(), 1, 4).unwrap(), b"PDF");
        assert!(matches!(
            compiler.read(&id.to_string(), 4, 6),
            Err(Error::InvalidInput)
        ));
        assert!(matches!(
            compiler.read(&Uuid::new_v4().to_string(), 0, 3),
            Err(Error::NotFound)
        ));
    }

    #[cfg(all(
        feature = "local-latex",
        target_os = "linux",
        target_arch = "x86_64",
        target_env = "gnu"
    ))]
    #[test]
    #[ignore = "needs the pinned Arch profile, bubblewrap and a real systemd user manager"]
    fn arch_profile_runs_saved_source_and_cancels_the_sandbox() {
        use std::{sync::mpsc, thread, time::Duration};

        let compiler = Compiler::default();
        let note_id = Uuid::new_v4().to_string();
        let request = |id: Uuid, generation| Request {
            operation_id: id.to_string(),
            note_id: note_id.clone(),
            generation,
        };
        let id = Uuid::new_v4();
        let source = r"Zażółć gęślą jaźń. \[\int_0^1 x^2\,dx=\frac13.\]";
        let artifact = compiler.run(request(id, 3), source, |_| {}).unwrap();
        assert_eq!(
            (artifact.note_id.as_str(), artifact.generation),
            (note_id.as_str(), 3)
        );
        assert_eq!(compiler.read(&artifact.id, 0, 5).unwrap(), b"%PDF-");
        let failed = compiler.run(
            request(Uuid::new_v4(), 4),
            r"\nieznanemakroMathNotes",
            |_| {},
        );
        assert!(
            matches!(failed, Err(Error::Typesetting(log)) if log.contains("Undefined control sequence"))
        );
        let (ready, wait) = mpsc::channel();
        let id = Uuid::new_v4();
        let background = compiler.clone();
        let input = request(id, 5);
        let cancelled = thread::spawn(move || {
            background.run(input, r"\loop\iftrue\repeat", |phase| {
                if phase == Phase::Compiling {
                    let _ = ready.send(());
                }
            })
        });
        wait.recv_timeout(Duration::from_secs(8)).unwrap();
        thread::sleep(Duration::from_millis(850));
        compiler.cancel(&id.to_string()).unwrap();
        assert!(matches!(cancelled.join().unwrap(), Err(Error::Cancelled)));
        assert_eq!(compiler.read(&artifact.id, 0, 5).unwrap(), b"%PDF-");
        assert!(
            compiler
                .run(
                    request(Uuid::new_v4(), 6),
                    include_str!("../../tests/fixtures/latex/multiline.tex"),
                    |_| {}
                )
                .is_ok()
        );
    }
}
