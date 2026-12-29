struct ParticleFrame {
    // Viewport width and height, tick and ticks per second.
    clock: vec4<u32>,
    // Scale and offset of the 2D layer in the viewport.
    fit: vec4<f32>,
};
@group(2) @binding(0) var<uniform> particle_frame: ParticleFrame;

struct ParticleOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) clip_xy: vec2<f32>,
    @location(3) @interpolate(flat) lit: f32,
};

@vertex fn particle_vertex(
    @builtin(vertex_index) index: u32,
    @location(0) origin_velocity: vec4<f32>,
    @location(1) acceleration_size: vec4<f32>,
    @location(2) life: vec2<u32>,
    @location(3) uv_rect: vec4<f32>,
    @location(4) start_color: vec4<f32>,
    @location(5) end_color: vec4<f32>,
    @location(6) spin_lit: vec2<f32>,
) -> ParticleOutput {
    let corners = array<vec2<f32>, 6>(
        vec2<f32>(0., 0.), vec2<f32>(1., 0.), vec2<f32>(0., 1.),
        vec2<f32>(0., 1.), vec2<f32>(1., 0.), vec2<f32>(1., 1.));
    let age = f32(particle_frame.clock.z - life.x);
    let seconds = age / f32(particle_frame.clock.w);
    let amount = clamp(age / f32(life.y), 0., 1.);
    let size = mix(acceleration_size.z, acceleration_size.w, amount);
    let offset = (corners[index] - .5) * size;
    let degrees = spin_lit.x * seconds;
    let angle = radians(degrees - trunc(degrees / 360.) * 360.);
    let s = sin(angle);
    let c = cos(angle);
    let rotated = vec2<f32>(offset.x * c - offset.y * s, offset.x * s + offset.y * c);
    let origin = origin_velocity.xy + origin_velocity.zw * seconds
        + .5 * acceleration_size.xy * seconds * seconds;
    let pixel = (origin + rotated + size * .5) * particle_frame.fit.x + particle_frame.fit.yz;
    let clip = pixel / vec2<f32>(particle_frame.clock.xy) * vec2<f32>(2., -2.) + vec2<f32>(-1., 1.);
    let tint = round(mix(start_color, end_color, amount) * 255.) / 255.;
    return ParticleOutput(vec4<f32>(clip, 0., 1.), uv_rect.xy + corners[index] * uv_rect.zw,
                          tint, clip, spin_lit.y);
}

@fragment fn particle_fragment(input: ParticleOutput) -> @location(0) vec4<f32> {
    let texel = textureSample(atlas, sampling, input.uv) * input.color;
    if input.lit == 0. { return texel; }
    return vec4<f32>(min(texel.rgb * sprite_irradiance(input.clip_xy), vec3<f32>(1.)), texel.a);
}

@fragment fn particle_encode_srgb(input: ParticleOutput) -> @location(0) vec4<f32> {
    let texel = textureSample(atlas, sampling, input.uv) * input.color;
    if input.lit == 0. { return display_color(texel); }
    return display_color(vec4<f32>(min(texel.rgb * sprite_irradiance(input.clip_xy), vec3<f32>(1.)), texel.a));
}
