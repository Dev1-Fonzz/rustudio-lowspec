//! Low-spec device profile: gentler defaults for machines with little RAM or
//! few CPU threads (a 2-core Windows laptop, an entry-level Android phone).
//!
//! It only changes defaults. A value the user saved in Settings, or set with
//! an environment variable, always wins, and nothing is removed from the app.
//! The renderer's own weak-GPU mode (rustudio-render gpu_caps.rs) and the
//! Android texture budgets are separate and unchanged; this adds the
//! CPU-side and pacing defaults they did not cover:
//!
//! - an Editor frame limit of [`FPS_DEFAULT`] (a 120 Hz phone panel otherwise
//!   asks a small GPU for 120 frames a second, which overheats and throttles);
//! - one fewer physics worker thread than there are CPU threads, so the
//!   physics pool no longer competes with the main and render threads.
//!
//! Switches (first match wins):
//! 1. `RUSTUDIO_LOWSPEC=1` / `=0` at run time forces the profile on / off.
//! 2. A binary built with `RUSTUDIO_LOWSPEC_BUILD=1` in the build
//!    environment has it on (the "lowspec" release workflows set this).
//! 3. Otherwise, on Windows and Android only: total RAM at or below
//!    [`LOW_RAM_BYTES`] or at most [`LOW_CPU_THREADS`] CPU threads. Not in a
//!    CI or deterministic harness run (`CI`, `GITHUB_ACTIONS`,
//!    `RUSTUDIO_DETERMINISTIC`): a 2-vCPU CI runner must not change what the
//!    tests measure.
//!
//! Tuning numbers are estimates for 2-core / 4 GB class hardware, not
//! measurements of Roblox Studio (see docs/MECHANICS.md for that convention).

use std::sync::OnceLock;

/// Editor frame limit applied by default on a low-spec device, in frames per second.
pub const FPS_DEFAULT: f32 = 30.0;
/// [`FPS_DEFAULT`] as a Settings choice id.
pub const FPS_DEFAULT_ID: &str = "30";

/// Total RAM at or below which a Windows or Android device counts as low-spec.
/// A "4 GB" machine reports about 3.4 to 3.9 GiB and a "6 GB" phone about
/// 5.4 GiB, so 5 GiB separates them.
pub const LOW_RAM_BYTES: u64 = 5 * 1024 * 1024 * 1024;

/// CPU threads at or below which a Windows or Android device counts as low-spec.
pub const LOW_CPU_THREADS: usize = 2;

/// `RUSTUDIO_LOWSPEC` as a switch: Some(true) on, Some(false) off, None unset or unknown.
pub fn parse_switch(raw: &str) -> Option<bool> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "on" | "yes" => Some(true),
        "0" | "false" | "off" | "no" => Some(false),
        _ => None,
    }
}

/// The decision, from its inputs (a pure function so it is testable).
/// `auto_platform` is whether this platform detects by hardware at all.
pub fn decide(forced: Option<bool>, built_for_lowspec: bool, auto_platform: bool, total_ram: Option<u64>, cpu_threads: usize) -> bool {
    if let Some(on) = forced {
        return on;
    }
    if built_for_lowspec {
        return true;
    }
    auto_platform && (total_ram.is_some_and(|b| b <= LOW_RAM_BYTES) || cpu_threads <= LOW_CPU_THREADS)
}

/// Whether this is a CI or deterministic harness run, where hardware
/// detection stays off so tests see the normal defaults.
fn harness_run() -> bool {
    ["CI", "GITHUB_ACTIONS", "RUSTUDIO_DETERMINISTIC"]
        .iter()
        .any(|k| std::env::var_os(k).is_some_and(|v| !v.is_empty()))
}

/// Whether the low-spec profile is on for this run (decided once).
pub fn active() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let forced = std::env::var("RUSTUDIO_LOWSPEC").ok().and_then(|v| parse_switch(&v));
        let built = option_env!("RUSTUDIO_LOWSPEC_BUILD").is_some_and(|v| parse_switch(v) == Some(true));
        let auto_platform = cfg!(any(windows, target_os = "android")) && !harness_run();
        let ram = if auto_platform { crate::platform::total_ram_bytes() } else { None };
        let cpus = std::thread::available_parallelism().map_or(usize::MAX, |n| n.get());
        let on = decide(forced, built, auto_platform, ram, cpus);
        if on {
            log::info!(
                target: "rustudio::lowspec",
                "low-spec profile on (ram {} MiB, {} CPU threads, forced {:?}, lowspec build {}): editor frame limit {} FPS, one fewer physics thread; RUSTUDIO_LOWSPEC=0 turns it off",
                ram.map_or(0, |b| b >> 20),
                cpus,
                forced,
                built,
                FPS_DEFAULT,
            );
        }
        on
    })
}

/// Texture budget caps `(part textures, GUI and effect textures)` in bytes for a
/// low-spec desktop with little RAM, where the GPU shares memory with the CPU:
/// a big place otherwise fills RAM, the system pages to a slow drive and the
/// app stalls. None when the profile is off or RAM is unknown or ample.
/// `RUSTUDIO_TEXTURE_VRAM_MB` / `RUSTUDIO_GUI_VRAM_MB` still override.
pub fn desktop_vram_caps() -> Option<(usize, usize)> {
    if !active() {
        return None;
    }
    desktop_vram_caps_for(crate::platform::total_ram_bytes())
}

/// RAM tiers of [`desktop_vram_caps`]: <= 3.5 GiB gets (128, 64) MiB,
/// <= [`LOW_RAM_BYTES`] gets (192, 128) MiB, more or unknown gets none.
pub fn desktop_vram_caps_for(total_ram: Option<u64>) -> Option<(usize, usize)> {
    const MIB: usize = 1024 * 1024;
    const TINY_RAM_BYTES: u64 = 7 * 512 * 1024 * 1024;
    match total_ram {
        Some(b) if b <= TINY_RAM_BYTES => Some((128 * MIB, 64 * MIB)),
        Some(b) if b <= LOW_RAM_BYTES => Some((192 * MIB, 128 * MIB)),
        _ => None,
    }
}

/// How many worker threads a pool may use when the machine has `available`
/// CPU threads: all of them normally, one fewer on a low-spec device (never
/// below 1), leaving a thread for the main and render threads.
pub fn worker_threads_for(low_spec: bool, available: usize) -> usize {
    let available = available.max(1);
    if low_spec {
        available.saturating_sub(1).max(1)
    } else {
        available
    }
}

/// [`worker_threads_for`] with this run's profile.
pub fn worker_threads(available: usize) -> usize {
    worker_threads_for(active(), available)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1024 * 1024 * 1024;

    #[test]
    fn switch_parses_common_spellings() {
        assert_eq!(parse_switch("1"), Some(true));
        assert_eq!(parse_switch(" On "), Some(true));
        assert_eq!(parse_switch("TRUE"), Some(true));
        assert_eq!(parse_switch("0"), Some(false));
        assert_eq!(parse_switch("off"), Some(false));
        assert_eq!(parse_switch(""), None);
        assert_eq!(parse_switch("maybe"), None);
    }

    #[test]
    fn env_beats_build_beats_hardware() {
        // Forced off beats a lowspec build and weak hardware.
        assert!(!decide(Some(false), true, true, Some(2 * GIB), 2));
        // Forced on beats strong hardware, on any platform.
        assert!(decide(Some(true), false, false, Some(32 * GIB), 16));
        // A lowspec build is on without detection.
        assert!(decide(None, true, false, None, 16));
    }

    #[test]
    fn hardware_detection_only_where_the_platform_asks_for_it() {
        // 4 GB / 2 threads on Windows or Android: on.
        assert!(decide(None, false, true, Some(4 * GIB), 4));
        assert!(decide(None, false, true, Some(16 * GIB), 2));
        // A 6 GB, 8 thread phone and a 16 GB desktop: off.
        assert!(!decide(None, false, true, Some(6 * GIB), 8));
        assert!(!decide(None, false, true, Some(16 * GIB), 4));
        // Unknown RAM does not by itself turn it on.
        assert!(!decide(None, false, true, None, 8));
        // Other platforms never detect: a small Linux box stays unchanged.
        assert!(!decide(None, false, false, Some(2 * GIB), 1));
    }

    #[test]
    fn workers_leave_a_thread_for_the_main_and_render_threads() {
        assert_eq!(worker_threads_for(false, 2), 2);
        assert_eq!(worker_threads_for(true, 2), 1);
        assert_eq!(worker_threads_for(true, 1), 1);
        assert_eq!(worker_threads_for(true, 0), 1);
        assert_eq!(worker_threads_for(true, 8), 7);
        assert_eq!(worker_threads_for(false, 8), 8);
    }

    #[test]
    fn desktop_texture_caps_follow_ram_tiers() {
        const MIB: usize = 1024 * 1024;
        assert_eq!(desktop_vram_caps_for(Some(3 * GIB)), Some((128 * MIB, 64 * MIB)));
        assert_eq!(desktop_vram_caps_for(Some(4 * GIB)), Some((192 * MIB, 128 * MIB)));
        assert_eq!(desktop_vram_caps_for(Some(8 * GIB)), None);
        assert_eq!(desktop_vram_caps_for(None), None);
    }

    #[test]
    fn default_frame_limit_matches_its_settings_id() {
        assert_eq!(FPS_DEFAULT_ID.parse::<f32>().ok(), Some(FPS_DEFAULT));
    }
}
