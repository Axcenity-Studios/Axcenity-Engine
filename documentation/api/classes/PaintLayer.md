---
description: "Inside a SurfacePaint: one material it paints with (a built-in Material, a material file or your own texture maps, with a tint and tiling)."
---

# PaintLayer

```luau
Instance.new("PaintLayer")
```

Inside a SurfacePaint: one material it paints with (a built-in Material, a material file or your own texture maps, with a tint and tiling). The first PaintLayer is layer 1, the next layer 2, and so on.

It also has every member of [Instance](Instance.md).

### Properties

#### Material

```luau
PaintLayer.Material: EnumMaterial | "Plastic" | "SmoothPlastic" | "Wood" | "WoodPlanks" | "Marble" | "Granite" | "Concrete" | "Slate" | "Brick" | "Fabric" | "Sand" | "Metal" | "Glass" | "Neon" | "Ice" | "Rubber"
```

The built-in material it paints with (Brick, Plaster, Slate...), unless MaterialVariant or ColorMap is set.

#### MaterialVariant

```luau
PaintLayer.MaterialVariant: string
```

A material file in the project, such as "assets/materials/moss.material.json", painted in place of Material. Empty for none.

#### Color

```luau
PaintLayer.Color: Color
```

Tints the layer's textures, or is its color without them.

#### ColorMap

```luau
PaintLayer.ColorMap: string
```

The layer's own color texture, relative to the project folder, used in place of Material. Empty means none.

#### NormalMap

```luau
PaintLayer.NormalMap: string
```

The layer's normal map. Empty means none.

#### RoughnessMap

```luau
PaintLayer.RoughnessMap: string
```

The layer's roughness map. Empty means none.

#### MetalnessMap

```luau
PaintLayer.MetalnessMap: string
```

The layer's metalness map. Empty means none.

#### AmbientOcclusionMap

```luau
PaintLayer.AmbientOcclusionMap: string
```

The layer's ambient occlusion map. Empty means none.

#### HeightMap

```luau
PaintLayer.HeightMap: string
```

The layer's height map: light is high. Where layers meet, the higher one shows through first.

#### Metalness

```luau
PaintLayer.Metalness: number
```

0 to 1: how metallic the layer is, without a metalness map.

#### Roughness

```luau
PaintLayer.Roughness: number
```

0 to 1: how rough the layer is, without a roughness map.

#### NormalStrength

```luau
PaintLayer.NormalStrength: number
```

Scales the normal map's bumps.

#### NormalMapDirectX

```luau
PaintLayer.NormalMapDirectX: boolean
```

True for a DirectX-style normal map, whose green points down.

#### RoughnessChannel

```luau
PaintLayer.RoughnessChannel: EnumTextureChannel | "Red" | "Green" | "Blue" | "Alpha"
```

Which channel of RoughnessMap holds the roughness.

#### InvertRoughness

```luau
PaintLayer.InvertRoughness: boolean
```

Reads RoughnessMap as smoothness (1 minus the value).

#### MetalnessChannel

```luau
PaintLayer.MetalnessChannel: EnumTextureChannel | "Red" | "Green" | "Blue" | "Alpha"
```

Which channel of MetalnessMap holds the metalness.

#### AmbientOcclusionChannel

```luau
PaintLayer.AmbientOcclusionChannel: EnumTextureChannel | "Red" | "Green" | "Blue" | "Alpha"
```

Which channel of AmbientOcclusionMap holds the occlusion.

#### TileSize

```luau
PaintLayer.TileSize: number
```

Units one copy of the textures covers (8 by default, as a part's brick).

#### TextureRotation

```luau
PaintLayer.TextureRotation: number
```

Turns the textures on the part, in degrees.

#### AntiTiling

```luau
PaintLayer.AntiTiling: number
```

0 to 1: mixes in a larger, turned copy of the textures so repeats show less.

#### HeightBlend

```luau
PaintLayer.HeightBlend: number
```

0 to 1: how sharply it meets the layers under it where they have height maps.

