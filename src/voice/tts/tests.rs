use super::*;

#[test]
fn strips_markdown_and_emoji() {
    assert_eq!(speakable("**Super!** 😀 Das ist _toll_."), "Super! Das ist toll.");
    assert_eq!(speakable("# Titel\n- Punkt"), "Titel - Punkt");
}

#[test]
fn reads_abbreviations_in_full() {
    assert_eq!(speakable("Obst, z. B. Äpfel, usw."), "Obst, zum Beispiel Äpfel, und so weiter");
    assert_eq!(speakable("Das kostet ca. 5 Euro."), "Das kostet circa 5 Euro.");
    assert_eq!(speakable("Na ja… vielleicht"), "Na ja, vielleicht");
}

#[test]
fn slower_is_two_steps_down() {
    assert_eq!(Pace::NORMAL.slower().label, "0.8×");
    assert_eq!(Pace::SLOWEST.slower(), Pace::SLOWEST);
}

#[test]
fn leaves_plain_german_alone() {
    let text = "Möchten Sie auch ein Stück Kuchen? Gern, mit Sahne.";
    assert_eq!(speakable(text), text);
}
