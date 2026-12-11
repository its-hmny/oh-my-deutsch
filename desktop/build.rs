// The content crate (../content/) embeds the content and rebuilds when it changes. The store embeds
// ../migrations/ with `include_dir!`, which doesn't tell Cargo, so rebuild when it changes.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../migrations");
    #[cfg(windows)]
    windows_resources();
}

/// Gives the .exe its icon and the name Explorer and Task Manager show. GPUI uses icon 1 for the
/// window and the taskbar, so without it they show Windows' generic one.
#[cfg(windows)]
fn windows_resources() {
    use std::{env, fs, path::Path};

    let icon = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("packaging/windows/oh-my-deutsch.ico");
    println!("cargo:rerun-if-changed={}", icon.display());

    let version = env!("CARGO_PKG_VERSION");
    let numbers = version.split(['.', '-']).take(3).collect::<Vec<_>>().join(",");
    let rc = format!(
        r#"#include <winver.h>
1 ICON "{icon}"
VS_VERSION_INFO VERSIONINFO
FILEVERSION {numbers},0
PRODUCTVERSION {numbers},0
FILEOS VOS_NT_WINDOWS32
FILETYPE VFT_APP
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "Enea Guidi"
      VALUE "FileDescription", "Oh My Deutsch"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "oh-my-deutsch"
      VALUE "OriginalFilename", "oh-my-deutsch.exe"
      VALUE "ProductName", "Oh My Deutsch"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#,
        icon = icon.display().to_string().replace('\\', "\\\\"),
    );
    let path = Path::new(&env::var("OUT_DIR").unwrap()).join("oh-my-deutsch.rc");
    fs::write(&path, rc).unwrap();
    // Required: a release without its icon should fail to build, not ship.
    embed_resource::compile(&path, embed_resource::NONE).manifest_required().unwrap();
}
