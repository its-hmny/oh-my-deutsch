//! Why recording failed, and what the learner can do about it on each system.

use gpui_kit::component::speech::SpeechError;

/// Windows' `E_ACCESSDENIED` as the audio input reports it: std's
/// "(os error N)" with the HRESULT as an `i32`. The text before it is in the
/// system's language, the number isn't.
const WINDOWS_ACCESS_DENIED: &str = "(os error -2147024891)";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    MacOs,
    Windows,
    Linux,
}

impl System {
    pub const fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::MacOs
        } else if cfg!(target_os = "windows") {
            Self::Windows
        } else {
            Self::Linux
        }
    }
}

/// What the learner sees when recording fails.
#[derive(Debug, PartialEq, Eq)]
pub struct MicHelp {
    pub text: String,
    /// A button that opens the system's microphone settings: its label and link.
    pub settings: Option<(&'static str, &'static str)>,
}

/// macOS reports denied access itself; on Windows it arrives as an input
/// error, recognized by its code. Linux has no per-app microphone access.
fn access_off(error: &SpeechError, system: System) -> bool {
    match error {
        SpeechError::PermissionDenied => true,
        SpeechError::Input(error) => system == System::Windows && format!("{error:#}").contains(WINDOWS_ACCESS_DENIED),
        _ => false,
    }
}

pub fn help(error: &SpeechError, system: System) -> MicHelp {
    let text = |text: &str| text.to_string();
    if access_off(error, system) {
        return match system {
            System::MacOs => MicHelp {
                text: text(
                    "Microphone access is off. Turn it on in System Settings › Privacy & Security › Microphone.",
                ),
                settings: Some((
                    "Open System Settings",
                    "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone",
                )),
            },
            System::Windows => MicHelp {
                text: text(
                    "Microphone access is off. Turn it on in Settings › Privacy & security › Microphone, \
                     including “Let desktop apps access your microphone”.",
                ),
                settings: Some(("Open Settings", "ms-settings:privacy-microphone")),
            },
            System::Linux => MicHelp { text: text("Microphone access is off."), settings: None },
        };
    }
    let text = match error {
        SpeechError::NoInputDevice => text("No microphone found."),
        other if system == System::Linux => {
            format!(
                "Recording failed: {other}. Check that a microphone is connected and selected in your sound settings."
            )
        }
        other => format!("Recording failed: {other}."),
    };
    MicHelp { text, settings: None }
}

#[cfg(test)]
#[path = "mic_tests.rs"]
mod tests;
