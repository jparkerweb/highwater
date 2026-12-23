# Making a theme

Highwater reads every `.toml` file in its themes folder and updates while you edit.
The easiest start: Settings, Look, "Make my own from this". That writes a complete file here.

A theme only needs what it changes. `base` names the theme it starts from:

    base = "tide-table"
    name = "My theme"
    dark = false

    [colors]
    accent = "#0a7f62"

Everything you can set is in the copy the app writes. The choices that are words:

- `gauge`: staff, cells, blocks, logs
- `chart`: bands, fade, flat, hatch
- `marks`: flags, letters
- `scene`: harbour, campfire, garden, desk, branch, express, none
- fonts: any built-in name (Archivo, B612, National Park, Familjen, Dela, Atkinson, each also with
  " Bold"), or the file name, without ending, of a `.ttf` or `.otf` in a `fonts` folder here.

The `[scene]` colours are shared by every picture. The six sky colours (`day_top` to `night_low`)
mean the same everywhere. The other seven mean something different in each scene:

| Colour | Harbour | Campfire | Garden | Desk | Branch | Express |
|---|---|---|---|---|---|---|
| `far` | far hills | hills | far hills | wall | far hills | mountains |
| `near` | shore | trees | hedge, stems | monitor, lamp arm | field, leaves | hillside, pines |
| `fill` | water | fire glow, flame | barrel water | code, screen glow | engine, tender | engine, tender |
| `deep` | deep water | outer flame | deep water | screen glass | chimney, tyres | roofs, smokebox |
| `craft` | boat, lighthouse | log ends | petals, hoops | mug, lamp shade | smoke, rail, fence | smoke, snow, rail |
| `trim` | boat trim | bark, hearth logs | barrel, flower centres | desk, window frame | wheels, buffer beam | wheels, stripes |
| `glow` | sun, lamp | flame tips, sparks | sun, petals, bees | sticky notes, lamp, cursor | windows, brass, fire | windows, fire |

In every scene `glow` is also the sun and `craft` the stars and moon. Desk draws its
steam from `day_low`.
