//! Sharp when still: on a low-spec device the editor viewport draws at the
//! reduced "3D resolution" while the camera moves or a drag is under way, then
//! once the view has held still for [`SETTLE_DELAY_S`] it draws one frame at
//! full resolution. Navigation stays light and the resting picture is sharp,
//! without a slower frame rate. Only the 3D render size changes; the quality
//! profile, shadows and materials are untouched.
//!
//! On only when the low-spec profile is on (rustudio_core::lowspec) and
//! `RUSTUDIO_SETTLE_RES` is not `0`. Playtests and fixed render sizes are
//! left alone (the caller checks).

/// How long the view must hold still before the full-resolution frame, in seconds.
pub const SETTLE_DELAY_S: f64 = 0.35;

/// What the settle tracker says for this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// The view changed or a drag is on: draw at the reduced resolution.
    Moving,
    /// Still, but not for long enough yet; carries the seconds left.
    Waiting(f64),
    /// Still long enough: draw at full resolution.
    Settled,
}

/// Camera view as a comparable signature: position, yaw, pitch, field of view.
pub type ViewSig = [f32; 6];

#[derive(Default)]
pub struct SettleRes {
    sig: Option<ViewSig>,
    still_since: f64,
    settled: bool,
}

impl SettleRes {
    /// Advance by one frame at time `now` (seconds); `busy` is a drag in progress.
    pub fn update(&mut self, now: f64, sig: ViewSig, busy: bool) -> Phase {
        if busy || self.sig != Some(sig) {
            self.sig = Some(sig);
            self.still_since = now;
            self.settled = false;
            return Phase::Moving;
        }
        if self.settled {
            return Phase::Settled;
        }
        let waited = now - self.still_since;
        if waited >= SETTLE_DELAY_S {
            self.settled = true;
            Phase::Settled
        } else {
            Phase::Waiting(SETTLE_DELAY_S - waited)
        }
    }

    /// Forget the view (play mode, another viewport): the next frame starts as Moving.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Whether the settle behaviour is on for this run.
pub fn enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        rustudio_core::lowspec::active() && std::env::var("RUSTUDIO_SETTLE_RES").map_or(true, |v| rustudio_core::lowspec::parse_switch(&v) != Some(false))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: ViewSig = [1.0, 2.0, 3.0, 0.5, 0.1, 70.0];
    const B: ViewSig = [1.0, 2.5, 3.0, 0.5, 0.1, 70.0];

    #[test]
    fn first_frame_and_movement_are_moving() {
        let mut s = SettleRes::default();
        assert_eq!(s.update(0.0, A, false), Phase::Moving);
        assert_eq!(s.update(0.1, B, false), Phase::Moving);
    }

    #[test]
    fn holding_still_waits_then_settles_and_stays_settled() {
        let mut s = SettleRes::default();
        s.update(0.0, A, false);
        assert!(matches!(s.update(0.1, A, false), Phase::Waiting(left) if (left - 0.25).abs() < 1e-9));
        assert_eq!(s.update(SETTLE_DELAY_S, A, false), Phase::Settled);
        assert_eq!(s.update(5.0, A, false), Phase::Settled);
    }

    #[test]
    fn moving_again_drops_back_and_restarts_the_wait() {
        let mut s = SettleRes::default();
        s.update(0.0, A, false);
        assert_eq!(s.update(1.0, A, false), Phase::Settled);
        assert_eq!(s.update(1.1, B, false), Phase::Moving);
        assert!(matches!(s.update(1.2, B, false), Phase::Waiting(_)));
        assert_eq!(s.update(1.5, B, false), Phase::Settled);
    }

    #[test]
    fn a_drag_keeps_it_moving_even_if_the_camera_is_still() {
        let mut s = SettleRes::default();
        s.update(0.0, A, false);
        assert_eq!(s.update(1.0, A, true), Phase::Moving);
        assert_eq!(s.update(1.1, A, true), Phase::Moving);
        assert!(matches!(s.update(1.2, A, false), Phase::Waiting(_)));
    }

    #[test]
    fn reset_starts_over() {
        let mut s = SettleRes::default();
        s.update(0.0, A, false);
        s.update(1.0, A, false);
        s.reset();
        assert_eq!(s.update(2.0, A, false), Phase::Moving);
    }
}
