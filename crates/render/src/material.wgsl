// Games may sample inside a branch. The mip level may be wrong at its edge.
diagnostic(off, derivative_uniformity);

struct RgScene {
    camera: mat4x4<f32>, eye: vec4<f32>, ambient: vec4<f32>, sunlight: vec4<f32>,
    direction: vec4<f32>, sky_top: vec4<f32>, sky_horizon: vec4<f32>, fog: vec4<f32>,
    surface: vec4<f32>,
};
@group(0) @binding(0) var<uniform> rg_scene: RgScene;
struct RgParameters {
    values: array<vec4<f32>, 16>,
    pose: vec4<f32>,
    // The vector part of the rotation that comes before the yaw in `pose`.
    tilt: vec4<f32>,
};
@group(0) @binding(1) var<uniform> rg_params: RgParameters;
@group(0) @binding(2) var rg_atlas: texture_2d<f32>;
@group(0) @binding(3) var rg_atlas_sampler: sampler;
@group(1) @binding(0) var rg_behind: texture_2d<f32>;
@group(1) @binding(1) var rg_mirror: texture_2d<f32>;

struct RgLocalLight {
    position_range: vec4<f32>,
    radiance: vec4<f32>,
    direction: vec4<f32>,
    cone: vec4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
};
struct RgLights {
    count: vec4<f32>,
    lights: array<RgLocalLight, 8>,
};
@group(0) @binding(4) var<uniform> rg_lights: RgLights;

struct Surface {
    position: vec3<f32>, normal: vec3<f32>, color: vec3<f32>, uv: vec2<f32>, pixel: vec2<f32>,
};
struct Frame {
    time: f32, height: f32, camera: vec3<f32>, ambient: vec3<f32>, sunlight: vec3<f32>,
    sun_direction: vec3<f32>, sky_top: vec3<f32>, sky_horizon: vec3<f32>,
};
var<private> frame: Frame;

fn atlas_color(uv: vec2<f32>) -> vec4<f32> {
    return textureSample(rg_atlas, rg_atlas_sampler, uv);
}

// The way from a point to the camera. An orthographic camera has w at 0 and sees
// every point along the same direction, which is the depth axis of its matrix.
fn rg_to_eye(world: vec3<f32>) -> vec3<f32> {
    let way = rg_scene.eye.xyz - world;
    if rg_scene.eye.w != 0. { return way; }
    let back = -normalize(vec3<f32>(rg_scene.camera[0].z, rg_scene.camera[1].z, rg_scene.camera[2].z));
    return back * dot(back, way);
}

fn with_fog(color: vec3<f32>, position: vec3<f32>) -> vec3<f32> {
    let amount = smoothstep(rg_scene.fog.x, rg_scene.fog.y, length(rg_to_eye(position)));
    return mix(color, rg_scene.sky_horizon.rgb, amount);
}

fn local_light_count() -> u32 {
    return u32(rg_lights.count.x);
}

struct MaterialLightSample {
    direction: vec3<f32>,
    radiance: vec3<f32>,
};

fn local_light_samples(index: u32) -> u32 {
    if index >= local_light_count() { return 0u; }
    return select(1u, 4u, rg_lights.lights[index].cone.z == 2.);
}

// Each sample already includes its share of the emitter's intensity.
fn sample_local_light(index: u32, tap: u32, position: vec3<f32>) -> MaterialLightSample {
    let count = local_light_samples(index);
    if tap >= count { return MaterialLightSample(vec3<f32>(0.), vec3<f32>(0.)); }
    let lamp = rg_lights.lights[index];
    let offset = select(vec3<f32>(0.),
        select(-lamp.right.xyz, lamp.right.xyz, tap % 2u == 0u)
        + select(-lamp.up.xyz, lamp.up.xyz, tap < 2u), count == 4u);
    let delta = lamp.position_range.xyz + offset - position;
    let distance = length(delta);
    let toward = delta / max(distance, 1.e-6);
    let relative = distance * lamp.position_range.w;
    let falloff = max(0., 1. - relative * relative);
    var amount = falloff * falloff / f32(count);
    if lamp.cone.z == 1. {
        amount *= smoothstep(lamp.cone.y, lamp.cone.x, dot(-toward, lamp.direction.xyz));
    } else if count == 4u {
        amount *= max(0., dot(-toward, lamp.direction.xyz));
    }
    return MaterialLightSample(toward, lamp.radiance.rgb * amount);
}

// Unshadowed diffuse irradiance from one current point, spot or area light.
fn local_light(index: u32, position: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    let count = local_light_samples(index);
    var sum = vec3<f32>(0.);
    for (var i = 0u; i < count; i += 1u) {
        let light = sample_local_light(index, i, position);
        sum += light.radiance * max(0., dot(normal, light.direction));
    }
    return sum;
}

fn local_lighting(surface: Surface) -> vec3<f32> {
    var irradiance = vec3<f32>(0.);
    for (var i = 0u; i < local_light_count(); i += 1u) {
        irradiance += local_light(i, surface.position, surface.normal);
    }
    return irradiance;
}

// The images hold sRGB values where the attachment does not decode them.
fn rg_linear(c: vec3<f32>) -> vec3<f32> {
    if rg_scene.fog.w < .5 { return c; }
    return select(c / 12.92, pow((c + .055) / 1.055, vec3<f32>(2.4)), c > vec3<f32>(.04045));
}

fn scene_color(pixel: vec2<f32>) -> vec3<f32> {
    let last = vec2<i32>(textureDimensions(rg_behind)) - 1;
    let c = textureLoad(rg_behind, clamp(vec2<i32>(floor(pixel)), vec2<i32>(0), last), 0).rgb;
    return rg_linear(c);
}

// Alpha is zero where the mirrored camera saw only sky, or without a plane.
fn scene_reflection(pixel: vec2<f32>) -> vec4<f32> {
    let size = vec2<f32>(textureDimensions(rg_mirror));
    let uv = pixel / vec2<f32>(textureDimensions(rg_behind));
    let inset = .5 / size;
    let c = textureSampleLevel(rg_mirror, rg_atlas_sampler, clamp(uv, inset, 1. - inset), 0.);
    if rg_scene.surface.z <= 0. || c.a <= 0. { return vec4<f32>(0.); }
    return vec4<f32>(rg_linear(c.rgb / c.a), c.a);
}

struct RgOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) uv: vec2<f32>,
};

@vertex fn rg_vertex(@location(0) authored: vec3<f32>, @location(1) color: vec3<f32>,
                     @location(2) uv: vec2<f32>) -> RgOut {
    var o: RgOut;
    let pose = rg_params.pose;
    let tilt = rg_params.tilt.xyz;
    let w = sqrt(max(0., 1. - dot(tilt, tilt)));
    let p = authored + 2. * cross(tilt, cross(tilt, authored) + w * authored);
    let s = sin(pose.w);
    let c = cos(pose.w);
    o.world = vec3<f32>(p.x * c - p.z * s, p.y, p.x * s + p.z * c) + pose.xyz;
    o.clip = rg_scene.camera * vec4<f32>(o.world, 1.);
    o.color = color;
    o.uv = uv;
    return o;
}

fn rg_shade(input: RgOut) -> vec4<f32> {
    let flat_normal = cross(dpdx(input.world), dpdy(input.world));
    let size = length(flat_normal);
    let view = rg_to_eye(input.world);
    var normal = select(vec3<f32>(0., 1., 0.), flat_normal / max(size, 1e-30), size > 0.);
    if dot(normal, view) < 0. { normal = -normal; }
    frame = Frame(rg_scene.fog.z, rg_scene.surface.w, rg_scene.eye.xyz, rg_scene.ambient.rgb,
                  rg_scene.sunlight.rgb, rg_scene.direction.xyz, rg_scene.sky_top.rgb,
                  rg_scene.sky_horizon.rgb);
    rg_load_params();
    let c = material(Surface(input.world, normal, input.color, input.uv, input.clip.xy));
    // The image stays opaque whatever an opaque material returns.
    return vec4<f32>(max(c.rgb, vec3<f32>(0.)), select(clamp(c.a, 0., 1.), 1., rg_opaque));
}

@fragment fn rg_fragment(input: RgOut) -> @location(0) vec4<f32> {
    return rg_shade(input);
}
@fragment fn rg_encode_srgb(input: RgOut) -> @location(0) vec4<f32> {
    let c = rg_shade(input);
    return vec4<f32>(select(12.92*c.rgb, 1.055*pow(c.rgb,vec3<f32>(1./2.4))-.055,
                            c.rgb>vec3<f32>(.0031308)), c.a);
}
