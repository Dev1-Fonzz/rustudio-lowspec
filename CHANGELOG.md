# Changelog

## 0.11.2-lowspec.3 - 2026-12-17

- Mobile menu: "PERFORMANCE MODE" one-tap presets (Saver / Balanced / Sharp), RAM readout (Android), Auto-Recovery status, "Auto-Save Now" and "Unlock All" tiles.
- Mobile action bar: Lock button shows "Unlock" (open-lock icon) when the selection is locked.
- Long-press on empty space or a locked part (Insert Here popover): new "Unlock All Locked Parts" button.
- Heavy-model drag (low-spec only): the soft-snap scan at drag start is capped to 300 parts and a 256-stud reach (it built geometry for every part in a 2000-stud lane, freezing the UI); automatic Join Surfaces at drag end is skipped for selections above 200 parts.
- Drag phase timers (`DragTimer`): any drag phase (start, per-frame update, finish, joint prep, soft-snap scan) over 80 ms logs `slow drag phase: <name> took <ms> ms` to the Debug Report. Soft-snap budget lowered to 120 parts under low-spec.
- Black-box recorder / stability doctor (`rustudio-core/src/blackbox.rs`): every 2 s writes RAM use and the UI step in progress to `<logs>/blackbox/blackbox.log` (kept as `blackbox.prev.log` for the next run). `bench::scope` steps, drags, watchdog stalls, panics, suspend/resume and clean exit are recorded. On the next start an abnormal end is explained in the Output panel (low RAM, freeze inside which step, panic, or system/driver kill). Debug Report gets a `blackbox` section; mobile menu has "Copy Stability Report".
- Mobile menu: "Save Model File" (selection to .rbxm, action `save_model_file`) and "Import Model/Image" (action `import_model`, supports .rbxm, 3D meshes, images, audio, so a photo can be picked from the phone gallery).
- Inserting a model into a huge place (low-spec, 5000+ parts): the landing-height check queries the scene's spatial index for parts under the footprint instead of reading every Workspace descendant (`insert_boxes_near`); same result, far less work on the UI thread.
- Performance Mode panel also shows the part count and current selection size with a heavy-place hint.
- Mobile menu: "ALL FEATURES > All Tools" is now a "Tools dock" (`src/mobile_tools.rs`): a strip of icon tiles under the top bars that scrolls left and right, grouped by 7 categories (~100 tiles), collapsible to one chip; the menu "Tools Dock" tile shows or hides it. It for desktop commands that had no phone button (131 of 188 audited); each tile runs the same action id as the desktop menu, with live enabled/active state. "Search" opens the command palette.
- README: low-spec section; secret scan of the tree found no keys or keystores.
- New action `autosave_now`; new action `copy_stability_report`. No existing action changed.

## 0.11.2-lowspec.2 - 2026-12-17

- Sharp when still (`settle_res.rs`): under the low-spec profile the editor viewport
  draws at the "3D resolution" setting while the camera moves or a drag is on, and at
  100% once the view holds still for 0.35 s. `RUSTUDIO_SETTLE_RES=0` turns it off.
  The automatic quality governor ignores the full-resolution frames.
- Low-spec desktops with <= 5 GiB RAM cap part textures at 192 MiB and GUI/FX textures
  at 128 MiB (`lowspec::desktop_vram_caps`).
- Under the profile the live Join Surfaces highlight is skipped while dragging more than
  24 parts (`part_drag::skip_live_join_preview`); joints are still made on release.
- Desktop texture caps now have a tiny tier: <= 3.5 GiB RAM gets 128 / 64 MiB.
- Auto-Recovery interval defaults to 1 minute under the profile (5 otherwise); a saved
  setting wins. `tests/autosave.rs` expects the matching default.
- Package size: removed the captured probe screenshots and logs under
  `tools/parity_probe/` (`*.png`, `*.log`, 26 MB uncompressed). No build, test or
  workflow reads them; the `.luau`, `.py`, `.json` and `.md` probe sources stay.

## 0.11.2-lowspec.1 - 2026-12-16

Low-spec device profile for the Infinix Smart 10 Plus (Android) and the Dell
Inspiron 11 3180 (Windows 10, external USB drive). Defaults only; nothing removed.

- Added `rustudio_core::lowspec` (docs/LOWSPEC.md): on by `RUSTUDIO_LOWSPEC=1`, by a
  build with `RUSTUDIO_LOWSPEC_BUILD=1`, or on Windows and Android with <= 5 GiB RAM or
  <= 2 CPU threads. `RUSTUDIO_LOWSPEC=0` turns it off.
- Editor frame limit defaults to 30 FPS under the profile (a saved setting or
  `RUSTUDIO_PERF_FPS` still wins).
- The physics worker pool leaves one CPU thread free under the profile
  (`RUSTUDIO_PHYSICS_THREADS` still wins).
- Added `platform::total_ram_bytes()` (Windows, Linux, Android).
- Added manual workflows `lowspec-android.yml` and `lowspec-windows.yml`; `ci.yml`,
  `android.yml`, `ios.yml` and `web-check.yml` are unchanged.
- Added Windows portable launchers for a USB drive (`tools/windows/`).

## 0.11.2-lowspec.4
- Low-spec: selecting a very large model (>400 parts) draws one bounding-box outline instead of a per-part GPU outline rebuilt every frame (was ~340 ms/frame on a 260k-part place).
- Heavy place on a small GPU (low-spec editor, over 60,000 parts): the 3D size is capped, 50% while the camera moves and 67% once it is still (the 3D RESOLUTION setting can only lower it further). Cuts the GPU and paint time that stayed at ~95 ms a frame in the Debug Report. Playtests and fixed render sizes are unchanged.
- Tools dock is now off by default and no longer shows a chip on screen; open it from Menu > ALL FEATURES > Tools Dock.
- Tools dock: off-screen tiles are skipped (no state lookup or text layout), cutting its per-frame cost.
- Diagnostics: viewport overlays are split into named steps (`vp_ov_handles`, `vp_ov_highlights`, `vp_ov_primary_boxes`, `vp_ov_pixel_inspect`, `sel_walk_parts`) so the stability report names the slow one.
- Black box: every 10 s a `prof` line lists the UI-thread steps that used the most time (`name=total ms/calls`, nested steps included), so one stability report shows where frames go even when no single step is slow.
- Copy Stability Report: besides the clipboard it now saves `stability-report.txt` in the blackbox folder (Android/data/io.github.rippelz.rustudio/files/Logs/blackbox/) and opens the share sheet, because the clipboard call can fail silently.
- Menu: removed the duplicate Saver/Balanced/Sharp row (GRAPHICS Auto/Low/Med/High and 3D RESOLUTION already do this); the block is now a read-only STATUS section (RAM, parts, Auto-Recovery) plus the Auto-Save Now / Unlock All / Copy Stability Report tiles.
- Cross-platform: the Web (wasm32) black-box stub gained `dir()`, and the drag timer uses the wasm-safe `rustudio_core::time::Instant`. Upstream workflows (ci, android, ios, web-check) are unchanged.
- Selecting a heavy Model (no PrimaryPart): the gizmo pivot walked every descendant part, several times per frame. It is now cached per model and document journal position (`part_drag::editor_model_pivot`) and logged as `model_pivot_walk` when it runs.
- Black box: `slow` lines are limited to one per step every 2 s (a laggy session used to fill the report with `slow frame`), and reports now start with a "time per step" section. Settings > Debug Report includes it, so the Copy button is not required.
- Android updates: `lowspec-android.yml` sets an increasing `versionCode` (1103000 + run number). Added `docs/KEMASKINI-TANPA-UNINSTALL.md` explaining the one-time signing-key setup needed to install over the old app.
- Black box history: the last 12 sessions are kept in `Logs/blackbox/history/` (one file per session) instead of only the previous one. Debug Report and Stability Report add an "older sessions" section (start line, last time-per-step windows, panics, stalls, abnormal ends).
- Fixed lowspec-android.yml: the versionCode step used arithmetic inside a workflow expression, which GitHub rejects; it is now computed in a shell step.
- Low-spec editor: the effects pass (particles, beams, trails) and its repaint now run at most every 250 ms while the camera is still, reusing the last effect draws in between (`Effects::last_drawn`). Camera movement, Play mode and multi-window runs are unchanged. Based on a real report: effects used ~40 % of each 62 ms frame and `request_repaint` kept the editor rendering back to back at ~6 fps with nothing moving.
- Added manual low-spec workflows for iOS, macOS, Linux (x64 and ARM64) and Web, mirroring the upstream jobs with `RUSTUDIO_LOWSPEC_BUILD=1`. Upstream workflows are untouched.
