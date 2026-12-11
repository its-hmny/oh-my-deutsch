// The content is embedded with `include_str!`/`include_dir!`; rebuild whenever any of it changes.
fn main() {
    for dir in ["lessons", "drills", "chat"] {
        println!("cargo:rerun-if-changed={dir}");
    }
}
