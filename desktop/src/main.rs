// Windows: no console window next to the app. Debug builds keep it for `eprintln!`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    oh_my_deutsch::run();
}
