// amount, mode (full, left, right, top, bottom, radial), start in turns, sweep
fn hud_image_filled(uv: vec2<f32>, mask: vec4<f32>) -> bool {
    if mask.x >= 1. { return true; }
    if mask.x <= 0. { return false; }
    let mode = u32(mask.y);
    switch mode {
        case 1u: { return uv.x <= mask.x; }
        case 2u: { return 1. - uv.x <= mask.x; }
        case 3u: { return uv.y <= mask.x; }
        case 4u: { return 1. - uv.y <= mask.x; }
        case 5u: {
            let d = uv - vec2<f32>(0.5);
            if all(d == vec2<f32>(0.)) { return true; }
            let angle = atan2(d.x, -d.y) / 6.28318530718;
            return fract((angle - mask.z) * mask.w) < mask.x;
        }
        default: { return true; }
    }
}
