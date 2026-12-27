//! Frame times, logged every few seconds to `c2rs.log`. The phone has no
//! title bar to show them in, and the desktop window has none either: the
//! log is where a slow machine's numbers are read from.

use std::time::Duration;

/// Frame times over a window of [`FrameStats::EVERY_S`] seconds, logged
/// once the window is full.
#[derive(Default)]
pub(crate) struct FrameStats {
    frames: u32,
    total: f32,
    worst: f32,
    /// The game's own work: updating, recording and submitting the frame
    /// (not waiting for the GPU or the display).
    cpu: f32,
    /// Waiting for a swapchain image: long when the GPU sets the pace.
    pub(crate) wait: f32,
    /// Handing the frame to the display (some platforms hold it here).
    pub(crate) present: f32,
}

impl FrameStats {
    pub(crate) const EVERY_S: f32 = 5.0;

    /// Adds CPU time spent on the frame.
    pub(crate) fn cpu(&mut self, t: Duration) {
        self.cpu += t.as_secs_f32();
    }

    /// Counts one frame of `dt` seconds, and logs the window once it is full.
    pub(crate) fn add(&mut self, dt: f32) {
        self.frames += 1;
        self.total += dt;
        self.worst = self.worst.max(dt);
        if self.total >= Self::EVERY_S {
            tracing::info!(
                "frames: {:.1} fps, {:.1} ms average, {:.1} ms worst, {:.1} ms CPU, {:.1} ms acquire, {:.1} ms present",
                self.frames as f32 / self.total,
                self.total * 1000.0 / self.frames as f32,
                self.worst * 1000.0,
                self.cpu * 1000.0 / self.frames as f32,
                self.wait * 1000.0 / self.frames as f32,
                self.present * 1000.0 / self.frames as f32
            );
            *self = Self::default();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_restarts_once_it_has_been_reported() {
        let mut s = FrameStats::default();
        // Half-second steps are exact in f32, so the window fills at 5.0 s.
        for _ in 0..9 {
            s.add(0.5);
        }
        assert_eq!(s.frames, 9);
        s.add(0.5);
        assert_eq!(s.frames, 0);
        assert_eq!(s.total, 0.0);
    }

    #[test]
    fn cpu_and_the_worst_frame_are_kept_for_the_report() {
        let mut s = FrameStats::default();
        s.cpu(Duration::from_millis(4));
        s.add(0.02);
        s.add(0.05);
        assert!((s.cpu - 0.004).abs() < 1e-6);
        assert_eq!(s.worst, 0.05);
    }
}
