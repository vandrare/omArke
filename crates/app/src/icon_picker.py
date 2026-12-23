"""Embedded GTK 4 icon picker. Return only the cache key and presentation flags."""
import hashlib
import json
import os
from pathlib import Path
import sys
import tempfile

import gi
gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
from gi.repository import Gdk, GdkPixbuf, Gio, GLib, Gtk


def decode(data):
    loader = GdkPixbuf.PixbufLoader.new()

    def resize(reader, w, h):
        ratio = 512 / max(w, h, 1)
        reader.set_size(max(1, round(w * ratio)), max(1, round(h * ratio)))

    loader.connect("size-prepared", resize)
    loader.write(data)
    loader.close()
    image = loader.get_pixbuf()
    if not image or max(image.get_width(), image.get_height()) > 512:
        raise ValueError("Choose an image that can be scaled to 512 px.")
    return image if image.get_has_alpha() else image.add_alpha(False, 0, 0, 0)


def mask(image, rgb, invert):
    w, h = image.get_width(), image.get_height()
    stride = image.get_rowstride()
    src = image.get_pixels()
    pixels = bytearray((*rgb, 0)) * (w * h)
    for y in range(h):
        alpha = src[y*stride+3:y*stride+4*w:4]
        if invert:
            alpha = alpha.translate(bytes(range(255, -1, -1)))
        pixels[4*w*y+3:4*w*(y+1):4] = alpha
    return GdkPixbuf.Pixbuf.new_from_bytes(GLib.Bytes.new(bytes(pixels)),
        GdkPixbuf.Colorspace.RGB, True, 8, w, h, 4*w)


def trace(image, rgb):
    """Follow exposed pixel boundaries, merging straight runs. Even-odd preserves holes."""
    w, h = image.get_width(), image.get_height()
    stride, pixels = image.get_rowstride(), image.get_pixels()
    rows = [bytes(w+2)]
    for y in range(h):
        rows.append(bytes(1) + pixels[y*stride+3:y*stride+4*w:4] + bytes(1))
    rows.append(bytes(w+2))
    edges = {}
    for y in range(h):
        row = rows[y+1]
        for x in range(w):
            if row[x+1] < 128:
                continue
            if rows[y][x+1] < 128:
                edges.setdefault((x,y), []).append((x+1,y))
            if row[x+2] < 128:
                edges.setdefault((x+1,y), []).append((x+1,y+1))
            if rows[y+2][x+1] < 128:
                edges.setdefault((x+1,y+1), []).append((x,y+1))
            if row[x] < 128:
                edges.setdefault((x,y+1), []).append((x,y))
        if len(edges) > 40000:
            raise ValueError("Too many edges to trace. Use the alpha mask instead.")
    if not edges:
        raise ValueError("No opaque shape to trace. Use the alpha mask instead.")
    parts = []
    while edges:
        start = pos = next(iter(edges))
        parts.append("M%d %d" % pos)
        previous = None
        while True:
            dest = edges[pos].pop()
            if not edges[pos]:
                del edges[pos]
            direction = dest[0] - pos[0], dest[1] - pos[1]
            if previous and previous != direction:
                parts.append("L%d %d" % pos)
            previous, pos = direction, dest
            if pos == start:
                break
        parts.append("Z")
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" '
            f'width="{w}" height="{h}"><path fill="#{bytes(rgb).hex()}" '
            f'fill-rule="evenodd" d="{"".join(parts)}"/></svg>').encode()


def save(directory, image, vector):
    directory.mkdir(mode=0o700, parents=True, exist_ok=True)
    png = image.save_to_bufferv("png", [], [])[1]
    key = hashlib.sha256(png + (vector or b"")).hexdigest()
    for ext, data in ((".svg", vector), (".png", png)):
        if data:
            with tempfile.NamedTemporaryFile(dir=directory, delete=False) as temp:
                temp.write(data)
            os.replace(temp.name, directory / (key + ext))
    return key + ".png"


def button(box, title, callback):
    b = Gtk.Button(label=title)
    b.connect("clicked", callback)
    box.append(b)
    return b


class Picker:
    def __init__(self, app, directory, accent, kind, art):
        self.directory = Path(directory)
        self.accent = bytes.fromhex(accent[1:])
        self.source = None
        self.win = Gtk.ApplicationWindow(application=app, title="omArke · Change tag icon" if kind == "tag" else "omArke · Change icon", resizable=False)
        column = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=12,
                         margin_top=18, margin_bottom=18, margin_start=20, margin_end=20)
        self.win.set_child(column)
        self.tabs = Gtk.Notebook()
        column.append(self.tabs)
        self.tabs.append_page(self.gallery([(name, svg.encode()) for name, svg in zip(
            ("Documents","Downloads","Music","Pictures","Videos","Network","Shared","Templates"), art)]),
            Gtk.Label(label="Built-in"))
        icons = Gtk.IconTheme.get_for_display(self.win.get_display())
        system = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=4)
        search = Gtk.SearchEntry(placeholder_text="Search system icons")
        system.append(search)
        results = Gtk.Box()
        system.append(results)
        names = sorted(icons.get_icon_names())

        def lookup(entry):
            query = entry.get_text().casefold() or "folder"
            found = []
            for name in names:
                if query in name.casefold():
                    icon = icons.lookup_icon(name, None, 128, 1, Gtk.TextDirection.NONE, Gtk.IconLookupFlags(0))
                    file = icon.get_file()
                    if file and file.get_path():
                        found.append((name, Path(file.get_path())))
                    if len(found) == 16:
                        break
            if results.get_first_child():
                results.remove(results.get_first_child())
            results.append(self.gallery(found))

        lookup(search)
        search.connect("search-changed", lookup)
        self.tabs.append_page(system, Gtk.Label(label="System"))
        custom = Gtk.Box(halign=Gtk.Align.CENTER, valign=Gtk.Align.CENTER)
        button(custom, "Choose image…", self.browse)
        self.tabs.append_page(custom, Gtk.Label(label="Custom"))
        recent = sorted(self.directory.glob("*.png"), key=lambda p:p.stat().st_mtime, reverse=True)[:16]
        self.tabs.append_page(self.gallery([("Recent icon", p) for p in recent])
                              if recent else Gtk.Label(label="No imported icons yet"), Gtk.Label(label="Recent"))
        self.notice = Gtk.Label(label="Choose an icon or drop a PNG or SVG here.", wrap=True, max_width_chars=52)
        column.append(self.notice)
        pair = Gtk.Box(spacing=32, halign=Gtk.Align.CENTER)
        column.append(pair)
        self.images = []
        for label in ("Original", "Preview"):
            cell = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6)
            picture = Gtk.Picture(width_request=100, height_request=100, can_shrink=True)
            cell.append(picture)
            cell.append(Gtk.Label(label=label))
            pair.append(cell)
            self.images.append(picture)
        options = Gtk.Box(spacing=8)
        column.append(options)
        follow = "Follow tag color" if kind == "tag" else "Follow theme accent"
        self.mode = Gtk.DropDown.new_from_strings(["Original colors", follow, "Custom color"])
        self.mode.set_selected(1)
        options.append(self.mode)
        self.color = Gtk.ColorButton()
        color = Gdk.RGBA()
        color.parse(accent)
        self.color.set_rgba(color)
        options.append(self.color)
        self.invert = Gtk.CheckButton(label="Invert mask")
        options.append(self.invert)
        self.svg = Gtk.CheckButton(label="Trace to SVG")
        options.append(self.svg)
        self.preview = Gtk.CheckButton(label="Show folder contents preview", visible=kind=="folder")
        column.append(self.preview)
        self.mode.connect("notify::selected", self.refresh)
        self.color.connect("color-set", self.refresh)
        self.invert.connect("toggled", self.refresh)
        self.svg.connect("toggled", self.refresh)
        drop = Gtk.DropTarget.new(Gio.File, Gdk.DragAction.COPY)
        drop.connect("drop", lambda _,f,x,y:self.load(Path(f.get_path())) if f.get_path() else False)
        self.win.add_controller(drop)
        actions = Gtk.Box(spacing=8)
        column.append(actions)
        button(actions, "Restore default", lambda _:self.finish(None))
        actions.append(Gtk.Box(hexpand=True))
        button(actions, "Cancel", lambda _:self.win.close())
        self.apply = button(actions, "Apply", self.commit)
        self.apply.add_css_class("suggested-action")
        self.refresh()
        self.win.present()

    def gallery(self, items):
        grid = Gtk.Grid(column_spacing=4, row_spacing=4, halign=Gtk.Align.CENTER, valign=Gtk.Align.CENTER)
        for i, (name, src) in enumerate(items):
            try:
                image = (GdkPixbuf.Pixbuf.new_from_file_at_scale(str(src),32,32,True)
                         if isinstance(src,Path) else decode(src))
                b = Gtk.Button(tooltip_text=name, child=Gtk.Image.new_from_pixbuf(image))
                b.get_child().set_pixel_size(32)
                b.connect("clicked", lambda _,s=src:self.load(s))
                grid.attach(b, i%8, i//8, 1, 1)
            except (GLib.Error, ValueError):
                continue
        return grid

    def browse(self, _):
        dialog = Gtk.FileChooserNative.new("Choose icon",self.win,Gtk.FileChooserAction.OPEN,"Open","Cancel")
        images = Gtk.FileFilter()
        images.set_name("Images")
        images.add_pixbuf_formats()
        dialog.add_filter(images)

        def picked(d, response):
            if response == Gtk.ResponseType.ACCEPT and d.get_file().get_path():
                self.load(Path(d.get_file().get_path()))
            d.destroy()

        dialog.connect("response", picked)
        self.dialog = dialog
        dialog.show()

    def show_image(self, index, image):
        w, h = image.get_width(), image.get_height()
        scale = 100 / max(w, h)
        small = image.scale_simple(max(1, round(w*scale)), max(1, round(h*scale)), GdkPixbuf.InterpType.BILINEAR)
        self.images[index].set_paintable(Gdk.Texture.new_for_pixbuf(small))

    def load(self, src):
        try:
            if isinstance(src,Path):
                if not src.is_file() or src.stat().st_size > 16*1024*1024:
                    raise ValueError("Choose a local image under 16 MB.")
                src = src.read_bytes()
            self.source = decode(src)
            self.show_image(0, self.source)
            self.refresh()
            return True
        except (GLib.Error, ValueError, OSError) as error:
            self.notice.set_text(str(error))
            self.apply.set_sensitive(False)
            return False

    def refresh(self, *_):
        mode = self.mode.get_selected()
        self.color.set_sensitive(mode == 2)
        self.invert.set_sensitive(mode != 0)
        self.svg.set_sensitive(mode != 0)
        self.apply.set_sensitive(False)
        if self.source is None:
            return
        try:
            self.output, self.vector = self.source, None
            if mode:
                c = self.color.get_rgba()
                rgb = self.accent if mode == 1 else [round(x*255) for x in (c.red, c.green, c.blue)]
                self.output = mask(self.source, rgb, self.invert.get_active())
                if self.svg.get_active():
                    self.vector = trace(self.output, rgb)
                    self.output = decode(self.vector)
            self.show_image(1, self.output)
            self.notice.set_text("SVG tracing uses the opaque outline." if self.vector else
                                 "Color follows transparency. Check the preview before applying." if mode else
                                 "The original file stays unchanged.")
            self.apply.set_sensitive(True)
        except (GLib.Error, ValueError) as error:
            self.notice.set_text(str(error))

    def commit(self, _):
        try:
            file = save(self.directory, self.output, self.vector)
            self.finish(dict(file=file, accent=self.mode.get_selected()==1, preview=self.preview.get_active()))
        except (OSError, GLib.Error) as error:
            self.notice.set_text(str(error))

    def finish(self, result):
        print(json.dumps(result))
        self.win.close()


if __name__ == "__main__":
    app = Gtk.Application(application_id="com.vandrare.omarke.icons", flags=Gio.ApplicationFlags.NON_UNIQUE)
    def start(app):
        app.picker = Picker(app, *sys.argv[1:4], sys.argv[4:])
    app.connect("activate", start)
    app.run([])
