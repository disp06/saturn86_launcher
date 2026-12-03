//! Launching games and tracking play sessions in background threads.

use crate::platform;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub enum SessionEvent {
    Started { game: u64, pid: u32 },
    Ended { game: u64, secs: u64 },
    Failed { game: u64, error: String },
    Log(String),
}

#[derive(Clone)]
pub struct Active {
    pub game: u64,
    pub started: Instant,
}

pub type Queue = Arc<Mutex<Vec<SessionEvent>>>;

pub struct LaunchSpec {
    pub game: u64,
    pub exe: String,
    pub args: Vec<String>,
    pub pre_launch: String,
    pub track_dir: String,
}

/// Spawn a session thread. Events are queued; `wake` is called after each event (to repaint / restore the UI).
pub fn launch(spec: LaunchSpec, queue: Queue, wake: impl Fn(bool) + Send + 'static) {
    std::thread::Builder::new()
        .name(format!("s86-session-{}", spec.game))
        .spawn(move || {
            let push = |e: SessionEvent| queue.lock().unwrap().push(e);
            let exe_path = Path::new(&spec.exe);
            let cwd = exe_path.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| ".".into());

            if !spec.pre_launch.trim().is_empty() {
                push(SessionEvent::Log(format!("PRE-LAUNCH SCRIPT: {}", spec.pre_launch.trim())));
                match platform::run_script(spec.pre_launch.trim(), &cwd) {
                    Ok(0) => {}
                    Ok(c) => push(SessionEvent::Log(format!("PRE-LAUNCH SCRIPT EXIT CODE {c}"))),
                    Err(e) => push(SessionEvent::Log(format!("PRE-LAUNCH SCRIPT FAILED: {e}"))),
                }
            }

            let started = Instant::now();
            let spawned = match platform::launch(&spec.exe, &spec.args, &cwd) {
                Ok(s) => s,
                Err(e) => {
                    push(SessionEvent::Failed { game: spec.game, error: e });
                    wake(false);
                    return;
                }
            };
            push(SessionEvent::Started { game: spec.game, pid: spawned.pid });
            wake(false);
            (spawned.wait)();
            let mut last_alive = Instant::now();

            // The direct child exited. Many games use launchers/bootstrappers that hand over to another
            // process living in the same directory, so keep watching the game directory.
            let me = std::process::id();
            let track = if spec.track_dir.is_empty() { cwd.to_string_lossy().to_string() } else { spec.track_dir.clone() };
            let quick_exit = started.elapsed() < Duration::from_secs(20);
            let mut misses = 0;
            let mut waited_for_handoff = Duration::ZERO;
            loop {
                let alive = !platform::processes_under(&track, me).is_empty();
                if alive {
                    misses = 0;
                    last_alive = Instant::now();
                } else {
                    misses += 1;
                    // Short-lived bootstrapper: give the real game some time to appear.
                    if quick_exit && waited_for_handoff < Duration::from_secs(15) {
                        waited_for_handoff += Duration::from_secs(3);
                        if misses < 5 {
                            std::thread::sleep(Duration::from_secs(3));
                            continue;
                        }
                    }
                    if misses >= 2 {
                        break;
                    }
                }
                std::thread::sleep(Duration::from_secs(3));
            }
            // Session lasts until the last moment a game process was seen alive.
            let _ = misses;
            let secs = last_alive.duration_since(started).as_secs();
            push(SessionEvent::Ended { game: spec.game, secs });
            wake(true);
        })
        .expect("spawn session thread");
}
