//! Finding and starting the Pincel desktop app for a sprite file
//! (docs/specs/open-in-pincel.md).
//!
//! The editor only starts Pincel with a file; it does not wait for it and
//! does not talk to it. A running Pincel takes the file as a new tab.

use std::fmt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The page the "not found" message points to (Pincel's `homepage`).
pub const PINCEL_HOMEPAGE: &str = "https://amigo-labs.dev/pincel/";

/// The operating systems whose install locations the search knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    /// Windows: `%LOCALAPPDATA%` and `%ProgramFiles%`.
    Windows,
    /// macOS: `Pincel.app` in `/Applications` and `~/Applications`.
    MacOs,
    /// Linux and other Unix systems: the usual `bin` folders.
    Linux,
}

impl Platform {
    /// The platform this program runs on.
    pub fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else {
            Self::Linux
        }
    }
}

/// Where the search for Pincel looks, besides the configured path. Taken
/// from the process with [`PincelSearch::from_process`]; tests fill it in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PincelSearch {
    /// The platform whose program name and install locations apply.
    pub platform: Platform,
    /// The directories on `PATH`, in order.
    pub path: Vec<PathBuf>,
    /// The user's home directory.
    pub home: Option<PathBuf>,
    /// `%LOCALAPPDATA%` (Windows).
    pub local_app_data: Option<PathBuf>,
    /// `%ProgramFiles%` (Windows).
    pub program_files: Option<PathBuf>,
}

impl PincelSearch {
    /// The search of this process: its platform, `PATH` and folders.
    pub fn from_process() -> Self {
        let var = |key: &str| std::env::var_os(key).filter(|v| !v.is_empty());
        let home = if cfg!(windows) {
            var("USERPROFILE")
        } else {
            var("HOME")
        };
        Self {
            platform: Platform::current(),
            path: var("PATH")
                .map(|p| std::env::split_paths(&p).collect())
                .unwrap_or_default(),
            home: home.map(PathBuf::from),
            local_app_data: var("LOCALAPPDATA").map(PathBuf::from),
            program_files: var("ProgramFiles").map(PathBuf::from),
        }
    }

    /// The name of Pincel's program in a `PATH` directory.
    fn program_name(&self) -> &'static str {
        match self.platform {
            Platform::Windows => "pincel.exe",
            Platform::MacOs | Platform::Linux => "pincel",
        }
    }

    /// The standard install locations, in search order. A location whose
    /// folder is unknown is left out.
    pub fn install_locations(&self) -> Vec<PathBuf> {
        match self.platform {
            Platform::Windows => [&self.local_app_data, &self.program_files]
                .into_iter()
                .flatten()
                .flat_map(|root| {
                    let dir = root.join("Pincel");
                    [dir.join("pincel.exe"), dir.join("Pincel.exe")]
                })
                .collect(),
            Platform::MacOs => {
                let apps = std::iter::once(PathBuf::from("/Applications"))
                    .chain(self.home.as_ref().map(|h| h.join("Applications")));
                apps.flat_map(|dir| app_binaries(&dir.join("Pincel.app")))
                    .collect()
            }
            Platform::Linux => {
                let mut found = vec![
                    PathBuf::from("/usr/bin/pincel"),
                    PathBuf::from("/usr/local/bin/pincel"),
                ];
                if let Some(home) = &self.home {
                    found.push(home.join(".local").join("bin").join("pincel"));
                }
                found
            }
        }
    }
}

/// The programs inside a macOS app bundle that may be Pincel's.
fn app_binaries(app: &Path) -> [PathBuf; 2] {
    let dir = app.join("Contents").join("MacOS");
    [dir.join("pincel"), dir.join("Pincel")]
}

/// Why Pincel could not be opened. Its text is what the status line shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PincelError {
    /// `[editor] pincel` names no program.
    NotAtConfigured(PathBuf),
    /// Neither `PATH` nor the install locations hold Pincel.
    NotFound,
    /// The program was found but did not start.
    CouldNotStart(String),
}

impl fmt::Display for PincelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAtConfigured(path) => write!(
                f,
                "Pincel not found at {} ([editor] pincel in amigo.toml)",
                path.display()
            ),
            Self::NotFound => write!(
                f,
                "Pincel not found. Install it from {PINCEL_HOMEPAGE} or set [editor] pincel in amigo.toml."
            ),
            Self::CouldNotStart(reason) => write!(f, "Could not start Pincel: {reason}"),
        }
    }
}

impl std::error::Error for PincelError {}

/// The Pincel program to start: the `configured` one (`[editor] pincel`,
/// already resolved to an absolute path), else the first `pincel` on
/// `PATH`, else the first install location that holds one. Directories
/// never count; a configured path that names no program is an error and
/// stops the search.
pub fn locate(configured: Option<&Path>, search: &PincelSearch) -> Result<PathBuf, PincelError> {
    if let Some(configured) = configured {
        let candidates: Vec<PathBuf> = if configured.extension().is_some_and(|e| e == "app") {
            app_binaries(configured).to_vec()
        } else {
            vec![configured.to_path_buf()]
        };
        return candidates
            .into_iter()
            .find(|c| c.is_file())
            .ok_or_else(|| PincelError::NotAtConfigured(configured.to_path_buf()));
    }
    let name = search.program_name();
    search
        .path
        .iter()
        .map(|dir| dir.join(name))
        .chain(search.install_locations())
        .find(|c| c.is_file())
        .map(|c| absolute(&c))
        .ok_or(PincelError::NotFound)
}

/// Start `program` with `file` as its only argument, without waiting for it
/// to exit. A thread collects its exit status so it does not linger as a
/// zombie; the program keeps running when the game ends.
pub fn launch(program: &Path, file: &Path) -> Result<(), PincelError> {
    let mut child = Command::new(program)
        .arg(file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| PincelError::CouldNotStart(e.to_string()))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// `path` made absolute against the current directory, symbolic links not
/// resolved.
pub fn absolute(path: &Path) -> PathBuf {
    if path.is_absolute() {
        return path.to_path_buf();
    }
    std::env::current_dir()
        .map(|cwd| cwd.join(path))
        .unwrap_or_else(|_| path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("amigo_pincel_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn touch(path: &Path) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"").unwrap();
    }

    fn search(platform: Platform) -> PincelSearch {
        PincelSearch {
            platform,
            path: Vec::new(),
            home: None,
            local_app_data: None,
            program_files: None,
        }
    }

    // AC-07
    #[test]
    fn the_configured_path_wins_over_path() {
        let dir = temp_dir("configured_wins");
        let configured = dir.join("mine").join("pincel");
        let on_path = dir.join("bin").join("pincel");
        touch(&configured);
        touch(&on_path);
        let mut s = search(Platform::Linux);
        s.path = vec![dir.join("bin")];
        assert_eq!(locate(Some(&configured), &s), Ok(configured));
    }

    // AC-07
    #[test]
    fn path_is_searched_in_order_and_directories_are_skipped() {
        let dir = temp_dir("path_order");
        // A directory named like the program does not count.
        std::fs::create_dir_all(dir.join("a").join("pincel")).unwrap();
        touch(&dir.join("b").join("pincel"));
        touch(&dir.join("c").join("pincel"));
        let mut s = search(Platform::Linux);
        s.path = vec![dir.join("a"), dir.join("b"), dir.join("c")];
        assert_eq!(locate(None, &s), Ok(dir.join("b").join("pincel")));
    }

    // AC-07
    #[test]
    fn windows_looks_for_pincel_exe_on_path() {
        let dir = temp_dir("windows_path");
        touch(&dir.join("pincel"));
        touch(&dir.join("pincel.exe"));
        let mut s = search(Platform::Windows);
        s.path = vec![dir.clone()];
        assert_eq!(locate(None, &s), Ok(dir.join("pincel.exe")));
    }

    // AC-07
    #[test]
    fn path_comes_before_the_install_locations() {
        let dir = temp_dir("path_first");
        touch(&dir.join("bin").join("pincel.exe"));
        touch(&dir.join("local").join("Pincel").join("pincel.exe"));
        let mut s = search(Platform::Windows);
        s.path = vec![dir.join("bin")];
        s.local_app_data = Some(dir.join("local"));
        assert_eq!(locate(None, &s), Ok(dir.join("bin").join("pincel.exe")));
    }

    // AC-07
    #[test]
    fn install_locations_follow_the_platform_order() {
        let mut s = search(Platform::Windows);
        s.local_app_data = Some(PathBuf::from("L"));
        s.program_files = Some(PathBuf::from("P"));
        let pincel = |root: &str, exe: &str| PathBuf::from(root).join("Pincel").join(exe);
        assert_eq!(
            s.install_locations(),
            [
                pincel("L", "pincel.exe"),
                pincel("L", "Pincel.exe"),
                pincel("P", "pincel.exe"),
                pincel("P", "Pincel.exe"),
            ]
        );

        let mut s = search(Platform::MacOs);
        s.home = Some(PathBuf::from("/home/u"));
        let mac = |dir: &str, bin: &str| {
            PathBuf::from(dir)
                .join("Pincel.app")
                .join("Contents")
                .join("MacOS")
                .join(bin)
        };
        assert_eq!(
            s.install_locations(),
            [
                mac("/Applications", "pincel"),
                mac("/Applications", "Pincel"),
                mac("/home/u/Applications", "pincel"),
                mac("/home/u/Applications", "Pincel"),
            ]
        );

        let mut s = search(Platform::Linux);
        s.home = Some(PathBuf::from("/home/u"));
        assert_eq!(
            s.install_locations(),
            [
                PathBuf::from("/usr/bin/pincel"),
                PathBuf::from("/usr/local/bin/pincel"),
                PathBuf::from("/home/u/.local/bin/pincel"),
            ]
        );
    }

    // AC-07
    #[test]
    fn unknown_folders_drop_their_locations() {
        assert!(search(Platform::Windows).install_locations().is_empty());
        assert_eq!(search(Platform::MacOs).install_locations().len(), 2);
        assert_eq!(search(Platform::Linux).install_locations().len(), 2);
    }

    /// Whether `found` is the file `expected`. On macOS and Windows the file
    /// system ignores case, so `pincel` finds a file named `Pincel` under the
    /// spelling it asked for: compare the files' contents, not the names.
    fn same_file(found: &Path, expected: &Path) -> bool {
        found.to_string_lossy().to_lowercase() == expected.to_string_lossy().to_lowercase()
            && std::fs::read(found).ok() == std::fs::read(expected).ok()
    }

    // AC-07
    #[test]
    fn an_installed_pincel_is_found() {
        let dir = temp_dir("installed");
        let exe = dir.join("Pincel").join("Pincel.exe");
        touch(&exe);
        std::fs::write(&exe, b"installed").unwrap();
        let mut s = search(Platform::Windows);
        s.program_files = Some(dir.clone());
        let found = locate(None, &s).unwrap();
        assert!(same_file(&found, &exe), "{found:?}");
    }

    // AC-08
    #[test]
    fn a_configured_path_that_names_no_program_stops_the_search() {
        let dir = temp_dir("configured_missing");
        touch(&dir.join("bin").join("pincel"));
        let mut s = search(Platform::Linux);
        s.path = vec![dir.join("bin")];
        for configured in [
            dir.join("nowhere").join("pincel"),
            dir.join("bin"),
            dir.join("Empty.app"),
        ] {
            let err = locate(Some(&configured), &s).unwrap_err();
            assert_eq!(err, PincelError::NotAtConfigured(configured.clone()));
            assert_eq!(
                err.to_string(),
                format!(
                    "Pincel not found at {} ([editor] pincel in amigo.toml)",
                    configured.display()
                )
            );
        }
    }

    // AC-08
    #[test]
    fn a_configured_app_bundle_stands_for_its_program() {
        let dir = temp_dir("configured_app");
        let app = dir.join("Pincel.app");
        let bin = app.join("Contents").join("MacOS").join("Pincel");
        touch(&bin);
        std::fs::write(&bin, b"bundled").unwrap();
        let found = locate(Some(&app), &search(Platform::MacOs)).unwrap();
        assert!(same_file(&found, &bin), "{found:?}");
    }

    // AC-09
    #[test]
    fn nothing_found_names_the_homepage_and_the_setting() {
        let err = locate(None, &search(Platform::Windows)).unwrap_err();
        assert_eq!(err, PincelError::NotFound);
        assert_eq!(
            err.to_string(),
            "Pincel not found. Install it from https://amigo-labs.dev/pincel/ or set [editor] pincel in amigo.toml."
        );
    }

    #[cfg(unix)]
    fn script(path: &Path, body: &str) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    // AC-04
    #[cfg(unix)]
    #[test]
    fn launch_passes_the_file_and_does_not_wait() {
        let dir = temp_dir("launch");
        let program = dir.join("pincel");
        let args = dir.join("args.txt");
        script(
            &program,
            &format!("printf '%s\\n' \"$@\" > '{}'\nsleep 5", args.display()),
        );
        let file = dir.join("sprites").join("my hero.aseprite");

        let started = std::time::Instant::now();
        launch(&program, &file).unwrap();
        assert!(
            started.elapsed() < std::time::Duration::from_secs(1),
            "launch waited {:?}",
            started.elapsed()
        );

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let recorded = loop {
            if let Ok(text) = std::fs::read_to_string(&args)
                && text.ends_with('\n')
            {
                break text;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "the stand-in never ran"
            );
            std::thread::sleep(std::time::Duration::from_millis(20));
        };
        assert_eq!(recorded, format!("{}\n", file.display()));
    }

    // AC-11
    #[cfg(unix)]
    #[test]
    fn a_program_that_cannot_start_reports_the_reason() {
        let dir = temp_dir("not_executable");
        let program = dir.join("pincel");
        touch(&program);
        let err = launch(&program, Path::new("x.png")).unwrap_err();
        let PincelError::CouldNotStart(reason) = &err else {
            panic!("expected CouldNotStart, got {err:?}");
        };
        assert!(reason.contains("ermission denied"), "{reason}");
        assert_eq!(err.to_string(), format!("Could not start Pincel: {reason}"));
    }
}
