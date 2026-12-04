// The field HUD canvas on the GPU. See hud_canvas.rs; the per-pixel math is
// gauge.rs's software canvas (`pixel`, `TileScratch::draw`).

struct Vertex {
    @location(0) position: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) colour: vec4<f32>,
    @location(3) depth: f32,
}

struct Output {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) colour: vec4<f32>,
    // The draw's z as a depth: written by masks, tested by sprites. Flat, so
    // a sprite and a mask of the same z compare equal.
    @location(2) @interpolate(flat) depth: f32,
}

@group(0) @binding(0) var sheet: texture_2d<f32>;
@group(0) @binding(1) var bilinear: sampler;

@vertex
fn vertex(in: Vertex) -> Output {
    var out: Output;
    out.clip = vec4<f32>(in.position, 0.5, 1.0);
    out.uv = in.uv;
    out.colour = in.colour;
    out.depth = in.depth;
    return out;
}

struct Sprite {
    @location(0) colour: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

// Texture x vertex colour, colour clamped at 1 and alpha to 0..1; a pixel
// with no alpha draws nothing. The blend state does the rest.
@fragment
fn sprite(in: Output) -> Sprite {
    let texel = textureSample(sheet, bilinear, in.uv);
    let a = clamp(texel.a * in.colour.a, 0.0, 1.0);
    if a <= 0.0 {
        discard;
    }
    var out: Sprite;
    out.colour = vec4<f32>(min(texel.rgb * in.colour.rgb, vec3<f32>(1.0)), a);
    out.depth = in.depth;
    return out;
}

// Depth only.
@fragment
fn mask(in: Output) -> @builtin(frag_depth) f32 {
    return in.depth;
}

// Premultiplied colour and coverage to straight alpha; `sheet` is the
// drawn canvas here.
@fragment
fn resolve(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let c = textureLoad(sheet, vec2<i32>(at.xy), 0);
    if c.a <= 0.0 {
        return vec4<f32>(0.0);
    }
    let rgb = min(c.rgb / c.a, vec3<f32>(1.0));
#ifdef SRGB_TARGET
    // The sRGB image itself (OpenGL has no plain view of it): decode, so
    // the target's encode stores the gamma values.
    return vec4<f32>(select(pow((rgb + 0.055) / 1.055, vec3<f32>(2.4)), rgb / 12.92, rgb <= vec3<f32>(0.04045)), min(c.a, 1.0));
#else
    return vec4<f32>(rgb, min(c.a, 1.0));
#endif
}
