//! Whether the title has drawn its world yet, told from the draws of its
//! frames. The bridge needs it for `WINMAC_WHOLE_SCREEN=1`: what the title
//! shows before that are whole pictures, and they stay where they are
//! (tools/metal/bridge/whole-screen.h). An upscale says it too, but with
//! `WINMAC_FIDELITYFX_METALFX=0` the title upscales by itself and the bridge
//! sees none.

/// On the 14-inch M5 a frame of the world had about 4500 draws, one of the
/// startup pictures and of loading 11 at most, both as means.
const DRAWS: u64 = 1000;
/// So many frames in a row: what is drawn once while loading does not count.
const FRAMES: u32 = 60;

#[derive(Debug, Default)]
pub(super) struct World {
    /// The title's draws since the start, at the frame before.
    before: u64,
    /// Frames of the world in a row, up to [`FRAMES`]; then it has come, for good.
    seen: u32,
}

impl World {
    /// The next frame, by the title's draws since the start.
    pub(super) fn frame(&mut self, draws: u64) -> bool {
        let of_frame = draws.saturating_sub(std::mem::replace(&mut self.before, draws));
        if self.seen < FRAMES {
            self.seen = if of_frame >= DRAWS { self.seen + 1 } else { 0 };
        }
        self.seen == FRAMES
    }
}

#[cfg(test)]
mod tests {
    use super::{DRAWS, FRAMES, World};

    #[test]
    fn the_world_comes_after_enough_full_frames_and_stays() {
        let (mut world, mut draws) = (World::default(), 0);
        let mut frames = |each: u64, count: u32| {
            (0..count).fold(false, |_, _| {
                draws += each;
                world.frame(draws)
            })
        };
        assert!(!frames(11, 2000), "startup pictures");
        assert!(!frames(DRAWS - 1, 2000), "a full menu");
        assert!(!frames(DRAWS, FRAMES - 1));
        assert!(!frames(11, 1), "not in a row");
        assert!(!frames(4500, FRAMES - 1));
        assert!(frames(4500, 1));
        assert!(frames(11, 2000), "a later menu or loading picture");
    }
}
