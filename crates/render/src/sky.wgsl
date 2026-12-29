@group(0) @binding(0) var<uniform> scene: array<vec4<f32>, 12>;

struct SkyPoint {
    @builtin(position) position: vec4<f32>,
    @location(0) ray: vec3<f32>,
};

@vertex fn vertex(@builtin(vertex_index) i: u32) -> SkyPoint {
    var points = array<vec2<f32>,3>(vec2<f32>(-1.,-1.),vec2<f32>(3.,-1.),vec2<f32>(-1.,3.));
    let p = points[i];
    let right = vec3<f32>(scene[0].x, scene[1].x, scene[2].x);
    let up = vec3<f32>(scene[0].y, scene[1].y, scene[2].y);
    let forward = vec3<f32>(scene[0].w, scene[1].w, scene[2].w);
    if dot(forward,forward) == 0. {
        // Parallel rays would all meet one colour of the sky. Draw it as a
        // perspective camera with the same direction would see it.
        let ahead = normalize(vec3<f32>(scene[0].z, scene[1].z, scene[2].z));
        let wide = right * p.x * length(up) / dot(right,right) + normalize(up) * p.y;
        return SkyPoint(vec4<f32>(p, .999, 1.), ahead + .6 * wide);
    }
    let ray = forward + right * p.x / dot(right,right) + up * p.y / dot(up,up);
    return SkyPoint(vec4<f32>(p, .999, 1.), ray);
}

fn sky(input: SkyPoint) -> vec3<f32> {
    return sky_radiance(normalize(input.ray), scene[8], scene[9],
                        scene[6].rgb, scene[7].xyz, scene[10].z);
}

@fragment fn fragment(input: SkyPoint) -> @location(0) vec4<f32> {
    return vec4<f32>(sky(input),1.);
}

@fragment fn encode_srgb(input: SkyPoint) -> @location(0) vec4<f32> {
    let c = sky(input);
    return vec4<f32>(select(12.92*c,1.055*pow(c,vec3<f32>(1./2.4))-0.055,c>vec3<f32>(0.0031308)),1.);
}
