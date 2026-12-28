# omArke

## 0.13.34 (2026-12-28)

### Fixes

- Match Omarchy plugin icons and text to omArke appearance settings

## 0.13.33 (2026-12-27)

### Fixes

- Add independent font sizes, live typography preview and optional Omarchy font tracking

## 0.13.32 (2026-12-27)

### Fixes

- Match Stacks header icons and add a themed Omarke title and copyright and version footer

## 0.13.31 (2026-12-24)

### Fixes

- Keep folder tag backgrounds transparent in grid view

## 0.13.30 (2026-12-23)

### Features

- Choose custom folder tag icons and match them to tag colors

## 0.13.29 (2026-12-23)

### Features

- Customize Omarchy keyboard shortcuts with Super key support, a modified filter and conflict-safe resets

## 0.13.28 (2026-12-23)

### Features

- Customize file and folder icons with theme colors and SVG tracing, and set grid sizes globally or per folder

## 0.13.27 (2026-12-23)

### Features

- Redesign the omArke top-bar popup with compact navigation, folder tags and drive usage bars

## 0.13.26 (2026-12-23)

### Features

- Add folder performance diagnostics, pace large directory updates and share the thumbnail decode budget

## 0.13.25 (2026-12-22)

### Features

- Add native Omarchy top-bar plugin with folder shortcuts, Trash controls and live transfer progress

## 0.13.24 (2026-12-22)

### Features

- Organize folders with customizable tags, icon badges and filters

## 0.13.23 (2026-12-22)

### Features

- Find duplicate files by content and review extra copies before moving them to Trash

## 0.13.22 (2026-12-22)

### Features

- Save folder pairs, preview two-way sync and preserve exclusions on Retry and Redo

## 0.13.21 (2026-12-22)

### Features

- Preview and selectively copy files between compared folders

## 0.13.20 (2026-12-22)

### Features

- Compare folders side by side with optional SHA-256 verification

## 0.13.19 (2026-12-21)

### Fixes

- Keep Undo available when Linux cannot move copies to Trash

## 0.13.18 (2026-12-21)

### Fixes

- Retry skipped Linux transfers and handle unavailable clipboard and network paths

## 0.13.17 (2026-12-18)

### Features

- Enable signed Linux updates and rollback, label the SMB address field and verify narrow windows

## 0.13.16 (2026-12-17)

### Features

- Quit on last window by default on Linux and add background mode selection and Ctrl+Q

## 0.13.15 (2026-12-17)

### Fixes

- Ignore pointer drift when holding the title bar or search field

## 0.13.14 (2026-12-17)

### Features

- Personalize Home with recent folders, storage usage and cached network status

## 0.13.13 (2026-12-16)

### Features

- Unify Settings and menu icons with theme colors, distinct drive actions and Linux Trash labels

## 0.13.12 (2026-12-16)

### Features

- Show file and folder Properties inside the current omArke window on Linux

## 0.13.11 (2026-12-16)

### Features

- Open Properties as a dialog, show drive icons in the collapsed sidebar and unify spacing presets

## 0.13.10 (2026-12-16)

### Features

- Smooth sidebar section transitions and respect Linux desktop animation preferences

## 0.13.9 (2026-12-16)

### Features

- Show cached share and reconnect details in Network sidebar tooltips

## 0.13.8 (2026-12-16)

### Features

- Compare thumbnails and text excerpts side by side before replacing files

## 0.13.7 (2026-12-16)

### Features

- Show transfer amounts and elapsed time on themed progress bars, honor pause on Linux and retry failed copies and moves

## 0.13.6 (2026-12-15)

### Highlights

- Browse SMB shares and manage servers directly from the Network sidebar.
- Use Linux desktop actions and open GNOME Disks for eligible USB storage.

### Features

- Track each functional update with a patch version and a dated summary in What's New.

### Fixes

- Format a USB volume or open the whole drive in GNOME Disks. Read-only installer filesystems on writable USB drives now qualify.
- omArke checks that the same USB drive is still connected before opening Disks.

## 0.13.5 (2026-12-15)

### Fixes

- Removed Windows-specific instructions from Linux settings and menus. Hid the protected system files setting on Linux.

## 0.13.4 (2026-12-15)

### Fixes

- Removed Disk Cleanup from the Linux sidebar and restricted formatting to USB storage. File System no longer offers either action.

## 0.13.3 (2026-12-15)

### Features

- Rename servers, manage connections and reconnect or disconnect shares from the Network sidebar.
- Browse advertised, mounted and saved SMB servers. Enter a server address to list its shares.

## 0.13.2 (2026-12-15)

### Fixes

- Retry a missing GitHub release draft using its existing tag without duplicating a draft or published release.

## 0.13.1 (2026-12-15)

### Fixes

- About and `omarke --version` now display the Arch package revision. About also shows the build date and Git commit.

## 0.13.0 (2026-12-14)

### Highlights

- Open an SMB share from the address bar or **Network → +**. Mounted shares appear under their servers.
- Set opacity separately for the main pane and the sidebar with its title bar.
- Browse with Cypher folder previews and theme-colored file icons. Press F4 for a terminal in the current folder.

### Features

- **0.13.0-8** English is now the default language for new profiles and the sole language for release notes. Removed Simplified and Traditional Chinese translations and Pinyin matching. Unicode filenames remain searchable by their original text.
- **0.13.0-7** Updated the built-in release notes to cover all seven package revisions.
- **0.13.0-6** Name servers and restore collapsed groups across sessions. View mount status and free space. Enable silent automatic reconnect for individual saved shares. Connection attempts now have time limits.
- **0.13.0-5** Replaced Windows drive mapping with Connect to Server. Browse existing GVFS and system mounts, save and forget addresses, and unmount GVFS shares. SMB share names match regardless of case.
- **0.13.0-4** The main pane can follow Omarchy’s active opacity and the sidebar and title bar can follow inactive opacity. Override either setting independently.
- **0.13.0-3** Added support for Omarchy opacity profiles and separate Transparent and Glassy overrides.
- **0.13.0-2** Added live background opacity and blur controls on Linux.
- **0.13.0-1** Introduced omArke for Omarchy with desktop integration, Cypher icons, folder previews, an F4 terminal and Arch packaging.
