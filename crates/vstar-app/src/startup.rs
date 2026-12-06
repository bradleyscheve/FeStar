//! Opening the window on computers whose graphics drivers misbehave.
//!
//! FeStar draws with wgpu, which picks DirectX 12 or Vulkan on Windows. Some
//! drivers fail there, either with an error or by killing the process outright,
//! and because the Windows build has no console the user saw nothing at all.
//!
//! So startup tries a list of renderers in turn:
//!
//! 1. wgpu with its usual choice (DirectX 12 / Vulkan, or `WGPU_BACKEND`),
//! 2. wgpu on OpenGL only (what `WGPU_BACKEND=gl` does by hand),
//! 3. the separate OpenGL renderer (glow).
//!
//! An error or panic while a renderer starts restarts FeStar with the next one
//! (the window system can't be set up twice in one process). A crash
//! that kills the process can't be caught, so a marker file names the renderer
//! being tried, and it is removed once a few frames have been drawn. If the
//! marker is still there at the next start, that renderer killed FeStar and
//! startup skips it. The renderer that worked is remembered in `graphics.txt`
//! for five minutes; after that the usual renderer is tried again.
//!
//! Everything is written to `startup.log`, a panic is written to `crash.log`,
//! and a message box says where they are when FeStar can't start at all.

use std::io::Write as _;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

use eframe::egui_wgpu::{WgpuSetup, WgpuSetupCreateNew};
use eframe::wgpu;

/// Kept as the old name so saved settings carry over after the rename.
pub const APP_ID: &str = "VStar-RS";

/// Frames drawn before a renderer counts as working.
const FRAMES_TO_CONFIRM: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Attempt {
    /// wgpu with its default backend choice.
    Wgpu,
    /// wgpu restricted to OpenGL.
    WgpuGl,
    /// eframe's OpenGL (glow) renderer.
    Glow,
}

const ATTEMPTS: [Attempt; 3] = [Attempt::Wgpu, Attempt::WgpuGl, Attempt::Glow];

impl Attempt {
    fn name(self) -> &'static str {
        match self {
            Attempt::Wgpu => "wgpu",
            Attempt::WgpuGl => "wgpu-gl",
            Attempt::Glow => "opengl",
        }
    }

    fn describe(self) -> &'static str {
        match self {
            Attempt::Wgpu => "DirectX 12 / Vulkan (wgpu)",
            Attempt::WgpuGl => "OpenGL through wgpu",
            Attempt::Glow => "OpenGL (glow)",
        }
    }

    fn index_of(name: &str) -> Option<usize> {
        ATTEMPTS.iter().position(|a| a.name() == name.trim())
    }

    fn apply(self, options: &mut eframe::NativeOptions) {
        match self {
            Attempt::Wgpu => options.renderer = eframe::Renderer::Wgpu,
            Attempt::WgpuGl => {
                options.renderer = eframe::Renderer::Wgpu;
                let mut setup = WgpuSetupCreateNew::without_display_handle();
                setup.instance_descriptor.backends = wgpu::Backends::GL;
                options.wgpu_options.wgpu_setup = WgpuSetup::CreateNew(setup);
            }
            Attempt::Glow => options.renderer = eframe::Renderer::Glow,
        }
    }
}

/// Which attempt is running, as an index into [`ATTEMPTS`].
static CURRENT: AtomicUsize = AtomicUsize::new(0);
/// Frames drawn by the current attempt.
static FRAMES: AtomicU32 = AtomicU32::new(0);
/// Set once the current attempt has drawn [`FRAMES_TO_CONFIRM`] frames.
static CONFIRMED: AtomicBool = AtomicBool::new(false);
/// The last panic message, so a failed attempt can report it.
static LAST_PANIC: Mutex<Option<String>> = Mutex::new(None);

fn data_dir() -> Option<PathBuf> {
    let dir = eframe::storage_dir(APP_ID)?;
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

fn file(name: &str) -> Option<PathBuf> {
    data_dir().map(|d| d.join(name))
}

fn marker_path() -> Option<PathBuf> {
    file("graphics-starting.txt")
}

fn saved_path() -> Option<PathBuf> {
    file("graphics.txt")
}

fn timestamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("unix {secs}")
}

/// Appends a line to `startup.log` (and stderr, for anyone running from a console).
pub fn log(line: &str) {
    eprintln!("FeStar: {line}");
    let Some(path) = file("startup.log") else {
        return;
    };
    // Keep the log small: start over once it passes 256 KB.
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 256 * 1024) {
        let _ = std::fs::remove_file(&path);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let _ = writeln!(f, "[{}] {line}", timestamp());
    }
}

fn show_error(title: &str, text: &str) {
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title(title)
        .set_description(text)
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
}

fn log_location() -> String {
    data_dir()
        .map(|d| d.display().to_string())
        .unwrap_or_else(|| "(no data folder)".into())
}

/// Writes panics to `crash.log`. A panic after the window is up also gets a
/// message box, since the Windows build has no console to print it to.
fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let message = info.to_string();
        if let Ok(mut last) = LAST_PANIC.lock() {
            *last = Some(message.clone());
        }
        let backtrace = std::backtrace::Backtrace::force_capture();
        let report = format!(
            "FeStar {} crashed ({}, {}).\n\n{message}\n\nBacktrace:\n{backtrace}\n",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            timestamp(),
        );
        if let Some(path) = file("crash.log") {
            let _ = std::fs::write(&path, &report);
        }
        log(&format!("panic: {message}"));
        default_hook(info);
        // Only a panic on the main (window) thread closes FeStar. A panic in a
        // background job (a period search, a download) ends just that job,
        // which then reports an error, so it gets no "has to close" box.
        let on_main_thread = std::thread::current().name() == Some("main");
        if CONFIRMED.load(Ordering::SeqCst) && on_main_thread {
            show_error(
                "FeStar has crashed",
                &format!(
                    "FeStar ran into an error and has to close.\n\n{message}\n\n\
                     Details are in crash.log in:\n{}",
                    log_location()
                ),
            );
        }
    }));
}

/// Called by the app on every frame. After a few frames the renderer counts as
/// working: the crash marker is removed and the renderer is remembered.
pub fn frame_drawn() {
    if CONFIRMED.load(Ordering::Relaxed) {
        return;
    }
    if FRAMES.fetch_add(1, Ordering::SeqCst) + 1 < FRAMES_TO_CONFIRM {
        return;
    }
    CONFIRMED.store(true, Ordering::SeqCst);
    let index = CURRENT.load(Ordering::SeqCst);
    let attempt = ATTEMPTS[index];
    if let Some(marker) = marker_path() {
        let _ = std::fs::remove_file(marker);
    }
    if let Some(saved) = saved_path() {
        if index == 0 {
            let _ = std::fs::remove_file(saved);
        } else {
            let _ = std::fs::write(saved, attempt.name());
        }
    }
    log(&format!("window is drawing with {}", attempt.describe()));
}

/// How long a fallback renderer is remembered. After this FeStar tries the
/// usual renderer again, so a one-off failure (two copies started at once, a
/// driver being updated) doesn't leave it on OpenGL for good.
const FALLBACK_MEMORY: std::time::Duration = std::time::Duration::from_secs(5 * 60);

/// The renderer saved in `graphics.txt`, if it was saved less than
/// [`FALLBACK_MEMORY`] ago. An older one is removed.
fn saved_fallback() -> Option<String> {
    let path = saved_path()?;
    let modified = std::fs::metadata(&path).ok()?.modified().ok()?;
    // A clock set backwards gives an error here: treat that as recent.
    let age = modified.elapsed().unwrap_or_default();
    if age > FALLBACK_MEMORY {
        let _ = std::fs::remove_file(&path);
        log(&format!(
            "the fallback renderer was chosen {} minutes ago; trying the usual one again",
            age.as_secs() / 60
        ));
        return None;
    }
    std::fs::read_to_string(path).ok()
}

/// Set on a copy of FeStar started to try the next renderer.
const RELAUNCH_ENV: &str = "FESTAR_GRAPHICS_RETRY";
/// The failures so far, passed to the relaunched copy for the final message.
const FAILURES_ENV: &str = "FESTAR_GRAPHICS_FAILURES";

/// Runs the app, falling back to other renderers if one fails to start.
///
/// Each process tries one renderer. When it fails, FeStar starts a fresh copy
/// of itself for the next one, because the window system can't be set up a
/// second time in the same process after a failure.
pub fn run(options: eframe::NativeOptions, open_file: Option<PathBuf>) -> eframe::Result {
    install_panic_hook();
    let relaunched = std::env::var_os(RELAUNCH_ENV).is_some();
    let mut failures: Vec<String> = std::env::var(FAILURES_ENV)
        .ok()
        .filter(|f| !f.is_empty())
        .map(|f| f.lines().map(str::to_owned).collect())
        .unwrap_or_default();
    // Don't hand these on to anything FeStar starts later (e.g. Stellarium).
    // SAFETY: nothing else is running yet; no other threads read the environment.
    unsafe {
        std::env::remove_var(RELAUNCH_ENV);
        std::env::remove_var(FAILURES_ENV);
    }
    if !relaunched {
        log(&format!(
            "FeStar {} starting on {}",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS
        ));
    }

    let mut start = 0;
    if std::env::var_os("VSTAR_OPENGL").is_some() {
        start = Attempt::index_of("opengl").unwrap_or(0);
        log("VSTAR_OPENGL is set: using OpenGL");
    } else if let Some(saved) = saved_fallback()
        && let Some(i) = Attempt::index_of(&saved)
    {
        start = i;
        log(&format!(
            "using {} (worked last time)",
            ATTEMPTS[i].describe()
        ));
    }
    if let Some(crashed) = marker_path().and_then(|p| std::fs::read_to_string(p).ok())
        && let Some(i) = Attempt::index_of(&crashed)
    {
        if !relaunched {
            log(&format!(
                "the last start ended while opening {}; skipping it",
                ATTEMPTS[i].describe()
            ));
        }
        start = start.max(i + 1);
    }
    if start >= ATTEMPTS.len() {
        if let Some(p) = marker_path() {
            let _ = std::fs::remove_file(p);
        }
        if let Some(p) = saved_path() {
            let _ = std::fs::remove_file(p);
        }
        if relaunched {
            return give_up(&failures);
        }
        // Every renderer failed on an earlier start. Clear the history and try
        // them all again rather than refusing to start forever.
        log("every renderer failed before; trying them all again");
        start = 0;
    }

    let attempt = ATTEMPTS[start];
    CURRENT.store(start, Ordering::SeqCst);
    if let Some(marker) = marker_path() {
        let _ = std::fs::write(marker, attempt.name());
    }
    log(&format!("trying {}", attempt.describe()));

    let mut attempt_options = options;
    attempt.apply(&mut attempt_options);
    let app_file = open_file.clone();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        eframe::run_native(
            APP_ID,
            attempt_options,
            Box::new(move |cc| Ok(Box::new(crate::app::VStarApp::new(cc, app_file)))),
        )
    }));

    if CONFIRMED.load(Ordering::SeqCst) {
        // The app ran; whatever happened next is not a startup problem.
        return match result {
            Ok(r) => r,
            // The panic hook has already logged it and told the user.
            Err(_) => std::process::exit(101),
        };
    }

    let reason = match result {
        Ok(Ok(())) => {
            // Closed before the window drew anything; nothing to fall back from.
            if let Some(marker) = marker_path() {
                let _ = std::fs::remove_file(marker);
            }
            log("closed before the first frame");
            return Ok(());
        }
        Ok(Err(err)) => err.to_string(),
        Err(_) => LAST_PANIC
            .lock()
            .ok()
            .and_then(|p| p.clone())
            .unwrap_or_else(|| "panic".into()),
    };
    // One line per failure; the message box lists them.
    let reason = reason.replace(['\r', '\n'], " ");
    log(&format!("{} failed: {reason}", attempt.describe()));
    failures.push(format!("• {}: {reason}", attempt.describe()));

    if start + 1 >= ATTEMPTS.len() {
        if let Some(marker) = marker_path() {
            let _ = std::fs::remove_file(marker);
        }
        return give_up(&failures);
    }

    // The marker still names the renderer that failed, so the new copy skips it.
    let Ok(exe) = std::env::current_exe() else {
        return give_up(&failures);
    };
    log(&format!(
        "restarting FeStar to try {}",
        ATTEMPTS[start + 1].describe()
    ));
    let status = std::process::Command::new(exe)
        .args(std::env::args_os().skip(1))
        .env(RELAUNCH_ENV, "1")
        .env(FAILURES_ENV, failures.join("\n"))
        .status();
    match status {
        Ok(status) => std::process::exit(status.code().unwrap_or(1)),
        Err(err) => {
            log(&format!("could not restart FeStar: {err}"));
            give_up(&failures)
        }
    }
}

/// Tells the user that no renderer worked and where the details are.
fn give_up(failures: &[String]) -> eframe::Result {
    let text = format!(
        "FeStar could not open its window. Every way FeStar knows to draw it \
         failed on this computer:\n\n{}\n\nUpdating the graphics driver often \
         fixes this. The details are in startup.log in:\n{}",
        failures.join("\n"),
        log_location()
    );
    log("giving up: no renderer worked");
    show_error("FeStar could not start", &text);
    std::process::exit(1)
}
