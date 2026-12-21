//! Black-box recorder and "stability doctor".
//!
//! Records what the editor was doing in a small text file that survives a
//! crash or a kill (every line is written straight to the OS), so the next
//! start can explain how the previous session ended without a debugger:
//!
//! * a heartbeat every 2 s: resident RAM, free RAM and the step the UI thread
//!   is inside (`a > b > c`, from [`Span`], which `bench::scope` feeds);
//! * every step slower than 80 ms (`slow`), every watchdog stall (`stall`),
//!   every panic (`panic`), suspend/resume (`bg`/`fg`) and clean exit (`exit`);
//! * [`previous_session`] turns the last session's file into plain findings;
//! * [`report_text`] gives one block of text to copy and send.
//!
//! Files live next to the crash reports: `<logs>/blackbox/blackbox.log`
//! (this session) and `blackbox.prev.log` (the one before).
//!
//! Spans only track the thread that called [`mark_main_thread`] (the UI
//! thread), so worker threads never disturb the stack. Nothing here changes
//! editor behaviour; recording failures are ignored.

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use std::collections::VecDeque;
    use std::io::{Seek, SeekFrom, Write};
    use std::path::PathBuf;
    use std::sync::{Mutex, MutexGuard, OnceLock};
    use std::time::{Instant, SystemTime, UNIX_EPOCH};

    const RING_CAP: usize = 400;
    const SLOW_SPAN_MS: u128 = 80;
    const HEARTBEAT_EVERY_S: u64 = 2;
    const MAX_FILE_BYTES: u64 = 512 * 1024;
    /// Free RAM below this at the last heartbeat points at the system killing the app.
    const LOW_AVAIL_MIB: u64 = 350;

    struct State {
        ring: VecDeque<String>,
        file: Option<std::fs::File>,
        written: u64,
        last_hb: Option<Instant>,
    }

    static STATE: Mutex<State> = Mutex::new(State { ring: VecDeque::new(), file: None, written: 0, last_hb: None });
    static SPANS: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    /// Per-step totals since the last `prof` line: (name, microseconds, calls).
    static ACC: Mutex<Vec<(&'static str, u64, u32)>> = Mutex::new(Vec::new());
    static LAST_PROF: Mutex<Option<Instant>> = Mutex::new(None);
    static LAST_SLOW: Mutex<Vec<(&'static str, Instant)>> = Mutex::new(Vec::new());
    const PROF_EVERY_S: u64 = 10;
    static T0: OnceLock<Instant> = OnceLock::new();
    static PREVIOUS: OnceLock<Vec<String>> = OnceLock::new();

    thread_local! {
        static IS_MAIN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
        m.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Folder holding the recorder files.
    pub fn dir() -> PathBuf {
        crate::crash::dir().with_file_name("blackbox")
    }

    /// Starts the recorder: keeps the last session's file as `blackbox.prev.log`
    /// and begins a new one. Call once, early.
    pub fn init() {
        T0.get_or_init(Instant::now);
        let d = dir();
        if std::fs::create_dir_all(&d).is_ok() {
            let cur = d.join("blackbox.log");
            let prev = d.join("blackbox.prev.log");
            if prev.exists() {
                archive_session(&d, &prev);
            }
            if cur.exists() {
                let _ = std::fs::rename(&cur, &prev);
            }
            let lines: Vec<String> = std::fs::read_to_string(&prev)
                .map(|s| s.lines().map(str::to_owned).collect())
                .unwrap_or_default();
            let _ = PREVIOUS.set(lines);
            if let Ok(f) = std::fs::File::create(&cur) {
                lock(&STATE).file = Some(f);
            }
        }
        record(
            "boot",
            format!(
                "v{} {}/{} lowspec={}",
                env!("CARGO_PKG_VERSION"),
                std::env::consts::OS,
                std::env::consts::ARCH,
                crate::lowspec::active()
            ),
        );
    }

    /// Sessions kept in `history/` (oldest are deleted first).
    const HISTORY_KEEP: usize = 12;

    /// Moves the session before last into `history/session-<unix time>.log`,
    /// so the record survives many app restarts, not just one.
    fn archive_session(d: &std::path::Path, prev: &std::path::Path) {
        let h = d.join("history");
        if std::fs::create_dir_all(&h).is_err() {
            return;
        }
        let stamp = std::fs::metadata(prev)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |t| t.as_secs());
        let _ = std::fs::rename(prev, h.join(format!("session-{stamp:012}.log")));
        let mut files: Vec<_> = std::fs::read_dir(&h)
            .map(|r| r.filter_map(Result::ok).map(|e| e.path()).collect())
            .unwrap_or_default();
        files.sort();
        while files.len() > HISTORY_KEEP {
            let _ = std::fs::remove_file(files.remove(0));
        }
    }

    /// Short summaries of the last few older sessions: start line, the last
    /// `prof` windows, and any panic, stall or abnormal end.
    fn history_summary() -> String {
        let h = dir().join("history");
        let mut files: Vec<_> = std::fs::read_dir(&h)
            .map(|r| r.filter_map(Result::ok).map(|e| e.path()).collect())
            .unwrap_or_default();
        files.sort();
        let mut out = String::new();
        for f in files.iter().rev().take(5) {
            let Ok(text) = std::fs::read_to_string(f) else { continue };
            let lines: Vec<&str> = text.lines().collect();
            out.push_str(&format!("[{}]\n", f.file_name().and_then(|n| n.to_str()).unwrap_or("session")));
            let ended_clean = lines.iter().any(|l| l.contains(" exit clean") || l.contains(" bg "));
            if let Some(b) = lines.iter().find(|l| l.contains(" boot ")) {
                out.push_str(b);
                out.push('\n');
            }
            let prof: Vec<&&str> = lines.iter().filter(|l| l.contains(" prof ")).collect();
            for l in prof.iter().skip(prof.len().saturating_sub(2)) {
                out.push_str(l);
                out.push('\n');
            }
            let mut n = 0;
            for l in lines.iter().filter(|l| l.contains(" panic ") || l.contains(" stall ")).take(4) {
                out.push_str(l);
                out.push('\n');
                n += 1;
            }
            if !ended_clean && n == 0 {
                out.push_str("(no clean exit recorded: closed by the system or crashed)\n");
            }
            if let Some(l) = lines.iter().rev().find(|l| l.contains(" hb ")) {
                out.push_str("last heartbeat: ");
                out.push_str(l);
                out.push('\n');
            }
        }
        out
    }

    /// Marks the calling thread as the UI thread (call each frame; cheap).
    pub fn mark_main_thread() {
        IS_MAIN.with(|m| m.set(true));
    }

    /// Adds one line to the recorder (ring buffer and file).
    pub fn record(kind: &str, msg: impl AsRef<str>) {
        let t = T0.get_or_init(Instant::now).elapsed().as_secs_f32();
        let unix = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let line = format!("{unix} +{t:.1}s {kind} {}", msg.as_ref().replace('\n', " | "));
        let mut guard = lock(&STATE);
        let st = &mut *guard;
        if st.ring.len() >= RING_CAP {
            st.ring.pop_front();
        }
        st.ring.push_back(line.clone());
        if let Some(f) = st.file.as_mut() {
            if st.written > MAX_FILE_BYTES {
                let _ = f.set_len(0);
                let _ = f.seek(SeekFrom::Start(0));
                st.written = 0;
            }
            if writeln!(f, "{line}").is_ok() {
                st.written += line.len() as u64 + 1;
            }
        }
    }

    /// A step on the UI thread. Records `slow` if it lasts 80 ms or more.
    pub struct Span {
        name: &'static str,
        t0: Option<Instant>,
        detail: usize,
    }

    /// Enters step `name` (no-op off the UI thread).
    pub fn span(name: &'static str) -> Span {
        span_n(name, 0)
    }

    /// Like [`span`], with a size (parts, items...) shown if the step is slow.
    pub fn span_n(name: &'static str, detail: usize) -> Span {
        if IS_MAIN.with(|m| m.get()) {
            lock(&SPANS).push(name);
            Span { name, t0: Some(Instant::now()), detail }
        } else {
            Span { name, t0: None, detail }
        }
    }

    impl Drop for Span {
        fn drop(&mut self) {
            let Some(t0) = self.t0 else { return };
            {
                let mut s = lock(&SPANS);
                if let Some(pos) = s.iter().rposition(|n| *n == self.name) {
                    s.truncate(pos);
                }
            }
            let el = t0.elapsed();
            {
                let mut a = lock(&ACC);
                let us = el.as_micros() as u64;
                if let Some(e) = a.iter_mut().find(|e| e.0 == self.name) {
                    e.1 += us;
                    e.2 += 1;
                } else if a.len() < 256 {
                    a.push((self.name, us, 1));
                }
            }
            let ms = el.as_millis();
            if ms >= SLOW_SPAN_MS {
                // One line per step every 2 s, so a laggy session does not
                // fill the log with `slow frame` lines and push out the rest.
                let now = Instant::now();
                let mut last = lock(&LAST_SLOW);
                let due = match last.iter_mut().find(|e| e.0 == self.name) {
                    Some(e) if now.duration_since(e.1).as_secs() < 2 => false,
                    Some(e) => {
                        e.1 = now;
                        true
                    }
                    None => {
                        last.push((self.name, now));
                        true
                    }
                };
                drop(last);
                if due {
                    record("slow", format!("{} {} ms n={}", self.name, ms, self.detail));
                }
            }
        }
    }

    /// The UI thread's current steps, outermost first (`a > b > c`).
    pub fn current_stack() -> String {
        lock(&SPANS).join(" > ")
    }

    /// Records a watchdog stall together with the steps the UI thread is inside.
    pub fn stall(msg: &str) {
        record("stall", format!("{msg} | inside: {}", current_stack()));
    }

    /// Resident and available RAM in MiB (Linux and Android).
    fn mem_mib() -> (Option<u64>, Option<u64>) {
        #[cfg(any(target_os = "linux", target_os = "android"))]
        {
            let rss = std::fs::read_to_string("/proc/self/statm")
                .ok()
                .and_then(|s| s.split_whitespace().nth(1).and_then(|p| p.parse::<u64>().ok()))
                .map(|pages| pages * 4096 / (1024 * 1024));
            let avail = std::fs::read_to_string("/proc/meminfo").ok().and_then(|s| {
                s.lines()
                    .find(|l| l.starts_with("MemAvailable:"))
                    .and_then(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok())
                    .map(|kb| kb / 1024)
            });
            (rss, avail)
        }
        #[cfg(not(any(target_os = "linux", target_os = "android")))]
        {
            (None, None)
        }
    }

    /// Every 10 s writes the steps that used the most UI-thread time
    /// (`name=total ms/calls`), so a report shows where frames go even when no
    /// single step is slow. Totals include nested steps.
    fn profile_summary(now: Instant) {
        {
            let mut l = lock(&LAST_PROF);
            match *l {
                Some(t) if now.duration_since(t).as_secs() < PROF_EVERY_S => return,
                _ => *l = Some(now),
            }
        }
        let mut rows = std::mem::take(&mut *lock(&ACC));
        if rows.is_empty() {
            return;
        }
        rows.sort_by(|a, b| b.1.cmp(&a.1));
        let text: Vec<String> = rows
            .iter()
            .take(14)
            .map(|(n, us, c)| format!("{n}={}ms/{c}", us / 1000))
            .collect();
        record("prof", text.join(" "));
    }

    /// Records a heartbeat at most every 2 s (call from the watchdog thread).
    pub fn heartbeat(extra: &str) {
        let now = Instant::now();
        {
            let mut st = lock(&STATE);
            if st.last_hb.is_some_and(|t| now.duration_since(t).as_secs() < HEARTBEAT_EVERY_S) {
                return;
            }
            st.last_hb = Some(now);
        }
        profile_summary(now);
        let (rss, avail) = mem_mib();
        let f = |v: Option<u64>| v.map_or("?".to_string(), |x| x.to_string());
        record(
            "hb",
            format!("rss={}MiB avail={}MiB inside=[{}] {extra}", f(rss), f(avail), current_stack()),
        );
    }

    /// The app is leaving the foreground (a later kill is then normal).
    pub fn mark_background() {
        record("bg", "app suspended");
    }

    /// The app is back in the foreground.
    pub fn mark_foreground() {
        record("fg", "app resumed");
    }

    /// The app is closing normally.
    pub fn mark_clean_exit() {
        record("exit", "clean");
    }

    fn parts(line: &str) -> (u64, &str, &str) {
        let mut it = line.splitn(4, ' ');
        let unix = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        let _ = it.next();
        let kind = it.next().unwrap_or("");
        (unix, kind, it.next().unwrap_or(""))
    }

    fn num_after(text: &str, key: &str) -> Option<u64> {
        let rest = text.split(key).nth(1)?;
        rest.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().ok()
    }

    /// Plain-language findings about how a recorded session ended. Empty when
    /// it ended normally (clean exit, or in the background).
    pub fn analyze(lines: &[String]) -> Vec<String> {
        if lines.is_empty() {
            return Vec::new();
        }
        let last = lines.iter().rev().map(|l| parts(l)).find(|(_, k, _)| !matches!(*k, "hb"));
        match last {
            Some((_, "exit", _)) | Some((_, "bg", _)) => return Vec::new(),
            _ => {}
        }
        let mut out = vec!["The previous session did not end normally.".to_string()];
        let end_unix = lines.last().map(|l| parts(l).0).unwrap_or(0);
        if let Some((_, _, msg)) = lines.iter().rev().map(|l| parts(l)).find(|(_, k, _)| *k == "panic") {
            out.push(format!("Program error (panic): {msg}"));
        }
        let hb = lines.iter().rev().map(|l| parts(l)).find(|(_, k, _)| *k == "hb");
        if let Some((unix, _, msg)) = hb {
            out.push(format!("Last heartbeat {} s before the end: {msg}", end_unix.saturating_sub(unix)));
            if let Some(avail) = num_after(msg, "avail=") {
                if avail < LOW_AVAIL_MIB {
                    out.push(format!(
                        "Free RAM was only {avail} MiB: Android most likely closed the app for lack of memory."
                    ));
                }
            }
        }
        if let Some((_, _, msg)) = lines.iter().rev().map(|l| parts(l)).find(|(_, k, _)| *k == "stall") {
            out.push(format!("Last UI freeze reported by the watchdog: {msg}"));
        }
        let mut slow: Vec<(u64, &str)> = lines
            .iter()
            .map(|l| parts(l))
            .filter(|(_, k, _)| *k == "slow")
            .map(|(_, _, m)| (num_after(m, " ").unwrap_or(0), m))
            .collect();
        // `slow` lines read "<name> <ms> ms n=<n>": rank by the ms field.
        for s in slow.iter_mut() {
            let ms = s.1.split_whitespace().rev().nth(2).and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
            s.0 = ms;
        }
        slow.sort_by(|a, b| b.0.cmp(&a.0));
        for (_, m) in slow.iter().take(3) {
            out.push(format!("Slow step: {m}"));
        }
        let panicked = lines.iter().any(|l| parts(l).1 == "panic");
        let stalled = lines.iter().any(|l| parts(l).1 == "stall");
        if !panicked && !stalled && out.len() <= 2 {
            out.push("No panic or freeze was recorded: the system closed the app, or the graphics driver crashed.".into());
        } else if !panicked {
            out.push(
                "No panic was recorded: after the freeze the system or the graphics driver most likely ended the app."
                    .into(),
            );
        }
        out
    }

    /// Findings about the previous session (empty if it ended normally).
    pub fn previous_session() -> Vec<String> {
        analyze(PREVIOUS.get().map(Vec::as_slice).unwrap_or(&[]))
    }

    /// One block of text for a bug report: findings and both tails.
    pub fn report_text() -> String {
        let mut s = String::from("RuStudio stability report\n");
        let prev = previous_session();
        if prev.is_empty() {
            s.push_str("Previous session: ended normally or no record.\n");
        } else {
            for l in &prev {
                s.push_str(l);
                s.push('\n');
            }
        }
        if let Some(p) = PREVIOUS.get() {
            s.push_str("\n--- previous session, last 50 lines ---\n");
            for l in p.iter().skip(p.len().saturating_sub(50)) {
                s.push_str(l);
                s.push('\n');
            }
        }
        let st = lock(&STATE);
        s.push_str("\n--- time per step (UI thread, 10 s windows), newest last ---\n");
        let prof: Vec<&String> = st.ring.iter().filter(|l| l.contains(" prof ")).collect();
        for l in prof.iter().skip(prof.len().saturating_sub(6)) {
            s.push_str(l);
            s.push('\n');
        }
        let older = history_summary();
        if !older.is_empty() {
            s.push_str("\n--- older sessions (newest first, kept across restarts) ---\n");
            s.push_str(&older);
        }
        s.push_str("\n--- this session, last 80 lines ---\n");
        for l in st.ring.iter().skip(st.ring.len().saturating_sub(80)) {
            s.push_str(l);
            s.push('\n');
        }
        s
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn lines(v: &[&str]) -> Vec<String> {
            v.iter().map(|s| s.to_string()).collect()
        }

        #[test]
        fn archive_keeps_only_the_newest_sessions() {
            let d = std::env::temp_dir().join(format!("bb-hist-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            for i in 0..(HISTORY_KEEP + 3) {
                let prev = d.join("blackbox.prev.log");
                std::fs::write(&prev, format!("1 +0.0s boot n{i}\n")).unwrap();
                archive_session(&d, &prev);
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            let n = std::fs::read_dir(d.join("history")).unwrap().count();
            assert!(n <= HISTORY_KEEP && n >= 1, "kept {n}");
            let _ = std::fs::remove_dir_all(&d);
        }

        #[test]
        fn clean_exit_and_background_are_normal() {
            assert!(analyze(&lines(&["100 +0.0s boot x", "101 +1.0s exit clean"])).is_empty());
            assert!(analyze(&lines(&["100 +0.0s boot x", "102 +2.0s bg app suspended"])).is_empty());
        }

        #[test]
        fn low_free_ram_is_called_out() {
            let r = analyze(&lines(&[
                "100 +0.0s boot x",
                "110 +10.0s hb rss=1900MiB avail=200MiB inside=[mobile_editor_ui]",
            ]));
            assert!(r.iter().any(|l| l.contains("lack of memory")), "{r:?}");
        }

        #[test]
        fn stall_and_slow_steps_are_reported() {
            let r = analyze(&lines(&[
                "100 +0.0s boot x",
                "105 +5.0s slow soft snap scan 4200 ms n=900",
                "106 +6.0s stall in-frame stall 10.0s | inside: mobile_editor_ui > gizmo drag start",
                "107 +7.0s hb rss=1900MiB avail=1900MiB inside=[mobile_editor_ui > gizmo drag start]",
            ]));
            assert!(r.iter().any(|l| l.contains("Slow step: soft snap scan 4200 ms")), "{r:?}");
            assert!(r.iter().any(|l| l.contains("freeze")), "{r:?}");
            assert!(r.iter().any(|l| l.contains("graphics driver")), "{r:?}");
        }

        #[test]
        fn panic_is_reported() {
            let r = analyze(&lines(&["100 +0.0s boot x", "101 +1.0s panic index out of bounds at a.rs:1"]));
            assert!(r.iter().any(|l| l.contains("panic")), "{r:?}");
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod imp {
    pub struct Span;
    pub fn init() {}
    pub fn dir() -> std::path::PathBuf {
        std::path::PathBuf::new()
    }
    pub fn mark_main_thread() {}
    pub fn record(_kind: &str, _msg: impl AsRef<str>) {}
    pub fn span(_name: &'static str) -> Span {
        Span
    }
    pub fn span_n(_name: &'static str, _detail: usize) -> Span {
        Span
    }
    pub fn current_stack() -> String {
        String::new()
    }
    pub fn stall(_msg: &str) {}
    pub fn heartbeat(_extra: &str) {}
    pub fn mark_background() {}
    pub fn mark_foreground() {}
    pub fn mark_clean_exit() {}
    pub fn previous_session() -> Vec<String> {
        Vec::new()
    }
    pub fn report_text() -> String {
        String::new()
    }
}

pub use imp::*;
