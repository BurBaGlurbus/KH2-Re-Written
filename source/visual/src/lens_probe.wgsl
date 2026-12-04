// The depth under the sun's test block, written out at the block's size so it
// can be copied (a depth texture copies only whole). See lens_probe.rs.

#ifdef FLOAT_DEPTH
// OpenGL: the depth bound as a float texture (GLSL cannot load a depth one).
#ifdef MULTISAMPLED
@group(0) @binding(0) var depth: texture_multisampled_2d<f32>;
#else
@group(0) @binding(0) var depth: texture_2d<f32>;
#endif
#else
#ifdef MULTISAMPLED
@group(0) @binding(0) var depth: texture_depth_multisampled_2d;
#else
@group(0) @binding(0) var depth: texture_depth_2d;
#endif
#endif
@group(0) @binding(1) var<uniform> origin: vec4<u32>;

@fragment
fn fragment(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let texel = vec2<i32>(at.xy) + vec2<i32>(origin.xy);
#ifdef FLOAT_DEPTH
    return vec4<f32>(textureLoad(depth, texel, 0).r, 0.0, 0.0, 1.0);
#else
    return vec4<f32>(textureLoad(depth, texel, 0), 0.0, 0.0, 1.0);
#endif
}
