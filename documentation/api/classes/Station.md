---
description: "A station on a railway (a TerrainPath with a Track surface): its platforms, the railway's own kind (surface, underground under a vault, or raised under a canopy, as its StationStyle says), beside the tracks nearest its Position, or of its Railway, their middle level with where it was put."
---

# Station

```luau
Instance.new("Station")
```

A station on a railway (a TerrainPath with a Track surface): its platforms, the railway's own kind (surface, underground under a vault, or raised under a canopy, as its StationStyle says), beside the tracks nearest its Position, or of its Railway, their middle level with where it was put. A railway takes as many stations as fit along it, each at least 10 m from its ends and 30 m from the next; one put too near another says so. A Train stops at each in turn, the railway's own station too, opening its doors on the side its platforms stand on, and a TransitLine's stop can be any of them. Its parts are made again whenever its settings or its railway change and are never saved.

It also has every member of [Instance](Instance.md).

### Properties

#### Position

```luau
Station.Position: Vector3
```

Where it was put, in units: its platforms' middle is level with the point on the railway's line nearest here, beside its tracks.

#### StationName

```luau
Station.StationName: string
```

The name its name boards show, and a line's stops and announcements read. Empty by default: no boards.

#### Platforms

```luau
Station.Platforms: any
```

Which sides of the tracks its platforms stand on (Enum.StationPlatforms), seen from where the railway starts: Both (the default), Right or Left.

#### PlatformLength

```luau
Station.PlatformLength: number
```

How long its platforms are, in units (a unit is 0.35 m): 400 (140 m, six metro cars) by default. Shorter where the railway's ends or another station leave less room.

#### PlatformCanopy

```luau
Station.PlatformCanopy: any
```

A canopy over its platforms' middle (Enum.TerrainPathPlatformCanopy): None (the default), Modern steel, or Traditional cast iron and slate.

#### Railway

```luau
Station.Railway: Instance?
```

The TerrainPath with a Track surface it stands beside. Nil (the default) takes the railway nearest its Position.

#### CanCollide

```luau
Station.CanCollide: boolean
```

If true (the default), its platforms and walls are solid.

