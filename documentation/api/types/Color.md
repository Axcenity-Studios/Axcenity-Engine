---
description: "A color, with each channel from 0 to 1."
---

# Color

A color, with each channel from 0 to 1.

### Properties

#### R

```luau
Color.R: number
```

Red, from 0 to 1.

#### G

```luau
Color.G: number
```

Green, from 0 to 1.

#### B

```luau
Color.B: number
```

Blue, from 0 to 1.

### Functions

#### Lerp

```luau
Color:Lerp(goal: Color, alpha: number): Color
```

The color `alpha` of the way from this one to `goal` (0 is this one, 1 is `goal`).

#### ToHSV

```luau
Color:ToHSV(): (number, number, number)
```

Hue, saturation and value, each from 0 to 1, as `Color.fromHSV` takes them.

#### ToHex

```luau
Color:ToHex(): string
```

Six lowercase hex digits without a `#`, such as `"ff8000"`.

#### new

```luau
Color.new(r: number?, g: number?, b: number?): Color
```

A color from channels between 0 and 1. Left-out channels are 0.

#### fromRGB

```luau
Color.fromRGB(r: number?, g: number?, b: number?): Color
```

A color from channels between 0 and 255, as in most paint programs.

```lua
world.Sign.Color = Color.fromRGB(255, 200, 0)
```

#### fromHSV

```luau
Color.fromHSV(hue: number, saturation: number, value: number): Color
```

A color from hue, saturation and value, each from 0 to 1. Hue goes round the color wheel from red (0) through green (1/3) and blue (2/3) back to red (1).

```lua
-- Cycle a part through the rainbow.
local hue = 0
while true do
	hue = (hue + 0.01) % 1
	world.Disco.Color = Color.fromHSV(hue, 1, 1)
	task.wait()
end
```

#### fromHex

```luau
Color.fromHex(hex: string): Color
```

A color from six hex digits such as `"#ff8000"` or three such as `"#f80"`, with or without the `#`.

