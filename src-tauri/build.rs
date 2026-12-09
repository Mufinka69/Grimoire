fn main() {
    let attributes =
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&[
            "library_list",
            "ipc_probe_denied",
            "job_start_demo",
            "job_attach",
            "job_cancel",
        ]));
    tauri_build::try_build(attributes).expect("could not prepare MathNotes Tauri build");
}
