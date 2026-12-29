fn material(surface: Surface) -> vec4<f32> {
    let toward_camera = normalize(frame.camera - surface.position);
    let rim = pow(1. - clamp(dot(toward_camera, surface.normal), 0., 1.), 3.);
    let sun = frame.sunlight * max(0., dot(surface.normal, frame.sun_direction));
    let light = frame.ambient + sun + local_lighting(surface);
    let bands = .5 + .5 * cos(42. * surface.uv.y - frame.time * 3.);
    let glow = pow(bands, 8.) * params.pulse * 2.5 + rim * .4;
    let color = params.color * (light * .46 + glow);
    return vec4<f32>(with_fog(color, surface.position), 1.);
}
