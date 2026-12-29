@group(0) @binding(0) var world: texture_2d<f32>;
@group(0) @binding(1) var nearest: sampler;
struct Grade {
    effects: vec4<f32>,
    output: vec4<f32>,
};
@group(0) @binding(2) var<uniform> grade: Grade;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> VertexOutput {
    let positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    var output: VertexOutput;
    output.position = vec4<f32>(positions[index], 0.0, 1.0);
    output.uv = vec2<f32>((output.position.x + 1.0) * 0.5, (1.0 - output.position.y) * 0.5);
    return output;
}

@fragment
fn fragment(input: VertexOutput) -> @location(0) vec4<f32> {
    let pixel = textureSample(world, nearest, input.uv);
    let colour_transform = grade.output.y != grade.output.z;
    if grade.output.w == 0. && !colour_transform { return pixel; }
    if pixel.a <= 0. { return pixel; }
    var color = linear_pixel(pixel.rgb / pixel.a);
    if grade.output.w > 0. {
        if grade.effects.w > 0. {
            let step = 3. / vec2<f32>(textureDimensions(world));
            var bloom = vec3<f32>(0.);
            for (var i = 0u; i < 4u; i += 1u) {
                let offset = vec2<f32>(select(-step.x, step.x, i % 2u == 0u),
                    select(-step.y, step.y, i < 2u));
                let tap_color = textureSampleLevel(world, nearest, input.uv + offset, 0.);
                bloom += max(linear_pixel(tap_color.rgb) - vec3<f32>(1.), vec3<f32>(0.));
            }
            color += bloom * (grade.effects.w * .25);
        }
        color *= exp2(grade.effects.x);
        if grade.output.x == 1. {
            color = color / (color + vec3<f32>(1.));
        } else if grade.output.x == 2. {
            color = clamp((color * (2.51 * color + .03)) / (color * (2.43 * color + .59) + .14),
                vec3<f32>(0.), vec3<f32>(1.));
        }
        let gray = dot(color, vec3<f32>(.2126, .7152, .0722));
        color = max(vec3<f32>(0.), mix(vec3<f32>(gray), color, grade.effects.y));
        color *= 1. - grade.effects.z * smoothstep(.3, .72, length(input.uv - .5));
    }
    if grade.output.z > 0. {
        color = display_color(color);
    }
    return vec4<f32>(color * pixel.a, pixel.a);
}

// Repeats the image. `effects` holds the repetitions and the offset.
@fragment
fn pattern(input: VertexOutput) -> @location(0) vec4<f32> {
    let at = input.uv * grade.effects.xy + grade.effects.zw;
    let color = textureSample(world, nearest, at).rgb;
    return vec4<f32>(select(color, display_color(color), grade.output.z > 0.), 1.);
}

fn display_color(color: vec3<f32>) -> vec3<f32> {
    return select(color * 12.92, 1.055 * pow(color, vec3<f32>(1. / 2.4)) - .055,
        color > vec3<f32>(.0031308));
}

fn linear_pixel(value: vec3<f32>) -> vec3<f32> {
    let c = max(vec3<f32>(0.), value);
    if grade.output.y == 0. { return c; }
    return select(c / 12.92, pow((c + .055) / 1.055, vec3<f32>(2.4)),
        c > vec3<f32>(.04045));
}
