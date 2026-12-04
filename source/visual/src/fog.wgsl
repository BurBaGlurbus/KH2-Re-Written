#import bevy_pbr::{
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT,
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::view,
}

struct FogExt {
    param: vec4<f32>,
    colour: vec4<f32>,
    tint: vec4<f32>,
    stealth: vec4<f32>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> fog: FogExt;

fn to_gamma(c: vec3<f32>) -> vec3<f32> {
    return select(1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3<f32>(0.0031308));
}

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

@fragment
fn fragment(vertex_output: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
#ifdef FOG_STEALTH
    // A stealth group (area_fog.rs): the pipeline multiplies the frame by
    // this colour, taken to linear so the product matches the exe's gamma one.
    var stealth: FragmentOutput;
    stealth.color = vec4<f32>(to_linear(fog.stealth.rgb), 1.0);
    return stealth;
#else
    var pbr_input = pbr_input_from_standard_material(vertex_output, is_front);
    // Pixel shaders 039 / 026: `c = tex * vc` on the stored (gamma) texel,
    // vc = raw / 128 times the draw colour (cbShaderParam[1]: a character's
    // light, `tint`). Bevy multiplies the decoded (linear) texel, which turns
    // a vertex colour of 0.5 into about 0.73 of the stored value and 1.5
    // into about 1.2: baked shadows came out faint and lit faces flat. Take
    // the colour back out and multiply it in on the stored value.
    var scale = vec3<f32>(1.0);
    var decoded = pbr_input.material.base_color.rgb;
#ifdef VERTEX_COLORS
    let vc = vertex_output.color.rgb;
    decoded = select(decoded / max(vc, vec3<f32>(1e-5)), vec3<f32>(0.0), vc <= vec3<f32>(1e-5));
    scale = vc;
#endif
    if fog.tint.w > 0.5 {
        scale = scale * fog.tint.rgb;
    }
    pbr_input.material.base_color = vec4<f32>(
        to_linear(to_gamma(decoded) * scale),
        pbr_input.material.base_color.a,
    );
    pbr_input.material.base_color = alpha_discard(pbr_input.material, pbr_input.material.base_color);
    var out: FragmentOutput;
#ifdef FOG_UNLIT
    // An unlit material's pipeline (`FogExt::unlit`): the branch below
    // without its lit side.
    out.color = pbr_input.material.base_color;
#else
    if (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        out.color = apply_pbr_lighting(pbr_input);
    } else {
        out.color = pbr_input.material.base_color;
    }
#endif
    if fog.colour.w > 0.5 {
        let w = -(view.view_from_world * vec4<f32>(vertex_output.world_position.xyz, 1.0)).z;
        let f = clamp(fog.param.x * w + fog.param.y, fog.param.z, fog.param.w);
        let c = to_gamma(out.color.rgb) * f + fog.colour.rgb * (1.0 - f);
        out.color = vec4<f32>(to_linear(c), out.color.a);
    }
#ifdef PREMULTIPLY_ALPHA
    // Additive and subtractive draws: the exe's target is 8-bit UNORM, so its
    // blend takes Cs and As clamped to [0, 1] before it multiplies them, and a
    // vertex alpha over 0x80 (c / 128 > 1) counts as 1. Bevy premultiplies
    // the unclamped values.
    let coverage = clamp(out.color.a, 0.0, 1.0);
    out.color = main_pass_post_lighting_processing(pbr_input, vec4<f32>(out.color.rgb, 1.0));
    out.color = vec4<f32>(clamp(out.color.rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * coverage, out.color.a * coverage);
#else
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
#endif
#ifdef GLOW_STENCIL
    // An opaque triangle's glow class, the exe's stencil (glow.rs).
#ifdef VERTEX_UVS_B
    out.color.a = vertex_output.uv_b.x;
#else
    out.color.a = 0.0;
#endif
#endif
    return out;
#endif
}
