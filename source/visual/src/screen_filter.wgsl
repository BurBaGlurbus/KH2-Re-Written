// The exe's final copy (pixel shader 046): brightness exponent, then the
// colour-vision error shift, on the gamma-encoded picture. See
// screen_filter.rs.
#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput

struct Filter {
    inverse_gamma: f32,
    kind: u32,
    pad0: u32,
    pad1: u32,
    // Each column holds a row of the exe's matrix: `rgb * m` = m . rgb.
    simulation: mat3x3<f32>,
    error_shift: mat3x3<f32>,
}

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var bilinear: sampler;
@group(0) @binding(2) var<uniform> settings: Filter;

fn to_gamma(c: vec3<f32>) -> vec3<f32> {
    let lo = c * 12.92;
    let hi = 1.055 * pow(c, vec3(1.0 / 2.4)) - 0.055;
    return select(hi, lo, c <= vec3(0.0031308));
}

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    let lo = c / 12.92;
    let hi = pow((c + 0.055) / 1.055, vec3(2.4));
    return select(hi, lo, c <= vec3(0.04045));
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let c = textureSample(source, bilinear, in.uv);
    var rgb = c.rgb;
#ifdef SRGB_MAIN
    rgb = to_gamma(rgb);
#endif
    rgb = exp2(log2(max(rgb, vec3(0.0))) * settings.inverse_gamma);
    if (settings.kind != 0u) {
        let sim = rgb * settings.simulation;
        rgb = rgb + (rgb - sim) * settings.error_shift;
    }
#ifdef SRGB_MAIN
    rgb = to_linear(max(rgb, vec3(0.0)));
#endif
    return vec4(rgb, c.a);
}
