# fuSHion shape spec (version 1)

You describe the subject as simple shapes. The engine turns them into real
bricks, checks the build holds together, and renders it so you can compare it
with the source image. You never place individual bricks.

## Frame and units
- `+y` is up. The ground is the lowest point of the model.
- The subject's **front faces `-z`**. The viewer stands at `-z` looking toward
  `+z`, so `+x` is the viewer's right (the subject's left).
- Use any units you like, with real proportions: one unit up is as long as one
  unit across. A good habit is to make the subject about 20 units tall.
- The engine scales the model so its longest side is `resolution` studs, or
  picks the largest size that fits `budget` parts. One stud is 8 mm; bricks are
  9.6 mm tall, so the grid is finer vertically (plates are 3.2 mm).

## Top level
```json
{
  "version": 1,
  "title": "Red fox",
  "mode": "sculpture",          // sculpture | relief | scene
  "budget": 400,                // max parts (optional)
  "resolution": 24,             // longest side in studs (optional; overrides budget)
  "default_color": "Orange",    // for shapes without a colour
  "shapes": [ ... ],            // sculpture and scene
  "relief": { ... },            // relief only
  "base": { "color": "Dark Bluish Gray", "margin": 1, "plates": 1 },  // optional baseplate
  "faces": [ ... ],             // face plates on the front (see "Face plates")
  "notes": "free text you want to keep between rounds"
}
```

## Shapes
Every shape has `"shape"`, geometry fields, and optional `id`, `color`, `op`,
`rotate` and `mirror_x`. Shapes apply **in order**; later shapes win.

| shape | fields | notes |
|---|---|---|
| `box` | `center`, `size` | `size` is full width/height/depth |
| `ellipsoid` | `center`, `size` | spheres, heads, bodies |
| `cylinder` | `center`, `size`, `axis` (`x`/`y`/`z`, default `y`) | `size` along the axis is the length |
| `cone` | `center`, `size`, `axis`, `top_scale` (0–1) | tip points toward `+axis`; `top_scale` > 0 makes a frustum. Point it down with `"rotate": [180,0,0]` |
| `capsule` | `from`, `to`, `radius` | rods: legs, arms, tails, necks |
| `extrude` | `plane`, `points`, `depth` | polygon outline: `xz` footprint extruded along y; `xy` front silhouette extruded along z; `zy` side profile extruded along x |
| `group` | `at`, `rotate_y`, `scale`, `children` | move several shapes as one (scenes, repeated items) |

- `op`: `add` (default), `subtract` (carve away), or `paint` (recolour what is
  already there without adding volume; use for eyes, patches, stripes, logos).
  Paint is slightly enlarged so small details survive.
- `rotate`: `[rx, ry, rz]` degrees about the shape's centre (box, ellipsoid,
  cylinder, cone).
- `mirror_x: true` adds a copy mirrored across `x = 0`. Model symmetric
  subjects centred on `x = 0` and mirror ears, eyes, legs and arms.

## Colours
Use these names (or `#RRGGBB`, which snaps to the nearest one):
Black, White, Light Bluish Gray, Dark Bluish Gray, Very Light Bluish Gray,
Red, Dark Red, Orange, Bright Light Orange, Yellow, Bright Light Yellow,
Tan, Dark Tan, Light Nougat, Nougat, Medium Nougat, Reddish Brown, Dark Brown,
Brown, Lime, Medium Lime, Bright Green, Green, Dark Green, Olive Green,
Sand Green, Dark Turquoise, Medium Azure, Dark Azure, Medium Blue, Blue,
Dark Blue, Bright Light Blue, Sand Blue, Lavender, Medium Lavender,
Dark Purple, Magenta, Dark Pink, Bright Pink, Sand Red.

Printed builds also get **the picture's own colours**, named like `Picture 1 (6B7F3A)`: the
few dominant colours of this picture that the list above lacks (a muted olive, a greyish
tan), which the filament suggestions match to real spools. Use them for large areas, they
match the picture much better than the nearest LEGO colour. The list for this picture is
added at the end of this guide; `colour_of`, `colour_at`, `nearest_colour` and `bands(part,
"picture")` return them too, and a `#RRGGBB` snaps to them as well.

## Relief mode
A picture built lying flat, studs up. The top row of the picture is the far
edge, so the top view reads like the image.

Either draw it yourself:
```json
"relief": {
  "rows": ["..yy..", ".yyyy.", "yykkyy"],
  "legend": {"y": "Yellow", "k": "Black"},
  "heights": {"rows": {"rows": ["002200", "023320", "000000"]}},
  "base_plates": 1
}
```
or sample the source image directly and only choose the size and colours:
```json
"relief": {"source": "image", "width": 48, "max_colors": 8, "drop_background": true,
           "heights": {"luminance": {"max_plates": 3}}}
```
`drop_background` removes the region touching the picture's border that has
the border's colour (plain studio or sky backgrounds). Reliefs are reviewed
from the top and iso views only.
`heights` is `"flat"` (default), `{"rows": {"rows": [...]}}` with one character
per cell (`0`–`9`, then `a`–`z` = 10–35 extra plates), or
`{"luminance": {"max_plates": N}}`.

## Scene mode
Use `group`s for each object (a house, a tree, a car) and place them with
`at`. Add a `base` so everything stands on one baseplate. Keep objects
touching the ground or each other; floating pieces are reported as errors.

## Designing details
Replicate the picture as closely as you can. Bricks make the masses; every feature that
bricks can't capture (a flower, a petal, a leaf or fern frond, a stem, an eye, a nose, a
beak, a horn, an ear tip) becomes a printed **detail** that you design:
1. `design_detail` with a template (`list_details` shows them all with their parameters)
   or your own SolidCraft commands. Name it for what it is (`red_rose`, `owl_eye`).
2. Look at the picture it returns (iso, front, right, top). Check the shape, size and
   proportions against the source picture; change the parameters and design again until
   it reads right. A design is saved under its name; designing the same name replaces it.
3. Place it, as many times as the picture shows, with the spec's `details`. One design
   can be used many times in different colours.

**Flowers follow LEGO's Botanical bouquets** (10280 Flower Bouquet, 10313 Wildflower
Bouquet): each head is a hub with petals arranged around it, often in two layers offset
by half a petal, with a separate centre in a contrasting colour. Pick the species
template that matches the picture: `rose` (two layers of large cupped petals around a
spiral of small inner petals), `daisy` (one ring of rounded petals around a round
yellow centre), `aster` and `gerbera` (many narrow petals in concentric rings), `poppy`
(four large cupped petals, flat dark centre), `cornflower` (a ring of trumpet florets),
`spike` for snapdragon, lupin, lavender and larkspur (rings of florets stacked up a stem,
smaller toward the tip), `umbel` for cow parsley, and `fern` / `leaf` for foliage. Count
the petals in the picture and match them; match each flower's colour and its size
relative to the rest of the model (a LEGO rose head is about 32 mm, a daisy about 16 mm;
1 stud = 8 mm). A head can stand on its own `stem_height`; tall stems are thin, so keep
them short on a model that will be handled. Flowers in a vase go on printed stems
instead: see "Bouquets" below.

## Details (printed parts)
Bricks can't make a petal, an eye, a beak or a leaf. For features like these, design a
printed **detail** part first (see "Custom printable parts" below), then place it with
`details`:
```json
"details": [
  {"design": "daisy", "at": [0, 14, -2], "turn": 0, "color": "White",
   "colors": {"centre": "Yellow", "stem": "Green"}},
  {"design": "leaf", "at": [1.5, 9, -1], "turn": 1, "color": "Green"}
]
```
A detail is a **kit** of separately printed parts, like LEGO's botanical flowers: petals
clipped onto a hub, a centre pressed in, a stem, leaves. Each part has a colour **role**
(`main`, `centre`, `stem`, `leaf`, `pupil`…; the design lists its own). `color` sets the
`main` role; `colors` sets any others, and roles left out keep the design's defaults.
So one design serves a red rose and a yellow rose. An unknown role is an error that lists
the design's roles.
- `design`: the name of a design you made. An unknown name is an error that lists the
  designs that exist.
- `at`: where the centre of the detail's base should sit, in the same units as the
  shapes (relief: `[column, plates, row]` from the picture's top left). The engine puts
  it on the highest surface of the model under its base at or below that height.
- `turn`: quarter turns about the vertical axis (0–3). `color`: the `main` role,
  defaulting to `default_color`. `colors`: other roles by name.
- A detail must sit on the model's top surface, not overlap it or another detail. Only
  what its parts really fill counts: a leaf's blade can rise over a pot's rim as long as
  it clears it. Its base must cover at
  least two studs in a row, since a fused stud can't stand alone. The report warns when
  a detail is skipped, or has no stud under its base and would fall off.

## Face plates: faces, masks, leaf faces, emblems
A face drawn on flat art (a mask, leaf-shaped eyes, a cheek, a badge, an emblem) is not
painted into bricks: it becomes a **face plate**, a flat printed plate (about 4 mm thick,
its front softly pillowed) that plugs onto **side studs** on the front of the printed
body, like the leaf mask of a hand-made "Leaf Sprout" figure. Draw each plate's outline on
the body's front plane; the engine finds side studs behind it and adds them to the bricks.
```json
"faces": [
  {"name": "leaf_upper_left", "color": "Green", "layer": 1,
   "outline": [[-0.4,13.2],[-1.6,15.6],[-4.2,16.0],[-5.8,14.2],[-5.2,11.6],[-2.6,10.8]],
   "lines": [{"points": [[-4.6,13.4],[-3.4,12.8],[-2.0,13.2]], "width_mm": 1.0},
             {"points": [[-0.8,12.0],[-3.0,13.6],[-5.0,14.8]], "width_mm": 0.6, "depth_mm": 0.4}],
   "dots": [{"at": [-4.4,15.0], "diameter_mm": 1.6, "raised": true}]},
  {"name": "nose", "color": "Bright Light Yellow", "outline": [[-0.6,12.0],[0.6,12.0],[0.6,13.2],[-0.6,13.2]]}
]
```
- `outline`: a closed polygon of `[x, y]` points on the front plane, in the shapes' units
  (`x` across, the viewer's right; `y` up). Draw it the size and place it has in the
  picture. Use 8–30 points for round shapes; it must not cross itself.
- `layer`: `0` (default) lies on the body. `1` lies **over** layer-0 plates: it stands
  forward by their thickness on bosses, so it may overlap them (upper leaves over lower
  ones). Plates in the same layer must not overlap.
- `lines`: grooves engraved in the front: veins, closed-eye arcs, a mouth, brows.
  Polylines in the same units; `width_mm` (default 0.8) and `depth_mm` (default 0.6).
  Points off the plate are left out.
- `dots`: `at`, `diameter_mm` (default 1.6), `raised` (default false: a sunk dot).
- `thickness_mm`: 3.6–10 (default 4). `color`: default `default_color`.
  `facing`: only `"front"` for now.
- A plate needs a side stud behind it: a socket (6.9 mm across, plus a 1 mm rim) must fit
  inside its outline over the body's front, at a stud's centre 4 mm under the top of a
  course. Plates under about 8 mm across can't hold one; a small round plate (a nose, a
  button, about 9–10 mm across) is moved up to 6 mm onto the nearest stud. A plate bigger
  than 64 mm on a side is refused. Each plate's back sits on the frontmost part of the body
  behind it (the engine fills a round front out flat behind the plate), so a body whose
  front is already **flat** where plates go looks best from the side.
- The report says how many plates were hung on how many side studs, and why any plate
  was left off. Plates print face up and go on in the last step.
- **Character figures from flat art** (a cartoon sprite, a mascot) should be shallow:
  only about 2 studs (16 mm) deep, with a flat front for the face plates, rather than round;
  the plates then stand a stud or more in front of that on their side studs (the Leaf Sprout
  kit is 2 studs deep, which is why its side view reads right).

## Bouquets: stems, heads and leaves
Flowers in a vase are built like LEGO's Botanical bouquets: every flower is a printed
**stem** (one long piece, printed flat) plugged into a printed **hub** on the vase top,
with its **head** pushed onto the stem's tip and **leaves** clipped on along it.
- Build the **vase** from body shapes: a solid or thick-walled cylinder (or box) with a
  flat top. The hub sits on the studs of that top, so leave it flat and at least 3–4
  studs across where the stems come out.
- Put **every flower on a stem** in `bouquet`. Never build stems from bricks, and don't
  pile a brick mound for flowers to sit on.
- Heads and leaves need **stem mounts**: a bar hole under a head, a clip on a leaf. Use
  the stem versions of the templates; a design without a mount is refused with a note
  to make one.
- **Size heads to the model**: a rose about 6–8 studs (48–64 mm) across in a bouquet 30
  studs wide, smaller flowers in proportion. Tiny heads on long stems look wrong.
- **Fan the stems out**: the tallest in the middle, others leaning out around it, tips
  spread so heads don't overlap. Place the tips; **leave `bend` out**: the engine bends
  each stem so its head bows out toward the viewer (about 45° from upright), keeps heads,
  leaves and stems clear of each other, and leans stems less at the hub where their holes
  would crowd. Give `bend` only to force a shape. A stem must print in one piece, so keep
  each at most **240 mm** (30 studs) from the vase top to its head; longer ones are
  shortened. Heads far out at the sides and low face sideways: put such tips a little
  forward (`-z`) or higher.
- A fan that leans to one side can tip the vase: the report says so. Give the vase a
  wider or solid base, or lean the stems less.
- **Each flower brings its own stem**, as in LEGO's bouquet: the head design suggests
  one, and `"style": "auto"` (the default) uses it. A daisy comes as a forked sprig of
  three heads, lavender as a brown stem branching into sprigs each tipped with a spike, a
  snapdragon as a stalk with buds along the top, grass as a headless fan of blades. So one
  stem entry can carry several heads: count them against the picture.
- To change a stem's look, write the style out: `"style": {"name": "daisy sprig",
  "diameter": 4, "color": "Green", "head_on_tip": true, "branches": [{"at": 0.6,
  "angle": 30, "length": 0.3, "bend": -10, "head": true}], "leaves": [0.3]}`. `at` and
  `length` are fractions of the stem; `angle` and `bend` degrees; a branch ends in a head
  (`"head": true`), a `tip` (`{"kind": "bud" | "blade", "length": mm, "width": mm}`) or
  nothing. `head_on_tip: false` leaves the main stem's end to its `tip` (lavender, grass).
  `branch_heads: ["daisy_white", "daisy_pink"]` varies the heads on branches.
  Headless stems (grass) take `"head": null` and `"tip_shape": {"kind": "blade", …}`.
- Branches stay in the stem's plane, since the whole stem prints flat as one piece; the
  engine turns that plane so branches fan toward the viewer and sideways, away from other
  stems. A whole stem must lie within 240 × 200 mm flat; the report gives the largest.
- Leaves: leave `leaves` out and a stem gets its style's suggested leaves (with a leaf
  design named `leaf`), each placed where it touches nothing, or left off with a note.
  `"leaves": []` means none. Listed leaves start where you put them and move a little
  (up or down the stem, turned about it) if they would touch something.

```json
"resolution": 30,
"shapes": [{"shape": "cylinder", "center": [0, 4, 0], "size": [8, 8, 8], "color": "Sand Blue"}],
"bouquet": {
  "hub": [0, 8, 0],
  "stems": [
    {"head": "peach_rose", "tip": [0, 26, 1], "head_color": "Coral",
     "leaves": [{"design": "leaf", "at": 0.35, "side": 90}]},
    {"head": "peach_rose", "tip": [-7, 22, -2], "leaves": []},
    {"head": "white_daisy", "tip": [7, 21, -3], "spin": 20,
     "head_colors": {"centre": "Yellow"},
     "leaves": [{"design": "leaf", "at": 0.5, "side": -90, "color": "Dark Green"}]},
    {"head": "peach_rose", "tip": [2, 19, 7]},
    {"head": "lavender", "tip": [-4, 24, 5]},
    {"head": null, "tip": [9, 14, 2], "tip_shape": {"kind": "blade", "length": 40, "width": 5},
     "style": {"name": "grass", "diameter": 3.5, "color": "Bright Green", "head_on_tip": false,
               "branches": [{"at": 0.3, "angle": 20, "length": 0.5, "tip": {"kind": "blade", "length": 30, "width": 5}}]}}
  ]
}
```
- `hub`: the centre of the vase's top, in the shapes' units. The hub goes on the highest
  surface there.
- Each stem: `tip` is where its head sits (shapes' units); `head` a design or `null`;
  `bend` degrees (leave it out: chosen so the head faces the viewer; 0: straight); `color` the
  stem's (default: its style's, else Dark Green); `style`, `branch_heads`, `tip_shape` as
  above; `head_color` and `head_colors` (by role) the head's;
  `spin` degrees to turn the head about the stem (by default its front faces the viewer,
  `-z`); `leaves` (left out: the style's; `[]`: none), each a `design` clipped `at` a
  fraction (0–1) of the stem from its base, turned `side` degrees around the stem
  (0: outward), `color` default Green.
- `resolution` measures the whole bouquet, vase and stem tips together.
- The report lists the stems ("Stems: 7 (longest 182 mm)…") and the hub's holes; build
  the vase, put on the hub, then plug in the stems by hole number.

## Building for 3D printing
When the model is built for printing, every brick is designed for its place: same-colour
areas merge into bricks of any shape up to 8 × 8 studs. A feature only one stud wide in
both directions (a 1 × 1 pole, a single-stud nub) can't be held, because its stud would
stand alone. Make thin parts at least two studs long along one direction, or use a
detail.

Surfaces are smooth in print mode: where a brick's outside is exposed, it is cut to the
true shape you described (a dome is a dome, a back is rounded), not stair-stepped. Studs
appear only where another part sits; exposed tops are smooth. So describe the real
curves with ellipsoids, cones and capsules instead of approximating them with boxes.
Anything that overhangs more than 45° (the underside of a ball, a jutting chin) keeps
its true shape, but its bricks are flagged as needing supports when printed. Where you
have a choice, let shapes sit on their widest part (a dome rather than a ball, a head
resting on the body rather than hanging off it).

## Designing in Blender (figures, mascots, characters from flat art)
For a character or figure, design it as a short Python script with the `design_in_blender`
tool instead of writing the spec by hand. You draw the way a hand-made generator does:
outlines traced from the picture, extruded into a shallow body, face plates over its front.
Blender renders the design beside the picture, at the same scale and laid over it, and the
script writes the spec for you. Then `brickify_preview` packs it into printable bricks:
split-fit connectors everywhere, and bricks cut to your curved outlines.

```python
from fushion_design import *
# Real size first: 165 mm from the feet to the highest point. Give the picture's pixel
# rows of the top and of the feet, and its centre column, then trace in picture pixels.
setup("Sprite", height_mm=165, top_px=12, bottom_px=520, centre_px=256, default_colour="Tan")
torso = px_path((200, 230), [((260, 220), (320, 240), (318, 330)),   # cubic Beziers:
                             ((316, 420), (290, 470), (256, 470)),   # (control, control, end)
                             ((210, 470), (196, 420), (194, 330)),
                             ((192, 280), (190, 240), (200, 230))])
body("torso", torso, front=-14, back=14)                # mm; the front faces -y
body("arm_l", px_path([(196, 300), (120, 260), (112, 270), (190, 340)]), front=-8, back=8)
body("arm_r", mirror(px_path([(196, 300), (120, 260), (112, 270), (190, 340)])), front=-8, back=8)
bands("torso", "picture", choices=["Tan", "Dark Tan"])  # stripes by 9.6 mm course, as the picture
outline = px_path((256, 150), [...])
leaf = plate("leaf_left", outline, colour_of(outline), layer=1)  # the picture's colour there
groove(leaf, px_path((210, 140), [((220, 150), (240, 150), (250, 138))]), width=1.3)  # closed eye
groove(leaf, px_path((250, 160), [((230, 150), (215, 140), (200, 130))]), width=0.6)  # vein
plate("nose", circle(px(256, 165), 5.5), "Light Nougat", layer=2)
```

Kit (millimetres, `x` the viewer's right, `z` up from the ground, the front toward `-y`):
- `setup(title, height_mm, top_px, bottom_px, centre_px, default_colour)`; `px(u, v)` maps a
  picture pixel to mm; `px_path(start, [(c1, c2, end), ...])` traces cubic Beziers in pixels
  (or `px_path([points])` a polygon); `bezier`, `circle(centre, r)`, `ellipse(centre, rx, rz,
  turn_deg=)`, `mirror(points)` work in mm.
- `body(name, outline, front, back, colour)`: the outline extruded from `y = front` to
  `y = back`. Bricks fill it and are cut to its curves. `box`, `ellipsoid`, `cylinder`,
  `cone`, `capsule` add round masses (centre `(x, y, z)`, size `(x, y, z)`); `op="subtract"`
  carves.
- `bands(part, colours, start_course=, end_course=)`: colours by course, cycling; or
  `bands(part, "picture", choices=[...])`: each course the choice nearest the picture there
  (the picture's stripes, behind face plates ignored); add `across=True` and each course also
  changes along its width, a stud at a time, where the picture clearly does (a lighter
  belly, darker sides). `paint(name, outline, colour)` recolours a patch.
- `colour_of(outline)` / `colour_at(point)`: the palette colour nearest the picture inside an
  outline or around a point (background and ink left out). Colour parts and plates with it
  instead of guessing names.
- `plate(name, outline, colour, layer=0, thickness=4)`: a face plate; `groove(plate, points,
  width, depth)` engraves a line; `dot(plate, at, diameter, raised)`.

How to design (this is how the hand-made reference kit was drawn in one go):
1. **Fix the size and trace the silhouette before anything else.** Set `height_mm` to the
   real figure (a desk figure is 120-180 mm). Mark the landmarks in pixels: the top and low
   points of the crown or hair, the outer edges of the face, the arm tips, the waist, the
   feet and the gap between them. Keep figures from flat art shallow: two studs, 16 mm, deep (`front=-8, back=8`).
2. **Trace each body part's own outline** with Beziers: the head or crown with its real
   sweep and points, the torso tapering to the waist, the arms at their real angle (raised
   arms point up), the feet as separate short pieces. Never fall back to a box or a grid
   where the picture has a curve; bricks follow your curves.
3. **Draw a face or mask as one composition**, then split it into plates around a shared
   hub: the bigger front pieces in a higher layer over the smaller ones behind (`layer=1`
   over `layer=0`); neighbours in one layer may touch (they are trimmed apart at the seam).
   Eyes, closed eyelids and mouths are their own `groove`s, wider (1.2-1.6 mm) than veins
   or texture (0.5-0.8 mm), so the expression reads first.
4. **Small details at the hub** (a nose, a button) go in `layer=2`, at least 9-10 mm across;
   the plates under them are notched for their mount automatically.
5. **Colour from the picture**: `colour_of` for every part and plate (check that a front
   and a back piece of a face come out as distinct shades, and choose by hand where a tiny
   feature like a nose samples badly); `bands(part, "picture", across=True)` for every
   body (add `choices=[...]` to limit the colours); the picture shades its bodies side to side
   as well as by course, and a flat colour per course loses that. Printed builds can use every colour listed above and
   the picture's own `Picture N` colours; let `colour_of` choose, don't pull a bright LEGO
   green or tan over a picture that is muted.
6. **Check every run**: the user picks the figure's height (it replaces `setup`'s), and each
   run reports `silhouette.match` (how much of the picture's subject and your front
   coincide) with the `worst_bands` where the outlines part, plus a difference panel (red:
   picture only, blue: design only). Fix the worst bands first (arms at the wrong angle, a
   crown without its sweep, a torso that doesn't taper) and run again until the match is
   at least 0.85. Then `brickify_preview` and read its report: every plate must be mounted
   (a plate "left off" needs moving or enlarging).

## How to work
1. Look at the image. Pick the mode. Note the 3–6 features that make the
   subject recognisable (silhouette, proportions, colour regions, eyes).
2. Block the big masses first (body, head), then limbs, then paint details.
   Design printed details for features bricks can't make (flowers, petals, leaves,
   eyes, beaks) and place them with `details`. A face, mask, leaf faces or an emblem on
   a figure's front go on as `faces` (face plates), with eyes, veins and mouths as their
   `lines`, not as painted bricks.
3. Build, then read the report and the rendered views next to the image.
   Check silhouette, proportions, key features and colour regions, in that
   order. Fix the spec, not individual bricks.
4. Stop when it reads clearly, or after four rounds.

## Report terms
- **floating**: parts not connected to the ground. Make the shapes overlap
  or touch, or add a support.
- **weak joint**: a group of parts held by a single stud. Thicken the neck,
  overlap more, or widen the contact.
- **off balance**: the centre of mass is outside the footprint. Widen the
  base, add a stand or a baseplate.
- **no effect**: a shape was too small to show at this size. Make it bigger
  or raise the resolution.

## Custom printable parts
When the report lists a custom part candidate (a colour never produced, a
rare part) or a shape no catalog part can make, design a printable part:
- `make_custom_part` with a template: `{"kind":"box","w":2,"d":4,"plates":3}`,
  `{"kind":"slope45","w":2,"d":3,"plates":3}`, `{"kind":"curve","w":1,"d":3,"plates":3}`
  or `{"kind":"footprint","cells":[[0,0],[1,0],[1,1]],"plates":3}`. Sizes are
  studs and plates; slopes fall toward -Y. Every part has fused studs (Slant
  3D's v2 stud reshaped to fit standard bricks): each row's studs are joined in
  pairs, and an odd run of 3 or more gets one triple as near its middle as it
  can go (3 = T, 5 = P+T, 7 = P+T+P, 9 = P+P+T+P), with a leaf-spring fin on
  each end lobe that presses the wall of the brick on top by 0.15 mm (it is
  freed by a hooked slot and a pocket in the top that follows the fin 0.25 mm
  out, showing as a thin even gap around it). A stud
  can't stand alone in its row, so a 1×1 (or a 1-wide slope, or a footprint
  that leaves a lone stud whichever way its rows run) is refused: use a real
  part. Bricks pushed onto a custom part must start and end on a pair or triple,
  never between its studs (their wall would land on a waist). 1-wide parts have
  no pins: the fins of the brick below grip their walls. The profile is
  `StudProfile::fused`: 1.4 mm top, centre ribs, 0.2 mm bottom chamfer, 0.4 mm
  rounded vertical edges. `compliant_stud` is accepted and ignored. Not yet
  settable through `make_custom_part`: `wall_ribs` (off by default; on fused
  bricks only on the end walls, two 0.6 mm ribs per stud centred 1.7 mm either
  side of it, 0.80 mm proud, pressing a Ø4.8 stud from below by 0.05 mm, so the
  fins of a brick below turned 90° meet them by at most 0.06 mm) and
  `edge_radius`.
- `make_custom_part_from_commands` for anything else, written as a SolidCraft
  command batch in millimetres (8 mm pitch, 9.6 mm brick, Ø4.8 × 1.8 mm studs,
  Ø6.51/4.8 mm tubes, 1.2 mm walls, 0.1 mm side clearance) with an `expect`
  block for the volume and bounding box.

Export already writes printable files (fused studs) for never-produced and rare
colours; a part that would need a lone stud (a 1×1) is listed in the notes
instead.
