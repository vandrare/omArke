# omArke for Omarchy

This guide covers the Linux build from the main branch of [vandrare/omArke](https://github.com/vandrare/omArke).

## Keyboard shortcuts

Open **Settings → Keyboard shortcuts** and search by command or key. Select a key label or **Not set**, then press the new combination. You can also focus a command with the arrow keys and press Enter. Press Esc to cancel. New bindings take effect immediately and are saved automatically.

- If another command uses the key, choose **Swap** to exchange bindings or **Cancel** to keep them. Assigning a shortcut replaces the command's existing keys.
- Select **Modified** to review your changes. Hover over a command to remove its keys with × or restore its defaults with ↺. Restoring a default reclaims that key from another command. **Reset all** restores all shortcuts.
- **Manage folder tags**, **Find duplicate files in this folder** and **Performance diagnostics** start without shortcuts. The last two work in folder views.
- Shortcuts apply inside omArke. Ctrl+Q remains available to quit. Omarchy can intercept Super combinations before they reach omArke. Choose a free combination if this happens.

## Custom icons and grid size

Open **Properties → Change icon** on one file or folder. Pick a built-in or system icon, browse for a local image, drop it on the picker, or reuse a recent import. **Restore default** removes the assignment. These preferences are local to omArke. In-app moves and renames carry them along. Changes made outside omArke may leave an assignment at its old path.

To change the badge shared by every folder with a tag, open **Folder tags… → Edit → Change icon…**. The same picker is available for new tags. Choose **Follow tag color** to use the selected swatch, including **Theme** for the current accent. Select **Use preset** or any built-in tag symbol to switch back. Choose **Apply** in the picker and editor, then **Save tags**. The folder icon set in Properties stays independent.

For a transparent PNG, **Follow theme accent** keeps the alpha channel and replaces the colors. **Trace to SVG** outlines pixels with at least 50% opacity. Check the preview for lost shading and fine detail. Use **Original colors** for photographs or multicolor artwork. Folder previews can be overlaid when thumbnails are available. The source stays untouched. Cached PNGs and optional traced SVGs live under `$XDG_DATA_HOME/omarke/icons` (normally `~/.local/share/omarke/icons`). The app uses a raster copy up to 512 px for display.

Under **Settings → Appearance → Grid icons**, choose **Global** (default) or **Per folder**. Use the presets or slider to set the default from 32 to 256 px. Ctrl+wheel and the view menu adjust the current scope. Switching to Global keeps individual overrides for later. Reset clears those overrides and restores 88 px without changing the layout or sort order.

## Customize Home

Drag a heading to reorder sections or click it to collapse or expand the section. omArke remembers the layout. Choose which sections appear under **Settings → Sidebar and Home**.

- **Favorites** uses the same names and icons as the sidebar.
- **Recent folders** shows up to six distinct folders when folder history is enabled. It skips favorites and drive roots.
- **Storage & network** shows used capacity and low-space warnings when available. Saved shares use cached connection status. Click a disconnected share to reconnect. Hiding Network in the sidebar hides saved shares here while keeping mapped drives accessible.
- **Recent files** shows the five newest entries. Choose **View all** to see up to ten, then **Show fewer** to return to five.

## Closing omArke

Under **Settings → General → Startup and background**, choose what happens when the last window closes. **Quit omArke** is the Linux default, including after upgrading from 0.13.15. **Keep running in background** speeds up reopening. Choosing omArke as the default file manager leaves this preference unchanged.

Click **×** or use your window manager’s close shortcut (Super+W on Omarchy) to close one window. Press **Ctrl+Q** to quit all windows in either mode. Active file operations finish before exit. If no window is open, run `omarke --quit` in a terminal.

## Desktop integration

Open Settings → Omarchy to follow the desktop theme, accent, font and Hyprland rounding. The system palette comes from `~/.local/state/omarchy/current/theme/colors.toml` or the corresponding XDG state directory. The theme-set hook repaints the launcher icon. A launcher that caches icons may need to be reopened.

Choose **Layout spacing** under Settings → Appearance or Settings → Omarchy. Compact, Standard and Comfortable adjust file rows, sidebar rows and control spacing together. Both pages share the same preference.

Use Ctrl+B to collapse the sidebar. Local and network drives keep distinct icons. Hover over a drive for its name.

Select files or folders and press Alt+Enter or choose **Properties** from the context menu. The panel opens inside the current omArke window. Scroll for more details and use Tab or Shift+Tab to move between controls. Press Escape, click Close or click the dimmed background to dismiss it. Requests from other applications can still open a standalone Properties window.

Under **Settings → Omarchy → Icon style**, choose **Accent** for a single theme color or **Semantic** to distinguish command groups and file types. Settings and context menus share the same icons. Destructive commands use the danger color and disabled commands stay muted. Toolbar icons and folder previews scale independently. Cycle a folder's color from its context menu to return to the default. Folder previews retain their original content colors.

Favorites, This PC and Network expand and collapse smoothly. To skip animations, disable desktop animations in the GTK settings. omArke reads `org.gnome.desktop.interface enable-animations` during its background settings refresh when GSettings is available.

Press F4 to open or hide a tmux shell in the current folder. It retains its working directory while hidden. Use the external terminal for full-screen tools and advanced keyboard input. Open in Codex is available from folder and sidebar menus when enabled and Codex is installed.

### Network shares

Open **Network → +** or **Settings → Network shares → Manage** to connect to a server. Enter an address such as `smb://server/Team Files` in the dialog or the path bar. The dialog also supports SFTP, NFS and secure WebDAV (`davs://`) when the corresponding GVFS backend is installed. Install `gvfs-smb` for SMB.

The dialog lists SMB servers advertised by the desktop alongside saved and mounted servers. Select a server to browse its shares, or enter `smb://server` and click **Connect**. Select a share to fill in the address, then click **Connect**. If the server restricts browsing, enter the full share address directly.

Hover over a server in Network to see its address, mounted and saved share counts, and reconnect activity. Hover over a share for its mount status and available space when known. These details come from the last refresh. A mount can remain listed while a server sleeps.

Right-click a server heading in Network to rename it, manage saved connections, reconnect a saved share or disconnect a mounted share. System-managed mounts must be unmounted outside omArke.

Mounted shares appear under their server in the sidebar. The dialog shows free space when available. **Save** keeps addresses in `$XDG_CONFIG_HOME/omarke/shares.json` (normally `~/.config/omarke/shares.json`). Use the desktop authentication prompt for passwords and keyring options. **Forget** removes the bookmark and leaves the mount alone. Right-click a GVFS share to unmount it. System-managed mounts remain under system control.

Use **Name server** to customize the sidebar heading. Apply a blank name to restore the address. Click the heading to collapse or expand the group. omArke remembers both choices. A filled dot indicates a mounted server. Offline bookmarks have hollow circles. Click one to reconnect. Space bars use the same units as the file list. Mount status does not guarantee a server is responding.

After saving a share, click **Auto reconnect off** to enable silent retries. omArke checks saved mounts when a window opens and periodically while it remains open. It retries missing opted-in shares at most once a minute, without prompting for credentials. If a login or host key needs confirmation, use **Reconnect**. Auto reconnect preferences live in `auto-shares.json` alongside the bookmarks. Forgetting a bookmark or unmounting it through omArke disables its retries. Disable retries first if you plan to unmount elsewhere.

## Comparing files before replacing them

When copying or moving into a folder with matching names, select a conflict with a click or the Up and Down keys. The left card shows the incoming item and the right card shows the item it conflicts with. Each includes the path, size and modified date when available.

The comparison shows thumbnails for supported media or a short excerpt for text and code. Disabled previews, unavailable files and unsupported types use icons. Network locations follow the network thumbnail preference. Enlarge a small window to reveal the comparison.

Choose **Keep Both**, **Replace** or **Skip** for each item, or use the buttons for all eligible items. Press Escape to cancel before any replacement.

## Sessions

Enable session restoration to reopen tabs and splits. Keep folder memory enabled for scroll positions. The default file manager switch is optional. Installing alone leaves existing folder associations and Hyprland shortcuts intact.

## Window transparency

Open **Settings → Appearance → Window transparency** to select a style. Follow Omarchy tracks the desktop style. Opaque makes both sections solid. Transparent draws clear backgrounds and Glassy requests desktop blur.

For each style except Opaque, choose Omarchy or Custom separately for each section.

- **Main window opacity** uses the desktop’s active percentage for the main pane.
- **Sidebar opacity** uses the desktop’s inactive percentage for both the sidebar and title bar.

![Main pane following Omarchy and a custom sidebar opacity](docs/screenshots/section-opacity.png)

The two percentages stay in place when focus changes. Choose Custom to reveal a live slider for that section. Switching back to Omarchy preserves your custom value. Each style remembers its own choices, and Restore defaults resets only that style.

Follow Omarchy starts with both sections linked. Transparent and Glassy start with independent local values and keep the percentages saved by earlier versions. On upgrade, an existing Glassy preset at the old 75% and 75% defaults links both sections to Omarchy. The desktop percentages come from the current Omarchy preset, even when the local style differs.

On Hyprland, omArke sets properties only on its own windows so text and icons stay solid and the compositor does not fade the background twice. Closing the window discards those properties. The desktop configuration stays untouched.

**Background image opacity** appears after you select an image under Background image. Set it to 0% to hide the image.

## Updates and rollback

Open **Settings → About → Updates** to check GitHub, read signed release notes or change automatic updates. The stable channel skips drafts and prereleases. Run `omarke --check-updates` for a read-only check of stable Linux bundles. A newer commit on GitHub does not trigger an update.

The local installation in `~/.local/lib/omarke` checks about once an hour while running if automatic updates are enabled. omArke verifies the signature, asset name and version before installing. It checks the new executable and swaps the app, video host and share manager together. Pacman-managed installations use pacman.

After an in-app update, quit omArke fully and run `omarke --rollback` to restore the preceding bundle. Automatic checks pause on the restored copy until the next manual update. Rollback leaves settings and user files in place. Launcher icons and desktop integration are updated separately by the local installation procedure.

## Local build and updates

Install Rust 1.100 using rustup and the Arch build dependencies. The project pins its toolchain in rust-toolchain.toml. A working Vulkan driver is required. Install gvfs-smb for SMB shares.

```sh
sudo pacman -S --needed base-devel git rustup desktop-file-utils alsa-lib fontconfig freetype2 wayland libxkbcommon-x11 libxcb vulkan-icd-loader openssl zstd gstreamer gst-plugins-base gtk4 python-gobject gvfs tmux librsvg
git clone https://github.com/vandrare/omArke.git
cd omArke
export CARGO_PROFILE_DEV_DEBUG=0
cargo build --locked -j 5 -p arke-app -p arke-video-host --bins
```

Run `target/debug/omarke` for a quick look. Quit omArke before installing. For a per-user installation run the following from the repository root.

```sh
packaging/linux/stage-omarchy.sh "$HOME/.local" "$HOME/.local"
update-desktop-database "$HOME/.local/share/applications"
```

For a pacman-managed installation instead, follow the [Arch packaging guide](packaging/linux/README.md). Both methods use the same desktop ID. Choose one installation method.

To keep the launcher icon in sync with your theme, run these commands from the repository root after installation.

```sh
omarchy hook install theme-set "$PWD/packaging/linux/omarke-icon"
omarke-icon
```

The launcher is omarke.desktop. User preferences live under `~/.config/omarke` by default. To update from source, pull the latest main branch and repeat the build and installation steps. These builds omit privileged file operations and the optional indexing service.

## USB formatting

Install `gnome-disk-utility` for the USB formatting actions. Right-click a mounted USB volume in the sidebar. A read-only installer filesystem can still be on a writable drive.

- **Format Volume…** opens the GNOME Disks format dialog for the selected partition.
- **Format Drive…** opens GNOME Disks with the physical USB drive selected. Check the device and capacity, then choose **Format Disk…** in its drive menu. Formatting the drive removes all partitions. Create a partition in the resulting free space to use the full capacity.

For an unpartitioned USB device the menu shows only the drive action. omArke rechecks the device identity before opening Disks and never performs a format itself.

## Optional omArke top-bar plugin

The native plugin requires Omarchy Shell, Hyprland, Python 3 and GIO. It uses the per-user omArke installation. To install it on a new desktop from the repository root, run the following commands.

```sh
omarchy plugin validate "$PWD/packaging/linux/vandrare.omarke"
mkdir -p "$HOME/.config/omarchy/plugins/vandrare.omarke"
cp -a packaging/linux/vandrare.omarke/. "$HOME/.config/omarchy/plugins/vandrare.omarke/"
omarchy bar put vandrare.omarke --section right
```

Left-click to launch, focus or hide omArke. A hidden window waits on a special workspace until you click again. Middle-click or use **+** for a new window.

The popup follows the app’s interface scale and header, sidebar and footer text sizes. Folder icons use the sidebar icon size. Toolbar icon scaling applies to the action buttons and the launcher, which is capped at the bar height. Changes apply automatically.

Right-click for Places, Recent, Drives and Trash. The star and tag buttons reveal favorites and tagged folders when available. Click **Recent** to expand the five most recent paths to ten. A tilde represents your home directory. Click the disk summary at the bottom to open the file system.

Drive bars show the proportion of space in use. Opening the popup requests free space from local disks and mounted shares separately from the folder list. An unavailable capacity shows a dash. The Trash count comes from GIO when available. Click **Trash** to browse it. The adjacent **…** opens a separate confirmation before permanently emptying Trash across drives.

The plugin receives aggregate operation status and percentage over a local socket in the user runtime directory. No filenames travel over the socket. Transfers that finish in less than a progress update may not show a badge.

To restore the simple launcher, first bring back any hidden window. Replace the vandrare.omarke entry in the bar layout with the previous command entry from your shell.json backup. Leave other widgets and settings unchanged.
