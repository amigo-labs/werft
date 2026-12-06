---
status: todo
created: 2026-12-06
size: M
crates: [amigo_editor, amigo_engine]
design: [tooling/editor.md, config/amigo-toml.md]
---

# Open a sprite in Pincel from the editor

## Context

Pincel (amigo-labs/pincel) is the pixel-art and image editor of the amigo-labs tools. Its desktop app opens a file passed on its command line, and a running Pincel takes the file as a new tab in its open window instead of starting a second one (Pincel's `tauri_plugin_single_instance` in `src-tauri/src/main.rs`). The engine reloads a sprite under `assets/sprites/` when its file changes (hot reload). So a sprite can already be drawn in Pincel and seen in the running game. What is missing is the way from the editor to Pincel: the editor has no list of the game's sprites, and nothing starts Pincel for one of them.

Asset generation is not part of this spec: Pincel generates images itself, and an agent drives it through Pincel's own MCP endpoint. The editor only starts Pincel; it does not show Pincel's UI or talk to it.

Terms used below:

- **The editor** is the level editor overlay drawn by `draw_editor_panels` (F9, feature `editor`), not the experimental `editor_v2`.
- **The sprites folder** is `sprites/` inside the editor's assets folder (the folder that holds the editor's levels folder — the same folder a dropped sprite is imported into).
- **The status line** is the editor's existing status message; a new message replaces the previous one.
- **The sprites folder's name** in messages is its path as the editor holds it, with a trailing `/` (usually `assets/sprites/`).
- **A sprite file** is a file or a symbolic link to a file (not a directory) whose extension the sprite loader reads: exactly `png`, `aseprite` or `ase`, case-sensitive, as the game loads them.
- **The tileset name** is the level's saved `tileset` metadata value with surrounding whitespace removed, not text still being typed in the field.

## Scope

### In scope

- A Sprites panel in the editor listing the sprite files in the sprites folder, each with an "Open in Pincel" action.
- The same action next to the level's "Tileset sprite" field.
- Finding the installed Pincel: an explicit path in `amigo.toml`, else on `PATH`, else in the standard install locations of Windows, macOS and Linux.
- Messages in the status line when Pincel cannot be found or started, or the file is gone.

### Out of scope

- Embedding Pincel's UI in the editor — because the user wants Pincel as its own program.
- Generating assets from the engine, or talking to Pincel over MCP — because Pincel generates itself and an agent drives it directly.
- Creating a new, empty sprite from the editor — because Pincel has no command-line option for a new document at a given path; backlog.
- An `editor.*` JSON-RPC action for opening in Pincel — because an agent that wants Pincel uses Pincel's own MCP endpoint.
- Opening atlas manifests (`.atlas.ron`) in Pincel — because Pincel cannot edit them; they are not listed.
- Noticing that Pincel exited right after it was started (crash, bad argument) — because the editor does not wait for Pincel; Pincel shows its own errors.
- Remembering the panel's state between runs — because the editor stores no settings between runs today.
- Installing or updating Pincel — because that is Pincel's installer's job.
- `editor_v2` — because it is an experimental, separate UI behind its own feature.

## Acceptance criteria

- [ ] AC-01 (always): The engine lists, in the editor's Sprites panel, every sprite file in the sprites folder and its subfolders, each once, by its path relative to the sprites folder with `/` as separator and its extension, sorted by that path. Directories, other files and symbolic links to directories are not listed, and symbolic links to directories are not followed.
- [ ] AC-02 (state): While the sprites folder is missing or holds no sprite file, the Sprites panel shows the hint "No sprites in <sprites folder's name>" and no entries.
- [ ] AC-03 (event): Each time the editor is opened (F9), when the user presses the panel's Refresh button, and after any file was dropped on the window (imported or not), and after a failed open (AC-10), the engine reads the sprites folder again, so the list shows files added, renamed or deleted since. Between these events the list does not change.
- [ ] AC-04 (event): When the user chooses "Open in Pincel" on a listed file, the engine starts the found Pincel program with the file's absolute path (the sprites folder made absolute against the current directory, symbolic links not resolved) as its only argument and shows "Opened <relative path> in Pincel" in the status line. The action returns without waiting for Pincel to exit: with a Pincel stand-in that runs for 5 seconds, it returns in under 1 second.
- [ ] AC-05 (event): When the user chooses "Open in Pincel" next to the "Tileset sprite" field, the engine opens the tileset's sprite file as in AC-04, the status line naming the file's relative path with its extension. If the tileset name ends in `.aseprite`, `.ase` or `.png`, that file is opened; otherwise `<name>.aseprite`, then `<name>.ase`, then `<name>.png` is tried and the first that is a sprite file is opened.
- [ ] AC-06 (state): While the tileset name is empty, its "Open in Pincel" action is disabled.
- [ ] AC-07 (always): The engine uses the first Pincel it finds in this order: the path in `amigo.toml` under `[editor] pincel`; a file named `pincel` (`pincel.exe` on Windows) in a directory on `PATH`; the standard install locations of the platform it runs on, in the order listed under Technical notes. In the `PATH` and install-location search a candidate counts when it is a file (executable or not); directories are skipped. An empty `[editor] pincel` counts as not set.
- [ ] AC-08 (error): If `[editor] pincel` is set but names no file (missing path, a directory, or a `.app` bundle without `Contents/MacOS/pincel`), then the engine does not search `PATH` or the install locations, starts nothing, and the status line says "Pincel not found at <path> ([editor] pincel in amigo.toml)".
- [ ] AC-09 (error): If no Pincel is found, then the engine starts nothing and the status line says "Pincel not found. Install it from https://amigo-labs.dev/pincel/ or set [editor] pincel in amigo.toml."
- [ ] AC-10 (error): If the file to open no longer exists, the tileset name matches no sprite file, or the tileset name is absolute or has a `..` path component, then the engine starts nothing, says "<relative path or tileset name> not found in <sprites folder's name>" in the status line, and reads the sprites folder again.
- [ ] AC-11 (error): If Pincel is found but cannot be started (for example the file is not executable), then the status line says "Could not start Pincel: <the operating system's error text>", and the editor keeps running.
- [ ] AC-12 (error): If the sprites folder or one of its subfolders cannot be read, then the panel lists what it could read, and the status line says "Could not read <folder>: <the operating system's error text>"; this message replaces the message of the action that started the read (an import or a failed open).
- [ ] AC-13 (always): `amigo.toml` files with and without an `[editor]` section, and with unknown keys in it, load in builds with and without the `editor` feature.
- [ ] AC-14 (event, manual: needs a window, a GPU and an installed Pincel): When a sprite is opened in Pincel from the editor, changed and saved there, the running game shows the change without a restart; a second "Open in Pincel" while Pincel runs opens the file as a tab in the same Pincel window; Pincel keeps running after the game is closed.

## Technical notes

- Standard install locations (AC-07), in this order. Windows: `%LOCALAPPDATA%\Pincel\`, `%ProgramFiles%\Pincel\`, each with `pincel.exe`, then `Pincel.exe`. macOS: `/Applications/Pincel.app/Contents/MacOS/`, `~/Applications/Pincel.app/Contents/MacOS/`, each with `pincel`, then `Pincel`. Linux: `/usr/bin/pincel`, `/usr/local/bin/pincel`, `~/.local/bin/pincel`. Both spellings are tried because Tauri may name the bundled binary after the product name; the Linux path `/usr/bin/pincel` is the one Pincel's own tests use, `%LOCALAPPDATA%\Pincel` the folder its Windows installer uses (Pincel `docs/RELEASING.md`). A location whose environment variable or home directory is unknown is skipped. The binary is named `pincel` (`[[bin]]` in Pincel's `src-tauri/Cargo.toml`); the install URL is Pincel's `homepage` in its `tauri.conf.json`.
- `[editor] pincel`: a relative path is relative to the folder of `amigo.toml`; `~` and environment variables are not expanded. A path ending in `.app` stands for its `Contents/MacOS/pincel` (or `Pincel`).
- The search must be testable for all three platforms' lists on any CI runner, with temporary folders and a stand-in `pincel` script that records its arguments.
- `[editor]` is a new, optional section of `amigo.toml`, read by the engine and handed to the editor; no prelude type changes. No new dependency. Not simulation state.

## Edge cases

| Scenario | Expected behavior |
| -------- | ----------------- |
| `hero.png` and `hero.aseprite` both exist | Both are listed; the tileset action for `hero` opens `hero.aseprite` (AC-05) |
| Sprite in a subfolder (`meer/wache.aseprite`) | Listed as `meer/wache.aseprite`; tileset name `meer/wache` finds it |
| "Open in Pincel" pressed twice quickly | Pincel is started twice; Pincel's single-instance handling turns the second into a tab |
| Path with spaces or non-ASCII characters | Passed unchanged as one argument |
| Several hundred sprite files | The panel scrolls; the list is read only on the events of AC-03 |
| A dropped `HERO.PNG` is imported | Not listed, because the game does not load it either (case-sensitive extension) |
| A dropped `.atlas.ron` is imported | The folder is read again (AC-03); the manifest is not listed |
| Game's `dev.hot_reload` is off | Pincel opens the file; the game shows the change only after a restart (existing behavior) |
| No level open | The Sprites panel works; the tileset action is disabled (empty tileset name) |
| File name that is not valid UTF-8 (Linux) | Shown with replacement characters; opening passes the real path |
| `[editor] pincel = 3` (wrong type) | The `[editor]` section is ignored with a warning in the log; the rest of `amigo.toml` loads (see Decisions) |
| `hero.aseprite` is a directory, `hero.png` a file | The tileset action for `hero` opens `hero.png` |
| A non-executable `pincel` on `PATH` hides an installed Pincel | AC-11's message names the reason; `[editor] pincel` points at the right one |

## Assumptions

| Assumption | Reason | Risk |
| ---------- | ------ | ---- |
| A wrong `[editor] pincel` is an error, not a fallback to the search | The user set it on purpose; silently starting another Pincel would hide the mistake | A user with a stale entry has to fix it |
| `PATH` before the install locations | A developer build on `PATH` should win over an installed release | Someone with an old `pincel` on `PATH` starts that one; `[editor] pincel` overrides |
| `.aseprite` before `.ase` before `.png` for a tileset name | The Aseprite file is the source; a PNG next to it is usually an export | A project that edits the PNG on purpose opens the wrong file from the tileset field; the Sprites panel still offers both |
| Pincel is started as an independent program and outlives the game | The user keeps drawing in Pincel after closing the game | On a platform that ends child processes with the parent, AC-14 fails and needs a detached start |
| Standard install paths as listed | Derived from Pincel's bundle settings (product name "Pincel", binary `pincel`); not checked against every installer | An installer that uses another folder is only found via `PATH` or `amigo.toml` |

## Open questions

<!-- One bullet per open question; empty means: everything settled, spec-build may start -->

## Evidence

| AC    | Test | Status | Commit |
| ----- | ---- | ------ | ------ |
| AC-01 | `the_list_holds_every_sprite_file_sorted_by_path`, `links_to_files_are_listed_and_links_to_folders_are_not_followed` (crates/amigo_editor/src/sprites.rs); `the_sprites_panel_lists_files_refreshes_and_opens_one` (crates/amigo_editor/src/egui_ui.rs); `the_editor_lists_the_extensions_the_sprite_loader_reads` (crates/amigo_engine/src/engine.rs) | built |  |
| AC-02 | `a_missing_or_empty_folder_lists_nothing` (crates/amigo_editor/src/sprites.rs); `the_sprites_panel_lists_files_refreshes_and_opens_one` (crates/amigo_editor/src/egui_ui.rs) | built |  |
| AC-03 | `a_refresh_shows_added_renamed_and_deleted_files` (crates/amigo_editor/src/sprites.rs); `the_sprites_panel_lists_files_refreshes_and_opens_one`, `a_dropped_file_refreshes_the_list_even_when_not_imported` (crates/amigo_editor/src/egui_ui.rs); `opening_the_editor_reads_the_sprites_folder` (crates/amigo_engine/src/engine.rs); after a failed open: AC-10 tests | built |  |
| AC-04 | `launch_passes_the_file_and_does_not_wait` (crates/amigo_editor/src/pincel.rs, Unix); `opening_starts_pincel_with_the_absolute_file_and_says_so` (Unix), `opening_without_pincel_says_so` (crates/amigo_editor/src/sprites.rs); `the_sprites_panel_lists_files_refreshes_and_opens_one` (crates/amigo_editor/src/egui_ui.rs) | built |  |
| AC-05 | `the_tileset_name_finds_its_file_by_extension_order`, `opening_starts_pincel_with_the_absolute_file_and_says_so` (crates/amigo_editor/src/sprites.rs); `the_tileset_action_is_disabled_without_a_name_and_opens_the_file` (crates/amigo_editor/src/egui_ui.rs) | built |  |
| AC-06 | `an_empty_tileset_name_has_no_file` (crates/amigo_editor/src/sprites.rs); `the_tileset_action_is_disabled_without_a_name_and_opens_the_file` (crates/amigo_editor/src/egui_ui.rs) | built |  |
| AC-07 | `the_configured_path_wins_over_path`, `path_is_searched_in_order_and_directories_are_skipped`, `windows_looks_for_pincel_exe_on_path`, `path_comes_before_the_install_locations`, `install_locations_follow_the_platform_order`, `unknown_folders_drop_their_locations`, `an_installed_pincel_is_found` (crates/amigo_editor/src/pincel.rs) | built |  |
| AC-08 | `a_configured_path_that_names_no_program_stops_the_search`, `a_configured_app_bundle_stands_for_its_program` (crates/amigo_editor/src/pincel.rs) | built |  |
| AC-09 | `nothing_found_names_the_homepage_and_the_setting` (crates/amigo_editor/src/pincel.rs) | built |  |
| AC-10 | `a_vanished_file_is_reported_and_the_list_read_again`, `a_tileset_name_that_matches_nothing_or_leaves_the_folder_is_not_found` (crates/amigo_editor/src/sprites.rs) | built |  |
| AC-11 | `a_program_that_cannot_start_reports_the_reason` (crates/amigo_editor/src/pincel.rs, Unix); `a_pincel_that_cannot_start_is_reported` (crates/amigo_editor/src/sprites.rs, Unix) | built |  |
| AC-12 | `a_folder_that_cannot_be_read_is_reported`, `an_unreadable_subfolder_is_reported_and_the_rest_listed` (Unix; as root only the listing is checked) (crates/amigo_editor/src/sprites.rs) | built |  |
| AC-13 | `an_editor_section_leaves_the_engine_config_loading` (with and without `editor`), `a_wrongly_typed_editor_section_is_ignored`, `the_pincel_path_is_taken_relative_to_the_config_folder` (crates/amigo_engine/src/config.rs); `opening_the_editor_reads_the_sprites_folder` (crates/amigo_engine/src/engine.rs) | built |  |
| AC-14 |      | open   |        |

## Decisions

- 2026-12-06: A Sprites panel listing the sprites folder plus an action at the tileset field, instead of only the tileset field — the user chose it; the editor had no sprite selection otherwise.
- 2026-12-06: Pincel is found automatically with an `amigo.toml` override, not via the OS default program — the default for `.aseprite` may be Aseprite.
- 2026-12-06 (build): The Sprites panel is a collapsible section of the Properties panel, and the tileset action a button "Open tileset in Pincel" under the field — the editor has one side panel for level-related controls, and a second side panel would crowd the view.
- 2026-12-06 (build): The editor keeps its own copy of the loader's extension list instead of depending on `amigo_assets`; `the_editor_lists_the_extensions_the_sprite_loader_reads` in `amigo_engine` fails if the two drift apart.
- 2026-12-06 (build): A thread waits for the started Pincel so it does not linger as a zombie process; the game does not wait for it.
- 2026-12-06 (build): The process, launch and permission tests run on Unix only (they need a shell script as Pincel stand-in); the search order is tested for all three platforms on every runner.
- 2026-12-06 (build): `[editor]` is read in its own pass over `amigo.toml` instead of as a field of `EngineConfig` — a new public field on `EngineConfig` (prelude) would break games that build it with a struct literal. So a wrongly typed `[editor] pincel` only drops the `[editor]` section with a warning, not the whole file; the edge case is changed accordingly. `an_editor_section_leaves_the_engine_config_loading` was green at once for `EngineConfig`, which already ignored unknown sections.
- 2026-12-06 (build): The egui UI tests were written together with the panel, so their red run was a missing function; the logic under them (`sprites.rs`) had a red run against stubs.
