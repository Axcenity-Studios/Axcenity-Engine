# Runs one benchmark and quits: a still view, or the tour's camera played
# at a sixtieth of a second a frame, as the Unity and Unreal ports'
# HomesteadBench do. Frame time is the wall time between the starts of
# consecutive frames (Time.get_ticks_usec in _process, which runs first
# in a frame). Run with `--fixed-fps 60` so each frame is a sixtieth of a
# second of game time; the port's own arguments come after `--`:
#
#   --hs-view x,y,z,pitch,yaw,fov   a still view (the engine's numbers)
#   --hs-tour <seconds>             the tour from its start, this long
#   --hs-frames <n>                 frames measured for a still (600)
#   --hs-warmup <n>                 frames before measuring (240)
#   --hs-size <w>x<h>               the window's size (1920x1080)
#   --hs-out <file.json>            where the result goes
#   --hs-shot <file.png>            a picture of the last warm-up frame
#   --hs-fullscreen                 exclusive full screen at that size
#   --hs-set name=value,...         changes the look for this run (set_look)
extends Node3D

## How each of the tour's shots is focused, from the project's script:
## from, to, distance, sharp range, blur in front and behind.
const LENSES := [
	[11.02, 20.02, 9.5, 4.0, 0.5, 0.9],
	[20.02, 30.02, 16.0, 7.0, 0.4, 0.6],
	[30.02, 40.02, 20.0, 10.0, 0.3, 0.5],
]
## The tour's fades (start, end, from, to), from its sequence file.
const FADES := [
	[0.0, 2.5, 1.0, 0.0], [19.4, 20.0, 0.0, 1.0], [20.0, 20.6, 1.0, 0.0], [40.0, 40.6, 1.0, 0.0],
	[49.4, 50.0, 0.0, 1.0], [50.0, 50.6, 1.0, 0.0], [61.2, 62.0, 0.0, 1.0],
]
const LETTERBOX := 0.105
const LETTERBOX_RAMP := 1.5
## The engine's vignette (look.txt): intensity 0.2, size 0.62.
const VIGNETTE := """shader_type canvas_item;
uniform float intensity = 0.2;
uniform float size = 0.62;
void fragment() {
	vec2 p = (SCREEN_UV - 0.5) * 2.0;
	float edge = smoothstep(size, size + 0.8, length(p));
	COLOR = vec4(0.0, 0.0, 0.0, edge * intensity);
}
"""

@onready var world: HomesteadWorld = $World
@onready var view: Camera3D = $Camera
@onready var look: Environment = ($Look as WorldEnvironment).environment
@onready var sun: DirectionalLight3D = $Sun

var out_path := ""
var shot_path := ""
var width := 1920
var height := 1080
var frames := 600
var warmup := 240
var tour := false
var tour_seconds := 0.0
var still := {"position": Vector3(-5.0, 5.26, 72.0), "pitch": 0.24, "yaw": -5.55, "fov": 36.0}
var track: Array = []
var settings := ""
var load_ms := 0.0
var baked_fov := -1.0

var bars_top: ColorRect
var bars_bottom: ColorRect
var fade: ColorRect

var frame := -1
var times := PackedFloat64Array()
var last_usec := 0
var started_unix := 0.0
var clock_start := 0
var sums := {"cpu_render_ms": 0.0, "gpu_ms": 0.0, "draw_calls": 0.0, "triangles": 0.0, "objects": 0.0}
var timed := 0
var fixed_step := true


func arg(name: String) -> String:
	var args := OS.get_cmdline_user_args()
	var at := args.find(name)
	return args[at + 1] if at >= 0 and at + 1 < args.size() else ""


func _ready() -> void:
	process_priority = -1000  # time the frame before anything else runs
	out_path = arg("--hs-out")
	if out_path == "":
		out_path = OS.get_executable_path().get_base_dir().path_join("homestead-result.json")
	shot_path = arg("--hs-shot")
	if arg("--hs-frames") != "":
		frames = int(arg("--hs-frames"))
	if arg("--hs-warmup") != "":
		warmup = int(arg("--hs-warmup"))
	if arg("--hs-size") != "":
		var size := arg("--hs-size").split("x")
		width = int(size[0])
		height = int(size[1])
	if arg("--hs-view") != "":
		var v := arg("--hs-view").split(",")
		still = {"position": Vector3(float(v[0]), float(v[1]), float(v[2])), "pitch": float(v[3]), "yaw": float(v[4]), "fov": float(v[5])}
	if arg("--hs-tour") != "":
		tour = true
		tour_seconds = float(arg("--hs-tour"))
		track = read_track(FileAccess.get_file_as_string("res://homestead/data/tour.txt"))
		frames = mini(roundi(tour_seconds * 60.0), track.size())
	settings = arg("--hs-set")

	# Uncapped: mailbox (project.godot says why not vsync off).
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_MAILBOX)
	Engine.max_fps = 0
	# No title bar: Godot's own (libdecor) would take rows from the picture.
	get_window().borderless = true
	if OS.get_cmdline_user_args().has("--hs-fullscreen"):
		get_window().mode = Window.MODE_EXCLUSIVE_FULLSCREEN
	get_window().size = Vector2i(width, height)
	overlay()
	if settings != "":
		set_look(settings)

	var load_start := Time.get_ticks_usec()
	world.spawn()
	place(track[0] if tour else still)
	load_ms = (Time.get_ticks_usec() - load_start) / 1000.0
	RenderingServer.viewport_set_measure_render_time(get_viewport().get_viewport_rid(), true)
	print("HOMESTEAD_WORLD %d instances in %d nodes, %d groups (worst copy %.0f%% of its cull distance from its chunk's middle, radius %.0f%% off its group's mean)" % [
		world.instance_count, world.node_count, world.groups.size(), world.worst_offset_share * 100.0, world.worst_radius_share * 100.0])


func read_track(csv: String) -> Array:
	var poses := []
	var lines := csv.split("\n")
	for i in range(1, lines.size()):
		var c := lines[i].split(",")
		if c.size() < 9:
			continue
		poses.append({"position": Vector3(float(c[2]), float(c[3]), float(c[4])), "pitch": float(c[5]), "yaw": float(c[6]), "fov": float(c[8])})
	return poses


## Places the camera as the engine does: straight ahead is -Z, a positive
## pitch looks up and a positive yaw turns toward -X (Godot's space is the
## engine's).
func place(pose: Dictionary) -> void:
	var pitch := deg_to_rad(clampf(pose["pitch"], -89.0, 89.0))
	var yaw := deg_to_rad(pose["yaw"])
	var ahead := Vector3(-sin(yaw) * cos(pitch), sin(pitch), -cos(yaw) * cos(pitch))
	var position: Vector3 = pose["position"]
	view.look_at_from_position(position, position + ahead, Vector3.UP)
	if not is_equal_approx(baked_fov, pose["fov"]):
		baked_fov = pose["fov"]
		view.fov = baked_fov
		world.bake(baked_fov)


func focus(seconds: float) -> void:
	var lens: CameraAttributesPractical = view.attributes
	for l in LENSES:
		if seconds >= l[0] and seconds < l[1]:
			var distance: float = l[2]
			var sharp: float = l[3]
			lens.dof_blur_near_enabled = true
			lens.dof_blur_near_distance = maxf(0.2, distance - sharp)
			lens.dof_blur_near_transition = maxf(0.1, (distance - sharp) * 0.75)
			lens.dof_blur_far_enabled = true
			lens.dof_blur_far_distance = distance + sharp
			lens.dof_blur_far_transition = distance * 4.0
			lens.dof_blur_amount = 0.1 * maxf(l[4], l[5])
			return
	lens.dof_blur_near_enabled = false
	lens.dof_blur_far_enabled = false


## The vignette (Godot has none of its own), and the tour's bars and fades.
func overlay() -> void:
	var layer := CanvasLayer.new()
	add_child(layer)
	var vignette := ColorRect.new()
	vignette.set_anchors_preset(Control.PRESET_FULL_RECT)
	vignette.mouse_filter = Control.MOUSE_FILTER_IGNORE
	var shader := Shader.new()
	shader.code = VIGNETTE
	vignette.material = ShaderMaterial.new()
	vignette.material.shader = shader
	layer.add_child(vignette)
	for i in 3:
		var rect := ColorRect.new()
		rect.color = Color.BLACK
		rect.mouse_filter = Control.MOUSE_FILTER_IGNORE
		rect.visible = false
		layer.add_child(rect)
	bars_top = layer.get_child(1)
	bars_bottom = layer.get_child(2)
	fade = layer.get_child(3)


func show_tour_overlay(seconds: float) -> void:
	var size := get_viewport().get_visible_rect().size
	var bars := LETTERBOX * clampf(seconds / LETTERBOX_RAMP, 0.0, 1.0) * size.y
	bars_top.visible = bars > 0.0
	bars_bottom.visible = bars > 0.0
	bars_top.position = Vector2.ZERO
	bars_top.size = Vector2(size.x, bars)
	bars_bottom.position = Vector2(0.0, size.y - bars)
	bars_bottom.size = Vector2(size.x, bars)
	var shade := 0.0
	for f in FADES:
		if seconds >= f[0] and seconds <= f[1]:
			shade = lerpf(f[2], f[3], (seconds - f[0]) / (f[1] - f[0]))
	fade.visible = shade > 0.0
	fade.position = Vector2.ZERO
	fade.size = size
	fade.color = Color(0.0, 0.0, 0.0, shade)


## Changes the look for one run, to find the values the importer then
## bakes in and to switch one feature off at a time: ev (exposure), sun
## (the sun's energy), sky (the sky's energy), ambient (sky light on
## surfaces), skyenergy, rayleigh, mie, turbidity, rr, rg, rb (its Rayleigh
## colour) (the PhysicalSky's own),
## fog (density), fogheight, fogheightdensity, volfog (its
## density, 0 off), shadows (0 or 1),
## shadowdistance, ao (SSAO intensity, 0 off), ssr (0 or 1), contact (0 or
## 1), aa (0 none, 1 TAA), glow (intensity, 0 off), contrast, saturation.
func set_look(text: String) -> void:
	for pair in text.split(","):
		var parts := pair.split("=")
		var v := float(parts[1])
		match parts[0]:
			"ev": look.tonemap_exposure = v
			"sun": sun.light_energy = v
			"sky": look.background_energy_multiplier = v
			"ambient": look.ambient_light_energy = v
			"skyenergy": (look.sky.sky_material as PhysicalSkyMaterial).energy_multiplier = v
			"rayleigh": (look.sky.sky_material as PhysicalSkyMaterial).rayleigh_coefficient = v
			"mie": (look.sky.sky_material as PhysicalSkyMaterial).mie_coefficient = v
			"turbidity": (look.sky.sky_material as PhysicalSkyMaterial).turbidity = v
			"rr": (look.sky.sky_material as PhysicalSkyMaterial).rayleigh_color.r = v
			"rg": (look.sky.sky_material as PhysicalSkyMaterial).rayleigh_color.g = v
			"rb": (look.sky.sky_material as PhysicalSkyMaterial).rayleigh_color.b = v
			"fog": look.fog_density = v
			"fogheight": look.fog_height = v
			"fogheightdensity": look.fog_height_density = v
			"volfog":
				look.volumetric_fog_enabled = v > 0.0
				look.volumetric_fog_density = v
			"shadows": sun.shadow_enabled = v > 0.0
			"shadowdistance": sun.directional_shadow_max_distance = v
			"ao":
				look.ssao_enabled = v > 0.0
				look.ssao_intensity = v
			"ssr": look.ssr_enabled = v > 0.0
			"contact": sun.shadow_contact_shadows_allow = v > 0.0
			"aa": get_viewport().use_taa = v > 0.0
			"glow":
				look.glow_enabled = v > 0.0
				look.glow_intensity = v
			"contrast": look.adjustment_contrast = v
			"saturation": look.adjustment_saturation = v
			_: push_warning("--hs-set: no setting " + parts[0])


func _process(delta: float) -> void:
	frame += 1
	if frame < warmup:
		if shot_path != "" and frame == warmup - 1:
			# The frame drawn last (the warm-up's last but one).
			get_viewport().get_texture().get_image().save_png(shot_path)
		return
	var now := Time.get_ticks_usec()
	var measured := frame - warmup
	if measured == 0:
		started_unix = Time.get_unix_time_from_system()
		clock_start = now
	else:
		times.append((now - last_usec) / 1000.0)
		if absf(delta - 1.0 / 60.0) > 1e-6:
			fixed_step = false
		# The previous frame's numbers.
		var rid := get_viewport().get_viewport_rid()
		sums["cpu_render_ms"] += RenderingServer.viewport_get_measured_render_time_cpu(rid)
		sums["gpu_ms"] += RenderingServer.viewport_get_measured_render_time_gpu(rid)
		sums["draw_calls"] += RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_TOTAL_DRAW_CALLS_IN_FRAME)
		sums["triangles"] += RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_TOTAL_PRIMITIVES_IN_FRAME)
		sums["objects"] += RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_TOTAL_OBJECTS_IN_FRAME)
		timed += 1
	last_usec = now
	if measured == frames:
		report((now - clock_start) / 1e6)
		get_tree().quit()
		return
	if tour:
		var seconds := measured / 60.0
		place(track[measured])
		focus(seconds)
		show_tour_overlay(seconds)


func report(seconds: float) -> void:
	var n := times.size()
	var sorted := times.duplicate()
	sorted.sort()
	var total := 0.0
	for t in times:
		total += t
	var low := func(share: float) -> float:
		var count := maxi(1, roundi(n * share))
		var sum := 0.0
		for i in range(n - count, n):
			sum += sorted[i]
		return 1000.0 * count / sum
	var version := Engine.get_version_info()
	var size := get_window().size
	var result := {
		"engine": "Godot",
		"version": version["string"],
		"renderer": "Forward+",
		"graphics_api": RenderingServer.get_current_rendering_driver_name(),
		"gpu": RenderingServer.get_video_adapter_name(),
		"ray_tracing_supported": false,
		"drawn_at": [size.x, size.y],
		"fullscreen": get_window().mode == Window.MODE_EXCLUSIVE_FULLSCREEN,
		"instances": world.instance_count,
		"nodes": world.node_count,
		"load_ms": load_ms,
		"set": settings,
		"fixed_timestep": fixed_step,
		"vsync_mode": ["disabled", "enabled", "adaptive", "mailbox"][DisplayServer.window_get_vsync_mode()],
		"frames": n,
		"seconds": seconds,
		"measure_start_unix": started_unix,
		"fps_average": 1000.0 * n / total,
		"mean_ms": total / n,
		"median_ms": sorted[n / 2],
		"p95_ms": sorted[int(n * 0.95)],
		"p99_ms": sorted[int(n * 0.99)],
		"worst_ms": sorted[n - 1],
		"low_1_percent_fps": low.call(0.01),
		"low_01_percent_fps": low.call(0.001),
		"cpu_render_thread_ms": sums["cpu_render_ms"] / maxi(1, timed),
		"gpu_ms": sums["gpu_ms"] / maxi(1, timed),
		"draw_calls": sums["draw_calls"] / maxi(1, timed),
		"triangles": sums["triangles"] / maxi(1, timed),
		"objects": sums["objects"] / maxi(1, timed),
		"video_memory_bytes": RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_VIDEO_MEM_USED),
		"texture_memory_bytes": RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_TEXTURE_MEM_USED),
		"static_memory_bytes": OS.get_static_memory_usage(),
		"frame_ms": Array(times),
	}
	var file := FileAccess.open(out_path, FileAccess.WRITE)
	file.store_string(JSON.stringify(result, " "))
	file.close()
	print("HOMESTEAD_RESULT written to " + out_path)
