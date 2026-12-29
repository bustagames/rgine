fn material(surface: Surface) -> vec4<f32> {
    let sun = frame.sunlight * max(0., dot(surface.normal, frame.sun_direction));
    let light = frame.ambient + sun + local_lighting(surface);
    let band = step(.45, surface.uv.y) * (1. - step(.6, surface.uv.y));
    let color = params.color * (light * .45 + params.pulse * band * .8);
    return vec4<f32>(with_fog(color, surface.position), 1.);
}
