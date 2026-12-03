// Bends the image in waves and tints it. Uniforms come from the Lua schema
// { { "tint", "Vec4" }, { "time", "F32" }, { "strength", "F32" } }, in the same order.

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
}

struct Effect {
    tint: vec4<f32>,
    time: f32,
    strength: f32,
}

@group(1) @binding(0)
var image: texture_2d<f32>;
@group(1) @binding(1)
var image_sampler: sampler;

@group(3) @binding(0)
var<uniform> effect: Effect;

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let wave = sin(in.uv.y * 20.0 + effect.time * 4.0) * effect.strength;
    return textureSample(image, image_sampler, in.uv + vec2<f32>(wave, 0.0)) * in.color * effect.tint;
}
