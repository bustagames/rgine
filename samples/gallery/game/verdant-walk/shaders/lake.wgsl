// Clear lake water. The vertex colour holds the depth of the bed below the
// surface in red and the foam of the falls in green.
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

// Slope of a few crossing wave trains. Each one is shorter and faster.
fn wave_slope(p: vec2<f32>, t: f32, far: f32) -> vec2<f32> {
    var slope = vec2<f32>(0.);
    var direction = vec2<f32>(.8, .6);
    var frequency = 2.3;
    var height = .010;
    let q = p + .35 * vec2<f32>(noise(p * .9 + t * .13), noise(p.yx * .9 - t * .11));
    for (var i = 0; i < 6; i += 1) {
        let phase = dot(q, direction) * frequency + t * sqrt(9.8 * frequency) * .42;
        // Short waves fade with distance, where they would only shimmer.
        let kept = 1. - smoothstep(3., 26., far * f32(i));
        slope += direction * (cos(phase) * frequency * height * kept);
        direction = vec2<f32>(direction.x * -.58 - direction.y * .81,
                              direction.x * .81 - direction.y * .58);
        frequency *= 1.73;
        height *= .47;
    }
    return slope;
}

// Bright lines where the waves focus sunlight on the bed.
fn caustics(p: vec2<f32>, t: f32) -> f32 {
    var q = p;
    var light = 1.;
    for (var i = 0; i < 3; i += 1) {
        q += .38 * vec2<f32>(sin(q.y * 2.3 + t * .9), cos(q.x * 2.1 - t * .8));
        let cell = abs(sin(q.x * 2.7 + f32(i)) + cos(q.y * 2.9 - f32(i) * 1.7));
        light *= .45 + cell * .55;
        q = q * 1.31 + 1.7;
    }
    return pow(clamp(1.25 - light, 0., 1.), 5.);
}

fn sky(ray: vec3<f32>) -> vec3<f32> {
    let up = clamp(ray.y, 0., 1.);
    return mix(frame.sky_horizon, frame.sky_top, pow(up, .55));
}

fn material(surface: Surface) -> vec4<f32> {
    let t = frame.time;
    let p = surface.position.xz;
    let depth = max(surface.color.r, 0.);
    let to_eye = frame.camera - surface.position;
    let far = max(length(to_eye), .01);
    let view = to_eye / far;
    let foam = surface.color.g;

    var slope = wave_slope(p, t, far * .16) * params.waves;
    slope += foam * .22 * vec2<f32>(noise(p * 9. + t * 3.) - .5, noise(p.yx * 9. - t * 3.4) - .5);
    let normal = normalize(vec3<f32>(-slope.x, 1., -slope.y));

    // Bend the view towards the bed. The shift fades at the shore, so that dry
    // ground beside the water does not bleed into it.
    let submerged = smoothstep(0., .22, depth);
    let bend = slope * params.refraction * submerged * min(depth + .15, 1.) * frame.height / far;
    let seen = surface.pixel + vec2<f32>(bend.x, bend.y * .7);
    let cosine = sqrt(1. - (1. - view.y * view.y) / 1.77);
    let path = depth / cosine;
    let bed_point = p - view.xz / max(view.y, .12) * min(depth, .6) * .75;
    let sun = frame.sunlight * max(frame.sun_direction.y, 0.);
    var below = scene_color(seen);
    below *= 1. + caustics(bed_point * 1.6 + slope * 2., t) * params.caustics
        * submerged * exp(-depth * .8) * sun;
    let kept = exp(-params.absorption * path);
    let lit = frame.ambient + sun;
    below = below * kept + params.scatter * lit * (1. - exp(-path * params.murk));

    // The mirrored image is flat, so ripples stretch it mostly up and down.
    let ripple = slope * vec2<f32>(.16, .42) * frame.height * min(1., 5. / far);
    let mirror = scene_reflection(surface.pixel + vec2<f32>(ripple.x, ripple.y - abs(ripple.y) * .4));
    let ray = reflect(-view, normal);
    let above = mix(sky(vec3<f32>(ray.x, abs(ray.y), ray.z)), mirror.rgb, mirror.a);
    let facing = clamp(dot(normal, view), 0., 1.);
    let fresnel = .02 + .98 * pow(1. - facing, 5.);
    var color = mix(below, above, fresnel);

    let half_way = normalize(view + frame.sun_direction);
    let glint = pow(max(dot(normal, half_way), 0.), 900.) * 6.;
    color += frame.sunlight * glint * (1. - foam) * params.glint;

    // Broken white water under the falls and a thin wet line at the shore.
    let bubbles = noise(p * 13. + vec2<f32>(t * 1.1, -t * 1.7))
        * noise(p * 31. - vec2<f32>(t * 2.3, t * 1.3));
    let white = smoothstep(.22, .55, foam * (.35 + bubbles * 1.8));
    color = mix(color, vec3<f32>(.78, .86, .88) * lit * .8, white * .85);
    let edge = smoothstep(.0, .035, depth);
    color = mix(scene_color(surface.pixel) * .72, color, edge);
    return vec4<f32>(with_fog(color, surface.position), 1.);
}
