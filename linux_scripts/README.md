# Voxa Linux Scripts

Helper scripts for packaging, installing, and uninstalling the Linux release of Voxa (both the **AppImage** and the **native `linux-unpacked` build**).

## Contents

| Script | Purpose |
| :--- | :--- |
| `package-linux.sh` | Bundles `install.sh`, `uninstall.sh`, the `.AppImage` from `dist/`, and `dist/linux-unpacked/` into a `.tar.gz` release archive in the repo root. |
| `install.sh` | Interactive installer for end users inside an extracted release folder. Lets the user choose between the **AppImage** or **Native** build and creates the matching `.desktop` launcher. |
| `uninstall.sh` | Interactive uninstaller that removes the **AppImage**, **Native** build, or **both**, with an optional prompt to delete user data in `~/.voxa`. |

## For Maintainers (Packaging a Release)

1. Build the Linux artifacts from the repo root:

       npm run dist:linux

2. Run the packaging script from either the repo root or inside `linux_scripts/`:

       bash linux_scripts/package-linux.sh

3. This creates `voxa-<version>-linux-x64.tar.gz` in the repo root with `install.sh`, `uninstall.sh`, the `.AppImage`, and `linux-unpacked/` staged at the top level of the archive.

## For End Users (Installing / Uninstalling)

Extract the release archive and enter the extracted folder:

    tar -xzf voxa-<version>-linux-x64.tar.gz
    cd voxa-<version>-linux-x64

**Install:**

    chmod +x install.sh
    ./install.sh

Choose **1** for the AppImage (installed to `~/Appimage/`) or **2** for the native app (installed to `~/.local/share/voxa/`). Both create a `.desktop` launcher in `~/.local/share/applications/` with `Path=$HOME` so `whisper-cli` always starts in a valid working directory.

**Uninstall:**

    chmod +x uninstall.sh
    ./uninstall.sh

Choose **1** (AppImage), **2** (Native), or **3** (Both). You will also be prompted whether to keep or remove `~/.voxa`.

## Runtime Prerequisites

- `whisper-cli` on your `PATH` and model file at `~/whisper/ggml-base.en.bin` (for Local Whisper)
- `xdotool` and `xclip` (for auto-paste and selection capture on Linux)