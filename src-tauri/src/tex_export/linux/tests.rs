use std::{fs, os::unix::fs::symlink};

use super::*;

const LATEX: &str = "\\documentclass{article}\n\\begin{document}\nŁódź $a^2$.\n\\end{document}\n";

#[test]
fn exports_utf8_and_replaces_only_after_confirmation() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("Notatka");
    let output = path.with_extension("tex");
    Destination::prepare(path.clone())
        .unwrap()
        .publish(LATEX.as_bytes(), false)
        .unwrap();
    assert_eq!(fs::read_to_string(&output).unwrap(), LATEX);

    let replacement = "\\documentclass{article}\n\\begin{document}zmiana\\end{document}\n";
    let refused = Destination::prepare(path.clone())
        .unwrap()
        .publish(replacement.as_bytes(), false);
    assert_eq!(refused, Err(Error::DestinationChanged));
    assert_eq!(fs::read_to_string(&output).unwrap(), LATEX);

    Destination::prepare(path)
        .unwrap()
        .publish(replacement.as_bytes(), true)
        .unwrap();
    assert_eq!(fs::read_to_string(&output).unwrap(), replacement);
    assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 1);
}

#[test]
fn new_or_changed_destination_and_symlinks_are_never_followed() {
    let temp = tempfile::tempdir().unwrap();
    let output = temp.path().join("notatka.TEX");
    let absent = Destination::prepare(output.clone()).unwrap();
    fs::write(&output, "nowy").unwrap();
    assert_eq!(
        absent.publish(LATEX.as_bytes(), false),
        Err(Error::DestinationChanged)
    );
    assert_eq!(fs::read_to_string(&output).unwrap(), "nowy");

    let previous = Destination::prepare(output.clone()).unwrap();
    fs::write(&output, "zmieniony").unwrap();
    assert_eq!(
        previous.publish(LATEX.as_bytes(), true),
        Err(Error::DestinationChanged)
    );
    assert_eq!(fs::read_to_string(&output).unwrap(), "zmieniony");

    let link = temp.path().join("skrót.tex");
    symlink(&output, &link).unwrap();
    assert!(matches!(
        Destination::prepare(link),
        Err(Error::UnsafeDestination)
    ));
    assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 2);
}

#[test]
fn exchange_keeps_displaced_bytes_if_the_target_changed_at_publication() {
    let temp = tempfile::tempdir().unwrap();
    let output = temp.path().join("notatka.tex");
    fs::write(&output, "do zastąpienia").unwrap();
    let prepared = Destination::prepare(output.clone()).unwrap();
    fs::write(&output, "konkurencyjny zapis zachowany").unwrap();
    let recovery = OsString::from(".mathnotes-recovery-proof.tex");
    let staged = temp.path().join(&recovery);
    fs::write(&staged, LATEX).unwrap();
    assert_eq!(
        prepared.exchange_confirmed(&recovery),
        Err(Error::RecoveryAvailable)
    );
    assert_eq!(fs::read_to_string(output).unwrap(), LATEX);
    assert_eq!(
        fs::read_to_string(staged).unwrap(),
        "konkurencyjny zapis zachowany"
    );
}

#[test]
fn rejects_a_parent_directory_replaced_after_selection_and_can_retry() {
    let temp = tempfile::tempdir().unwrap();
    let selected = temp.path().join("wybrany");
    let moved = temp.path().join("przeniesiony");
    fs::create_dir(&selected).unwrap();
    let output = selected.join("notatka.tex");
    fs::write(&output, "poprzedni").unwrap();
    let prepared = Destination::prepare(output.clone()).unwrap();

    fs::rename(&selected, &moved).unwrap();
    fs::create_dir(&selected).unwrap();
    assert_eq!(
        prepared.publish(LATEX.as_bytes(), true),
        Err(Error::DestinationChanged)
    );
    assert!(!output.exists());
    assert_eq!(
        fs::read_to_string(moved.join("notatka.tex")).unwrap(),
        "poprzedni"
    );
    assert_eq!(fs::read_dir(&moved).unwrap().count(), 1);

    Destination::prepare(output.clone())
        .unwrap()
        .publish(LATEX.as_bytes(), false)
        .unwrap();
    assert_eq!(fs::read_to_string(output).unwrap(), LATEX);
}

#[test]
fn exchange_keeps_both_versions_when_the_parent_moves_at_publication() {
    let temp = tempfile::tempdir().unwrap();
    let selected = temp.path().join("wybrany");
    let moved = temp.path().join("przeniesiony");
    fs::create_dir(&selected).unwrap();
    let output = selected.join("notatka.tex");
    fs::write(&output, "poprzedni").unwrap();
    let prepared = Destination::prepare(output.clone()).unwrap();
    let recovery = OsString::from(".mathnotes-recovery-proof.tex");
    fs::write(selected.join(&recovery), LATEX).unwrap();

    fs::rename(&selected, &moved).unwrap();
    fs::create_dir(&selected).unwrap();
    assert_eq!(
        prepared.exchange_confirmed(&recovery),
        Err(Error::PublicationMoved)
    );
    assert!(!output.exists());
    assert_eq!(
        fs::read_to_string(moved.join("notatka.tex")).unwrap(),
        LATEX
    );
    assert_eq!(
        fs::read_to_string(moved.join(&recovery)).unwrap(),
        "poprzedni"
    );
}
