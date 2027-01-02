//! Keep a full-screen 16:9 video in its shape in the title's output before
//! presentation: all of it between bars, or without bars and its edges cut.

pub(crate) type Region = ([f32; 6], [u32; 4]);

/// The supported build composites the decoded picture with this vertex
/// and pixel program pair. The decoder and UI text have different pairs.
pub(crate) fn video_program(vertex: &str, pixel: &str) -> bool {
    vertex == "80cb958cde505e15" && pixel == "f9bf13c6c099ccec"
}

/// How a video gets its own shape back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shape {
    /// All of it, between black bars.
    Bars,
    /// No bars: what does not fit is cut off on both sides alike.
    Fill,
}

/// `WINMAC_VIDEO_ASPECT`: `1` bars, `2` fill, else the title's own stretch.
/// Unset, it fills the output with `WINMAC_WHOLE_SCREEN=1`.
#[cfg_attr(not(windows), allow(dead_code))]
fn shape_by(video: Option<&str>, whole_screen: Option<&str>) -> Option<Shape> {
    match video {
        Some("1") => Some(Shape::Bars),
        Some("2") => Some(Shape::Fill),
        None if whole_screen == Some("1") => Some(Shape::Fill),
        _ => None,
    }
}

#[cfg(windows)]
pub(crate) fn asked() -> Option<Shape> {
    static SHAPE: std::sync::OnceLock<Option<Shape>> = std::sync::OnceLock::new();
    *SHAPE.get_or_init(|| {
        let of = |key| std::env::var(key).ok();
        shape_by(of("WINMAC_VIDEO_ASPECT").as_deref(), of("WINMAC_WHOLE_SCREEN").as_deref())
    })
}

/// Return the viewport and scissor together. A full-screen triangle can
/// extend past the viewport, so the scissor must stop it at the bars. To
/// fill, the viewport goes past the target's edges instead.
pub(crate) fn fit(
    shape: Shape,
    [w, h]: [u32; 2],
    viewports: &[[f32; 6]],
    scissors: &[[u32; 4]],
) -> Option<Region> {
    let &[[x, y, width, height, near, far]] = viewports else {
        return None;
    };
    let &[[left, top, sw, sh]] = scissors else {
        return None;
    };
    if w == 0
        || h == 0
        || x != 0.0
        || y != 0.0
        // A full-height movie viewport can extend past the right edge.
        // Fit to the visible target even when the scissor clips that excess.
        || !width.is_finite()
        || width < w as f32
        || height != h as f32
        || left != 0
        || top != 0
        || sw < w
        || sh < h
    {
        return None;
    }
    let fw = u64::from(w).min(u64::from(h) * 16 / 9).max(1) as u32;
    let fh = u64::from(h).min(u64::from(w) * 9 / 16).max(1) as u32;
    if (fw, fh) == (w, h) {
        return None;
    }
    if shape == Shape::Fill {
        // One of the two is the target's own, and the other one larger.
        let width = (h as f32 * 16.0 / 9.0).max(w as f32);
        let height = (w as f32 * 9.0 / 16.0).max(h as f32);
        let (x, y) = ((w as f32 - width) / 2.0, (h as f32 - height) / 2.0);
        return Some(([x, y, width, height, near, far], [0, 0, w, h]));
    }
    let (x, y) = ((w - fw) / 2, (h - fh) / 2);
    Some((
        [x as f32, y as f32, fw as f32, fh as f32, near, far],
        [x, y, fw, fh],
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_video_composite_matches() {
        assert!(video_program("80cb958cde505e15", "f9bf13c6c099ccec"));
        assert!(!video_program("other", "f9bf13c6c099ccec"));
        assert!(!video_program("80cb958cde505e15", "other"));
    }

    #[test]
    fn the_switches_choose_the_shape() {
        assert_eq!(shape_by(None, None), None);
        assert_eq!(shape_by(Some("1"), None), Some(Shape::Bars));
        assert_eq!(shape_by(Some("2"), None), Some(Shape::Fill));
        assert_eq!(shape_by(None, Some("1")), Some(Shape::Fill));
        assert_eq!(shape_by(None, Some("0")), None);
        // What is asked of the video itself goes before the whole screen.
        assert_eq!(shape_by(Some("1"), Some("1")), Some(Shape::Bars));
        assert_eq!(shape_by(Some("0"), Some("1")), None);
    }

    #[test]
    fn filling_covers_the_target_and_keeps_the_shape() {
        for ([w, h], [x, y, width, height]) in [
            // The interface's plane at 1920x1248, then outputs: the sides go.
            ([3840, 2496], [-298.66666, 0., 4437.3335, 2496.]),
            ([1920, 1248], [-149.33333, 0., 2218.6667, 1248.]),
            ([1728, 1080], [-96., 0., 1920., 1080.]),
            // Wider than the video: as much above as below.
            ([2560, 1080], [0., -180., 2560., 1440.]),
        ] {
            let vp = [0., 0., w as f32, h as f32, 1., 0.];
            let (got, cut) = fit(Shape::Fill, [w, h], &[vp], &[[0, 0, w, h]]).unwrap();
            for (got, want) in got.iter().zip([x, y, width, height, 1., 0.]) {
                assert!((got - want).abs() < 0.01, "{w}x{h}: {got} for {want}");
            }
            assert!((got[2] / got[3] - 16. / 9.).abs() < 1e-4, "{w}x{h} is squeezed");
            assert_eq!(cut, [0, 0, w, h]);
        }
        let vp = [0., 0., 1920., 1080., 0., 1.];
        assert_eq!(fit(Shape::Fill, [1920, 1080], &[vp], &[[0, 0, 1920, 1080]]), None);
        // A draw that is not the full-screen video stays as it is.
        assert_eq!(fit(Shape::Fill, [1920, 1248], &[vp], &[[0, 0, 1920, 1248]]), None);
    }

    #[test]
    fn fits_both_axes_and_preserves_depth() {
        for ([w, h], rect) in [
            ([1728, 1080], [0, 54, 1728, 972]),
            ([2304, 1440], [0, 72, 2304, 1296]),
            ([2560, 1080], [320, 0, 1920, 1080]),
            ([3440, 1440], [440, 0, 2560, 1440]),
            ([1470, 918], [0, 46, 1470, 826]),
            ([2561, 1080], [320, 0, 1920, 1080]),
        ] {
            let vp = [0., 0., w as f32, h as f32, 1., 0.];
            let [x, y, width, height] = rect.map(|n| n as f32);
            assert_eq!(
                fit(Shape::Bars, [w, h], &[vp], &[[0, 0, w, h]]),
                Some(([x, y, width, height, 1., 0.], rect))
            );
        }
    }

    #[test]
    fn fits_a_wide_video_viewport_only_when_it_covers_the_target() {
        let size = [2304, 1440];
        let vp = [0., 0., 3840., 1440., 1., 0.];
        let full = [0, 0, 3840, 1440];
        for scissor in [[0, 0, 2304, 1440], full] {
            assert_eq!(
                fit(Shape::Bars, size, &[vp], &[scissor]),
                Some(([0., 72., 2304., 1296., 1., 0.], [0, 72, 2304, 1296]))
            );
        }
        assert_eq!(fit(Shape::Bars, size, &[vp], &[[0, 0, 2303, 1440]]), None);
        assert_eq!(fit(Shape::Bars, size, &[vp, vp], &[full]), None);
        for partial in [
            [1., 0., 3840., 1440., 1., 0.],
            [0., 0., 2303., 1440., 1., 0.],
            [0., 0., 3840., 1439., 1., 0.],
        ] {
            assert_eq!(fit(Shape::Bars, size, &[partial], &[full]), None);
        }
    }

    #[test]
    fn leaves_native_aspect_and_partial_draws_alone() {
        let v = [0., 0., 1728., 1080., 0., 1.];
        let s = [0, 0, 1728, 1080];
        let size = [1728, 1080];
        assert_eq!(
            fit(
                Shape::Bars,
                [1920, 1080],
                &[[0., 0., 1920., 1080., 0., 1.]],
                &[[0, 0, 1920, 1080]]
            ),
            None
        );
        assert_eq!(fit(Shape::Bars, size, &[v], &[[0, 0, 1728, 972]]), None);
        assert_eq!(fit(Shape::Bars, size, &[[0., 54., 1728., 972., 0., 1.]], &[s]), None);
        assert_eq!(fit(Shape::Bars, size, &[v, v], &[s, s]), None);
        assert_eq!(fit(Shape::Bars, size, &[], &[]), None);
    }
}
