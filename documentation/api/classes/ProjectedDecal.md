---
description: "A box that lays its picture (Texture) onto whatever solid surfaces are inside it, following their shape: bullet holes, puddles, road markings and dirt."
---

# ProjectedDecal

```luau
Instance.new("ProjectedDecal")
```

A box that lays its picture (Texture) onto whatever solid surfaces are inside it, following their shape: bullet holes, puddles, road markings and dirt. The picture faces the box's front (its Transform's LookVector, -Z), and fades from surfaces turned away from it past half of FadeAngle. With IgnoreCharacters on, characters walking through it stay bare. It isn't drawn at the Low graphics quality, and higher qualities draw more of them, further away. world:SpawnDecal places ones that fade out.

It also has every member of [Instance](Instance.md).

### Properties

#### Texture

```luau
ProjectedDecal.Texture: string
```

The picture, a project path such as "assets/textures/hole.png". Its alpha is its shape. Empty shows a plain square.

#### Color

```luau
ProjectedDecal.Color: Color
```

Tints the picture: white shows it as it is.

#### Transparency

```luau
ProjectedDecal.Transparency: number
```

0 shows the picture as it is, 1 hides it. `SpawnDecal`'s decals fade by raising it.

#### Position

```luau
ProjectedDecal.Position: Vector3
```

The middle of its box, in units.

#### Orientation

```luau
ProjectedDecal.Orientation: Vector3
```

Its turn in degrees (Z, then X, then Y). The picture faces the box's front, -Z (its Transform's LookVector); the default, 90 around X, faces up, so it lies on the ground below.

#### Size

```luau
ProjectedDecal.Size: Vector3
```

The picture's width and height, then how deep the box reaches (half in front of its middle, half behind): only surfaces inside the box are painted.

#### FadeAngle

```luau
ProjectedDecal.FadeAngle: number
```

Degrees a surface may turn away from the picture's facing before the decal is gone from it: 75 by default. It fades over the second half of that turn, so the sides of what's in the box aren't smeared.

#### IgnoreCharacters

```luau
ProjectedDecal.IgnoreCharacters: boolean
```

On (the default), characters walking through the box stay bare: it paints only the world around them.

#### OnlyOnSnow

```luau
ProjectedDecal.OnlyOnSnow: boolean
```

On, it shows only where snow lies, as much as lies there, pressed into the snow as slush: its picture's color in place of the snow's, wet and smoother, on the snow's own shape. For tire ruts, trodden paths and the slushy band along a curb; off (the default), snow covers it like any surface.

#### NormalMap

```luau
ProjectedDecal.NormalMap: string
```

An OpenGL normal map (green up the picture) for its bumps: cracks, grit and tread show their edges in the light. Empty (the default), it takes the surface's own shape.

#### RoughnessMap

```luau
ProjectedDecal.RoughnessMap: string
```

A picture of how matte it is in each place (its red: black glossy, white matte), in place of Roughness.

#### HeightMap

```luau
ProjectedDecal.HeightMap: string
```

A picture of how deep each place is (its red: white at the surface, black the deepest). Its hollows are shaded, and with Depth up close they sink in.

#### Roughness

```luau
ProjectedDecal.Roughness: number
```

How matte it is, 0 (a mirror, like fresh oil) to 1 (dry dust), where there is no RoughnessMap. 0.8 by default.

#### NormalStrength

```luau
ProjectedDecal.NormalStrength: number
```

How strongly NormalMap tips the light: 0 flat, 1 (the default) as painted, up to 4.

#### Depth

```luau
ProjectedDecal.Depth: number
```

How far below the surface its HeightMap's black lies, in units: up close (within about 40 units) the picture sinks in by parallax, so a crack or a trail looks dug in. 0 (the default) keeps it flat.

