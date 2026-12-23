# Gaea2 Knowledge Base

> Node usage, workflow patterns, property values and file-format details observed in real
> Gaea2 projects.

The numbers come from 31 projects analysed for the original Python server: 21 official
examples and 10 user terrains (`Level1` to `Level10`), 374 nodes and 440 connections in
total. They describe what those projects do, not limits that Gaea2 enforces. The server's
schema tables, suggestions and analysis heuristics (`src/schema.rs`, `src/analysis.rs`) are
based on this page and on QuadSpinner's
[node reference](https://github.com/QuadSpinner/Gaea2-Docs); where the published labels and
the files disagree, the files win.

## Node usage

| Node | Count | Node | Count |
|------|-------|------|-------|
| SatMap | 50 | Height | 14 |
| Combine | 48 | ColorErosion | 12 |
| Erosion2 | 31 | Crumble | 11 |
| TextureBase | 20 | Rivers | 10 |
| Adjust | 18 | FractalTerraces | 10 |

### What follows what

Share of a node's outgoing connections:

| Node | Followed by |
|------|-------------|
| Mountain | Erosion2 (80%) |
| Canyon | Stratify or Sandstone |
| Ridge | Erosion2 or Outcrops |
| Island | Adjust (67%), Blur (33%) |
| Crumble | Erosion2 (82%) |
| Erosion2 | Rivers (26%), TextureBase (23%), ColorErosion (19%), Height (13%) |
| Weathering | Combine (56%) |
| TextureBase | SatMap (95%) |
| SatMap | Combine (64%), ColorErosion (14%), Mixer (10%) |
| Combine | Combine (29%), Shear (21%), Weathering (10%) |
| Adjust | Combine (56%), Blur (33%) |

## Workflow patterns

The common order is base shape, erosion, detail, then color.

| Pattern | Chain |
|---------|-------|
| Slump terraces (most common, 9 occurrences) | Slump -> FractalTerraces -> Combine -> Shear, then an erosion chain |
| Mountain with rivers | Mountain -> Erosion2 -> Rivers -> Adjust -> TextureBase -> SatMap |
| High mountain peak | Mountain -> Erosion2 -> Sandstone -> TextureBase -> SatMap -> ColorErosion |
| Mesa | Mountain -> Erosion2 -> Sandstone -> TextureBase + Autolevel -> Combine -> SatMap |
| Canyon, layered | Canyon -> Stratify -> Outcrops -> SatMap |
| Canyon, eroded | Canyon -> Sandstone -> Stratify -> Erosion2 -> TextureBase -> SatMap |
| Canyon with water | Canyon -> Erosion2 -> HydroFix, with Sea for water bodies |
| Volcano, from a gradient | RadialGradient -> Erosion2 x3 -> Fold -> Erosion2 -> TextureBase -> SatMap -> ColorErosion |
| Volcano, from the node | Volcano -> Combine -> Thermal2 -> Erosion2 -> Weathering -> SatMap |
| Volcano with flank (Level1) | Volcano (Surface `Eroded`) + MountainSide (Detail 0.25) -> Combine |
| Terraced erosion | Erosion2 -> Terraces -> Erosion2 -> Rivers |
| Stratified rock | Sandstone -> Stratify -> Stratify -> SlopeBlur |
| Debris flow | Height -> Debris -> Debris -> Combine |
| Water-carved detail | Erosion2 -> Rivers -> Adjust -> Height -> Combine |
| Island mask | Island -> Adjust (Invert) -> Blur -> Combine `Input2` |
| Height compositing | Height (Range) -> Combine `Mask` -> Weathering |
| Color blending | TextureBase -> 2 or 3 SatMaps -> Combine (color) -> Height mask -> Combine |

Other observations:

- Rivers always comes after Erosion2. Terraces or Crumble precede the erosion, never both.
- Cliff scenes start from MountainSide.
- Final touches are Weathering (Level7, Level8), Perlin or Dusting (Level10).
- Chains of more than three erosion nodes are rare; the Volcano example uses four.
- Rivers' `Rivers` output usually feeds an Adjust as a mask, `Surface` adds detail, `Depth`
  is rarely used and `Direction` never is.
- Water masks (from Sea or Rivers) can drive the placement of Trees.

## Property values

"Examples" are the official projects, "Levels" the ten user terrains.

| Node | Examples | Levels |
|------|----------|--------|
| Mountain | Scale 0.5 to 0.847, Height 2.26 to 2.96, Style `Old` or default, Bulk mostly `High` | |
| Slump | | Scale 0.15 to 0.5 |
| Island | | Size 0.11 to 0.86 |
| FractalTerraces | | Spacing 0.1 to 0.37 |
| Terraces | | NumTerraces 10 to 223 |
| Shear | | Strength 0.025 |
| Crumble | | Duration 0.5, Strength 0.87 |
| Blur | | Radius 0.016 to 0.036 |
| Adjust | | Multiply 2.4 to 2.6 |
| Combine | Ratio 0.5 to 0.684, Mode includes `Difference` | Ratio 0.17 to 0.5 (1.0 for the main color blend), Mode `Add` for Slump + FractalTerraces |
| Height | Range X 0.0 to 0.446, Y 0.07 to 0.567, Falloff 0.15 | Falloff 0.006 to 0.3 |
| Sandstone | Passes 1 to 4, Iterations 10, Spacing 0.1 to 0.809, Intensity 0.5, Tilt 0.229 to 0.688, Chaos 0.056 to 0.323, Chipped true with Chipping 0.45 | |
| TextureBase | Slope 0.143 to 0.680, Scale 0.113 to 0.920, Soil 0.371 to 0.683, Patches 0.04 to 1.0, Chaos 0.1 to 1.0 | Scale 0.15 |
| ColorErosion | TransportDistance 0.5 to 1.445, SedimentDensity 0.871 to 1.0, Blend 0.5 to 1.0, ColorHold 0.5 to 1.0 | |

### Erosion2

| Property | Examples | Levels |
|----------|----------|--------|
| Duration | 10 to 74 | 1.6 to 10.3 |
| Downcutting | 0.018 to 0.697 | |
| ErosionScale | 141 to 16897 | 15620.922 |
| Shape | 0.2 | 0.42 |
| ShapeSharpness | 0.3 to 0.6 | 0.6 |
| ShapeDetailScale | 0.017 to 0.611 | 0.25 |
| SuspendedLoadDischargeAmount | 0.0 to 1.0 | |
| SuspendedLoadDischargeAngle | 24 | |
| BedLoadDischargeAngle | 15 | |
| CoarseSedimentsDischargeAngle | 10 to 35.5 | |

In multi-pass erosion the early passes use a long Duration (40 to 74) with low Downcutting
(0.05 to 0.25), the later ones a short Duration (10) with varied Downcutting (0.01 to 0.7).
Mesas use strong initial Downcutting (0.6 to 0.7) and 3 to 4 Sandstone passes. Build time and
memory grow with Duration.

### Rivers

- Low Headwaters (3 to 4) go with high Downcutting (0.7 and up), high Headwaters (200 and up)
  with low Downcutting (0.3 and below).
- RiverValleyWidth rises with Water.
- Build time and memory grow with Headwaters.

### SatMap

- Terrains use two or three SatMaps, one of them usually with `Reverse: true`.
- Library pairs: Green + Blue (vegetation, water), Rock + Green (mountains), Rock + Sand
  (arid), Sand + Color (desert); Blue leads on coasts, Rock with high item numbers on volcanoes.
- LibraryItem values such as 81, 176, 240 and 569 occur.
- `Enhance` is `Autolevel` or `Equalize`.

### Seeds

Seeds range from 3 to 64213. The Levels keep the seeds of related nodes in sync through a
bound variable (see [Variables and bindings](#variables-and-bindings)).

## File format

`.terrain` files are Json.NET documents: objects carry an `$id`, arrays are
`{"$id": .., "$values": [..]}`, and back-references are `{"$ref": "<id>"}`. Empty objects
still carry their `$id` (`{"$id": "72"}`).

**Property names are PascalCase without spaces** (`RockSoftness`, `SnowLine`,
`SettleDuration`). Gaea2's interface and its published reference show labels with spaces.
A label is not always the property name: "Terraces" on the Terraces node is `NumTerraces`.

### Nodes

Node ids are unique integers and need not be sequential (183, 668, 427, ...). Besides their
own properties, nodes may carry:

| Property | Values |
|----------|--------|
| `NodeSize` | `Small`, `Standard`, `Compact` |
| `IsMaskable` | `true` on most nodes |
| `IsLocked` | locks the node in the editor; often set on the last Combine or Weathering |
| `PortCount` | on nodes with a variable number of ports, such as Combine (2) |
| `RenderIntentOverride` | `Color` or `Height`; `Color` on every Combine that blends colors |
| `X`, `Y` | placement of the shape on the terrain, 0 to 1 (0.5 is the centre) |
| `Range` | `{"$id": "103", "X": 0.877, "Y": 1.0}`, with an `$id` of its own |

`Position` is the place in the graph editor, around 25000.

### Ports and connections

Port types are `PrimaryIn`, `In`, `PrimaryOut` and `Out`; a connected input also gets
`, Required`. There is no separate connection list: a connection is a `Record` inside the
receiving input port.

```json
{
  "$id": "31", "Name": "In", "Type": "PrimaryIn, Required", "IsExporting": true,
  "Parent": {"$ref": "28"},
  "Record": {"$id": "32", "From": 183, "To": 668, "FromPort": "Out", "ToPort": "In", "IsValid": true}
}
```

| Node | Ports seen besides `In` and `Out` |
|------|-----------------------------------|
| Rivers | in `Headwaters`, `Mask`; out `Rivers`, `Depth`, `Surface`, `Direction` |
| Sea | out `Water`, `Shore`, `Depth`, `Surface` |
| Erosion2 | out `Flow`, `Wear`, `Deposits` |
| Crumble | out `Wear` |
| FractalTerraces, Stratify | out `Layers` |
| Combine | in `Input2`, `Input3`, ..., and one or more `Mask` |
| Mixer | up to 6 ports, each layer with its own mask |

### Modifiers

Nodes can stack modifiers (Height, Blur, Warp, Influence, Invert, Clamp) in `Modifiers`. A
Height modifier limits an effect to an elevation range.

### Exports

`SaveDefinition` holds `Node`, `Filename`, `Format` and `IsEnabled`. It is not limited to
Export nodes: the Levels put it on Rivers (water mask) and the final Combine, always as `EXR`.

### Variables and bindings

`Automation.Variables` maps names to values, and `Automation.Bindings` ties node properties
to them:

```json
{"Variables": {"949_Seed": "58"},
 "Bindings": [{"Node": 949, "Property": "Seed", "Variable": "949_Seed"}]}
```

### Editor state

- `SelectedNode` is the current selection; `LockedNode` pins the viewport, usually to the
  final node.
- Groups and graph tabs use named colors: `Brass` (default), `Steel`, `Copper`.
- Draw nodes store their strokes as arrays of points with pressure.
- The usual preview resolution is 1024 and the bake resolution 2048.
