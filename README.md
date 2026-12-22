<p align="center"><img src="crates/app/assets/brand/omarke-128.png" width="88" alt=""></p>
<h1 align="center">omArke</h1>
<p align="center">A keyboard-friendly file manager for Omarchy and Hyprland, built with Rust and GPUI.</p>

![omArke showing folder previews and color-coded documents in the Studio sample folder](docs/screenshots/studio.png)

## Browse and organize

- Open two folders side by side, move between tabs and restore your workspace on startup.
- Recognize folders by their contents. Keep icons in the desktop accent, switch to file type colors or give individual folders their own color.
- Press **F4** to open a shell in the active folder. Press it again to hide the shell. Open a project in Codex from its folder menu.
- Check free space in the sidebar, reconnect saved network shares and copy local or network paths.

## Make it fit your desktop

Open **Settings → Omarchy** to follow the system palette, accent, font and Hyprland rounding. Adjust toolbar icons and preview sizes separately. Choose Compact, Standard or Comfortable under **Layout spacing**.

![The Omarchy settings page with theme, icon, layout and terminal controls](docs/screenshots/omarchy.png)

## Compare folders

Select two folders, right-click and choose **Compare folders**. For folders in different locations, right-click one and choose **Compare with…**, or right-click empty space and choose **Tools → Compare folders…**. In split view, **Ctrl+Shift+D** toggles comparison of the two open folders.

Comparison checks the current level only. It matches names exactly on Linux and marks one-sided items, newer or older versions, and size or type differences. Matching subfolder names tell you nothing about their contents. **SHA-256** reads matching, equal-size files to verify their contents. This can take time on network shares. **Select** highlights differences in both panes. Comparison never copies, overwrites or deletes files.

## Sync selected items

While comparing folders, select files or folders in the pane you want to copy **from**. Press **Alt+C** or right-click and choose **Preview sync…**. The preview shows the direction, destination, estimated size and free space when available. Uncheck anything you want to leave behind. Selected folders include their full contents, even though the comparison badges cover only the current level.

Choose **Copy selected** to recheck the plan and start a one-way copy. If the selection changed on disk, open a fresh preview. Resolve conflicting names in the normal copy dialog. Files found only in the destination stay in place. Use the file operations panel for progress, pause, cancel and retry on eligible failures. Press **Esc** to dismiss the preview without copying.

Selected folders include hidden files. A selection containing symbolic links, special files, nested mounts or incompatible destination types is blocked. Select supported items separately. Outside comparison mode, **Alt+C** keeps its usual copy behavior.

## Get started

This is a development build for Arch Linux. Start with the [build and installation guide](OMARCHY.md). Installing omArke leaves your existing file manager as the default until you change it in Settings.

The integrated terminal uses tmux for basic shell interaction. Use an external terminal for full-screen programs. Network connections depend on GIO and the installed GVfs backends.

[Changes](CHANGELOG.md) · [Contributing](CONTRIBUTING.md) · [Report a problem](https://github.com/vandrare/omArke/issues) · [Security](SECURITY.md)

## License

GNU AGPL version 3 only. See [LICENSE](LICENSE), [NOTICE](NOTICE), [third-party notices](THIRD_PARTY_NOTICES.md) and [dependency licenses](THIRD_PARTY_LICENSES.md).
