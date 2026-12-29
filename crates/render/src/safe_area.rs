/// Convert a window-local content rectangle into top, right, bottom and left insets.
pub(crate) fn content_insets(
    width: u32,
    height: u32,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
) -> [u32; 4] {
    let (Ok(left), Ok(top), Ok(right), Ok(bottom)) = (
        u32::try_from(left),
        u32::try_from(top),
        u32::try_from(right),
        u32::try_from(bottom),
    ) else {
        return [0; 4];
    };
    if right > width || bottom > height || left >= right || top >= bottom {
        return [0; 4];
    }
    [top, width - right, height - bottom, left]
}

/// Keep reported insets only while they leave room for content. They can
/// belong to the previous orientation for a moment after a rotation.
#[cfg(any(target_os = "android", test))]
pub(crate) fn fitting_insets(width: u32, height: u32, insets: [i32; 4]) -> [u32; 4] {
    let [top, right, bottom, left] = insets;
    content_insets(
        width,
        height,
        left,
        top,
        (width as i32).saturating_sub(right),
        (height as i32).saturating_sub(bottom),
    )
}

/// Convert positions reported in screen coordinates to a window-local content
/// rectangle before applying the same bounds checks as platform content rects.
#[cfg(any(target_os = "ios", test))]
pub(crate) fn positioned_content_insets(
    full_size: [u32; 2],
    outer_origin: [i32; 2],
    content_origin: [i32; 2],
    content_size: [u32; 2],
) -> [u32; 4] {
    let left = i64::from(content_origin[0]) - i64::from(outer_origin[0]);
    let top = i64::from(content_origin[1]) - i64::from(outer_origin[1]);
    let right = left + i64::from(content_size[0]);
    let bottom = top + i64::from(content_size[1]);
    let (Ok(left), Ok(top), Ok(right), Ok(bottom)) = (
        i32::try_from(left),
        i32::try_from(top),
        i32::try_from(right),
        i32::try_from(bottom),
    ) else {
        return [0; 4];
    };
    content_insets(full_size[0], full_size[1], left, top, right, bottom)
}

/// The quarters clockwise that would turn the screen upright for the player.
/// `rotation` counts the quarters that Android turned the drawing, and `up` is
/// the direction away from the ground in the axes of the device.
#[cfg_attr(
    not(target_os = "android"),
    allow(dead_code, reason = "only Android reports both")
)]
pub(crate) fn upright_turn(rotation: u8, [x, y]: [f32; 2]) -> u8 {
    let held = y.atan2(x).to_degrees();
    let drawn = 90. - 90. * f32::from(rotation);
    ((drawn - held) / 90.).round().rem_euclid(4.) as u8
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_accelerometer_tells_how_to_turn_the_screen() {
        use super::upright_turn;
        // An upright phone that draws in portrait, and then in both landscapes.
        assert_eq!(upright_turn(0, [0., 9.8]), 0);
        assert_eq!(upright_turn(1, [0.4, 9.7]), 3);
        assert_eq!(upright_turn(3, [-0.4, 9.7]), 1);
        // The player turned it to the left and to the right.
        assert_eq!(upright_turn(1, [9.8, 0.3]), 0);
        assert_eq!(upright_turn(3, [-9.8, 0.3]), 0);
        assert_eq!(upright_turn(1, [-9.8, 0.]), 2);
    }

    use super::{content_insets, fitting_insets, positioned_content_insets};

    #[test]
    fn reported_insets_must_fit_the_window() {
        assert_eq!(fitting_insets(2400, 1080, [0, 60, 40, 90]), [0, 60, 40, 90]);
        assert_eq!(fitting_insets(2400, 1080, [0; 4]), [0; 4]);
        assert_eq!(fitting_insets(2400, 1080, [600, 0, 600, 0]), [0; 4]);
        assert_eq!(fitting_insets(2400, 1080, [0, -1, 0, 0]), [0; 4]);
    }

    #[test]
    fn content_rect_tracks_rotation_and_rejects_unusable_geometry() {
        assert_eq!(content_insets(400, 800, 0, 48, 400, 776), [48, 0, 24, 0]);
        assert_eq!(content_insets(800, 400, 32, 0, 768, 400), [0, 32, 0, 32]);
        assert_eq!(content_insets(400, 800, -1, 0, 400, 800), [0; 4]);
        assert_eq!(content_insets(400, 800, 0, 0, 401, 800), [0; 4]);
        assert_eq!(content_insets(400, 800, 0, 800, 400, 800), [0; 4]);
    }

    #[test]
    fn positioned_content_rect_rejects_invalid_window_geometry() {
        assert_eq!(
            positioned_content_insets([400, 800], [10, 20], [10, 68], [400, 728]),
            [48, 0, 24, 0]
        );
        assert_eq!(
            positioned_content_insets([800, 400], [10, 20], [42, 20], [736, 400]),
            [0, 32, 0, 32]
        );
        assert_eq!(
            positioned_content_insets([400, 800], [10, 20], [9, 68], [400, 728]),
            [0; 4]
        );
        assert_eq!(
            positioned_content_insets([400, 800], [10, 20], [10, 68], [401, 728]),
            [0; 4]
        );
        assert_eq!(
            positioned_content_insets([400, 800], [0, 0], [i32::MAX, 0], [400, 800]),
            [0; 4]
        );
    }
}
