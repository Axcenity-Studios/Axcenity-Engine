// A terrain of the dump: up to eight layers mixed by their painted
// weights, as the engine mixes them (each layer's colour, normal and mask
// maps tiled over the world's X and Z by the layer's tile size). The
// engine's anti-tiling and height blend are left out, as in the Unity and
// Unreal ports.
shader_type spatial;
render_mode blend_mix, depth_draw_opaque, cull_back, diffuse_burley, specular_schlick_ggx;

uniform int layer_count = 1;
// Colour maps hold sRGB; the shader turns them linear itself (to_linear),
// so the result does not hang on how a sampler array takes source_color.
uniform sampler2D layer_color[8] : filter_linear_mipmap_anisotropic, repeat_enable;
// (Sampler arrays take no hint_normal: the maps are read as they are kept.)
uniform sampler2D layer_normal[8] : filter_linear_mipmap_anisotropic, repeat_enable;
// Red metalness, green occlusion, blue height, alpha smoothness.
uniform sampler2D layer_mask[8] : filter_linear_mipmap_anisotropic, repeat_enable;
uniform float layer_tile[8];
uniform float layer_normal_strength[8];
uniform vec3 layer_tint[8];
// Weights a height sample: layers 1 to 4, then 5 to 8.
uniform sampler2D weights_a : filter_linear, repeat_disable;
uniform sampler2D weights_b : filter_linear, repeat_disable;
// The terrain's least corner in X and Z, its size, and its samples a side.
uniform vec2 corner;
uniform vec2 size;
uniform float samples = 1025.0;

varying vec3 world;

vec3 to_linear(vec3 c) {
	return mix(c / 12.92, pow((c + 0.055) / 1.055, vec3(2.4)), step(vec3(0.04045), c));
}

void vertex() {
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
	// Texel centres are on the height samples.
	vec2 at = (world.xz - corner) / size * (samples - 1.0) / samples + 0.5 / samples;
	vec4 wa = texture(weights_a, at);
	vec4 wb = texture(weights_b, at);
	float weights[8] = float[8](wa.r, wa.g, wa.b, wa.a, wb.r, wb.g, wb.b, wb.a);
	vec3 albedo = vec3(0.0);
	vec3 n = vec3(0.0);
	float ao = 0.0;
	float smoothness = 0.0;
	float total = 0.0;
	for (int i = 0; i < 8; i++) {
		float w = i < layer_count ? weights[i] : 0.0;
		if (w <= 0.001) {
			continue;
		}
		vec2 uv = world.xz / layer_tile[i];
		albedo += w * to_linear(texture(layer_color[i], uv).rgb) * layer_tint[i];
		// Normal maps are kept as red and green (BC5): blue is rebuilt.
		vec3 ln;
		ln.xy = texture(layer_normal[i], uv).rg * 2.0 - 1.0;
		ln.z = sqrt(max(0.0, 1.0 - dot(ln.xy, ln.xy)));
		ln.xy *= layer_normal_strength[i];
		n += w * ln;
		vec4 mask = texture(layer_mask[i], uv);
		ao += w * mask.g;
		smoothness += w * mask.a;
		total += w;
	}
	total = max(total, 1e-4);
	ALBEDO = albedo / total;
	AO = ao / total;
	ROUGHNESS = 1.0 - smoothness / total;
	METALLIC = 0.0;
	// The layers' tangent space over the terrain: U along +X and the
	// image's up (green) along -Z, around the surface's own normal.
	vec3 up = normalize((INV_VIEW_MATRIX * vec4(NORMAL, 0.0)).xyz);
	vec3 t = normalize(vec3(1.0, 0.0, 0.0) - up * up.x);
	vec3 b = cross(up, t);
	n = normalize(vec3(n.xy, max(n.z, 1e-3)));
	vec3 bent = normalize(t * n.x + b * n.y + up * n.z);
	NORMAL = normalize((VIEW_MATRIX * vec4(bent, 0.0)).xyz);
}
