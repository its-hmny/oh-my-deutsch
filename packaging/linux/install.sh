#!/bin/sh
# Adds Oh My Deutsch to the app menu for the current user, from this unpacked folder. No root needed:
#   ~/.local/bin/oh-my-deutsch, and its desktop file and icons under ~/.local/share.
# Run it again from a newer version's folder to upgrade. `./install.sh --uninstall` removes those
# files; your progress, in ~/.local/share/oh-my-deutsch, stays.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
id=dev.hmny.oh-my-deutsch
bin_dir=$HOME/.local/bin
data_dir=${XDG_DATA_HOME:-$HOME/.local/share}
desktop=$data_dir/applications/$id.desktop
icons=$data_dir/icons/hicolor

refresh() {
  # Most desktops notice new files on their own; these speed it up where they're installed.
  update-desktop-database "$data_dir/applications" >/dev/null 2>&1 || true
  gtk-update-icon-cache -q -t "$icons" >/dev/null 2>&1 || true
}

if [ "${1:-}" = --uninstall ]; then
  rm -f "$bin_dir/oh-my-deutsch" "$desktop"
  rm -f "$icons"/*/apps/"$id".png
  refresh
  echo "Removed Oh My Deutsch. Your progress is still in $data_dir/oh-my-deutsch."
  exit 0
fi

# The menu entry names the binary by its full path: ~/.local/bin isn't always on the desktop's PATH.
case $bin_dir in
  *[\"\`\$\\]*) echo "Can't install into $bin_dir: the path has a quote, \$ or backslash in it." >&2; exit 1 ;;
esac

mkdir -p "$bin_dir" "$data_dir/applications"
# Copy, then rename: replacing the binary this way is safe while an old copy is running.
cp "$here/bin/oh-my-deutsch" "$bin_dir/.oh-my-deutsch.new"
chmod 0755 "$bin_dir/.oh-my-deutsch.new"
mv -f "$bin_dir/.oh-my-deutsch.new" "$bin_dir/oh-my-deutsch"

for icon in "$here"/share/icons/hicolor/*/apps/"$id".png; do
  size_dir=$(basename "$(dirname "$(dirname "$icon")")")
  mkdir -p "$icons/$size_dir/apps"
  cp "$icon" "$icons/$size_dir/apps/$id.png"
done

while IFS= read -r line; do
  case $line in
    Exec=*) printf 'Exec="%s"\n' "$bin_dir/oh-my-deutsch" ;;
    *) printf '%s\n' "$line" ;;
  esac
done < "$here/share/applications/$id.desktop" > "$desktop"

refresh
echo "Installed Oh My Deutsch for $(id -un). Open it from the app menu, or run $bin_dir/oh-my-deutsch."
