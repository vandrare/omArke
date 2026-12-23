//! Read-only measurement of the directory service, including partial listings.
//! Use a local directory or an already mounted share. No files are created.
use arke_core::{DirService, IoEvent, ListOptions, fs::RealFs};
use std::{
    sync::{Arc, mpsc},
    time::Duration,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os().nth(1).ok_or("expected a folder path")?;
    let (tx, rx) = mpsc::channel();
    let service = DirService::new(
        Arc::new(RealFs),
        Arc::new(move |event| {
            let _ = tx.send(event);
        }),
    );
    service.navigate(
        path.into(),
        ListOptions {
            sort: Default::default(),
            show_hidden: false,
            watch: false,
            follow_shortcut: false,
        },
    );
    loop {
        match rx.recv_timeout(Duration::from_secs(60))? {
            IoEvent::Listing {
                entries,
                timing,
                complete,
                ..
            } => {
                println!(
                    "{} entries · {:.1?} elapsed · {:.1?} sort · {}",
                    entries.len(),
                    timing.total,
                    timing.sort,
                    if complete { "complete" } else { "partial" }
                );
                if complete {
                    return Ok(());
                }
            }
            _ => return Err("directory listing failed".into()),
        }
    }
}
