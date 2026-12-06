# Flatpak packaging

`com.elyra.desktop.yml` builds an offline Flatpak bundle from the Debian package
produced by the Linux release workflow. The workflow copies
`Elyra-latest-x64.deb` next to the manifest, runs `flatpak-builder`, and attaches
the exported `.flatpak` file to the GitHub Release next to the AppImage and
`.deb` assets.

Using the `.deb` as the source is deliberate: the Tauri app is already compiled
for `x86_64` in the same job, so the Flatpak ships byte-for-byte the same binary
without a second npm/Cargo build inside the sandbox. The GNOME 46 runtime
provides GTK 3, WebKitGTK 4.1 and libsoup 3.

## Sandbox permissions

| Permission | Why |
| :--- | :--- |
| `--share=network` | IMAP, SMTP and HTTPS sync plus the Elyra Cloud relay. |
| `--share=ipc`, `--socket=wayland`, `--socket=fallback-x11` | WebKitGTK windowing. |
| `--device=dri` | Hardware-accelerated webview rendering. |
| `--talk-name=org.freedesktop.secrets` | Keychain-backed credentials when a secret service is available. |
| `--filesystem=xdg-download` | Saving attachments and exports to the user's Downloads folder. |

The local SQLite mailbox is stored through Tauri's app data directory, which
lives under the persisted `~/.var/app/com.elyra.desktop/.local/share/com.elyra.desktop`
path and therefore survives updates without an extra permission.

No host filesystem, home directory, or arbitrary device access is granted.

## Build locally

```sh
# From a directory that already contains the release .deb:
cp /path/to/Elyra-latest-x64.deb .
flatpak-builder --user --install --force-clean build-dir com.elyra.desktop.yml
flatpak run com.elyra.desktop
```

Export a distributable single-file bundle:

```sh
flatpak-builder --repo=repo --force-clean build-dir com.elyra.desktop.yml
flatpak build-bundle repo Elyra-latest-x64.flatpak com.elyra.desktop
```

The release workflow writes `Elyra-latest-x64.flatpak.sha256` alongside the
bundle. Verify it with `sha256sum -c` before installing:

```sh
flatpak install --user Elyra-latest-x64.flatpak
```

If the Flatpak sandbox cannot reach `org.freedesktop.secrets`, Elyra falls back
to the same local behaviour it uses outside Flatpak: cloud sign-in may be
unavailable and secrets are not persisted in the OS keychain. Local mail, search
and IMAP/SMTP accounts configured with an app password continue to work.

## Flathub

Flathub submission is not automated yet. The manifest and metainfo file are
ready for a maintainer-owned submission; a Flathub build would need vendored
Cargo and npm sources instead of the prebuilt `.deb` source used here.
