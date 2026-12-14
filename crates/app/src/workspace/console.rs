//! A private tmux PTY per window. Only a worker talks to tmux. Hiding preserves the shell.
use super::Workspace;
use crate::theme;
use gpui::{
    AnyElement, Context, FocusHandle, KeyDownEvent, MouseButton, Window, div, prelude::*, px,
};
use std::{path::PathBuf, process::Command, time::Duration};

enum Input {
    Literal(String),
    Key(String),
    Visible(bool),
}
pub(super) struct Console {
    focus: FocusHandle,
    input: flume::Sender<Input>,
    screen: String,
    visible: bool,
}

fn worker(dir: PathBuf, cols: usize, input: flume::Receiver<Input>, output: flume::Sender<String>) {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let socket = format!(
        "omarke-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    );
    let tmux = || {
        let mut c = Command::new("/usr/bin/tmux");
        c.env_remove("TMUX")
            .args(["-L", &socket, "-f", "/dev/null"]);
        c
    };
    let start = tmux()
        .args([
            "new-session",
            "-d",
            "-s",
            "console",
            "-x",
            &cols.to_string(),
            "-y",
            "11",
            "-c",
        ])
        .arg(&dir)
        .output();
    if !start.is_ok_and(|o| o.status.success()) {
        let _ = output.send(
            "Unable to start tmux in this folder. Check the folder and the tmux package.".into(),
        );
        return;
    }
    let mut last = String::new();
    let mut visible = true;
    loop {
        let timeout = if visible {
            Duration::from_millis(180)
        } else {
            Duration::from_secs(60)
        };
        match input.recv_timeout(timeout) {
            Ok(Input::Visible(v)) => visible = v,
            Ok(Input::Literal(s)) => {
                let _ = tmux()
                    .args(["send-keys", "-t", "console", "-l", "--", &s])
                    .output();
            }
            Ok(Input::Key(s)) => {
                let _ = tmux()
                    .args(["send-keys", "-t", "console", "--", &s])
                    .output();
            }
            Err(flume::RecvTimeoutError::Disconnected) => break,
            Err(flume::RecvTimeoutError::Timeout) => {}
        }
        if !visible || !input.is_empty() {
            continue;
        }
        let Ok(frame) = tmux()
            .args([
                "capture-pane",
                "-pt",
                "console",
                ";",
                "display-message",
                "-pt",
                "console",
                "#{cursor_y} #{cursor_x}",
            ])
            .output()
        else {
            break;
        };
        if !frame.status.success() {
            break;
        }
        let raw = String::from_utf8_lossy(&frame.stdout);
        let mut lines = raw.lines().map(str::to_owned).collect::<Vec<_>>();
        if let Some(pos) = lines.pop() {
            let mut coords = pos
                .split_whitespace()
                .filter_map(|s| s.parse::<usize>().ok());
            if let (Some(y), Some(x)) = (coords.next(), coords.next())
                && let Some(line) = lines.get_mut(y)
            {
                let pad = x.saturating_sub(line.chars().count());
                line.push_str(&" ".repeat(pad.min(cols)));
                let at = line.char_indices().nth(x).map_or(line.len(), |v| v.0);
                line.insert(at, '▏');
            }
        }
        let screen = lines.join("\n");
        if screen != last {
            last = screen.clone();
            if output.send(screen).is_err() {
                break;
            }
        }
    }
    let _ = tmux().args(["kill-session", "-t", "console"]).output();
}

impl Workspace {
    fn toggle_console(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(panel) = self.console.as_mut() {
            panel.visible = !panel.visible;
            let _ = panel.input.send(Input::Visible(panel.visible));
            if panel.visible {
                window.focus(&panel.focus, cx);
            } else {
                self.focus_active(window, cx);
            }
        } else {
            let Some(dir) = self
                .active_view()
                .read(cx)
                .current_path()
                .filter(|p| p.is_absolute())
                .map(PathBuf::from)
            else {
                return;
            };
            let width = f32::from(window.viewport_size().width - theme::sidebar_width());
            let cols =
                ((width - 32.) / (f32::from(theme::fs_12()) * 0.62)).clamp(24., 240.) as usize;
            let (send, rx) = flume::unbounded();
            let (tx, receive) = flume::unbounded();
            crate::explorer::spawn_thread("omarke-terminal", move || worker(dir, cols, rx, tx));
            let focus = cx.focus_handle();
            window.focus(&focus, cx);
            self.console = Some(Console {
                focus,
                input: send,
                screen: "Starting terminal…".into(),
                visible: true,
            });
            cx.spawn_in(window, async move |this, cx| {
                while let Ok(text) = receive.recv_async().await {
                    if this
                        .update_in(cx, |this, _, cx| {
                            if let Some(panel) = this.console.as_mut() {
                                panel.screen = text;
                                if panel.visible {
                                    cx.notify();
                                }
                            }
                        })
                        .is_err()
                    {
                        return;
                    }
                }
                let _ = this.update_in(cx, |this, window, cx| {
                    if let Some(c) = this.console.take() {
                        if c.focus.is_focused(window) {
                            this.focus_active(window, cx);
                        }
                        if c.screen.starts_with("Unable to") {
                            this.active_view().update(cx, |e, cx| {
                                e.notice.text = Some(c.screen);
                                cx.notify();
                            });
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        cx.notify();
    }
    pub(super) fn console_key(
        &mut self,
        e: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let k = &e.keystroke;
        if k.key == "f4" && k.modifiers == Default::default() {
            self.toggle_console(window, cx);
            cx.stop_propagation();
            window.prevent_default();
            return;
        }
        let Some(c) = self
            .console
            .as_ref()
            .filter(|p| p.visible && p.focus.is_focused(window))
        else {
            return;
        };
        let msg = if k.modifiers.control && k.key.len() == 1 {
            Input::Key(format!("C-{}", k.key))
        } else if let Some(s) = &k.key_char
            && !s.chars().any(char::is_control)
        {
            Input::Literal(s.clone())
        } else {
            Input::Key(
                match k.key.as_str() {
                    "enter" => "Enter",
                    "space" => "Space",
                    "backspace" => "BSpace",
                    "tab" => "Tab",
                    "escape" => "Escape",
                    "up" => "Up",
                    "down" => "Down",
                    "left" => "Left",
                    "right" => "Right",
                    "delete" => "DC",
                    "home" => "Home",
                    "end" => "End",
                    _ => return,
                }
                .into(),
            )
        };
        let _ = c.input.send(msg);
        cx.stop_propagation();
        window.prevent_default();
    }
    pub(super) fn with_console(&self, body: AnyElement, cx: &mut Context<Self>) -> AnyElement {
        let Some(c) = self.console.as_ref().filter(|p| p.visible) else {
            return body;
        };
        let focus = c.focus.clone();
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(div().flex().min_h_0().flex_1().child(body))
            .child(
                div()
                    .id("om-terminal")
                    .track_focus(&focus)
                    .bg(theme::surface())
                    .border_t_1()
                    .border_color(theme::signal())
                    .px(px(12.))
                    .py(px(6.))
                    .overflow_hidden()
                    .flex_none()
                    .on_mouse_down(MouseButton::Left, move |_, w, cx| w.focus(&focus, cx))
                    .child(
                        div()
                            .id("terminal-hide")
                            .cursor_pointer()
                            .text_color(theme::signal())
                            .text_size(theme::fs_12())
                            .child("Terminal     ·     F4 to hide     ·     exit to end session")
                            .on_click(cx.listener(|this, _, w, cx| this.toggle_console(w, cx))),
                    )
                    .child(
                        div()
                            .font_family(theme::mono_font())
                            .text_color(theme::text())
                            .text_size(theme::fs_12())
                            .line_height(theme::scaled_px(16.))
                            .h(theme::scaled_px(176.))
                            .whitespace_nowrap()
                            .child(c.screen.clone()),
                    ),
            )
            .into_any_element()
    }
}
