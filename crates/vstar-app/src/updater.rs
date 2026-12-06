//! Checking for a newer FeStar and installing it.
//!
//! At start-up FeStar asks GitHub for the newest release. If it is newer, the
//! status bar shows an "Update" button. The button downloads the file for this
//! computer, puts it in place of the running program and starts it again.

use std::path::{Path, PathBuf};
use std::time::Duration;

use egui::RichText;
use vstar_core::http::{HttpClient, ReqwestClient};
use vstar_core::update::{self, Update};
use vstar_core::{Error, Result};

use crate::task::Task;

/// The file in the release that fits this computer.
#[cfg(windows)]
const ASSET: &str = "festar.exe";
#[cfg(not(windows))]
const ASSET: &str = "festar-linux-x86_64.tar.gz";

const CURRENT: &str = env!("CARGO_PKG_VERSION");

#[derive(Default)]
pub struct UpdateState {
    check: Option<Task<Option<Update>>>,
    /// Gives the path of the new program once it is in place.
    install: Option<Task<PathBuf>>,
    available: Option<Update>,
    error: Option<String>,
    started: bool,
}

fn io(e: std::io::Error) -> Error {
    Error::Network(format!("couldn't write the new version: {e}"))
}

/// Put the downloaded file in place of the running program.
fn replace_program(data: &[u8]) -> Result<PathBuf> {
    let exe = std::env::current_exe().map_err(io)?;
    let dir = exe.parent().unwrap_or(Path::new("."));
    let new = dir.join("festar.new");
    #[cfg(windows)]
    {
        std::fs::write(&new, data).map_err(io)?;
        // A running .exe can be renamed but not overwritten.
        let old = dir.join("festar.old.exe");
        let _ = std::fs::remove_file(&old);
        std::fs::rename(&exe, &old).map_err(io)?;
        if let Err(e) = std::fs::rename(&new, &exe) {
            let _ = std::fs::rename(&old, &exe);
            return Err(io(e));
        }
    }
    #[cfg(not(windows))]
    {
        let work = dir.join("festar-update");
        let _ = std::fs::remove_dir_all(&work);
        std::fs::create_dir_all(&work).map_err(io)?;
        let archive = work.join("festar.tar.gz");
        std::fs::write(&archive, data).map_err(io)?;
        let status = std::process::Command::new("tar")
            .arg("xzf")
            .arg(&archive)
            .arg("-C")
            .arg(&work)
            .status()
            .map_err(io)?;
        if !status.success() {
            let _ = std::fs::remove_dir_all(&work);
            return Err(Error::Network("couldn't unpack the new version".into()));
        }
        let built = work.join("festar-linux-x86_64").join("festar");
        let copied = std::fs::copy(&built, &new).map_err(io);
        let _ = std::fs::remove_dir_all(&work);
        copied?;
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755)).map_err(io)?;
        // On Linux a running program can be replaced by renaming over it.
        std::fs::rename(&new, &exe).map_err(io)?;
    }
    Ok(exe)
}

impl UpdateState {
    /// Called every frame: starts the check once, collects results.
    pub fn poll(&mut self, ctx: &egui::Context) {
        if !self.started {
            self.started = true;
            // Tidy up after the last update.
            if let Ok(exe) = std::env::current_exe() {
                let _ = std::fs::remove_file(exe.with_file_name("festar.old.exe"));
            }
            self.check = Some(Task::spawn(ctx, "Checking for updates", |_| {
                let http = ReqwestClient::new()?;
                update::check(&http, CURRENT, ASSET)
            }));
        }
        if let Some(result) = self.check.as_ref().and_then(Task::poll) {
            self.check = None;
            // A failed check (no network) is not worth showing.
            if let Ok(found) = result {
                self.available = found;
            }
        }
        if let Some(result) = self.install.as_ref().and_then(Task::poll) {
            self.install = None;
            match result {
                Ok(exe) => {
                    // The new program is in place: start it and close this one.
                    // The path comes from before the swap: on Linux,
                    // current_exe() now names the replaced file "(deleted)".
                    match std::process::Command::new(&exe).spawn() {
                        Ok(_) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                        // Stay open, so the user isn't left with nothing.
                        Err(e) => {
                            self.available = None;
                            self.error = Some(format!(
                                "the new version is installed but couldn't be started \
                                 ({e}). Close FeStar and open it again."
                            ));
                        }
                    }
                }
                Err(e) => self.error = Some(e.to_string()),
            }
        }
    }

    /// The button for the left of the status bar. Returns true if it drew
    /// something (so the caller can skip the rest of the bar).
    pub fn show(&mut self, ui: &mut egui::Ui) -> bool {
        if self.install.is_some() {
            ui.spinner();
            ui.label("Installing the update…");
            return true;
        }
        let Some(u) = &self.available else {
            // Installed but not restarted: say so until FeStar is reopened.
            if let Some(e) = &self.error {
                ui.colored_label(ui.visuals().error_fg_color, format!("Update: {e}"));
                return true;
            }
            return false;
        };
        let version = u.version.clone();
        let page = u.page_url.clone();
        let clicked = ui
            .button(RichText::new(format!("Update to {version}")).strong())
            .on_hover_text(format!(
                "Download FeStar {version}, install it and restart. You have {CURRENT}."
            ))
            .clicked();
        if ui.small_button("What's new").clicked() && !page.is_empty() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(page));
        }
        if let Some(e) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, format!("Update failed: {e}"));
        }
        if clicked {
            self.error = None;
            if let Some(u) = self.available.clone() {
                self.install = Some(Task::spawn(
                    ui.ctx(),
                    format!("Downloading FeStar {}", u.version),
                    move |_| {
                        // The program is tens of megabytes: allow a slow line
                        // more than the usual two minutes.
                        let http = ReqwestClient::with_timeout(Duration::from_secs(20 * 60))?;
                        let data = http.get_bytes(&u.asset_url)?;
                        if data.len() < 100_000 {
                            return Err(Error::Network("the downloaded file is too small".into()));
                        }
                        // Only a file that matches the release's checksum is installed.
                        let checksum = http.get_text(&u.checksum_url)?;
                        update::verify(&data, &checksum)?;
                        replace_program(&data)
                    },
                ));
            }
        }
        true
    }
}
