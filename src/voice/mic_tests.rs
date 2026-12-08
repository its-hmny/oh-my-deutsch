use super::*;

/// The input error Windows gives when microphone access is off, here in German.
fn windows_denied() -> SpeechError {
    SpeechError::input(std::io::Error::other("Zugriff verweigert (os error -2147024891)"))
}

#[test]
fn macos_points_to_system_settings() {
    let help = help(&SpeechError::PermissionDenied, System::MacOs);
    assert!(help.text.contains("System Settings › Privacy & Security › Microphone"));
    assert_eq!(help.settings.map(|(label, _)| label), Some("Open System Settings"));
}

#[test]
fn windows_recognizes_denied_access_in_any_language() {
    let help = help(&windows_denied(), System::Windows);
    assert!(help.text.contains("Let desktop apps access your microphone"));
    assert_eq!(help.settings, Some(("Open Settings", "ms-settings:privacy-microphone")));
}

#[test]
fn other_input_errors_are_not_denied_access() {
    let failed = SpeechError::input(std::io::Error::other("device unplugged"));
    assert_eq!(help(&failed, System::Windows).settings, None);
    assert_eq!(help(&windows_denied(), System::MacOs).settings, None);
}

#[test]
fn linux_suggests_the_sound_settings() {
    let failed = SpeechError::input(std::io::Error::other("device busy"));
    let help = help(&failed, System::Linux);
    assert!(help.text.starts_with("Recording failed: audio input failed: device busy."));
    assert!(help.text.contains("sound settings"));
    assert_eq!(help.settings, None);
}

#[test]
fn no_microphone_reads_the_same_everywhere() {
    for system in [System::MacOs, System::Windows, System::Linux] {
        assert_eq!(
            help(&SpeechError::NoInputDevice, system),
            MicHelp { text: "No microphone found.".into(), settings: None }
        );
    }
}
