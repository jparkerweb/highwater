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
- `scene`: harbour, campfire, none
- fonts: any built-in name (Archivo, B612, National Park, Familjen, Dela, Atkinson, each also with
  " Bold"), or the file name, without ending, of a `.ttf` or `.otf` in a `fonts` folder here.
