use super::short_path_in;
use std::path::Path;

#[test]
fn the_home_folder_is_a_tilde_except_on_windows() {
    let home = Path::new("/home/anna");
    let data = home.join(".local").join("share").join("oh-my-deutsch");
    assert_eq!(short_path_in(&data, Some(home), false), "~/.local/share/oh-my-deutsch");
    assert_eq!(short_path_in(&data, Some(home), true), data.display().to_string());
}

#[test]
fn paths_outside_the_home_folder_stay_whole() {
    let path = Path::new("/opt/homebrew/bin/claude");
    assert_eq!(short_path_in(path, Some(Path::new("/home/anna")), false), "/opt/homebrew/bin/claude");
    assert_eq!(short_path_in(path, None, false), "/opt/homebrew/bin/claude");
}
