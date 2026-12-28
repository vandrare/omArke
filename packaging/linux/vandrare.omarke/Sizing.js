// Mirror theme::set_typography and the logical sizes in crates/ui/src/theme.rs.
function resolve(settings, shellSize) {
    function clamp(value, fallback, min, max) {
        return Number.isInteger(value) && value >= 0
            ? Math.max(min, Math.min(max, value)) : fallback
    }
    const scale = clamp(settings.ui_scale, 100, 80, 150) / 100
    const base = settings.follow_shell_font === true
        ? clamp(shellSize, 12, 9, 20) : clamp(settings.global_size, 14, 12, 18)
    function role(value, auto, min, max) {
        const size = Number.isInteger(value) && value > 0 ? value : auto
        return Math.round(scale * clamp(size, auto, min, max))
    }
    return {
        header: role(settings.header_size, base + 5, 14, 24),
        sidebar: role(settings.sidebar_size, base, 11, 20),
        footer: role(settings.footer_size, base + 1, 11, 20),
        icon: Math.round(scale * 16),
        toolbar: Math.round(scale * 22 * clamp(settings.toolbar_pct, 100, 75, 125) / 100)
    }
}
