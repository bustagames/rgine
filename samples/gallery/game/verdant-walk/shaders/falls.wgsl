// Falling water. U crosses the sheet and V follows the fall.
fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(.1031, .1130));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3. - 2. * f);
    return mix(mix(hash(i), hash(i + vec2<f32>(1., 0.)), u.x),
               mix(hash(i + vec2<f32>(0., 1.)), hash(i + vec2<f32>(1., 1.)), u.x), u.y);
}

fn material(surface: Surface) -> vec4<f32> {
    let t = frame.time;
    let u = surface.uv.x;
    // Water speeds up as it drops, so its streaks stretch.
    let travel = sqrt(surface.uv.y + .04) * 3.4 - t * 1.9;
    let sway = noise(vec2<f32>(u * 5., travel * .7)) - .5;
    let across = u + sway * .05;
    let strands = noise(vec2<f32>(across * 34., travel * 1.1)) * .55
        + noise(vec2<f32>(across * 78., travel * 2.3)) * .3
        + noise(vec2<f32>(across * 150., travel * 5.)) * .15;
    let clumps = noise(vec2<f32>(across * 7., travel * 1.6));
    let drop = smoothstep(.12, .95, surface.uv.y);
    // Clear and dark over the lip, broken and white below.
    let edge = smoothstep(0., .12, min(u, 1. - u) + (strands - .5) * .1);
    let white = smoothstep(.62 - drop * .34, .95 - drop * .3, strands * .72 + clumps * .4) * edge;
    let bend = vec2<f32>(strands - .5, clumps - .5) * params.refraction * frame.height;
    let lit = frame.ambient * 1.15
        + frame.sunlight * (.42 + .4 * max(dot(surface.normal, frame.sun_direction), 0.));
    let clear = scene_color(surface.pixel + bend * edge) * mix(vec3<f32>(1.), params.tint, edge * .8)
        + lit * .05 * edge;
    let foam = params.foam * lit * (.62 + .5 * strands);
    let color = mix(clear, foam, clamp(white * (.5 + .5 * drop), 0., .96));
    return vec4<f32>(with_fog(color, surface.position), 1.);
}
