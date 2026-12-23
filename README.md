<p align="center"><img src="crates/app/assets/brand/omarke-128.png" width="88" alt=""></p>
<h1 align="center">omArke</h1>
<p align="center">A keyboard-friendly file manager for Omarchy and Hyprland, built with Rust and GPUI.</p>

![omArke showing folder previews and color-coded documents in the Studio sample folder](docs/screenshots/studio.png)

## Browse and organize

- Open two folders side by side, move between tabs and restore your workspace on startup.
- Recognize folders by their contents. Keep icons in the desktop accent, switch to file type colors or give individual folders their own color.
- Press **F4** to open a shell in the active folder. Press it again to hide the shell. Open a project in Codex from its folder menu.
- Check free space in the sidebar, reconnect saved network shares and copy local or network paths.

## Organize folders with tags

Select one or more folders, right-click and choose **Folder tags…**. Check as many tags as you like, or choose **New tag** to pick a name, icon and color. **Theme** follows your desktop accent. Choose **Apply** and then **Save tags**. A tag marked “some” belongs to part of a selection. Check it to apply it to all selected folders, or check and then uncheck it to remove it from all of them.

Open **Tags** in the sidebar or **Tagged folders** on Home. Select multiple tags to find folders with all of them, then type part of a path to narrow the results. Click a path to open it or **Tags…** to change its labels. Under **Settings → Appearance → Layout**, manage tags and choose where badges and shortcuts appear.

Tags live in local settings and use folder paths. They follow ordinary moves and renames within omArke, including tagged subfolders. External changes, deletions or remounting a drive at a different path can leave stale labels. You can clear them from the Tags list. A tag such as **Private** is a label and grants no access protection.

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

## Save a folder pair

In a split tab, right-click empty space in either pane and choose **Tools → Save or edit folder pair…**. Name the pair and optionally enter comma-separated exclusions such as `*.tmp, .git, cache`. To reopen the folders in a new comparison tab, choose **Tools → Open pair** followed by the saved name. Reopening never starts a transfer. The editor also lets you forget a pair without deleting files.

Exclusions apply to **Preview sync** in either direction between those exact folders. They match entire names at every depth, ignoring case. Use `*` for any sequence and `?` for one character. A matching folder skips its entire tree and counts as one exclusion. Comparison still shows all items. Ordinary copy, move and drag-and-drop operations do not use pair rules.

Filtered sync uses the built-in copier. Retry and Redo keep the exclusion rules approved for the original copy, even after you edit or forget the pair. Start a new preview to use updated rules. Filtered jobs cannot run with administrator privileges. Undo remains available for successful copies.

## Preview two-way sync

While comparing mounted folders, right-click the background of either pane and choose **Tools → Preview two-way sync…**. This recursive check reads matching files to compare their contents, which can take time on a NAS. It includes hidden items and honors saved exclusions. Links, special files, nested mounts, incompatible file types and overlapping roots block the preview.

Files and folders found on only one side are selected for copying to the other side. Identical files are omitted. Different versions of the same file start on **Skip**. Choose **To left** or **To right** for each conflict you want to resolve. **Copy selected** rechecks the plan and starts the copy queue. The normal conflict dialog asks before overwriting. Canceling the preview makes no changes.

This is a manual operation with no deletion history. A missing file is treated as a candidate to copy back, even if you previously deleted it. Review those choices before confirming. Transfers run one destination folder at a time. An error or cancellation stops subsequent batches. Completed batches remain in the file operations panel for individual Undo. Retry applies to the failed batch. Preview again to finish any remaining folders.

## Diagnose slow folders

Right-click empty space inside a folder and choose **Tools → Performance diagnostics…**. The panel shows when the first listing was ready, how long the complete listing took and where that time went. **Refresh folder** repeats the normal folder read, which can contact a mounted server. It preserves caches, so a second read may be faster.

- On a network mount, compare opening time with time spent reading entries and metadata. Both can include server delays. The panel reports the network thumbnail policy without running a separate speed test.
- Intermediate listings let you browse a large folder before the final sort finishes. The delay between updates adjusts to the cost of preparing them.
- Picture statistics cover the last 128 background picture requests across all windows. Cache hits include compressed memory and disk cache reads. The 95th percentile shows how long 95% of those requests took or less. Video previews, icons and pictures already decoded for display are excluded.

Timing samples stay in memory. The diagnostic history keeps no paths. For a read-only directory service measurement from a source checkout, run `cargo run -p arke-core --example list_timing -- /path/to/folder`. This lists one directory without generating test files.

## Find duplicate files

Right-click empty space in a folder and choose **Tools → Find duplicate files…**. To search across folders, select them together and right-click **Find duplicate files…**.

omArke compares file sizes and SHA-256 hashes, so renamed copies can match. The scan skips empty files, symbolic links, files with multiple hard links, Trash and nested mounts. Turn on **Include hidden items** to scan hidden files and folders too.

Nothing starts selected. Choose extra copies, keep at least one file in each group and click **Review selected** to check the paths. **Move to Trash** rechecks the selected copies and a retained copy before cleanup. Files without Trash support cannot be selected. Use **Ctrl+Z** to undo. The size shown counts extra copies. Moving them to Trash does not immediately free disk space.

## Get started

This is a development build for Arch Linux. Start with the [build and installation guide](OMARCHY.md). Installing omArke leaves your existing file manager as the default until you change it in Settings.

The integrated terminal uses tmux for basic shell interaction. Use an external terminal for full-screen programs. Network connections depend on GIO and the installed GVfs backends.

[Changes](CHANGELOG.md) · [Contributing](CONTRIBUTING.md) · [Report a problem](https://github.com/vandrare/omArke/issues) · [Security](SECURITY.md)

## License

GNU AGPL version 3 only. See [LICENSE](LICENSE), [NOTICE](NOTICE), [third-party notices](THIRD_PARTY_NOTICES.md) and [dependency licenses](THIRD_PARTY_LICENSES.md).
