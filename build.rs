// Content is embedded with `include_str!`/`include_dir!`; rebuild whenever any file under `content/` changes.
fn main() {
    println!("cargo:rerun-if-changed=content");
}
