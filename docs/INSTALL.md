# Installing Oh My Deutsch

Download the file for your system from the
[latest release](https://github.com/its-hmny/oh-my-deutsch/releases/latest):

| System | File | |
| --- | --- | --- |
| macOS, Apple Silicon (M1 or later) | `oh-my-deutsch-X.Y.Z-macos-arm64.dmg` | [macOS](#macos) |
| Windows 10 or 11, 64-bit | `oh-my-deutsch-X.Y.Z-windows-x64-setup.exe` | [Windows](#windows) |
| Windows, without installing | `oh-my-deutsch-X.Y.Z-windows-x64-portable.zip` | [Portable](#portable-zip) |
| Debian, Ubuntu and their derivatives, 64-bit | `oh-my-deutsch_X.Y.Z_amd64.deb` | [.deb](#deb-debian-ubuntu) |
| Other Linux, 64-bit | `oh-my-deutsch-X.Y.Z-linux-x64.tar.gz` | [Tarball](#tarball-any-distribution) |

Intel Macs and ARM Linux aren't supported yet.

## What you need

**Lessons, Drills and Progress work right away**, offline, with nothing else
installed.

**Conversation and Voice** run on a chat model on your computer, so nothing
you write or say leaves it. The first time you open either, it offers a
one-time download of the model (Gemma 4 E4B, about 4.6 GB); Settings → Chat model
shows it and can remove it. The model needs about 7 GB of free memory while a
chat is open.

If your computer struggles with it, or you want sharper feedback, Settings →
Chat model can use **Claude** (Anthropic) or **ChatGPT** (OpenAI) instead, with
an API key from your own account; the providers charge per use, and each chat
shows how many tokens it used. The key is kept in your system keychain (on
Linux, the Secret Service: GNOME Keyring or KWallet). With a cloud model, what
you write or say in a chat is sent to that provider; speech is still turned into
text on your computer. The first time you open Voice, it also offers a one-time download
of its speech models (about 600 MB).

## The warnings, and why

Oh My Deutsch is a personal project and isn't signed with a paid Apple or
Microsoft certificate. So the first time you open it, macOS and Windows warn
that they can't check who made it. The steps below get you past that once per
version. If you want to be sure the file is the one published, compare its
checksum with the one in `SHA256SUMS.txt` on the release page:

```sh
shasum -a 256 oh-my-deutsch-X.Y.Z-macos-arm64.dmg        # macOS
sha256sum -c --ignore-missing SHA256SUMS.txt             # Linux, in the download folder
```

```powershell
Get-FileHash .\oh-my-deutsch-X.Y.Z-windows-x64-setup.exe  # Windows (PowerShell)
```

## macOS

1. Open the `.dmg` and drag **Oh My Deutsch** onto **Applications**. Then eject
   the disk image (the ⏏ next to it in Finder).
2. Open Oh My Deutsch from Applications. macOS says it can't verify the app:
   click **Done** (not Move to Trash).
3. Open **System Settings → Privacy & Security** and scroll down to Security.
   Next to "Oh My Deutsch was blocked to protect your Mac", click
   **Open Anyway**, then confirm with your password or Touch ID and click
   **Open**.

After that it opens like any other app. macOS asks again for each new version
you download.

Instead of steps 2 and 3, you can clear the "downloaded from the internet" flag
in Terminal, after step 1:

```sh
xattr -dr com.apple.quarantine "/Applications/Oh My Deutsch.app"
```

**Microphone:** Voice asks for the microphone the first time you hold Space.
If you said no, turn it on in System Settings → Privacy & Security →
Microphone. macOS may ask again after an update.

**Update:** drag the new version onto Applications and choose Replace.
**Uninstall:** drag Oh My Deutsch from Applications to the Trash.

## Windows

1. Run `oh-my-deutsch-X.Y.Z-windows-x64-setup.exe`. Microsoft Defender
   SmartScreen says "Windows protected your PC": click **More info**, then
   **Run anyway**.
2. The installer puts the app in your user account, so it doesn't need an
   administrator. Its first page offers to install it for all users instead.
3. Open Oh My Deutsch from the Start menu.

The chat model (Conversation and Voice) runs on the GPU through Vulkan, which
comes with the graphics driver from Intel, AMD or NVIDIA. Without it, the model
runs on the processor, more slowly; Settings › Chat model shows which. The GPU
hasn't been tested on Windows yet: if Settings shows the processor although you
have a GPU, please say so in an issue.

**Smart App Control:** on Windows 11 with Smart App Control turned on, Windows
blocks unsigned apps without a Run anyway button, and neither the installer nor
the portable zip will open. The only way around it is to turn Smart App
Control off in Windows Security → App & browser control → Smart App Control
settings. Depending on your Windows version, turning it back on later may
require resetting Windows, so decide whether that's worth it for you.

**Microphone:** if Voice can't hear you, turn on Settings → Privacy & security
→ Microphone → *Let desktop apps access your microphone*. Voice offers a
button that opens that page.

**Update:** run the newer installer; it replaces the old version.
**Uninstall:** Settings → Apps → Installed apps → Oh My Deutsch → Uninstall.

### Portable zip

Unzip it anywhere and run `oh-my-deutsch.exe`. Nothing is installed: there's
no Start menu entry, and you remove it by deleting the folder. SmartScreen may
warn the first time, as for the installer. To update, replace the `.exe`.

## Linux

The app needs a graphical session (Wayland or X11) and a **working Vulkan
driver**: it draws its window with Vulkan, so it can't start without one. Most
desktops have it already. Mesa's driver covers Intel and AMD graphics
(`mesa-vulkan-drivers` on Debian and Ubuntu), and NVIDIA's own driver includes
one. `vulkaninfo --summary`, from `vulkan-tools`, shows whether yours works.
The chat model runs on the GPU through the same driver, when it can.

It runs on distributions from about 2022 on: it needs glibc 2.35 or later
(Ubuntu 22.04, Debian 12, Fedora 36 and later).

On GNOME it opens through XWayland, so GNOME gives the window its own title bar
and buttons, which it doesn't do for Wayland apps. With fractional scaling
(125%, 150%) that can make the window a little blurry. Without XWayland the
app draws its own title bar.

### .deb (Debian, Ubuntu)

```sh
sudo apt install ./oh-my-deutsch_X.Y.Z_amd64.deb
```

apt installs the libraries it needs too. Open Oh My Deutsch from your app menu.
**Update:** install the newer `.deb` the same way.
**Uninstall:** `sudo apt remove oh-my-deutsch`.

### Tarball (any distribution)

First install the libraries it uses, with your package manager:

| Distribution | Packages |
| --- | --- |
| Debian, Ubuntu | `libasound2 libfontconfig1 libxkbcommon0 libxkbcommon-x11-0 libwayland-client0 libvulkan1 mesa-vulkan-drivers` (on Ubuntu 24.04 and later, `libasound2t64` instead of `libasound2`) |
| Fedora | `alsa-lib fontconfig libxkbcommon libxkbcommon-x11 libwayland-client vulkan-loader mesa-vulkan-drivers` |
| Arch | `alsa-lib fontconfig libxkbcommon libxkbcommon-x11 wayland vulkan-icd-loader`, and your GPU's Vulkan driver (`vulkan-intel`, `vulkan-radeon`, …) |

Then unpack it and add it to your app menu, for your user only (no root needed):

```sh
tar -xzf oh-my-deutsch-X.Y.Z-linux-x64.tar.gz
cd oh-my-deutsch-X.Y.Z-linux-x64
./install.sh
```

That copies the app to `~/.local/bin` and its menu entry and icon to
`~/.local/share`. To try it without installing, run `./bin/oh-my-deutsch` from
the unpacked folder instead.
**Update:** run `./install.sh` from the newer version's folder.
**Uninstall:** `./install.sh --uninstall`.

**Microphone:** if Voice can't hear you, check the input device in your sound
settings.

## Your progress

Uninstalling leaves your progress where it is, so a reinstall picks it up
again. It's in the app's data folder (Settings › Data shows it):

| System | Folder |
| --- | --- |
| macOS | `~/Library/Application Support/oh-my-deutsch` |
| Windows | `%APPDATA%\oh-my-deutsch` |
| Linux | `~/.local/share/oh-my-deutsch` |

Delete that folder to remove everything, including Voice's speech models. To
move to another computer, use File → Back Up and Restore.
