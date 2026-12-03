// Blends a second image (the pattern, passed in the shader params) over the drawn one.
// Uniforms: { { "amount", "F32" } }; then binding 1 is the pattern image and binding 2 its
// sampler, from new_shader_params' images and samplers.

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
}

struct Blend {
    amount: f32,
}

@group(1) @binding(0)
var image: texture_2d<f32>;
@group(1) @binding(1)
var image_sampler: sampler;

@group(3) @binding(0)
var<uniform> blend: Blend;
@group(3) @binding(1)
var pattern: texture_2d<f32>;
@group(3) @binding(2)
var pattern_sampler: sampler;

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let base = textureSample(image, image_sampler, in.uv) * in.color;
    let overlay = textureSample(pattern, pattern_sampler, in.uv * 4.0);
    // Only where the image is visible, so its outline stays.
    return vec4<f32>(mix(base.rgb, overlay.rgb * base.a, blend.amount), base.a);
}
