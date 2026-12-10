fn main() {
    let attributes =
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&[
            "library_list",
            "library_list_folders",
            "library_create_folder",
            "library_move_folder",
            "library_create_note",
            "library_open_note",
            "library_save_note",
            "library_list_revisions",
            "library_restore_note",
            "library_search",
            "pdf_import",
            "pdf_cancel_import",
            "pdf_open",
            "pdf_read_range",
            "pdf_index_begin",
            "pdf_index_append",
            "pdf_index_cancel",
            "pdf_index_status",
            "pdf_search",
            "ipc_probe_denied",
            "job_start_demo",
            "job_attach",
            "job_cancel",
        ]));
    tauri_build::try_build(attributes).expect("could not prepare MathNotes Tauri build");
}
