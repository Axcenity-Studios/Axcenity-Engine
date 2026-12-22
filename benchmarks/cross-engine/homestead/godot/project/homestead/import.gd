# Rebuilds Desert Homestead from the engine's dump, headless:
#
#   godot --headless --path <project> --script res://homestead/import.gd -- <dump folder>
#
# after prepare.py (the dump's `godot` folder), stage.py (the images and
# the instances in the project) and Godot's own import of the images. It
# writes, in res://homestead/: a material a dump material (materials/), a
# mesh a model and level of detail with a surface a piece (meshes/), the
# catalog the game spawns the instances from (data/catalog.json), the two
# terrains, the sun, the look and the scene (Homestead.scn).
#
# Godot is right-handed with Y up and the engine too, one unit a stud, so
# nothing is turned over (prepare.py turned the triangles' winding).
extends SceneTree

const ROOT := "res://homestead/"
## The look, by the stills' mean brightness against the engine's (the
## dump's sun is 3.25 in the engine's units).
const LOOK_SUN := 2.5
const LOOK_EXPOSURE := 0.5
## Godot's PhysicalSky set to a clear desert blue (the default Rayleigh
## colour and haze read as a flat blue-grey here), lit by the sun from the
## dump's direction (the first directional light).
const SKY_ENERGY := 1.35
const SKY_RAYLEIGH_COLOR := Color(0.17, 0.33, 0.95)
const SKY_MIE := 0.004
const SKY_TURBIDITY := 4.0

var dump := ""
var godot_dump := ""


func _init() -> void:
	var args := OS.get_cmdline_user_args()
	if args.is_empty():
		push_error("usage: godot --headless --path <project> --script res://homestead/import.gd -- <dump folder>")
		quit(1)
		return
	dump = args[0]
	godot_dump = dump.path_join("godot")
	for folder in ["materials", "meshes", "shaders", "terrain", "data"]:
		DirAccess.make_dir_recursive_absolute(ROOT + folder)
	var scene: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(dump.path_join("scene.json")))
	var materials := make_materials(scene)
	make_meshes(materials)
	var terrain := make_terrains()
	make_scene(scene, terrain)
	print("HOMESTEAD_IMPORT done")
	quit()


func srgb(values: Array, alpha := 1.0) -> Color:
	return Color(values[0], values[1], values[2], alpha).srgb_to_linear()


func texture(name: Variant) -> Texture2D:
	if name == null:
		return null
	var path := ROOT + "textures/%s.png" % name
	var loaded: Texture2D = load(path)
	if loaded == null:
		push_warning("no texture " + path)
	return loaded


## One shader a combination of the material's switches.
func variant(flags: PackedStringArray) -> Shader:
	var key := "_".join(flags) if not flags.is_empty() else "plain"
	var path := ROOT + "shaders/%s.gdshader" % key
	var cull := "cull_disabled" if flags.has("DOUBLE_SIDED") else "cull_back"
	var text := "// Written by import.gd: homestead.gdshaderinc with %s.\n" % key
	text += "shader_type spatial;\n"
	text += "render_mode blend_mix, depth_draw_opaque, %s, diffuse_burley, specular_schlick_ggx;\n" % cull
	for flag in flags:
		text += "#define %s\n" % flag
	text += "#include \"res://homestead/homestead.gdshaderinc\"\n"
	if not FileAccess.file_exists(path) or FileAccess.get_file_as_string(path) != text:
		var file := FileAccess.open(path, FileAccess.WRITE)
		file.store_string(text)
		file.close()
	return load(path)


func make_materials(scene: Dictionary) -> Array[Material]:
	var materials: Array[Material] = []
	var used := {}
	for i in scene["materials"].size():
		var def: Dictionary = scene["materials"][i]
		var flags := PackedStringArray()
		if def["alpha_cutoff"] > 0.0:
			flags.append("CUT_OUT")
		elif def["opacity"] < 1.0:
			flags.append("BLENDED")
		if def["double_sided"]:
			flags.append("DOUBLE_SIDED")
		if def["translucency"] > 0.0:
			flags.append("LEAVES")
		if def["normal_texture"] != null:
			flags.append("NORMAL_TEX")
		if def["mask_texture"] != null:
			flags.append("MASK_TEX")
		var emissive: Array = def["emissive"]
		if emissive[0] + emissive[1] + emissive[2] > 0.0:
			flags.append("EMISSIVE")
		used["_".join(flags)] = true
		var material := ShaderMaterial.new()
		material.shader = variant(flags)
		material.set_shader_parameter("albedo_color", srgb(def["base_color"], def["opacity"]))
		var base := texture(def["base_color_texture"])
		if base:
			material.set_shader_parameter("albedo_tex", base)
		material.set_shader_parameter("alpha_cutoff", def["alpha_cutoff"])
		material.set_shader_parameter("metalness", def["metalness"])
		material.set_shader_parameter("roughness", def["roughness"])
		material.set_shader_parameter("uv_scale", Vector2(def["uv_scale"][0], def["uv_scale"][1]))
		material.set_shader_parameter("uv_offset", Vector2(def["uv_offset"][0], def["uv_offset"][1]))
		if flags.has("NORMAL_TEX"):
			material.set_shader_parameter("normal_tex", texture(def["normal_texture"]))
			material.set_shader_parameter("normal_scale", def["normal_scale"])
			material.set_shader_parameter("normal_flip_green", def["normal_flip_green"])
		if flags.has("MASK_TEX"):
			material.set_shader_parameter("mask_tex", texture(def["mask_texture"]))
		if flags.has("EMISSIVE"):
			var glow: Color = srgb(emissive)
			material.set_shader_parameter("emissive", Vector3(glow.r, glow.g, glow.b))
			var glow_map := texture(def["emissive_texture"])
			if glow_map:
				material.set_shader_parameter("emissive_tex", glow_map)
		if flags.has("LEAVES"):
			material.set_shader_parameter("translucency", def["translucency"])
		var path := ROOT + "materials/m%03d.tres" % i
		ResourceSaver.save(material, path, ResourceSaver.FLAG_CHANGE_PATH)
		materials.append(material)
	print("HOMESTEAD_IMPORT %d materials, %d shader variants" % [materials.size(), used.size()])
	return materials


func make_meshes(materials: Array[Material]) -> void:
	var index: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(godot_dump.path_join("meshes.json")))
	var bytes := FileAccess.get_file_as_bytes(godot_dump.path_join("meshes.bin"))
	var models: Array = JSON.parse_string(FileAccess.get_file_as_string(godot_dump.path_join("models.json")))["models"]
	var cache := {}
	var catalog := []
	var surfaces := 0
	for model in models:
		var paths := []
		for level in int(model["levels"]):
			var mesh := ArrayMesh.new()
			for surface in model["surfaces"]:
				var key: String = surface["meshes"][level]
				var material: Material = materials[int(surface["material"])]
				var arrays: Array = cache.get(key, [])
				if arrays.is_empty():
					arrays = mesh_arrays(bytes, index[key], material)
					cache[key] = arrays
				mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays, [], {}, Mesh.ARRAY_FLAG_COMPRESS_ATTRIBUTES)
				mesh.surface_set_material(mesh.get_surface_count() - 1, material)
				surfaces += 1
			var path := ROOT + "meshes/%s_L%d.res" % [model["name"], level]
			ResourceSaver.save(mesh, path, ResourceSaver.FLAG_CHANGE_PATH | ResourceSaver.FLAG_COMPRESS)
			paths.append(path)
		catalog.append({"name": model["name"], "foliage": model["foliage"], "meshes": paths})
	var file := FileAccess.open(ROOT + "data/catalog.json", FileAccess.WRITE)
	file.store_string(JSON.stringify({"models": catalog}, " "))
	file.close()
	print("HOMESTEAD_IMPORT %d models, %d meshes (%d surfaces) from %d of the dump's" % [models.size(), catalog.reduce(func(n, m): return n + m["meshes"].size(), 0), surfaces, cache.size()])


## Godot's arrays for one of the dump's meshes (prepare.py's layout).
func mesh_arrays(bytes: PackedByteArray, entry: Dictionary, material: Material) -> Array:
	var n := int(entry["corners"])
	var at := int(entry["offset"])
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = bytes.slice(at, at + 12 * n).to_vector3_array()
	at += 12 * n
	arrays[Mesh.ARRAY_NORMAL] = bytes.slice(at, at + 12 * n).to_vector3_array()
	at += 12 * n
	if entry["uvs"]:
		arrays[Mesh.ARRAY_TEX_UV] = bytes.slice(at, at + 8 * n).to_vector2_array()
		at += 8 * n
	if entry["tangents"]:
		arrays[Mesh.ARRAY_TANGENT] = bytes.slice(at, at + 16 * n).to_float32_array()
		at += 16 * n
	arrays[Mesh.ARRAY_INDEX] = bytes.slice(at, at + 4 * int(entry["indices"])).to_int32_array()
	var normal_mapped: bool = material is ShaderMaterial and material.get_shader_parameter("normal_tex") != null
	if not entry["tangents"] and entry["uvs"] and normal_mapped:
		# A normal-mapped mesh the engine gave no tangents: Godot's own (MikkTSpace).
		var tool := SurfaceTool.new()
		tool.create_from_arrays(arrays)
		tool.generate_tangents()
		arrays = tool.commit_to_arrays()
	return arrays


func make_terrains() -> Node3D:
	var file: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(godot_dump.path_join("terrain.json")))
	var bytes := FileAccess.get_file_as_bytes(godot_dump.path_join("terrain.bin"))
	var shader: Shader = load(ROOT + "terrain.gdshader")
	var root := Node3D.new()
	root.name = "Terrain"
	for def in file["terrains"]:
		var n := int(def["samples"])
		var material := ShaderMaterial.new()
		material.shader = shader
		var layers: Array = def["layers"]
		var colors := []
		var normals := []
		var masks := []
		var tiles := PackedFloat32Array()
		var strengths := PackedFloat32Array()
		var tints := PackedVector3Array()
		for i in 8:
			var layer: Dictionary = layers[min(i, layers.size() - 1)]
			var stem: String = layer["textures"]
			colors.append(load(ROOT + "terrain/%s_color.jpg" % stem))
			normals.append(load(ROOT + "terrain/%s_normal.jpg" % stem))
			masks.append(load(ROOT + "terrain/%s_mask.png" % stem))
			tiles.append(layer["tile_size"])
			strengths.append(layer["normal_strength"])
			tints.append(Vector3(layer["color"][0], layer["color"][1], layer["color"][2]))
		material.set_shader_parameter("layer_count", layers.size())
		material.set_shader_parameter("layer_color", colors)
		material.set_shader_parameter("layer_normal", normals)
		material.set_shader_parameter("layer_mask", masks)
		material.set_shader_parameter("layer_tile", tiles)
		material.set_shader_parameter("layer_normal_strength", strengths)
		material.set_shader_parameter("layer_tint", tints)
		var at := int(def["weights"])
		for half in ["a", "b"]:
			var image := Image.create_from_data(n, n, false, Image.FORMAT_RGBA8, bytes.slice(at, at + 4 * n * n))
			at += 4 * n * n
			var weights := ImageTexture.create_from_image(image)
			var path := ROOT + "terrain/%s-weights-%s.res" % [def["name"], half]
			ResourceSaver.save(weights, path, ResourceSaver.FLAG_CHANGE_PATH | ResourceSaver.FLAG_COMPRESS)
			material.set_shader_parameter("weights_" + half, weights)
		var size: Array = def["size"]
		var place: Array = def["position"]
		material.set_shader_parameter("corner", Vector2(place[0] - size[0] * 0.5, place[2] - size[2] * 0.5))
		material.set_shader_parameter("size", Vector2(size[0], size[2]))
		material.set_shader_parameter("samples", float(n))
		ResourceSaver.save(material, ROOT + "terrain/%s.tres" % def["name"], ResourceSaver.FLAG_CHANGE_PATH)

		var terrain := Node3D.new()
		terrain.name = def["name"]
		root.add_child(terrain)
		terrain.owner = root
		var count := 0
		for chunk in def["chunks"]:
			var corners := int(chunk["corners"])
			var start := int(chunk["offset"])
			var arrays := []
			arrays.resize(Mesh.ARRAY_MAX)
			arrays[Mesh.ARRAY_VERTEX] = bytes.slice(start, start + 12 * corners).to_vector3_array()
			start += 12 * corners
			arrays[Mesh.ARRAY_NORMAL] = bytes.slice(start, start + 12 * corners).to_vector3_array()
			start += 12 * corners
			arrays[Mesh.ARRAY_INDEX] = bytes.slice(start, start + 4 * int(chunk["indices"])).to_int32_array()
			var mesh := ArrayMesh.new()
			mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays, [], {}, Mesh.ARRAY_FLAG_COMPRESS_ATTRIBUTES)
			mesh.surface_set_material(0, material)
			var path := ROOT + "terrain/%s-%03d.res" % [def["name"], count]
			ResourceSaver.save(mesh, path, ResourceSaver.FLAG_CHANGE_PATH | ResourceSaver.FLAG_COMPRESS)
			var instance := MeshInstance3D.new()
			instance.name = "Chunk %d" % count
			instance.mesh = mesh
			instance.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_ON
			terrain.add_child(instance)
			instance.owner = root
			count += 1
		print("HOMESTEAD_IMPORT terrain %s: %d chunks, %d layers" % [def["name"], count, layers.size()])
	return root


## The sun, the look and the camera: what the engine's Ultra draws for
## this world, in Godot's own terms (README.md, "The Godot port").
func make_scene(scene: Dictionary, terrain: Node3D) -> void:
	var root := Node3D.new()
	root.name = "Homestead"
	root.set_script(load(ROOT + "bench.gd"))

	var environment := Environment.new()
	environment.background_mode = Environment.BG_SKY
	var sky := Sky.new()
	var sky_material := PhysicalSkyMaterial.new()
	sky_material.use_debanding = true
	sky_material.energy_multiplier = SKY_ENERGY
	sky_material.rayleigh_color = SKY_RAYLEIGH_COLOR
	sky_material.mie_coefficient = SKY_MIE
	sky_material.turbidity = SKY_TURBIDITY
	sky.sky_material = sky_material
	sky.radiance_size = Sky.RADIANCE_SIZE_256
	sky.process_mode = Sky.PROCESS_MODE_REALTIME
	environment.sky = sky
	environment.ambient_light_source = Environment.AMBIENT_SOURCE_SKY
	environment.reflected_light_source = Environment.REFLECTION_SOURCE_SKY
	environment.tonemap_mode = Environment.TONE_MAPPER_FILMIC
	# The sun's energy and the exposure are set by the stills' mean
	# brightness against the engine's (README.md, "The Godot 4 port"):
	# 2026-12-22, the six views within a few percent on the whole.
	environment.tonemap_exposure = LOOK_EXPOSURE
	environment.glow_enabled = true
	environment.glow_intensity = 0.2
	environment.glow_hdr_threshold = 1.2
	environment.glow_blend_mode = Environment.GLOW_BLEND_MODE_SOFTLIGHT
	environment.ssao_enabled = true
	environment.ssao_intensity = 1.5
	environment.ssr_enabled = true
	environment.ssr_max_steps = 64
	environment.sdfgi_enabled = false
	# The engine's height fog (density 0.0015 at -130, thinning upward over
	# 50 studs: about 0.00011 to 0.0003 where the ground is) and its light
	# through the sun's shadows: Godot's fog with volumetric fog, at the
	# density near the ground.
	environment.fog_enabled = true
	environment.fog_mode = Environment.FOG_MODE_EXPONENTIAL
	environment.fog_density = 0.00015
	environment.fog_sun_scatter = 0.8
	environment.fog_aerial_perspective = 0.5
	environment.fog_sky_affect = 0.0
	environment.volumetric_fog_enabled = true
	environment.volumetric_fog_density = 0.0001
	environment.volumetric_fog_anisotropy = 0.6
	environment.volumetric_fog_length = 300.0
	environment.volumetric_fog_sky_affect = 0.0
	environment.adjustment_enabled = true
	environment.adjustment_contrast = 1.04
	environment.adjustment_saturation = 0.94
	ResourceSaver.save(environment, ROOT + "Look.tres", ResourceSaver.FLAG_CHANGE_PATH)
	var world_environment := WorldEnvironment.new()
	world_environment.name = "Look"
	world_environment.environment = environment
	root.add_child(world_environment)

	# The sun: the dump's direction points at it, and a light shines
	# along its -Z.
	var sun := DirectionalLight3D.new()
	sun.name = "Sun"
	var to_sun := Vector3(scene["sun"]["direction"][0], scene["sun"]["direction"][1], scene["sun"]["direction"][2]).normalized()
	sun.basis = Basis.looking_at(-to_sun, Vector3.UP if absf(to_sun.y) < 0.99 else Vector3.FORWARD)
	sun.light_color = Color(scene["sun"]["color"][0], scene["sun"]["color"][1], scene["sun"]["color"][2])
	sun.light_energy = LOOK_SUN
	sun.shadow_enabled = true
	sun.directional_shadow_mode = DirectionalLight3D.SHADOW_PARALLEL_4_SPLITS
	sun.directional_shadow_max_distance = 300.0
	sun.directional_shadow_blend_splits = true
	sun.light_angular_distance = 0.5
	sun.shadow_contact_shadows_allow = true
	root.add_child(sun)

	var camera := Camera3D.new()
	camera.name = "Camera"
	camera.near = 0.1
	camera.far = 5000.0
	camera.fov = 36.0
	camera.attributes = CameraAttributesPractical.new()
	root.add_child(camera)

	root.add_child(terrain)
	var world := Node3D.new()
	world.name = "World"
	world.set_script(load(ROOT + "world.gd"))
	root.add_child(world)

	for child in [world_environment, sun, camera, terrain, world]:
		child.owner = root
	for child in terrain.get_children():
		child.owner = root
		for chunk in child.get_children():
			chunk.owner = root
	var packed := PackedScene.new()
	packed.pack(root)
	ResourceSaver.save(packed, ROOT + "Homestead.scn", ResourceSaver.FLAG_COMPRESS)
	print("HOMESTEAD_IMPORT scene saved")
