//! Finds, downloads and installs new versions from the project's GitHub releases.

use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Mutex},
    thread,
};

use eframe::egui::Context;

const RELEASES: &str = "https://github.com/CynicaGaming/TCG-Viewer/releases";
const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Step {
    Checking,
    Latest,
    Available,
    Downloading,
    Ready,
    CheckFailed,
    UpdateFailed,
}

#[derive(Clone)]
pub struct Updater {
    step: Arc<Mutex<Step>>,
    ctx: Context,
}

impl Updater {
    /// Looks for a new version right away, without holding up the app.
    pub fn new(ctx: &Context) -> Self {
        let updater = Self {
            step: Arc::new(Mutex::new(Step::Checking)),
            ctx: ctx.clone(),
        };
        updater.check();
        updater
    }

    pub fn step(&self) -> Step {
        *self.step.lock().unwrap()
    }

    fn set(&self, step: Step) {
        *self.step.lock().unwrap() = step;
        self.ctx.request_repaint();
    }

    pub fn check(&self) {
        self.set(Step::Checking);
        let updater = self.clone();
        thread::spawn(move || {
            updater.set(match latest(RELEASES) {
                Ok(Some(version)) if newer(&version, VERSION) => Step::Available,
                Ok(_) => Step::Latest,
                Err(_) => Step::CheckFailed,
            });
            // By now the version this one replaced has closed.
            if let Ok(exe) = std::env::current_exe() {
                old_names(&exe).for_each(|old| _ = fs::remove_file(old));
            }
        });
    }

    pub fn download(&self) {
        self.set(Step::Downloading);
        let updater = self.clone();
        thread::spawn(move || {
            let done = std::env::current_exe()
                .and_then(|exe| download(RELEASES, &exe.with_extension("new")));
            updater.set(done.map_or(Step::UpdateFailed, |()| Step::Ready));
        });
    }

    /// Whether the new version has started, so this one should close.
    pub fn restart(&self) -> bool {
        let started = std::env::current_exe().and_then(|exe| {
            swap(&exe)?;
            Command::new(&exe).spawn()
        });
        if started.is_err() {
            self.set(Step::UpdateFailed);
        }
        started.is_ok()
    }
}

/// Windows has come with curl since 2018, and it trusts the certificates Windows trusts.
pub fn curl(args: &[&str]) -> io::Result<Vec<u8>> {
    // The full path, so a curl.exe left next to the app is never run instead.
    #[cfg(windows)]
    let mut command = {
        use std::os::windows::process::CommandExt;
        let windows = std::env::var("SystemRoot").unwrap_or(r"C:\Windows".into());
        let mut command = Command::new(Path::new(&windows).join(r"System32\curl.exe"));
        command.creation_flags(0x0800_0000); // no console window
        command
    };
    #[cfg(not(windows))]
    let mut command = Command::new("curl");

    let output = command
        .args(["--silent", "--fail", "--location", "--retry", "2"])
        .args(["--connect-timeout", "10"])
        // Give up on a connection that has gone quiet.
        .args(["--speed-limit", "1000", "--speed-time", "30"])
        .args([
            "--user-agent",
            concat!("TCGViewer/", env!("CARGO_PKG_VERSION")),
        ])
        .args(args)
        .output()?;
    if !output.status.success() {
        return Err(io::Error::other(format!("curl: {}", output.status)));
    }
    Ok(output.stdout)
}

/// The newest version, or nothing before the first release. GitHub sends "latest" on to the
/// release's own page, whose address ends in its version.
fn latest(releases: &str) -> io::Result<Option<String>> {
    let nowhere = if cfg!(windows) { "NUL" } else { "/dev/null" };
    let page = format!("{releases}/latest");
    let address = curl(&[
        "--output",
        nowhere,
        "--write-out",
        "%{url_effective}",
        &page,
    ])?;
    Ok(String::from_utf8_lossy(&address)
        .rsplit_once("/tag/v")
        .map(|(_, version)| version.to_string()))
}

fn newer(version: &str, than: &str) -> bool {
    let parts = |text: &str| -> Option<Vec<u32>> {
        text.split('.').map(|part| part.parse().ok()).collect()
    };
    match (parts(version), parts(than)) {
        (Some(version), Some(than)) => version > than,
        _ => false,
    }
}

fn download(releases: &str, to: &Path) -> io::Result<()> {
    let from = format!("{releases}/latest/download/tcg-viewer.exe");
    curl(&["--output", &to.to_string_lossy(), &from]).map(drop)
}

/// What a replaced version can be called until it has closed and can be removed.
fn old_names(exe: &Path) -> impl Iterator<Item = PathBuf> {
    ["old", "old1", "old2", "old3"]
        .map(|name| exe.with_extension(name))
        .into_iter()
}

/// Puts the downloaded version in place of the running one, which Windows lets us rename but
/// not overwrite.
fn swap(exe: &Path) -> io::Result<()> {
    // Windows won't replace a copy that is still open, so step past it to the next name.
    let old = old_names(exe)
        .find(|old| !old.exists() || fs::remove_file(old).is_ok())
        .ok_or(io::ErrorKind::AlreadyExists)?;
    fs::rename(exe, &old)?;
    fs::rename(exe.with_extension("new"), exe).inspect_err(|_| _ = fs::rename(&old, exe))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_as_numbers() {
        assert!(newer("0.10.0", "0.9.9"));
        assert!(newer("1.0.0", "0.14.2"));
        assert!(!newer("0.14.0", "0.14.0"));
        assert!(!newer("0.13.9", "0.14.0"));
        assert!(!newer("nonsense", "0.14.0"));
    }

    #[test]
    fn a_failed_swap_keeps_the_app() {
        let folder = std::env::temp_dir().join(format!("tcg-viewer-{}", fastrand::u64(..)));
        fs::create_dir(&folder).unwrap();
        let exe = folder.join("app.exe");
        fs::write(&exe, "one").unwrap();
        assert!(swap(&exe).is_err());
        assert_eq!(fs::read(&exe).unwrap(), b"one");

        fs::write(folder.join("app.new"), "two").unwrap();
        swap(&exe).unwrap();
        assert_eq!(fs::read(&exe).unwrap(), b"two");
        assert_eq!(fs::read(folder.join("app.old")).unwrap(), b"one");

        // A folder can't be removed as a file, just like a copy that is still open.
        fs::remove_file(folder.join("app.old")).unwrap();
        fs::create_dir(folder.join("app.old")).unwrap();
        fs::write(folder.join("app.new"), "three").unwrap();
        swap(&exe).unwrap();
        assert_eq!(fs::read(&exe).unwrap(), b"three");
        assert_eq!(fs::read(folder.join("app.old1")).unwrap(), b"two");
        fs::remove_dir_all(folder).unwrap();
    }
}
