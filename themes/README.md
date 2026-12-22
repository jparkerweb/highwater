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
- `scene`: harbour, campfire, garden, desk, kitchen, none
- fonts: any built-in name (Archivo, B612, National Park, Familjen, Dela, Atkinson, each also with
  " Bold"), or the file name, without ending, of a `.ttf` or `.otf` in a `fonts` folder here.

The `[scene]` colours are shared by every picture. The six sky colours (`day_top` to `night_low`)
mean the same everywhere. The other seven mean something different in each scene:

| Colour | Harbour | Campfire | Garden | Desk | Kitchen |
|---|---|---|---|---|---|
| `far` | far hills | hills | far hills | wall | wall |
| `near` | shore | trees | hedge, stems | monitor, lamp arm | stove, lamp cord |
| `fill` | water | fire glow, flame | barrel water | code, screen glow | tomato, burner flame |
| `deep` | deep water | outer flame | deep water | screen glass | lettuce, olive |
| `craft` | boat, lighthouse | log ends | petals, hoops | mug, lamp shade | pot, toothpick |
| `trim` | boat trim | bark, hearth logs | barrel, flower centres | desk, window frame | counter, crust, shelf |
| `glow` | sun, lamp | flame tips, sparks | sun, petals, bees | sticky notes, lamp, cursor | cheese, bread, lamp |

In every scene `glow` is also the sun and `craft` the stars and moon. Desk and Kitchen draw their
steam from `day_low`.
