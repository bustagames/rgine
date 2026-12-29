struct Scene {
    camera: mat4x4<f32>,
    eye: vec4<f32>,
    ambient: vec4<f32>,
    sunlight: vec4<f32>,
    direction: vec4<f32>,
    skyTop: vec4<f32>,
    skyHorizon: vec4<f32>,
    fog: vec4<f32>,
    surface: vec4<f32>,
};
@group(0) @binding(0) var<uniform> scene: Scene;
@group(0) @binding(1) var albedo_texture: texture_2d<f32>;
@group(0) @binding(2) var albedo_sampler: sampler;

struct LocalLight {
    position_range: vec4<f32>,
    radiance: vec4<f32>,
    direction: vec4<f32>,
    cone: vec4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
};
struct LocalLights {
    count: vec4<f32>,
    lights: array<LocalLight, 8>,
    cameras: array<mat4x4<f32>, 18>,
};
@group(2) @binding(0) var<uniform> local: LocalLights;
@group(2) @binding(1) var local_depth: texture_2d<f32>;

struct MeshSurface {
    base_rough: vec4<f32>,
    emission_metal: vec4<f32>,
    maps: vec4<f32>,
    extras: vec4<f32>,
};
struct LightProbe {
    position_range: vec4<f32>,
    upper: vec4<f32>,
    lower: vec4<f32>,
    normal: vec4<f32>,
    albedo: vec4<f32>,
};
struct ReflectionProbe {
    position_range: vec4<f32>,
    params: vec4<f32>,
};
struct Production {
    counts: vec4<f32>,
    surfaces: array<MeshSurface, 32>,
    probes: array<LightProbe, 8>,
    reflections: array<ReflectionProbe, 4>,
};
@group(3) @binding(0) var<uniform> production: Production;
@group(3) @binding(1) var color_maps: texture_2d_array<f32>;
@group(3) @binding(2) var data_maps: texture_2d_array<f32>;
@group(3) @binding(3) var map_sampler: sampler;

struct Output {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec3<f32>,
    @location(1) world: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) @interpolate(flat) material: vec4<u32>,
    @location(4) normal: vec3<f32>,
    @location(5) tangent: vec4<f32>,
};

// `tilt` is the vector part of a unit quaternion whose scalar part is not negative.
// It turns the mesh before the yaw, which comes as sine and cosine.
fn turned(v: vec3<f32>, yaw: vec2<f32>, tilt: vec3<f32>) -> vec3<f32> {
    let w = sqrt(max(0., 1. - dot(tilt, tilt)));
    let p = v + 2. * cross(tilt, cross(tilt, v) + w * v);
    return vec3<f32>(p.x*yaw.y-p.z*yaw.x, p.y, p.x*yaw.x+p.z*yaw.y);
}

fn vertex_core(p: vec3<f32>, color: vec3<f32>, uv: vec2<f32>, material: vec4<u32>,
               offset: vec3<f32>, yaw: vec2<f32>, tilt: vec3<f32>, normal: vec3<f32>,
               tangent: vec4<f32>) -> Output {
    var output: Output;
    output.world = turned(p, yaw, tilt) + offset;
    if (material.x & 3u) == 1u && scene.surface.x > 0. {
        let wave = dot(output.world.xz, vec2<f32>(1.31, .83)) - scene.fog.z * 1.87;
        let gust = .68 * sin(wave) + .32 * sin(wave * 2.3 + output.world.y * 3.7);
        output.world += vec3<f32>(.87, 0., .43) * gust * scene.surface.x;
    }
    output.position = scene.camera * vec4<f32>(output.world, 1.);
    output.color = color;
    output.uv = uv;
    output.material = material;
    output.normal = turned(normal, yaw, tilt);
    output.tangent = vec4<f32>(turned(tangent.xyz, yaw, tilt), tangent.w);
    return output;
}

@vertex
fn vertex(@location(0) p: vec3<f32>, @location(1) color: vec3<f32>, @location(4) uv: vec2<f32>,
          @location(5) material: vec4<u32>,
          @location(2) offset: vec3<f32>, @location(3) yaw: vec2<f32>,
          @location(8) tilt: vec3<f32>) -> Output {
    return vertex_core(p, color, uv, material, offset, yaw, tilt, vec3<f32>(0.), vec4<f32>(0.));
}

@vertex
fn vertex_smooth(@location(0) p: vec3<f32>, @location(1) color: vec3<f32>,
                 @location(4) uv: vec2<f32>, @location(5) material: vec4<u32>,
                 @location(2) offset: vec3<f32>, @location(3) yaw: vec2<f32>,
                 @location(8) tilt: vec3<f32>,
                 @location(6) normal: vec3<f32>, @location(7) tangent: vec4<f32>) -> Output {
    return vertex_core(p, color, uv, material, offset, yaw, tilt, normal, tangent);
}

// The vertex entry is shared so moving actors and wind stay aligned.
fn discard_caster_cutout(input: Output) {
    let alpha = textureSample(albedo_texture, albedo_sampler, input.uv).a;
    let kind = input.material.x & 3u;
    if kind == 2u || (kind == 1u && alpha < .42) { discard; }
}

@fragment
fn shadow_fragment(input: Output) {
    discard_caster_cutout(input);
}

@fragment
fn local_shadow_fragment(input: Output) -> @location(0) vec4<f32> {
    discard_caster_cutout(input);
    let depth = min(input.position.z, .99999994);
    let scaled = depth * 255.;
    let fine = fract(scaled) * 255.;
    return vec4<f32>(floor(scaled) / 255., floor(fine) / 255., fract(fine), 1.);
}

// The outlined parts of the image. Foliage keeps its cutouts.
@fragment
fn mask_fragment(input: Output) -> @location(0) f32 {
    let alpha = textureSample(albedo_texture, albedo_sampler, input.uv).a;
    if (input.material.x & 3u) == 1u && alpha < .42 { discard; }
    return 1.;
}

// GGX distribution, correlated Smith visibility and Schlick Fresnel.
// Sunlight is calibrated to the existing white diffuse response (irradiance / pi).
fn direct_pbr(base: vec3<f32>, n: vec3<f32>, v: vec3<f32>, l: vec3<f32>,
              direct: vec3<f32>, roughness: f32, metal: f32) -> vec3<f32> {
    let h = (l+v) * inverseSqrt(max(dot(l+v, l+v), 1.e-8));
    let nv = clamp(dot(n,v), .001, 1.);
    let nl = clamp(dot(n,l), 0., 1.);
    let nh = clamp(dot(n,h), 0., 1.);
    let vh = clamp(dot(v,h), 0., 1.);
    let alpha = max(.005, roughness * roughness);
    let a2 = alpha * alpha;
    let d = nh*nh*(a2 - 1.) + 1.;
    let distribution = a2 / (d*d);
    let gv = nl * sqrt(nv*nv*(1.-a2)+a2);
    let gl = nv * sqrt(nl*nl*(1.-a2)+a2);
    let visibility = .5 / max(gv+gl, 1.e-6);
    let f0 = mix(vec3<f32>(.04), base, metal);
    let f = f0 + (1.-f0) * pow(1.-vh, 5.);
    let diffuse = (1.-metal)*base;
    let specular = distribution * visibility * f;
    return direct * nl * ((1.-f)*diffuse + specular);
}

fn ambient_pbr(base: vec3<f32>, n: vec3<f32>, v: vec3<f32>, roughness: f32, metal: f32) -> vec3<f32> {
    let f0 = mix(vec3<f32>(.04), base, metal);
    let nv = clamp(dot(n,v), .001, 1.);
    let diffuse = (1.-metal)*base;
    let sky = mix(scene.skyHorizon.rgb, scene.skyTop.rgb, clamp(reflect(-v,n).y, 0., 1.));
    let env_f = f0 + (max(vec3<f32>(1.-roughness),f0)-f0) * pow(1.-nv,5.);
    return scene.ambient.rgb * ((1.-env_f)*diffuse + env_f*sky);
}

fn projected_shadow(light: LocalLight, world: vec3<f32>) -> f32 {
    if light.cone.w == 0. { return 1.; }
    let offset = (u32(light.cone.w) - 1u) * 6u;
    let from_light = world - light.position_range.xyz;
    let a = abs(from_light);
    var face = 0u;
    if light.cone.z == 0. {
        if a.x >= a.y && a.x >= a.z {
            face = select(1u, 0u, from_light.x >= 0.);
        } else if a.y >= a.z {
            face = select(3u, 2u, from_light.y >= 0.);
        } else {
            face = select(5u, 4u, from_light.z >= 0.);
        }
    }
    let tile = offset + face;
    let clip = local.cameras[tile] * vec4<f32>(world, 1.);
    if clip.w <= 0. { return 1.; }
    let p = clip.xyz / clip.w;
    if max(abs(p.x), abs(p.y)) > 1. || p.z <= 0. || p.z >= 1. { return 1.; }
    let size = i32(local.count.y);
    let origin = vec2<i32>(i32(tile % 3u), i32(tile / 3u)) * size;
    let pixel = vec2<i32>((p.xy * vec2<f32>(.5, -.5) + .5) * f32(size) - .5);
    var lit = 0.;
    for (var i = 0; i < 4; i += 1) {
        let tap = clamp(pixel + vec2<i32>(i % 2, i / 2), vec2<i32>(0), vec2<i32>(size - 1));
        let encoded = textureLoad(local_depth, origin + tap, 0).rgb;
        let depth = dot(encoded, vec3<f32>(1., 1. / 255., 1. / 65025.));
        lit += select(0., .25, p.z - .001 <= depth);
    }
    return lit;
}

fn local_radiance(light: LocalLight, delta: vec3<f32>, direction: vec3<f32>) -> vec3<f32> {
    let relative = length(delta) * light.position_range.w;
    var strength = max(0., 1. - relative * relative);
    strength *= strength;
    if light.cone.z == 1. {
        strength *= smoothstep(light.cone.y, light.cone.x, dot(-direction, light.direction.xyz));
    } else if light.cone.z == 2. {
        strength *= max(0., dot(-direction, light.direction.xyz));
    }
    return strength * light.radiance.rgb;
}

fn shade_local(world: vec3<f32>, base: vec3<f32>, normal: vec3<f32>, view: vec3<f32>,
               pbr: bool, roughness: f32, metal: f32) -> vec3<f32> {
    var sum = vec3<f32>(0.);
    for (var i = 0u; i < u32(local.count.x); i += 1u) {
        let light = local.lights[i];
        let shadow = projected_shadow(light, world);
        let count = select(1u, 4u, light.cone.z == 2.);
        for (var j = 0u; j < count; j += 1u) {
            let edge = select(vec3<f32>(0.),
                select(-light.right.xyz, light.right.xyz, j % 2u == 0u)
                + select(-light.up.xyz, light.up.xyz, j < 2u), count > 1u);
            let delta = light.position_range.xyz + edge - world;
            let l = delta / max(length(delta), 1.e-6);
            let radiance = local_radiance(light, delta, l) * (shadow / f32(count));
            if pbr {
                sum += direct_pbr(base, normal, view, l, radiance, roughness, metal);
            } else {
                sum += base * radiance * max(dot(normal, l), 0.);
            }
        }
    }
    return sum;
}

fn probe_weight(delta: vec3<f32>, inverse_radius: f32) -> f32 {
    let influence = max(0., 1. - length(delta) * inverse_radius);
    return influence * influence;
}

fn irradiance(world: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    var lighting = vec3<f32>(0.);
    var weights = 0.;
    for (var i = 0u; i < u32(production.counts.x); i += 1u) {
        let probe = production.probes[i];
        let delta = world - probe.position_range.xyz;
        let weight = probe_weight(delta, probe.position_range.w);
        if weight <= 0. { continue; }
        var light = mix(probe.lower.xyz, probe.upper.xyz, normal.y * .5 + .5);
        if production.counts.z > 0. && probe.normal.w > 0. {
            let point = probe.position_range.xyz;
            let n = probe.normal.xyz;
            var bounced = scene.sunlight.rgb * max(0., dot(n, scene.direction.xyz));
            for (var j = 0u; j < u32(local.count.x); j += 1u) {
                let lamp = local.lights[j];
                let toward = lamp.position_range.xyz - point;
                let direction = toward / max(1.e-6, length(toward));
                let incoming = local_radiance(lamp, toward, direction);
                bounced += incoming * max(0., dot(n, direction)) * projected_shadow(lamp, point);
            }
            let forward = delta / max(1.e-6, length(delta));
            light += bounced * probe.albedo.rgb * max(0., dot(n, forward))
                * max(0., dot(normal, -forward)) * .3183099;
        }
        lighting += weight * light;
        weights += weight;
    }
    return lighting / max(1., weights);
}

fn reflection_probes(world: vec3<f32>, direction: vec3<f32>, roughness: f32) -> vec3<f32> {
    let uv = vec2<f32>(atan2(direction.z, direction.x) * .15915494 + .5,
        acos(clamp(direction.y, -1., 1.)) * .3183099);
    let dimensions = textureDimensions(color_maps);
    let mip = roughness * floor(log2(f32(max(dimensions.x, dimensions.y))));
    var light = vec3<f32>(0.);
    var weights = 0.;
    for (var i = 0u; i < u32(production.counts.y); i += 1u) {
        let probe = production.reflections[i];
        let weight = probe_weight(world - probe.position_range.xyz, probe.position_range.w);
        if weight <= 0. { continue; }
        light += textureSampleLevel(color_maps, map_sampler, uv, i32(probe.params.y), mip).rgb
            * (probe.params.x * weight);
        weights += weight;
    }
    return light / max(1., weights);
}

// The way from a point to the camera. An orthographic camera has w at 0 and sees
// every point along the same direction, which is the depth axis of its matrix.
fn to_eye(world: vec3<f32>) -> vec3<f32> {
    let way = scene.eye.xyz - world;
    if scene.eye.w != 0. { return way; }
    let back = -normalize(vec3<f32>(scene.camera[0].z, scene.camera[1].z, scene.camera[2].z));
    return back * dot(back, way);
}

fn shade(input: Output) -> vec3<f32> {
    let direct = scene.sunlight.rgb * sunlight_at(input.world);
    let texel = textureSample(albedo_texture, albedo_sampler, input.uv);
    let kind = input.material.x & 3u;
    let slot = input.material.x >> 2u;
    let albedo = select(texel.rgb, vec3<f32>(1.), kind == 3u);
    let base = input.color * albedo;
    let way = to_eye(input.world);
    let distance = length(way);
    let view = way / max(distance, 1.e-6);
    let dx = dpdx(input.world);
    let dy = dpdy(input.world);
    let duv = dpdx(input.uv);
    let dvv = dpdy(input.uv);
    let n = cross(dx, dy);
    let facing = select(-1., 1., dot(n,view) > 0.);
    let face = facing * n * inverseSqrt(max(dot(n,n), 1.e-30));
    let smooth_normal = input.normal * inverseSqrt(max(dot(input.normal, input.normal), 1.e-30));
    let shading_normal = select(face, smooth_normal * select(-1., 1., dot(smooth_normal, view) >= 0.),
                                dot(input.normal, input.normal) > .25);
    let lum = dot(albedo, vec3<f32>(.2126, .7152, .0722));
    let grad = dpdx(lum)*cross(dy,shading_normal) + dpdy(lum)*cross(shading_normal,dx);
    if scene.surface.z < 0. && input.world.y < scene.surface.y { discard; }
    if kind == 1u && texel.a < .42 { discard; }

    let fog = smoothstep(scene.fog.x, scene.fog.y, distance);
    let diffuse = max(0., dot(shading_normal, scene.direction.xyz));
    var color = base * (scene.ambient.rgb + direct * (diffuse + select(0., .22, kind == 1u)));
    if slot > 0u {
        let material = production.surfaces[slot - 1u];
        let base_color = textureSampleGrad(color_maps, map_sampler, input.uv, i32(material.maps.x), duv, dvv).rgb
            * material.base_rough.rgb * input.color;
        let orm = textureSampleGrad(data_maps, map_sampler, input.uv, i32(material.maps.z), duv, dvv);
        let rough = clamp(orm.g * material.base_rough.w, .02, 1.);
        let metal = clamp(orm.b * material.emission_metal.w, 0., 1.);
        let occlusion = textureSampleGrad(data_maps, map_sampler, input.uv, i32(material.maps.w), duv, dvv).r;
        let sampled = textureSampleGrad(data_maps, map_sampler, input.uv, i32(material.maps.y), duv, dvv).xyz * 2. - 1.;
        var normal = shading_normal;
        if material.maps.y > 0. {
            var tangent = input.tangent.xyz - normal * dot(normal, input.tangent.xyz);
            var handedness = sign(input.tangent.w) * select(-1., 1., dot(normal, input.normal) >= 0.);
            let determinant = duv.x * dvv.y - duv.y * dvv.x;
            if dot(tangent, tangent) <= .000001 && abs(determinant) > .00000001 {
                let along_u = (dx * dvv.y - dy * duv.y) / determinant;
                let along_v = (dy * duv.x - dx * dvv.x) / determinant;
                tangent = along_u - normal * dot(normal, along_u);
                handedness = sign(dot(cross(normal, tangent), along_v));
            }
            if dot(tangent, tangent) > .000001 {
                tangent = normalize(tangent);
                let bitangent = cross(normal, tangent) * handedness;
                normal = normalize(tangent * sampled.x * material.extras.z
                    + bitangent * sampled.y * material.extras.z + normal * max(.001, sampled.z));
            }
        }
        let diffuse_base = base_color * (1. - metal);
        let baked = textureSampleGrad(data_maps, map_sampler, input.uv, i32(material.extras.y), duv, dvv).rgb;
        let bake_strength = select(0., material.extras.w, material.extras.y > 0.);
        let environment = reflection_probes(input.world, reflect(-view, normal), rough);
        let fresnel = mix(vec3<f32>(.04), base_color, metal);
        let direct_sun = direct_pbr(base_color, normal, view, scene.direction.xyz, direct, rough, metal);
        let ambient = ambient_pbr(base_color, normal, view, rough, metal);
        color = (direct_sun + ambient * occlusion) * (1. - min(1., bake_strength))
            + shade_local(input.world, base_color, normal, view, true, rough, metal)
            + (diffuse_base * (baked * bake_strength + irradiance(input.world, normal))
                + environment * fresnel) * occlusion
            + textureSampleGrad(color_maps, map_sampler, input.uv, i32(material.extras.x), duv, dvv).rgb * material.emission_metal.rgb;
    } else if input.material.y > 0u {
        let factors = vec3<f32>(input.material.yzw) / 255.;
        let relief = factors.z * factors.z;
        let normal = normalize(shading_normal - grad * (facing*relief / max(length(n), 1.e-15)));
        let bounded = clamp(base, vec3<f32>(0.), vec3<f32>(1.));
        color = direct_pbr(bounded, normal, view, scene.direction.xyz, direct, factors.x, factors.y)
            + ambient_pbr(bounded, normal, view, factors.x, factors.y)
            + shade_local(input.world, bounded, normal, view, true, factors.x, factors.y)
            + bounded * (1. - factors.y) * irradiance(input.world, normal);
    } else if kind != 2u {
        color += shade_local(input.world, base, shading_normal, view, false, 0., 0.)
            + base * irradiance(input.world, shading_normal);
    }
    if kind == 2u {
        // The mesh V coordinate represents travel time along the falling sheet.
        let flow = input.uv.y - scene.fog.z * 1.24;
        let u = input.uv.x;
        let rivulet = sin(u * 82. + sin(flow * 11. + u * 13.) * 1.8);
        let bubbles = sin(flow * 31. + sin(u * 46.) * 3.) * sin(u * 113. - flow * 7.);
        let foam = smoothstep(.76, 1., input.uv.y) + .16 * bubbles + .18 * rivulet;
        color = mix(input.color, vec3<f32>(.96, 1., 1.), clamp(.27 + foam, 0., 1.));
    }
    return mix(color, scene.skyHorizon.rgb, fog);
}

@fragment
fn fragment(input: Output) -> @location(0) vec4<f32> {
    return vec4<f32>(shade(input), 1.);
}

@fragment
fn encode_srgb(input: Output) -> @location(0) vec4<f32> {
    let c = shade(input);
    let display = select(12.92 * c, 1.055 * pow(c, vec3<f32>(1. / 2.4)) - 0.055,
                         c > vec3<f32>(0.0031308));
    return vec4<f32>(display, 1.);
}
