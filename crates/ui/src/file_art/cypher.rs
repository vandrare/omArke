//! Folded pages with a common outline, a format mark and optional vector lettering.
use super::{Art, Look, letters};

fn mark(art: Art) -> (&'static str, &'static str) {
    match art {
        Art::Doc => ("DOC", "M15 14H25M15 19H33M15 24H29"),
        Art::Sheet => ("XLS", "M15 14H33V25H15ZM15 19H33M22 14V25"),
        Art::Slides => (
            "PPT",
            "M15 14H33V24H15ZM24 24V27M20 27H28M20 20L24 17L28 20",
        ),
        Art::Pdf => (
            "PDF",
            "M16 25C24 22 27 12 24 12C20 12 24 23 31 23C35 23 31 18 23 20C15 21 13 26 16 25Z",
        ),
        Art::Text => ("TXT", "M15 14H27M15 19H33M15 24H25"),
        Art::Log => (
            "LOG",
            "M15 14H16M20 14H30M15 19H16M20 19H33M15 24H16M20 24H28",
        ),
        Art::Markdown => ("MD", "M15 24V15L20 21L25 15V24M31 15V24M28 21L31 24L34 21"),
        Art::Csv => ("CSV", "M15 15H33V24H15ZM21 15V24M27 15V24"),
        Art::Ebook => (
            "BOOK",
            "M24 25Q20 22 15 23V14Q20 13 24 16Q28 13 33 14V23Q28 22 24 25V16",
        ),
        Art::Photo | Art::Raw => (
            if art == Art::Raw { "RAW" } else { "IMG" },
            "M15 24L21 17L26 22L29 19L34 24ZM29 14a1.5 1.5 0 1 0 .1 0",
        ),
        Art::Vector => ("SVG", "M24 12L17 21L21 25H27L31 21ZM24 12V20"),
        Art::Layers => ("PSD", "M15 17L24 13L33 17L24 21ZM15 22L24 26L33 22"),
        Art::Video => ("VID", "M19 13V26L31 19.5Z"),
        Art::Subtitle => ("SUB", "M15 15H33V25H15ZM18 21H22M26 21H30"),
        Art::Audio | Art::Playlist => (
            if art == Art::Audio { "AUD" } else { "LIST" },
            "M21 23V15L31 13V21M21 23a3 2 0 1 1 0-.1M31 21a3 2 0 1 1 0-.1",
        ),
        Art::Archive => ("ZIP", "M21 12H24V15H27M21 18H24V21H27M21 22H27V26H21Z"),
        Art::Disk => ("ISO", "M24 13a6 6 0 1 0 .1 0M24 18a1 1 0 1 0 .1 0"),
        Art::Code => ("SRC", "M19 15L14 20L19 25M29 15L34 20L29 25M26 13L22 26"),
        Art::Data => (
            "DATA",
            "M21 13Q18 13 18 16T15 19Q18 19 18 22T21 25M27 13Q30 13 30 16T33 19Q30 19 30 22T27 25",
        ),
        Art::Config | Art::Registry => (
            if art == Art::Config { "CFG" } else { "REG" },
            "M15 16H33M15 23H33M21 13V19M28 20V26",
        ),
        Art::Script => ("SH", "M16 14L22 19L16 24M25 24H33"),
        Art::App | Art::Library | Art::Android => (
            match art {
                Art::App => "APP",
                Art::Library => "LIB",
                _ => "APK",
            },
            "M16 14H32V25H16ZM16 18H32",
        ),
        Art::Installer | Art::Torrent | Art::Partial => (
            match art {
                Art::Installer => "PKG",
                Art::Torrent => "TOR",
                _ => "PART",
            },
            "M24 12V22M19 17L24 22L29 17M16 25H32",
        ),
        Art::Font => ("FONT", "M17 25L23 13H25L31 25M20 21H28"),
        Art::Link => ("LNK", "M16 25Q16 17 29 17M25 13L30 17L25 21"),
        Art::Database => (
            "DB",
            "M16 16a8 3 0 1 0 16 0a8 3 0 1 0-16 0V23a8 3 0 0 0 16 0V16",
        ),
        Art::Mail => ("MAIL", "M15 14H33V25H15ZM15 14L24 21L33 14"),
        Art::Calendar => ("CAL", "M16 15H32V26H16ZM16 19H32M20 12V16M28 12V16"),
        Art::Contact => ("VCF", "M24 13a3 3 0 1 0 .1 0M17 26Q24 17 31 26"),
        Art::Key => ("KEY", "M20 15a4 4 0 1 0 .1 0M24 19H33V23M29 19V22"),
        Art::Model | Art::Cad => (
            if art == Art::Cad { "CAD" } else { "3D" },
            "M16 16L24 12L32 16V23L24 27L16 23ZM16 16L24 20L32 16M24 20V27",
        ),
        Art::Unknown => ("", "M15 16H26M15 21H31"),
        Art::Blank => ("", ""),
    }
}

pub(super) fn render(look: &Look, small: bool, rgb: u32) -> String {
    let ink = format!("#{rgb:06x}");
    let (fallback, glyph) = mark(look.art);
    let label = if look.label.as_str().is_empty() {
        fallback
    } else {
        look.label.as_str()
    };
    let weight = if small { 3.1 } else { 1.9 };
    let transform = if small {
        "translate(-3.6 5.5) scale(1.15)"
    } else {
        "translate(2.88 6.7) scale(.88)"
    };
    let mut out = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48" viewBox="0 0 48 48"><g fill="none" stroke="{ink}" stroke-width="{weight}" stroke-linejoin="round" stroke-linecap="round"><path d="M10 3H29L40 14V43Q40 45 38 45H10Q8 45 8 43V5Q8 3 10 3ZM29 3V12Q29 14 31 14H40" fill="{ink}" fill-opacity=".055"/>"#
    );
    if !glyph.is_empty() {
        out.push_str(&format!(r#"<path transform="{transform}" d="{glyph}"/>"#));
    }
    out.push_str("</g>");
    if !small && !label.is_empty() {
        out.push_str(r#"<g transform="translate(0 9)">"#);
        letters(&mut out, label, &ink);
        out.push_str("</g>");
    }
    out.push_str("</svg>");
    out
}
