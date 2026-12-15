use super::prefers_x11;

#[test]
fn gnome_goes_through_xwayland_for_its_title_bar() {
    assert!(prefers_x11(Some("ubuntu:GNOME"), true));
    assert!(prefers_x11(Some("GNOME"), true));
    assert!(prefers_x11(Some("GNOME-Classic:GNOME"), true));
}

#[test]
fn other_desktops_stay_on_wayland() {
    assert!(!prefers_x11(Some("KDE"), true));
    assert!(!prefers_x11(Some("sway"), true));
    assert!(!prefers_x11(None, true));
}

#[test]
fn gnome_without_xwayland_stays_on_wayland() {
    assert!(!prefers_x11(Some("ubuntu:GNOME"), false));
}
