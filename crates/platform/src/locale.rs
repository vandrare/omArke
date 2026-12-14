//! Which of Arke's languages a system locale stands for: the same rules on every system, fed the
//! locale names each system reports.

/// Resolve supported UI locales, falling back to English.
pub(crate) fn locale_for(system: &str) -> &'static str {
    let lower = system.to_ascii_lowercase();
    if is_language(&lower, "ja") {
        "ja"
    } else if is_language(&lower, "de") {
        "de"
    } else if is_language(&lower, "es") {
        "es"
    } else if is_language(&lower, "pt") {
        // Portugal's Portuguese reads Brazilian text far better than English.
        "pt-BR"
    } else if is_language(&lower, "ru") {
        "ru"
    } else if is_language(&lower, "fr") {
        // fr-CA, fr-BE, fr-CH and the other regions read the same French.
        "fr"
    } else if is_language(&lower, "ko") {
        "ko"
    } else if is_language(&lower, "th") {
        "th"
    } else {
        "en"
    }
}

/// Whether the lower-case locale name is `code` itself or one of its regions (`de`, `de-AT`).
pub(crate) fn is_language(lower: &str, code: &str) -> bool {
    lower
        .strip_prefix(code)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(['-', '_']))
}

/// [`locale_for`], but `None` for a language Arke has no locale for (it would read as English).
pub(crate) fn display_locale_for(name: &str) -> Option<&'static str> {
    let locale = locale_for(name);
    (locale != "en" || is_language(&name.to_ascii_lowercase(), "en")).then_some(locale)
}

/// Locale text is laid out in for UI language `ui` on a system whose user locale is `system`
/// (as the system's `user_locale_name` reports it), or `None` to keep the system's.
///
pub fn text_locale(ui: &str, system: &str) -> Option<&'static str> {
    let lower = system.to_ascii_lowercase();
    let (own, same) = match ui {
        "ja" => ("ja-JP", is_language(&lower, "ja")),
        "ko" => ("ko-KR", is_language(&lower, "ko")),
        _ => return None,
    };
    (!same).then_some(own)
}

#[cfg(test)]
mod tests {
    use super::{display_locale_for, locale_for, text_locale};

    #[test]
    fn display_language_without_a_translation_is_none() {
        assert_eq!(display_locale_for("en-US"), Some("en"));
        assert_eq!(display_locale_for("zh-TW"), None);
        assert_eq!(display_locale_for("fr-FR"), Some("fr"));
        assert_eq!(display_locale_for("it-IT"), None);
    }

    /// A CJK UI language lays text out in its own locale, unless the system's is already of that
    /// language and script; other UI languages keep the system's.
    #[test]
    fn maps_ui_languages_to_text_locales() {
        for system in ["en-US", "zh-TW", "zh-CN", "ko-KR", "jav"] {
            assert_eq!(text_locale("ja", system), Some("ja-JP"), "{system}");
        }
        for system in ["en-US", "zh-TW", "zh-CN", "ja-JP", "kok-IN"] {
            assert_eq!(text_locale("ko", system), Some("ko-KR"), "{system}");
        }
        for (ui, system) in [("ja", "ja-JP"), ("ja", "JA"), ("ko", "ko-KR")] {
            assert_eq!(text_locale(ui, system), None, "{ui} on {system}");
        }
        for ui in ["en", "de", "es", "pt-BR", "ru", "fr", "th", ""] {
            for system in ["en-US", "zh-TW", "zh-CN", "ja-JP", "ko-KR"] {
                assert_eq!(text_locale(ui, system), None, "{ui} on {system}");
            }
        }
    }

    #[test]
    fn maps_system_locales_to_ui_languages() {
        for unsupported in ["zh-TW", "zh-CN", "zh-Hant", "zh"] {
            assert_eq!(locale_for(unsupported), "en");
        }
        for (system, ui) in [
            ("ja-JP", "ja"),
            ("de-DE", "de"),
            ("de-AT", "de"),
            ("es-ES", "es"),
            ("es-MX", "es"),
            ("pt-BR", "pt-BR"),
            ("pt-PT", "pt-BR"),
            ("DE", "de"),
            ("ru-RU", "ru"),
            ("ru", "ru"),
            ("ru-UA", "ru"),
            ("fr-FR", "fr"),
            ("fr-CA", "fr"),
            ("fr-BE", "fr"),
            ("fr-CH", "fr"),
            ("FR", "fr"),
            ("ko-KR", "ko"),
            ("ko", "ko"),
            ("th-TH", "th"),
            ("th", "th"),
            ("TH", "th"),
        ] {
            assert_eq!(locale_for(system), ui, "{system}");
        }
        for en in [
            "en-US", "", "zhx", "dex", "jav", "frx", "rus", "kok-IN", "thx",
        ] {
            assert_eq!(locale_for(en), "en", "{en}");
        }
    }
}
