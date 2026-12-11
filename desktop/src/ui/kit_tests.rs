use super::short_path_in;
use std::path::Path;

#[test]
fn the_home_folder_is_a_tilde_except_on_windows() {
    // Written out, not joined: `join` would use `\` when the tests run on Windows.
    let (home, data) = (Path::new("/home/anna"), Path::new("/home/anna/.local/share/oh-my-deutsch"));
    assert_eq!(short_path_in(data, Some(home), false), "~/.local/share/oh-my-deutsch");
    assert_eq!(short_path_in(data, Some(home), true), "/home/anna/.local/share/oh-my-deutsch");
}

#[test]
fn paths_outside_the_home_folder_stay_whole() {
    let path = Path::new("/opt/homebrew/bin/claude");
    assert_eq!(short_path_in(path, Some(Path::new("/home/anna")), false), "/opt/homebrew/bin/claude");
    assert_eq!(short_path_in(path, None, false), "/opt/homebrew/bin/claude");
}
