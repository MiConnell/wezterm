use mux::renderable::StableCursorPosition;
use std::time::Instant;

#[derive(Clone)]
pub struct PrevCursorPos {
    /// Current/most recent position (for backward compat)
    pos: StableCursorPosition,
    when: Instant,
    /// The position we're trailing FROM (for comet effect)
    trail_from: Option<(StableCursorPosition, Instant)>,
    /// Track if we've received the first real cursor position
    initialized: bool,
}

/// Attempt to mimic neovide's critically damped spring easing
/// Fast start, smooth deceleration to destination
fn ease_out_expo(t: f32) -> f32 {
    if (t - 1.0).abs() < f32::EPSILON {
        1.0
    } else {
        1.0 - 2.0_f32.powf(-10.0 * t)
    }
}

impl PrevCursorPos {
    pub fn new() -> Self {
        PrevCursorPos {
            pos: StableCursorPosition::default(),
            when: Instant::now(),
            trail_from: None,
            initialized: false,
        }
    }

    /// Make the cursor look like it moved
    pub fn bump(&mut self) {
        self.when = Instant::now();
    }

    /// Update the cursor position if its different
    pub fn update(&mut self, newpos: &StableCursorPosition) {
        if &self.pos != newpos {
            // Only create trail if we've seen at least one real position
            // This prevents a trail from (0,0) on startup
            if self.initialized {
                self.trail_from = Some((self.pos, Instant::now()));
            }
            self.pos = *newpos;
            self.when = Instant::now();
            self.initialized = true;
        }
    }

    /// When did the cursor last move?
    pub fn last_cursor_movement(&self) -> Instant {
        self.when
    }

    /// Get trail info for neovide-style cursor stretching.
    /// Returns Some((from_x, from_y, tail_progress, head_progress)) where:
    /// - tail_progress: how far the TAIL has moved from origin to cursor (0=at origin, 1=at cursor)
    /// - head_progress: how far the HEAD has moved (always ahead of tail, creating stretch)
    /// The head moves faster initially, creating the stretch effect.
    pub fn get_trail(&self, decay_ms: u64) -> Option<(usize, isize, f32, f32)> {
        if decay_ms == 0 {
            return None;
        }

        let (from_pos, started) = self.trail_from.as_ref()?;
        let elapsed = Instant::now().duration_since(*started);
        let decay_duration = std::time::Duration::from_millis(decay_ms);

        if elapsed >= decay_duration {
            return None;
        }

        // Linear time progress
        let t = elapsed.as_secs_f32() / decay_duration.as_secs_f32();

        // Head moves fast (exponential ease out) - reaches destination quickly
        let head_progress = ease_out_expo(t);

        // Tail moves slower (linear or slightly eased) - lags behind creating the trail
        let tail_progress = ease_out_expo(t * 0.6); // Tail is slower

        Some((from_pos.x, from_pos.y, tail_progress, head_progress))
    }

    /// Check if there's an active trail
    pub fn has_active_trail(&self, decay_ms: u64) -> bool {
        self.get_trail(decay_ms).is_some()
    }

    /// Clean up expired trail
    pub fn cleanup_old_entries(&mut self, decay_ms: u64) {
        if let Some((_, started)) = &self.trail_from {
            let elapsed = Instant::now().duration_since(*started);
            if elapsed >= std::time::Duration::from_millis(decay_ms) {
                self.trail_from = None;
            }
        }
    }
}
