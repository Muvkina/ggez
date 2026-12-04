// One draw's uniforms (`MeshUniforms3d` in internal_canvas3d.rs).
struct DrawUniforms {
    color: vec4<f32>,
    model_transform: mat4x4<f32>,
    camera_transform: mat4x4<f32>,
    // From the draw's AlphaMode: fragments with a lower alpha are discarded (0 keeps all).
    alpha_cutoff: f32,
}

// Every plain draw of the canvas; each draw is drawn as instance `index..index + 1`, so
// `instance_index` selects its entry.
@group(0) @binding(0)
var<storage, read> draws: array<DrawUniforms>;

@group(1) @binding(0)
var t: texture_2d<f32>;

@group(1) @binding(1)
var s: sampler;


struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) tex_coords: vec2<f32>,
    @location(2) color: vec4<f32>,
}


struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) tex_coord: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) vertex_color: vec4<f32>,
    // The draw's alpha cutoff, passed on so the fragment stage doesn't need the draw's index.
    @location(3) @interpolate(flat) alpha_cutoff: f32,
}

fn srgb_to_linear(color: vec4<f32>) -> vec4<f32> {
    let low = color.rgb / vec3<f32>(12.92);
    let high = pow((color.rgb + vec3<f32>(0.055)) / vec3<f32>(1.055), vec3<f32>(2.4));
    return vec4<f32>(select(high, low, color.rgb <= vec3<f32>(0.04045)), color.a);
}

@vertex
fn vs_main(
    @builtin(instance_index) draw_index: u32,
    model: VertexInput,
) -> VertexOutput {
    let uniforms = draws[draw_index];
    var out: VertexOutput;
    out.tex_coord = model.tex_coords;
    out.clip_position = uniforms.camera_transform * uniforms.model_transform * vec4<f32>(model.position, 1.0);
    out.color = srgb_to_linear(uniforms.color);
    out.vertex_color = model.color;
    out.alpha_cutoff = uniforms.alpha_cutoff;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let color = in.color * in.vertex_color * textureSample(t, s, in.tex_coord);
    if color.a < in.alpha_cutoff {
        discard;
    }
    return color;
}
