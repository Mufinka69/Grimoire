use std::{env, path::PathBuf, process::Command};

fn build_local_tex_helper() {
    if env::var_os("CARGO_FEATURE_LOCAL_LATEX").is_none()
        || env::var("TARGET").as_deref() != Ok("x86_64-unknown-linux-gnu")
        || env::var("HOST").as_deref() != Ok("x86_64-unknown-linux-gnu")
    {
        return;
    }
    let source = "../tools/latex-p1/probe.c";
    println!("cargo:rerun-if-changed={source}");
    let output = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo output directory"));
    let status = Command::new("/usr/bin/cc")
        .args([
            "-static", "-O2", "-Wall", "-Wextra", "-Werror", source, "-o",
        ])
        .arg(output.join("mathnotes-tex-helper"))
        .status()
        .expect("compile the local LaTeX sandbox helper");
    assert!(status.success(), "local LaTeX helper build failed");
}

fn detect_frontend_kind() -> &'static str {
    println!("cargo:rerun-if-env-changed=TAURI_CONFIG");
    println!("cargo:rerun-if-changed=../dist/index.html");
    if let Ok(cfg) = env::var("TAURI_CONFIG") {
        let lower = cfg.to_ascii_lowercase();
        if lower.contains("frontenddist")
            || lower.contains("tests/desktop")
            || lower.contains("pdf-probe")
        {
            return "probe";
        }
    }
    if let Ok(html) = std::fs::read_to_string("../dist/index.html") {
        if html.contains("Odbiór IPC i CSP") || html.contains("probe.js") {
            return "probe";
        }
        if html.contains("<div id=\"root\">") {
            return "app";
        }
    }
    "dev"
}

fn main() {
    build_local_tex_helper();
    let frontend_kind = detect_frontend_kind();
    println!(
        "cargo:rustc-env=MATHNOTES_BUILD_MARKER=MATHNOTES_FRONTEND_KIND={frontend_kind};SCHEMA_VERSION=10;IPC_OLLAMA_STATUS=1"
    );
    let attributes =
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&[
            "library_list",
            "library_list_folders",
            "library_create_folder",
            "library_move_folder",
            "library_set_trashed",
            "library_list_trash",
            "library_rename_folder",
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
            "pdf_update_metadata",
            "pdf_get_position",
            "pdf_save_position",
            "pdf_list_anchors",
            "pdf_save_anchors",
            "tex_export",
            "tex_compile_available",
            "tex_compile_note",
            "tex_cancel_compile",
            "tex_read_artifact",
            "pdf_index_begin",
            "pdf_index_append",
            "pdf_index_cancel",
            "pdf_index_status",
            "pdf_search",
            "ipc_probe_denied",
            "job_start_demo",
            "job_attach",
            "job_cancel",
            "ai_credential_status",
            "ai_credential_set",
            "ai_credential_remove",
            "ai_ocr_catalog",
            "ai_ollama_status",
            "ai_ocr_prepare",
            "ai_ocr_estimate",
            "ai_ollama_discover",
            "ai_ocr_ollama_prepare_manifest",
            "ai_ocr_ollama_run",
            "ai_ocr_ollama_cancel",
            "ai_ocr_cloud_budget",
            "ai_ocr_cloud_prepare_manifest",
            "ai_ocr_cloud_run",
            "ai_ocr_cloud_cancel",
        ]));
    tauri_build::try_build(attributes).expect("could not prepare MathNotes Tauri build");
}
