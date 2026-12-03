OrangeEditor is not code-signed yet, so Windows and macOS warn on first launch. The
steps below get past the warning once. See [CHANGELOG.md](https://github.com/erinmel/OrangeEditor/blob/main/CHANGELOG.md)
for what changed in this release.

## Install

| System | Download | First launch |
|---|---|---|
| Windows 10 and 11 (x64) | `orange-editor-…-windows-x86_64.exe` | Save it anywhere and run it. No installation or unzipping is needed. Windows SmartScreen says it protected your PC: choose **More info**, then **Run anyway**. |
| macOS 11 or later (Apple Silicon) | `orange-editor-…-macos-arm64.dmg` | Drag OrangeEditor to Applications. macOS says it cannot check the app: right-click it and choose **Open**, or allow it in **System Settings → Privacy & Security**. |
| Ubuntu 22.04+, Debian 12+ (x64) | `orange-editor-…-linux-amd64.deb` | `sudo apt install ./orange-editor-…-linux-amd64.deb`, then start OrangeEditor from the menu. |
| Other Linux (x64), such as Fedora or Arch | `orange-editor-…-linux-x86_64.tar.gz` | Unpack and run `orange-editor`. It needs glibc 2.35 or later and the ALSA library. |

## Why the warnings

The program is not code-signed yet, so Windows and macOS cannot confirm who made
it. Check the download against `SHA256SUMS` in this release, and the build's
provenance with `gh attestation verify <file> --repo erinmel/OrangeEditor`.
