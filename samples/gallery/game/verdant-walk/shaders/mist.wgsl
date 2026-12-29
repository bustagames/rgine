// Spray that hangs where the falls reach the lake.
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
    let p = surface.uv;
    let layer = surface.color.r * 17.;
    let q = vec2<f32>(p.x * 4. + layer, p.y * 2.2 + t * .22);
    let cloud = noise(q + t * .05) * .6 + noise(q * 2.3 - t * .09) * .4;
    let side = (p.x - .5) * 2.;
    let shape = (1. - side * side) * smoothstep(0., .75, p.y) * smoothstep(1., .93, p.y);
    let lit = frame.ambient + frame.sunlight * .45;
    let alpha = params.density * shape * smoothstep(.22, .8, cloud);
    return vec4<f32>(with_fog(lit * .85, surface.position), alpha);
}
