use serde::Serialize;

#[derive(Debug, Serialize)]
pub(crate) struct LibraryItem {
    id: &'static str,
    title: &'static str,
    kind: &'static str,
}

pub(crate) fn list() -> Vec<LibraryItem> {
    vec![LibraryItem {
        id: "sample-note",
        title: "Granice ciągów",
        kind: "note",
    }]
}
