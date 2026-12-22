//! Best-effort progress for the optional Omarchy widget. Never transmit paths.
//! One writer per active batch, with a bounded queue so a stalled shell cannot
//! block file operations. Closing the stream clears the widget on quit, too.
use super::TaskbarProgress;
use std::{
    io::Write,
    os::unix::net::UnixStream,
    path::PathBuf,
    sync::mpsc::{SyncSender, TrySendError, sync_channel},
    time::Duration,
};

#[derive(Default)]
pub(super) struct Reporter(Option<SyncSender<TaskbarProgress>>);

impl Reporter {
    pub(super) fn report(&mut self, value: TaskbarProgress) {
        if value == TaskbarProgress::Off {
            self.0 = None;
            return;
        }
        if let Some(tx) = &self.0
            && !matches!(tx.try_send(value), Err(TrySendError::Disconnected(_)))
        {
            return;
        }
        let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
        else {
            return;
        };
        let path = dir.join("vandrare.omarke.sock");
        let (tx, rx) = sync_channel(1);
        let _ = tx.try_send(value);
        if std::thread::Builder::new()
            .name("bar-progress".into())
            .spawn(move || {
                let mut connection = None;
                let mut retry = std::time::Instant::now();
                for next in rx {
                    if connection.is_none() {
                        if std::time::Instant::now() < retry {
                            continue;
                        }
                        retry = std::time::Instant::now() + Duration::from_secs(2);
                        let Ok(stream) = UnixStream::connect(&path) else {
                            continue;
                        };
                        if stream
                            .set_write_timeout(Some(Duration::from_millis(200)))
                            .is_err()
                        {
                            continue;
                        }
                        connection = Some(stream);
                    }
                    if let Some(stream) = &mut connection
                        && send(stream, next).is_err()
                    {
                        connection = None;
                    }
                }
            })
            .is_ok()
        {
            self.0 = Some(tx);
        }
    }
}
fn send(stream: &mut UnixStream, value: TaskbarProgress) -> std::io::Result<()> {
    match value {
        TaskbarProgress::Indeterminate => writeln!(stream, "busy"),
        TaskbarProgress::Paused(n) => writeln!(stream, "paused {n}"),
        TaskbarProgress::Percent(n) => writeln!(stream, "progress {n}"),
        TaskbarProgress::Off => Ok(()),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bar_progress_stream() {
        use std::io::Read;
        let (mut a, mut b) = UnixStream::pair().unwrap();
        for state in [
            TaskbarProgress::Indeterminate,
            TaskbarProgress::Percent(55),
            TaskbarProgress::Paused(55),
            TaskbarProgress::Off,
        ] {
            send(&mut a, state).unwrap();
        }
        drop(a);
        let mut output = String::new();
        b.read_to_string(&mut output).unwrap();
        assert_eq!(output, "busy\nprogress 55\npaused 55\n");
    }
}
