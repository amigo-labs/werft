//! The Sprites panel's list of the game's sprite files, and opening one in
//! Pincel (docs/specs/open-in-pincel.md).

use std::path::{Component, Path, PathBuf};

use crate::EditorSession;
use crate::pincel;

/// A sprite file the Sprites panel lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpriteFile {
    /// Its path relative to the sprites folder, `/`-separated, with its
    /// extension (`meer/wache.aseprite`).
    pub label: String,
    /// Where it is: the sprites folder joined with its relative path.
    pub path: PathBuf,
}

/// What reading the sprites folder found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpriteScan {
    /// The sprite files, sorted by label.
    pub files: Vec<SpriteFile>,
    /// Folders that could not be read, with the operating system's reason.
    pub unreadable: Vec<(PathBuf, String)>,
}

/// The extensions the engine's sprite loader reads, case-sensitive
/// (`amigo_assets::is_sprite_file`; the editor does not depend on
/// `amigo_assets`, a test in `amigo_engine` keeps the two in step).
pub const SPRITE_EXTENSIONS: [&str; 3] = ["png", "aseprite", "ase"];

/// The order in which a tileset name without extension is tried: the
/// Aseprite source before a PNG export.
const TILESET_EXTENSION_ORDER: [&str; 3] = ["aseprite", "ase", "png"];

/// Whether the sprite loader reads files named like `path`.
pub fn has_sprite_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| SPRITE_EXTENSIONS.contains(&e))
}

/// Every sprite file in `dir` and its subfolders. Symbolic links to files
/// count; symbolic links to folders are neither listed nor followed. A
/// missing `dir` is an empty list, not an error.
pub fn scan_sprites(dir: &Path) -> SpriteScan {
    let mut scan = SpriteScan::default();
    match std::fs::read_dir(dir) {
        Ok(_) => walk(dir, dir, &mut scan),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => scan.unreadable.push((dir.to_path_buf(), e.to_string())),
    }
    scan.files.sort_by(|a, b| a.label.cmp(&b.label));
    scan
}

fn walk(root: &Path, dir: &Path, scan: &mut SpriteScan) {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) => {
            scan.unreadable.push((dir.to_path_buf(), e.to_string()));
            return;
        }
    };
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) => {
                scan.unreadable.push((dir.to_path_buf(), e.to_string()));
                continue;
            }
        };
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            walk(root, &path, scan);
            continue;
        }
        // A symbolic link counts when it leads to a file.
        let is_file = kind.is_file() || (kind.is_symlink() && path.is_file());
        if is_file && has_sprite_extension(&path) {
            scan.files.push(SpriteFile {
                label: label_of(root, &path),
                path,
            });
        }
    }
}

/// `path` relative to `root`, `/`-separated.
fn label_of(root: &Path, path: &Path) -> String {
    let rel = path.strip_prefix(root).unwrap_or(path);
    rel.components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

impl EditorSession {
    /// The game's sprites folder: `sprites/` in the editor's assets folder.
    pub fn sprites_dir(&self) -> PathBuf {
        self.assets_dir().join("sprites")
    }

    /// The sprites folder as messages name it, with a trailing `/`.
    pub fn sprites_dir_name(&self) -> String {
        format!("{}/", label_of(Path::new(""), &self.sprites_dir()))
    }

    /// Read the sprites folder again for the Sprites panel. A folder that
    /// cannot be read is reported in [`status`](Self::status).
    pub fn refresh_sprites(&mut self) {
        let scan = scan_sprites(&self.sprites_dir());
        self.ui.sprites = scan.files;
        if let Some((folder, reason)) = scan.unreadable.first() {
            self.status = Some(format!("Could not read {}: {reason}", folder.display()));
        }
    }

    /// The level's tileset name as the "Open in Pincel" action uses it:
    /// the saved `tileset` metadata, trimmed; empty when unset.
    pub fn tileset_name(&self) -> &str {
        self.level
            .metadata
            .get("tileset")
            .map(|s| s.trim())
            .unwrap_or_default()
    }

    /// The sprite file the tileset name stands for: the named file when the
    /// name has a sprite extension, else `<name>.aseprite`, `.ase`, `.png`,
    /// the first that is a file. `None` for a name that leaves the sprites
    /// folder (absolute, or with a `..` component) or matches nothing.
    pub fn tileset_file(&self) -> Option<SpriteFile> {
        let name = self.tileset_name();
        let rel = Path::new(name);
        let stays_inside = rel
            .components()
            .all(|c| matches!(c, Component::Normal(_) | Component::CurDir));
        if name.is_empty() || !stays_inside {
            return None;
        }
        let dir = self.sprites_dir();
        let candidates: Vec<String> = if has_sprite_extension(rel) {
            vec![name.to_string()]
        } else {
            TILESET_EXTENSION_ORDER
                .iter()
                .map(|ext| format!("{name}.{ext}"))
                .collect()
        };
        candidates.into_iter().find_map(|label| {
            let path = dir.join(&label);
            path.is_file().then(|| SpriteFile {
                label: label_of(&dir, &path),
                path,
            })
        })
    }

    /// "Open in Pincel" on the Sprites panel's entry `label`.
    pub fn open_sprite_in_pincel(&mut self, label: &str) {
        let file = self.ui.sprites.iter().find(|f| f.label == label).cloned();
        match file.filter(|f| f.path.is_file()) {
            Some(file) => self.open_in_pincel(&file),
            None => self.report_missing(label),
        }
    }

    /// "Open in Pincel" next to the "Tileset sprite" field.
    pub fn open_tileset_in_pincel(&mut self) {
        match self.tileset_file() {
            Some(file) => self.open_in_pincel(&file),
            None => {
                let name = self.tileset_name().to_string();
                self.report_missing(&name);
            }
        }
    }

    fn report_missing(&mut self, what: &str) {
        self.status = Some(format!("{what} not found in {}", self.sprites_dir_name()));
        self.refresh_sprites();
    }

    fn open_in_pincel(&mut self, file: &SpriteFile) {
        let started = pincel::locate(self.pincel.as_deref(), &self.pincel_search)
            .and_then(|program| pincel::launch(&program, &pincel::absolute(&file.path)));
        self.status = Some(match started {
            Ok(()) => format!("Opened {} in Pincel", file.label),
            Err(e) => e.to_string(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AmigoLevel;
    use crate::pincel::{PincelSearch, Platform};

    fn temp_dir() -> PathBuf {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("amigo_sprites_{}_{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn touch(path: &Path) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"").unwrap();
    }

    /// A session in `<root>/assets/levels`, with a Pincel search that finds
    /// nothing.
    fn session(root: &Path) -> EditorSession {
        let levels = root.join("assets").join("levels");
        let mut s = EditorSession::new(AmigoLevel::new("t", 2, 2, 16), levels.join("t.amigo"));
        s.pincel_search = PincelSearch {
            platform: Platform::Linux,
            path: Vec::new(),
            home: None,
            local_app_data: None,
            program_files: None,
        };
        s
    }

    fn labels(s: &EditorSession) -> Vec<&str> {
        s.ui.sprites.iter().map(|f| f.label.as_str()).collect()
    }

    fn set_tileset(s: &mut EditorSession, name: &str) {
        s.level
            .metadata
            .insert("tileset".to_string(), name.to_string());
    }

    // AC-01
    #[test]
    fn the_list_holds_every_sprite_file_sorted_by_path() {
        let root = temp_dir();
        let sprites = root.join("assets").join("sprites");
        for f in [
            "zebra.png",
            "hero.aseprite",
            "hero.png",
            "meer/wache.aseprite",
            "meer/tief/fisch.ase",
            "notes.txt",
            "HERO.PNG",
            "atlas.atlas.ron",
        ] {
            touch(&sprites.join(f));
        }
        // A folder named like a sprite is not one.
        std::fs::create_dir_all(sprites.join("folder.png")).unwrap();
        let mut s = session(&root);
        s.refresh_sprites();
        assert_eq!(
            labels(&s),
            [
                "hero.aseprite",
                "hero.png",
                "meer/tief/fisch.ase",
                "meer/wache.aseprite",
                "zebra.png",
            ]
        );
        assert_eq!(
            s.ui.sprites[3].path,
            sprites.join("meer").join("wache.aseprite")
        );
        assert_eq!(s.status, None, "a readable folder reports nothing");
    }

    // AC-01
    #[cfg(unix)]
    #[test]
    fn links_to_files_are_listed_and_links_to_folders_are_not_followed() {
        let root = temp_dir();
        let sprites = root.join("assets").join("sprites");
        let outside = root.join("outside");
        touch(&outside.join("far.png"));
        touch(&sprites.join("real.png"));
        std::os::unix::fs::symlink(outside.join("far.png"), sprites.join("link.png")).unwrap();
        std::os::unix::fs::symlink(&outside, sprites.join("linked_dir")).unwrap();
        // A loop must not hang the scan.
        std::os::unix::fs::symlink(&sprites, sprites.join("loop")).unwrap();
        let mut s = session(&root);
        s.refresh_sprites();
        assert_eq!(labels(&s), ["link.png", "real.png"]);
    }

    // AC-02
    #[test]
    fn a_missing_or_empty_folder_lists_nothing() {
        let root = temp_dir();
        let mut s = session(&root);
        s.refresh_sprites();
        assert!(s.ui.sprites.is_empty());
        assert_eq!(s.status, None, "a missing folder is no error");
        touch(&root.join("assets").join("sprites").join("readme.txt"));
        s.refresh_sprites();
        assert!(s.ui.sprites.is_empty());
        assert_eq!(
            s.sprites_dir_name(),
            format!(
                "{}/",
                label_of(Path::new(""), &root.join("assets").join("sprites"))
            )
        );
    }

    // AC-03
    #[test]
    fn a_refresh_shows_added_renamed_and_deleted_files() {
        let root = temp_dir();
        let sprites = root.join("assets").join("sprites");
        touch(&sprites.join("a.png"));
        touch(&sprites.join("b.png"));
        let mut s = session(&root);
        s.refresh_sprites();
        assert_eq!(labels(&s), ["a.png", "b.png"]);

        std::fs::remove_file(sprites.join("a.png")).unwrap();
        std::fs::rename(sprites.join("b.png"), sprites.join("c.png")).unwrap();
        touch(&sprites.join("d.aseprite"));
        assert_eq!(labels(&s), ["a.png", "b.png"], "no change until a refresh");
        s.refresh_sprites();
        assert_eq!(labels(&s), ["c.png", "d.aseprite"]);
    }

    // AC-05
    #[test]
    fn the_tileset_name_finds_its_file_by_extension_order() {
        let root = temp_dir();
        let sprites = root.join("assets").join("sprites");
        let mut s = session(&root);
        set_tileset(&mut s, " hero ");
        touch(&sprites.join("hero.png"));
        assert_eq!(s.tileset_file().unwrap().label, "hero.png");
        touch(&sprites.join("hero.ase"));
        assert_eq!(s.tileset_file().unwrap().label, "hero.ase");
        // A folder does not count as the file.
        std::fs::create_dir_all(sprites.join("hero.aseprite")).unwrap();
        assert_eq!(s.tileset_file().unwrap().label, "hero.ase");
        std::fs::remove_dir(sprites.join("hero.aseprite")).unwrap();
        touch(&sprites.join("hero.aseprite"));
        assert_eq!(s.tileset_file().unwrap().label, "hero.aseprite");

        set_tileset(&mut s, "hero.png");
        assert_eq!(s.tileset_file().unwrap().label, "hero.png");

        touch(&sprites.join("meer").join("wache.aseprite"));
        set_tileset(&mut s, "meer/wache");
        let file = s.tileset_file().unwrap();
        assert_eq!(file.label, "meer/wache.aseprite");
        assert_eq!(file.path, sprites.join("meer").join("wache.aseprite"));
    }

    // AC-06
    #[test]
    fn an_empty_tileset_name_has_no_file() {
        let root = temp_dir();
        touch(&root.join("assets").join("sprites").join(".aseprite"));
        let mut s = session(&root);
        assert_eq!(s.tileset_name(), "");
        assert_eq!(s.tileset_file(), None);
        set_tileset(&mut s, "   ");
        assert_eq!(s.tileset_name(), "");
        assert_eq!(s.tileset_file(), None);
    }

    // AC-10
    #[test]
    fn a_vanished_file_is_reported_and_the_list_read_again() {
        let root = temp_dir();
        let sprites = root.join("assets").join("sprites");
        touch(&sprites.join("gone.png"));
        let mut s = session(&root);
        s.refresh_sprites();
        std::fs::remove_file(sprites.join("gone.png")).unwrap();
        s.open_sprite_in_pincel("gone.png");
        assert_eq!(
            s.status.as_deref(),
            Some(format!("gone.png not found in {}", s.sprites_dir_name()).as_str())
        );
        assert!(s.ui.sprites.is_empty(), "the list was read again");
    }

    // AC-10
    #[test]
    fn a_tileset_name_that_matches_nothing_or_leaves_the_folder_is_not_found() {
        let root = temp_dir();
        touch(&root.join("assets").join("secret.png"));
        touch(
            &root
                .join("assets")
                .join("sprites")
                .join("meer")
                .join("a.png"),
        );
        let mut s = session(&root);
        for name in [
            "nothing",
            "../secret",
            "../secret.png",
            "meer/../../secret",
            "/etc/passwd",
        ] {
            set_tileset(&mut s, name);
            assert_eq!(s.tileset_file(), None, "{name}");
            s.open_tileset_in_pincel();
            assert_eq!(
                s.status.as_deref(),
                Some(format!("{name} not found in {}", s.sprites_dir_name()).as_str()),
            );
            assert_eq!(labels(&s), ["meer/a.png"], "the list was read again");
        }
    }

    // AC-04, AC-09: without Pincel the open reports where to get it.
    #[test]
    fn opening_without_pincel_says_so() {
        let root = temp_dir();
        touch(&root.join("assets").join("sprites").join("a.png"));
        let mut s = session(&root);
        s.refresh_sprites();
        s.open_sprite_in_pincel("a.png");
        assert_eq!(
            s.status.as_deref(),
            Some(pincel::PincelError::NotFound.to_string().as_str())
        );
    }

    // AC-04, AC-05
    #[cfg(unix)]
    #[test]
    fn opening_starts_pincel_with_the_absolute_file_and_says_so() {
        use std::os::unix::fs::PermissionsExt;
        let root = temp_dir();
        let sprites = root.join("assets").join("sprites");
        touch(&sprites.join("meer").join("wache.aseprite"));
        let program = root.join("pincel");
        let args = root.join("args.txt");
        std::fs::write(
            &program,
            format!("#!/bin/sh\nprintf '%s\\n' \"$@\" >> '{}'\n", args.display()),
        )
        .unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();

        let mut s = session(&root);
        s.pincel = Some(program);
        s.refresh_sprites();
        s.open_sprite_in_pincel("meer/wache.aseprite");
        assert_eq!(
            s.status.as_deref(),
            Some("Opened meer/wache.aseprite in Pincel")
        );
        set_tileset(&mut s, "meer/wache");
        s.open_tileset_in_pincel();
        assert_eq!(
            s.status.as_deref(),
            Some("Opened meer/wache.aseprite in Pincel")
        );

        let expected = format!(
            "{}\n",
            sprites.join("meer").join("wache.aseprite").display()
        );
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            let text = std::fs::read_to_string(&args).unwrap_or_default();
            if text == expected.repeat(2) {
                break;
            }
            assert!(std::time::Instant::now() < deadline, "recorded {text:?}");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    // AC-11
    #[cfg(unix)]
    #[test]
    fn a_pincel_that_cannot_start_is_reported() {
        let root = temp_dir();
        touch(&root.join("assets").join("sprites").join("a.png"));
        let program = root.join("pincel");
        touch(&program);
        let mut s = session(&root);
        s.pincel = Some(program);
        s.refresh_sprites();
        s.open_sprite_in_pincel("a.png");
        let status = s.status.clone().unwrap();
        assert!(status.starts_with("Could not start Pincel: "), "{status}");
    }

    // AC-12
    #[test]
    fn a_folder_that_cannot_be_read_is_reported() {
        let root = temp_dir();
        // A file where the sprites folder should be cannot be listed, even
        // by root (permissions would not stop root).
        touch(&root.join("assets").join("sprites"));
        let mut s = session(&root);
        s.status = Some("Imported x.png".to_string());
        s.refresh_sprites();
        assert!(s.ui.sprites.is_empty());
        let status = s.status.clone().unwrap();
        let prefix = format!("Could not read {}: ", s.sprites_dir().display());
        assert!(status.starts_with(&prefix), "{status}");
        assert!(status.len() > prefix.len(), "names the reason: {status}");
    }

    // AC-12
    #[cfg(unix)]
    #[test]
    fn an_unreadable_subfolder_is_reported_and_the_rest_listed() {
        use std::os::unix::fs::PermissionsExt;
        let root = temp_dir();
        let sprites = root.join("assets").join("sprites");
        touch(&sprites.join("ok.png"));
        let locked = sprites.join("locked");
        touch(&locked.join("hidden.png"));
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
        let locked_out = std::fs::read_dir(&locked).is_err();
        let mut s = session(&root);
        s.refresh_sprites();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
        if !locked_out {
            // Root reads it anyway; the case above covers the report.
            assert_eq!(labels(&s), ["locked/hidden.png", "ok.png"]);
            return;
        }
        assert_eq!(labels(&s), ["ok.png"]);
        let status = s.status.clone().unwrap();
        assert!(
            status.starts_with(&format!("Could not read {}: ", locked.display())),
            "{status}"
        );
    }
}
