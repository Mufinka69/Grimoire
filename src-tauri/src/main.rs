// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--print-build-info") {
        println!("{}", mathnotes_lib::BUILD_MARKER);
        return;
    }
    mathnotes_lib::run()
}
