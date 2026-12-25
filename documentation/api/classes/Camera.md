---
description: "A view of the world."
---

# Camera

```luau
Instance.new("Camera")
```

A view of the world. `world.CurrentCamera` (ClientScripts only) is the one the player sees through: its `CameraType` says who moves it, and it turns screen points into rays and back. Camera objects placed in the world are named viewpoints (shown as icons in the editor, not drawn in the game): `world.CurrentCamera = world.Overlook` looks through one, following it as it moves or tweens, and `world.CurrentCamera = nil` comes back. Sequences cut between them.

It also has every member of [Instance](Instance.md).

### Properties

#### Position

```luau
Camera.Position: Vector3
```

Where the camera is, in units.

#### Orientation

```luau
Camera.Orientation: Vector3
```

Which way it looks, in degrees like a Part's: X looks up (positive) and down, Y turns left (positive) and right. Z is ignored.

#### FieldOfView

```luau
Camera.FieldOfView: number
```

How much it sees from top to bottom, in degrees (1 to 120; 50 to start with). Smaller zooms in. With LensMode Physical it's worked out from FocalLength and the sensor instead.

#### LensMode

```luau
Camera.LensMode: EnumCameraLensMode | "Simple" | "Physical"
```

Simple uses FieldOfView as it is. Physical is a real camera's lens: the field of view comes from FocalLength and SensorSize (vertical field of view = 2·atan(sensor height / 2·focal length)), and a DepthOfFieldEffect in Lighting blurs by FStop and FocusDistance as a lens would.

#### FocalLength

```luau
Camera.FocalLength: number
```

The lens's focal length in millimeters, for LensMode Physical: 24 is wide, 50 normal, 85 a portrait lens, 200 a telephoto (35 to start with).

#### SensorSize

```luau
Camera.SensorSize: EnumCameraSensorSize | "FullFrame" | "Super35" | "ApsC" | "MicroFourThirds" | "Imax" | "Custom"
```

The sensor or film gate the lens covers: FullFrame 36 × 24 mm, Super35 24.89 × 18.66, ApsC 23.6 × 15.7, MicroFourThirds 17.3 × 13, Imax 70.41 × 52.63, or Custom (SensorWidth × SensorHeight).

#### SensorWidth

```luau
Camera.SensorWidth: number
```

The sensor's width in millimeters, for SensorSize Custom.

#### SensorHeight

```luau
Camera.SensorHeight: number
```

The sensor's height in millimeters, for SensorSize Custom: with FocalLength it sets the field of view.

#### FStop

```luau
Camera.FStop: number
```

The aperture as an f-number (2.8 to start with): smaller lets in more light and blurs what's out of focus more. Used by LensMode Physical's depth of field and ExposureMode Manual.

#### FocusDistance

```luau
Camera.FocusDistance: number
```

How far away, in units, what's sharp is, for LensMode Physical.

#### ExposureMode

```luau
Camera.ExposureMode: EnumCameraExposureMode | "Auto" | "Manual"
```

Auto keeps the scene's own exposure. Manual sets it from ShutterSpeed, ISO and FStop as a camera would (f/16, 1/100 s and ISO 100 look like Auto's starting exposure on a sunny day).

#### ShutterSpeed

```luau
Camera.ShutterSpeed: number
```

Seconds the shutter is open, for ExposureMode Manual (1/50 to start with): twice as long is twice as bright.

#### ISO

```luau
Camera.ISO: number
```

The sensor's sensitivity, for ExposureMode Manual (100 to start with): twice the ISO is twice as bright.

#### ShutterAngle

```luau
Camera.ShutterAngle: number
```

How much of each frame the shutter is open, in degrees (180 to start with, as cinema cameras shoot): a MotionBlurEffect's streaks are that share of a frame long while looking through this Camera.

#### FollowTarget

```luau
Camera.FollowTarget: Instance?
```

An Instance this Camera follows while the game runs (a Part, a Model, a character): it moves to the target's place plus FollowOffset. nil follows nothing.

#### FollowOffset

```luau
Camera.FollowOffset: Vector3
```

Where the Camera sits from its FollowTarget, in units along the world's axes ((0, 6, 16) to start with: above and behind).

#### FollowDamping

```luau
Camera.FollowDamping: number
```

Seconds the Camera takes to catch up about two thirds of the way to where its FollowTarget puts it (0.3 to start with); 0 follows rigidly.

#### LookAtTarget

```luau
Camera.LookAtTarget: Instance?
```

An Instance this Camera turns to face while the game runs, keeping its roll. nil looks where Orientation says.

#### ShakeStyle

```luau
Camera.ShakeStyle: EnumCameraShake | "None" | "Handheld" | "Dolly" | "Drone"
```

How the picture shakes while looking through this Camera: None, Handheld, Dolly or Drone. It moves the picture, never the Camera's Position.

#### ShakeAmount

```luau
Camera.ShakeAmount: number
```

How strong the ShakeStyle is (1 to start with, 0 for none). A Sequence can key it.

#### ShakeSeed

```luau
Camera.ShakeSeed: number
```

Any number: two Cameras with different seeds don't shake in step. The same seed shakes the same way every time.

#### Locked

```luau
Camera.Locked: boolean
```

If true, the editor's viewport can't select or change it, and the building tools leave it alone. It has no effect in a running game.

#### Transform

```luau
Camera.Transform: Transform
```

Its Position and Orientation as one Transform. `world.CurrentCamera.Transform = viewpoint.Transform` cuts to a viewpoint once; `world.CurrentCamera = viewpoint` keeps looking through it. TweenService moves either smoothly.

#### LookVector

```luau
Camera.LookVector: Vector3
```

`CurrentCamera` only: the direction it looks in, one unit long. Read-only.

#### CameraType

```luau
Camera.CameraType: EnumCameraType
```

`CurrentCamera` only: who moves it. `Custom` (the default) is the character controller's camera, or the fly camera; `Scriptable` leaves Transform entirely to scripts; `Follow` and `Track` follow CameraSubject from where the camera was (Follow turning as the subject turns, Track not); `Fixed` stays put. Back to Custom, the controller has it again.

#### CameraSubject

```luau
Camera.CameraSubject: Instance?
```

`CurrentCamera` only: what Follow and Track follow: a Model, a part, or a character controller or agent (its body). Nil follows nothing.

#### Focus

```luau
Camera.Focus: Transform
```

`CurrentCamera` only: what it's looking at: what a script set, otherwise CameraSubject, otherwise 10 units in front of it.

#### ViewportSize

```luau
Camera.ViewportSize: Vector2
```

`CurrentCamera` only: the view's size in pixels (the window, or the editor's viewport). Read-only.

#### Viewpoint

```luau
Camera.Viewpoint: Camera?
```

`CurrentCamera` only: the Camera object it looks through, or nil. Set it (or `world.CurrentCamera = viewpoint`) to switch to a placed Camera: the view takes its Transform and FieldOfView every frame, so tweening or keying the Camera moves the view. Nil, or setting CameraType, gives the camera back.

### Functions

#### ScreenPointToRay

```luau
Camera:ScreenPointToRay(x: number, y: number, depth: number?): Ray
```

`CurrentCamera` only: the ray from the camera through pixel `x`, `y` (from the view's top left, like `GetMouseLocation`), starting `depth` units (0 if left out) in front.

#### ViewportPointToRay

```luau
Camera:ViewportPointToRay(x: number, y: number, depth: number?): Ray
```

`CurrentCamera` only: the same as ScreenPointToRay; nothing covers part of the screen.

#### WorldToScreenPoint

```luau
Camera:WorldToScreenPoint(point: Vector3): (Vector3, boolean)
```

`CurrentCamera` only: where `point` shows, in pixels from the view's top left (Z: units in front of the camera, negative behind it), and whether it's on screen. Put a UI element there with `Span2.fromOffset(at.X, at.Y)`.

```lua
-- In a ClientScript: where the treasure is on screen.
local camera = world.CurrentCamera
local point, visible = camera:WorldToScreenPoint(world.Treasure.Position)
if visible then
	print("The treasure is at", point.X, point.Y)
end
```

#### WorldToViewportPoint

```luau
Camera:WorldToViewportPoint(point: Vector3): (Vector3, boolean)
```

`CurrentCamera` only: the same as WorldToScreenPoint.

#### Shake

```luau
Camera:Shake(intensity: number, duration: number): ()
```

`CurrentCamera` only: shakes the view for `duration` seconds, fading out, on top of any CameraType. An `intensity` of 1 moves it about a quarter of a unit and turns it a degree; shakes add up.

