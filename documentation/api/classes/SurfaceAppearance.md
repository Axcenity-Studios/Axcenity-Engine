---
description: "Texture maps for a Part, or for one material of a MeshPart (named by MaterialName, in place of the file's own)."
---

# SurfaceAppearance

```luau
Instance.new("SurfaceAppearance")
```

Texture maps for a Part, or for one material of a MeshPart (named by MaterialName, in place of the file's own). Delete it to go back to the part's Color and Material, or the file's maps.

It also has every member of [Instance](Instance.md).

### Properties

#### MaterialName

```luau
SurfaceAppearance.MaterialName: string
```

On a MeshPart, the model's material whose maps this replaces. Unused on a Part. Import Model sets it.

#### Color

```luau
SurfaceAppearance.Color: Color
```

Multiplies the material's color (and its ColorMap).

#### ColorMap

```luau
SurfaceAppearance.ColorMap: string
```

The base color texture, a file inside the project folder such as "assets/textures/wood.png". Empty for none.

#### NormalMap

```luau
SurfaceAppearance.NormalMap: string
```

The normal map's file, for bumps and grooves. Empty for none.

#### MetalnessMap

```luau
SurfaceAppearance.MetalnessMap: string
```

The metalness map's file (read from MetalnessChannel). Empty for the model's own metalness.

#### RoughnessMap

```luau
SurfaceAppearance.RoughnessMap: string
```

The roughness map's file (read from RoughnessChannel). Empty for the model's own roughness.

#### EmissiveMap

```luau
SurfaceAppearance.EmissiveMap: string
```

The file of colors the surface glows in. Empty for the model's own glow.

#### AmbientOcclusionMap

```luau
SurfaceAppearance.AmbientOcclusionMap: string
```

The ambient occlusion map's file: dark where ambient light can't reach. Empty for none.

#### OpacityMap

```luau
SurfaceAppearance.OpacityMap: string
```

The opacity map's file (read from OpacityChannel): the surface is cut out where it's below half. Empty for the color map's alpha.

#### SpecularMap

```luau
SurfaceAppearance.SpecularMap: string
```

How strongly non-metal parts shine, for older materials: mid grey is the usual. Empty for none.

#### HeightMap

```luau
SurfaceAppearance.HeightMap: string
```

How high each point of the surface stands (light is high, read from its red), drawn as real depth up close: bricks stand out of their mortar and hide it as the camera moves. Read in the opacity map's place, so it's left out when there's an OpacityMap. Empty for none.

#### DetailMap

```luau
SurfaceAppearance.DetailMap: string
```

A small texture tiled many times over the other maps, so the surface keeps fine grain up close (wood fibres, pores in stone, the weave of cloth). Packed as Unity HDRP's detail maps: red is brightness (mid grey changes nothing), green the normal's Y, blue smoothness (mid grey changes nothing), alpha the normal's X. It fades out by itself farther away. Read in the specular map's place, so it's left out when there's a SpecularMap. Empty for none.

#### NormalStrength

```luau
SurfaceAppearance.NormalStrength: number
```

How far the normal map tips the surface: 1 as made, 0 flat.

#### NormalMapDirectX

```luau
SurfaceAppearance.NormalMapDirectX: boolean
```

True for normal maps made for DirectX, whose green points the other way.

#### MetalnessChannel

```luau
SurfaceAppearance.MetalnessChannel: EnumTextureChannel | "Red" | "Green" | "Blue" | "Alpha"
```

Which channel of MetalnessMap holds metalness, for packed textures.

#### RoughnessChannel

```luau
SurfaceAppearance.RoughnessChannel: EnumTextureChannel | "Red" | "Green" | "Blue" | "Alpha"
```

Which channel of RoughnessMap holds roughness, for packed textures.

#### InvertRoughness

```luau
SurfaceAppearance.InvertRoughness: boolean
```

True if RoughnessMap is a glossiness or smoothness map: white is smooth.

#### AmbientOcclusionChannel

```luau
SurfaceAppearance.AmbientOcclusionChannel: EnumTextureChannel | "Red" | "Green" | "Blue" | "Alpha"
```

Which channel of AmbientOcclusionMap holds it, for packed textures.

#### AmbientOcclusionStrength

```luau
SurfaceAppearance.AmbientOcclusionStrength: number
```

How much AmbientOcclusionMap darkens, from 0 to 1.

#### OpacityChannel

```luau
SurfaceAppearance.OpacityChannel: EnumTextureChannel | "Red" | "Green" | "Blue" | "Alpha"
```

Which channel of OpacityMap holds opacity.

#### InvertOpacity

```luau
SurfaceAppearance.InvertOpacity: boolean
```

True if OpacityMap is white where the surface is see-through.

#### EmissiveStrength

```luau
SurfaceAppearance.EmissiveStrength: number
```

Multiplies the glow.

#### ParallaxDepth

```luau
SurfaceAppearance.ParallaxDepth: number
```

Units from the HeightMap's lightest to its darkest, 0 to 0.5 (0 keeps the surface flat). Fades out past about 40 units from the camera.

#### ClearCoat

```luau
SurfaceAppearance.ClearCoat: number
```

A clear varnish over the surface, 0 (none) to 1: car paint, lacquered wood, a polished floor. The coat gives a sharp white reflection of the light and sky on top of the colour, smooth even where the NormalMap is bumpy. 0 keeps the model's or material file's own coat.

#### ClearCoatRoughness

```luau
SurfaceAppearance.ClearCoatRoughness: number
```

How blurred the clear coat's reflection is, 0 (a mirror) to 1. Only with ClearCoat above 0.

#### DetailTiling

```luau
SurfaceAppearance.DetailTiling: number
```

How many times the DetailMap repeats over one copy of the other maps.

#### DetailStrength

```luau
SurfaceAppearance.DetailStrength: number
```

How strongly the DetailMap shows: 0 not at all, 1 as painted, up to 2.

#### Tiling

```luau
SurfaceAppearance.Tiling: Vector2
```

How many times as often the maps repeat, across and down: `Vector2.new(2, 2)` repeats them twice as often. On a Part, on top of its TileSize.

#### Offset

```luau
SurfaceAppearance.Offset: Vector2
```

Shifts the maps across and down, in copies of the texture: `Vector2.new(0.5, 0)` moves them half a copy across.

#### TextureRotation

```luau
SurfaceAppearance.TextureRotation: number
```

Turns the maps, in degrees, about the middle of a copy of the texture (after Tiling and Offset). The normal map turns with them, so bumps stay lit the right way.

