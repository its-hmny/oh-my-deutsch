#!/usr/bin/env bash
# Installs the Android SDK the mobile app's development build needs into $ANDROID_HOME
# (~/.cache/oh-my-deutsch/android-sdk, set in mise.toml), and the emulator with one virtual device
# in $ANDROID_AVD_HOME. Run it with `mise run android-sdk`, so those variables and the JDK are set.
# Running it again installs only what's missing; bump a version below and run it again to update.
#
#   mise run android-sdk                   # the SDK, the emulator and its virtual device
#   mise run android-sdk -- --no-emulator  # the SDK only, about 2.5 GB instead of about 6 GB
set -euo pipefail

# Google's command-line tools (sdkmanager, avdmanager), from
# https://dl.google.com/android/repository/repository2-3.xml, with the checksum listed there.
CMDLINE_TOOLS_ZIP=commandlinetools-linux-17093898_latest.zip
CMDLINE_TOOLS_SHA1=004febf4fc1c08a429c3a8bb9811ce5b48c69652

# What React Native 0.88 and Expo SDK 58 build with: compileSdk, build-tools and the NDK from
# react-native/gradle/libs.versions.toml, and the CMake the native modules (Reanimated, Worklets)
# configure with, and build-tools 36, the Android Gradle Plugin's own default, which the libraries
# that don't name a version build with.
PACKAGES=(
  "platform-tools"
  "platforms;android-37.0"
  "build-tools;37.0.0"
  "build-tools;36.0.0"
  "ndk;27.1.12297006"
  "cmake;3.22.1"
)

# The emulator, and one system image: Android 16 (the app's targetSdk), with Google APIs, for
# x86_64 machines with KVM.
SYSTEM_IMAGE="system-images;android-36;google_apis;x86_64"
EMULATOR_PACKAGES=("emulator" "$SYSTEM_IMAGE")
AVD_NAME=oh-my-deutsch
AVD_DEVICE=pixel_7
AVD_RAM_MB=3072

emulator=1
for arg in "$@"; do
  case "$arg" in
    --no-emulator) emulator=0 ;;
    *) echo "unknown option: $arg" >&2; exit 2 ;;
  esac
done

: "${ANDROID_HOME:?run this with mise run android-sdk, which sets ANDROID_HOME}"
: "${ANDROID_AVD_HOME:?run this with mise run android-sdk, which sets ANDROID_AVD_HOME}"
command -v java >/dev/null || { echo "no java: run mise install first" >&2; exit 1; }

sdkmanager="$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager"
avdmanager="$ANDROID_HOME/cmdline-tools/latest/bin/avdmanager"

if [[ ! -x "$sdkmanager" ]]; then
  echo "Downloading the Android command-line tools…"
  download=$(mktemp -d)
  trap 'rm -rf "$download"' EXIT
  curl -fL --progress-bar -o "$download/tools.zip" \
    "https://dl.google.com/android/repository/$CMDLINE_TOOLS_ZIP"
  echo "$CMDLINE_TOOLS_SHA1  $download/tools.zip" | sha1sum --check --quiet
  unzip -q "$download/tools.zip" -d "$download/unpacked"
  mkdir -p "$ANDROID_HOME/cmdline-tools"
  rm -rf "$ANDROID_HOME/cmdline-tools/latest"
  mv "$download/unpacked/cmdline-tools" "$ANDROID_HOME/cmdline-tools/latest"
fi

packages=("${PACKAGES[@]}")
((emulator)) && packages+=("${EMULATOR_PACKAGES[@]}")

# sdkmanager is deprecated in favour of `android sdk`, but still installs by the package ids Gradle
# and Google's docs use. `yes` accepts the licences if it asks; it ends with SIGPIPE once
# sdkmanager exits, which pipefail would count as a failure, so only sdkmanager's status counts.
echo "Installing ${packages[*]}…"
{ yes || true; } | "$sdkmanager" --install "${packages[@]}"

if ((emulator)) && [[ ! -d "$ANDROID_AVD_HOME/$AVD_NAME.avd" ]]; then
  echo "Creating the virtual device $AVD_NAME…"
  mkdir -p "$ANDROID_AVD_HOME"
  echo no | "$avdmanager" create avd --name "$AVD_NAME" --package "$SYSTEM_IMAGE" \
    --device "$AVD_DEVICE"
  config="$ANDROID_AVD_HOME/$AVD_NAME.avd/config.ini"
  sed -i '/^hw.ramSize=/d; /^hw.keyboard=/d; /^hw.gpu.enabled=/d; /^hw.gpu.mode=/d' "$config"
  printf 'hw.ramSize=%s\nhw.keyboard=yes\nhw.gpu.enabled=yes\nhw.gpu.mode=auto\n' \
    "$AVD_RAM_MB" >>"$config"
fi

echo "Done. The SDK is in $ANDROID_HOME."
