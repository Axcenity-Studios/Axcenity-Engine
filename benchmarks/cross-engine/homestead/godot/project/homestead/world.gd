# Spawns every instance of the dump with the engine's own drawing rules
# (render/src/renderer/lod.rs), as Godot draws many copies: a
# MultiMeshInstance3D a model, level of detail and shadow, a chunk of the
# world and a band of sizes, each shown over a band of distances
# (visibility_range_begin/end, fading itself at the levels' edges and the
# cull distance). A model's chunks are a share of its cull distance a side
# (CHUNK_SHARE, CHUNK_MIN to CHUNK_MAX studs), so a chunk's middle is about
# as near its copies for a pebble as for a tree, and its copies are split by
# size (RADIUS_STEP), since one model's copies are drawn from a few times
# smaller to a few times larger.
#
# The engine picks a level by the share of the screen's height an item's
# bounding sphere covers, and Godot shows a node by its distance, so the
# levels' sizes are turned into distances for the camera's field of view
# (bake). The engine decides for each item and the port for each chunk,
# by the chunk's middle and the mean radius of its copies: README.md,
# "The Godot port", says how far off that can be.
class_name HomesteadWorld
extends Node3D

## The engine's LOD_SCREEN_SIZES: below each, the next simpler copy.
const LOD_SCREEN_SIZES: Array[float] = [0.3, 0.12, 0.05]
## The share of its cull distance an item casts its shadow to, whole (the
## Unity and Unreal ports' SHADOW_REACH; the engine's then thins out to
## none at 0.45).
const SHADOW_REACH := 0.35
## The share of its cull distance an item fades out over, at the far end.
const CULL_FADE := 0.1
## The share of a level's edge the two levels cross-fade over.
const LOD_FADE := 0.05
## A chunk's side: this share of the model's (median) cull distance, in studs
## from CHUNK_MIN to CHUNK_MAX (CHUNK_MAX for what is never culled).
const CHUNK_SHARE := 0.25
const CHUNK_MIN := 16.0
const CHUNK_MAX := 128.0
## A chunk's copies are grouped by radius, a group from one radius to this
## many times it.
const RADIUS_STEP := 1.25
const DATA := "res://homestead/data/"

class Group:
	var radius: float
	var cull: float
	var casts: bool
	var copies: int
	## By level: [the node that casts a shadow, the one that doesn't]
	## (either may be null).
	var nodes: Array = []

var groups: Array[Group] = []
var instance_count := 0
var node_count := 0
## How far the chunks' copies are from their chunk's middle at most (a
## share of the copy's cull distance), and how far their radii are from
## their group's mean (a share of it).
var worst_offset_share := 0.0
var worst_radius_share := 0.0


func spawn() -> void:
	var catalog: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(DATA + "catalog.json"))
	var models: Array = catalog["models"]
	var meshes: Array = []
	for model in models:
		var levels: Array[Mesh] = []
		for path in model["meshes"]:
			levels.append(load(path))
		meshes.append(levels)

	var data := FileAccess.get_file_as_bytes(DATA + "instances.f32").to_float32_array()
	instance_count = data.size() / 16
	# Each model's chunk size, from the median of its copies' cull distances.
	var culls := []
	culls.resize(models.size())
	for m in models.size():
		culls[m] = PackedFloat32Array()
	for i in instance_count:
		culls[int(data[i * 16])].append(data[i * 16 + 13])
	var chunks := PackedFloat32Array()
	for m in models.size():
		var sorted: PackedFloat32Array = culls[m]
		sorted.sort()
		var median := sorted[sorted.size() / 2] if sorted.size() > 0 else 0.0
		chunks.append(clampf(median * CHUNK_SHARE, CHUNK_MIN, CHUNK_MAX) if median > 0.0 else CHUNK_MAX)
	# Copies by model, whether they cast a shadow, chunk and size.
	var buckets := {}
	for i in instance_count:
		var at := i * 16
		var m := int(data[at])
		var key := [m, data[at + 14] > 0.5, floori(data[at + 1] / chunks[m]), floori(data[at + 3] / chunks[m]),
			floori(log(data[at + 15]) / log(RADIUS_STEP))]
		if not buckets.has(key):
			buckets[key] = PackedInt32Array()
		buckets[key].append(i)

	for key in buckets:
		var copies: PackedInt32Array = buckets[key]
		var middle := Vector3.ZERO
		var radius := 0.0
		var cull := 0.0
		for i in copies:
			var at := i * 16
			middle += Vector3(data[at + 1], data[at + 2], data[at + 3])
			radius += data[at + 15]
			cull += data[at + 13]
		middle /= copies.size()
		radius /= copies.size()
		cull /= copies.size()
		# Godot's 3D multimesh rows: the basis's rows, each with the place's
		# coordinate, relative to the chunk's middle.
		var buffer := PackedFloat32Array()
		buffer.resize(copies.size() * 12)
		var k := 0
		for i in copies:
			var at := i * 16
			var place := Vector3(data[at + 1], data[at + 2], data[at + 3]) - middle
			if data[at + 13] > 0.0:
				worst_offset_share = maxf(worst_offset_share, Vector2(place.x, place.z).length() / data[at + 13])
			worst_radius_share = maxf(worst_radius_share, absf(data[at + 15] / radius - 1.0))
			for row in 3:
				buffer[k] = data[at + 4 + row]
				buffer[k + 1] = data[at + 7 + row]
				buffer[k + 2] = data[at + 10 + row]
				buffer[k + 3] = place[row]
				k += 4
		var model: Dictionary = models[key[0]]
		var group := Group.new()
		group.radius = radius
		group.cull = cull
		group.casts = key[1]
		group.copies = copies.size()
		var levels: Array[Mesh] = meshes[key[0]]
		for level in levels.size():
			var multimesh := MultiMesh.new()
			multimesh.transform_format = MultiMesh.TRANSFORM_3D
			multimesh.mesh = levels[level]
			multimesh.instance_count = copies.size()
			multimesh.buffer = buffer
			var pair := [null, null]
			for variant in 2:
				var shadow := variant == 0
				if shadow and not group.casts:
					continue
				if not shadow and group.casts and cull <= 0.0:
					continue
				var node := MultiMeshInstance3D.new()
				node.name = "%s L%d%s %d,%d" % [model["name"], level, "" if shadow else " no shadow", key[2], key[3]]
				node.multimesh = multimesh
				node.position = middle
				node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_ON if shadow else GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
				node.visibility_range_fade_mode = GeometryInstance3D.VISIBILITY_RANGE_FADE_SELF
				add_child(node)
				pair[variant] = node
				node_count += 1
			group.nodes.append(pair)
		groups.append(group)


## Sets every node's band of distances for a camera of this vertical field
## of view, in degrees.
func bake(fov: float) -> void:
	var tan_half := tan(deg_to_rad(fov) * 0.5)
	for group in groups:
		var levels := group.nodes.size()
		var culled := group.cull > 0.0
		var cull_end := group.cull if culled else INF
		var shadow_end := group.cull * SHADOW_REACH if culled else INF
		for level in levels:
			# The level's own band: from the size it starts below to the
			# size the next starts at.
			var begin := 0.0
			if level > LOD_SCREEN_SIZES.size():
				begin = INF  # more levels than the engine has sizes: never drawn
			elif level > 0:
				begin = _distance(group.radius, level - 1, tan_half)
			var end := INF
			if level < levels - 1 and level < LOD_SCREEN_SIZES.size():
				end = _distance(group.radius, level, tan_half)
			var pair: Array = group.nodes[level]
			for variant in 2:
				var node: MultiMeshInstance3D = pair[variant]
				if node == null:
					continue
				var from := begin
				var to := minf(end, cull_end)
				var from_fade := begin * LOD_FADE
				var to_fade := end * LOD_FADE if end < cull_end else 0.0
				if variant == 0:
					if shadow_end < to:
						to = shadow_end
						to_fade = 0.0
				elif group.casts and shadow_end > from:
					from = shadow_end
					from_fade = 0.0
				if to == cull_end and culled:
					# Faded out over the cull distance's last tenth.
					to_fade = group.cull * CULL_FADE
					to = group.cull - to_fade
				node.visible = from < to
				node.visibility_range_begin = from
				node.visibility_range_begin_margin = from_fade
				node.visibility_range_end = 0.0 if is_inf(to) else to
				node.visibility_range_end_margin = 0.0 if is_inf(to) else to_fade


func _distance(radius: float, size_index: int, tan_half: float) -> float:
	return radius / (LOD_SCREEN_SIZES[size_index] * tan_half)
