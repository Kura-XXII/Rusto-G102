use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

const INSTANCE_ADDR: &str = "127.0.0.1:47102";

pub struct SingleInstanceGuard {
    listener: TcpListener,
    pub show_requested: Arc<AtomicBool>,
}

/// Attempts to acquire the single-instance lock.
/// Returns `Some(guard)` if this is the first instance, or `None` if another instance
/// is already running (after signaling it to bring its window to the front).
pub fn acquire(wait_for_restart: bool) -> Option<SingleInstanceGuard> {
    let deadline = Instant::now() + if wait_for_restart {
        Duration::from_secs(4)
    } else {
        Duration::ZERO
    };

    loop {
        match TcpListener::bind(INSTANCE_ADDR) {
            Ok(listener) => {
                let _ = listener.set_nonblocking(true);
                return Some(SingleInstanceGuard {
                    listener,
                    show_requested: Arc::new(AtomicBool::new(false)),
                });
            }
            Err(_) => {
                if wait_for_restart && Instant::now() < deadline {
                    thread::sleep(Duration::from_millis(120));
                    continue;
                }
                // Signal the existing running instance to restore and focus its window.
                if let Ok(mut stream) = TcpStream::connect(INSTANCE_ADDR) {
                    let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
                    let _ = stream.write_all(b"SHOW\n");
                    let _ = stream.flush();
                }
                return None;
            }
        }
    }
}

impl SingleInstanceGuard {
    /// Spawns a tiny background listener that sets `show_requested` and wakes the egui window.
    pub fn start_listener(self, ctx: eframe::egui::Context) -> Arc<AtomicBool> {
        let flag = Arc::clone(&self.show_requested);
        let listener = self.listener;
        let _ = thread::Builder::new()
            .name("rusto-single-instance".into())
            .spawn(move || loop {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_read_timeout(Some(Duration::from_millis(300)));
                        let mut buf = [0u8; 32];
                        if let Ok(n) = stream.read(&mut buf) {
                            if buf[..n].starts_with(b"SHOW") {
                                flag.store(true, Ordering::Relaxed);
                                ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Visible(true));
                                ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Minimized(false));
                                ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Focus);
                                ctx.request_repaint();
                            }
                        }
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(120));
                    }
                    Err(_) => break,
                }
            });
        self.show_requested
    }
}
