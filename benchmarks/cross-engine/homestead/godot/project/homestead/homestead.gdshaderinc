// One material of the engine's dump (scene.json), drawn as the engine
// draws it. import.gd writes a small shader a combination of switches,
// each defining what it needs and then including this:
//
//   CUT_OUT       alpha cut-out (alpha scissor: shadows follow the cut-outs too)
//   BLENDED       see-through, blended
//   DOUBLE_SIDED  both faces drawn, backs lit like fronts
//   LEAVES        light through the leaves (backlight)
//   NORMAL_TEX    a normal map
//   MASK_TEX      the dump's mask map: red metalness, green occlusion,
//                 alpha smoothness (the material's own factors already in)
//   EMISSIVE      emission
//
// The variant's own file has the shader_type and render_mode lines (an
// include may not), cull_disabled for DOUBLE_SIDED.
//
// Colours come in linear (import.gd turns the dump's sRGB numbers over).

uniform vec4 albedo_color = vec4(1.0);
uniform sampler2D albedo_tex : source_color, hint_default_white, filter_linear_mipmap_anisotropic, repeat_enable;
uniform float alpha_cutoff = 0.5;
uniform float metalness = 0.0;
uniform float roughness = 1.0;
uniform vec2 uv_scale = vec2(1.0);
uniform vec2 uv_offset = vec2(0.0);
#ifdef NORMAL_TEX
uniform sampler2D normal_tex : hint_normal, filter_linear_mipmap_anisotropic, repeat_enable;
uniform float normal_scale = 1.0;
uniform bool normal_flip_green = false;
#endif
#ifdef MASK_TEX
uniform sampler2D mask_tex : hint_default_white, filter_linear_mipmap_anisotropic, repeat_enable;
#endif
#ifdef EMISSIVE
uniform vec3 emissive = vec3(0.0);
uniform sampler2D emissive_tex : source_color, hint_default_white, filter_linear_mipmap_anisotropic, repeat_enable;
#endif
#ifdef LEAVES
uniform float translucency = 0.0;
#endif

void vertex() {
	UV = UV * uv_scale + uv_offset;
}

void fragment() {
	vec4 base = albedo_color * texture(albedo_tex, UV);
	ALBEDO = base.rgb;
#ifdef CUT_OUT
	ALPHA = base.a;
	ALPHA_SCISSOR_THRESHOLD = alpha_cutoff;
#endif
#ifdef BLENDED
	ALPHA = base.a;
#endif
#ifdef MASK_TEX
	vec4 mask = texture(mask_tex, UV);
	METALLIC = mask.r;
	AO = mask.g;
	ROUGHNESS = 1.0 - mask.a;
#else
	METALLIC = metalness;
	ROUGHNESS = roughness;
#endif
#ifdef NORMAL_TEX
	vec3 n = texture(normal_tex, UV).rgb;
	if (normal_flip_green) {
		n.g = 1.0 - n.g;
	}
	NORMAL_MAP = n;
	NORMAL_MAP_DEPTH = normal_scale;
#endif
#ifdef EMISSIVE
	EMISSION = emissive * texture(emissive_tex, UV).rgb;
#endif
#ifdef LEAVES
	BACKLIGHT = base.rgb * translucency;
#endif
}
