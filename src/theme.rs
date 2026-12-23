//! The theme system. A theme is one TOML file: colours, type, shapes and scenery. Built-in themes
//! and the person's own are read the same way, and a theme only needs to say what it changes.

use crate::model::{Pace, Provider};
use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Stroke};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::SystemTime;

const BUILT_IN: &[(&str, &str)] = &[
    ("tide-table", include_str!("../themes/tide-table.toml")),
    ("night-watch", include_str!("../themes/night-watch.toml")),
    ("two-ink", include_str!("../themes/two-ink.toml")),
    ("campfire-day", include_str!("../themes/campfire-day.toml")),
    ("campfire", include_str!("../themes/campfire.toml")),
    ("witchfire", include_str!("../themes/witchfire.toml")),
    ("hill-express", include_str!("../themes/hill-express.toml")),
    ("hill-express-night", include_str!("../themes/hill-express-night.toml")),
    ("candy-express", include_str!("../themes/candy-express.toml")),
    ("branch-line", include_str!("../themes/branch-line.toml")),
    ("branch-line-night", include_str!("../themes/branch-line-night.toml")),
    ("travel-poster", include_str!("../themes/travel-poster.toml")),
    ("garden", include_str!("../themes/garden.toml")),
    ("moonlit-garden", include_str!("../themes/moonlit-garden.toml")),
    ("wonder-garden", include_str!("../themes/wonder-garden.toml")),
    ("desk-day", include_str!("../themes/desk-day.toml")),
    ("desk", include_str!("../themes/desk.toml")),
    ("phosphor", include_str!("../themes/phosphor.toml")),
    ("race-day", include_str!("../themes/race-day.toml")),
    ("night-race", include_str!("../themes/night-race.toml")),
    ("neon-circuit", include_str!("../themes/neon-circuit.toml")),
    ("clear-view", include_str!("../themes/clear-view.toml")),
    ("clear-view-dark", include_str!("../themes/clear-view-dark.toml")),
    ("blueprint", include_str!("../themes/blueprint.toml")),
];
/// The built-in themes as Settings lays them out: one picture to a row, in light, dark and creative colours.
pub const FAMILIES: [(&str, [&str; 3]); 8] = [
    ("Harbour", ["tide-table", "night-watch", "two-ink"]),
    ("Campfire", ["campfire-day", "campfire", "witchfire"]),
    ("Hill Express", ["hill-express", "hill-express-night", "candy-express"]),
    ("Branch Line", ["branch-line", "branch-line-night", "travel-poster"]),
    ("Garden", ["garden", "moonlit-garden", "wonder-garden"]),
    ("Computer Desk", ["desk-day", "desk", "phosphor"]),
    ("Race Car", ["race-day", "night-race", "neon-circuit"]),
    ("Plain", ["clear-view", "clear-view-dark", "blueprint"]),
];
pub const FALLBACK: &str = "tide-table";

macro_rules! font {
    ($f:literal) => {
        include_bytes!(concat!("../assets/fonts/", $f, ".ttf"))
    };
}
const FONTS: &[(&str, &[u8])] = &[
    ("Archivo", font!("archivo-regular")),
    ("Archivo Bold", font!("archivo-bold")),
    ("Archivo Italic", font!("archivo-italic")),
    ("Archivo Narrow Bold", font!("archivonarrow-bold")),
    ("B612", font!("b612-regular")),
    ("B612 Bold", font!("b612-bold")),
    ("B612 Mono Bold", font!("b612mono-bold")),
    ("National Park", font!("nationalpark-regular")),
    ("National Park Bold", font!("nationalpark-bold")),
    ("National Park Heavy", font!("nationalpark-heavy")),
    ("Familjen", font!("familjen-regular")),
    ("Familjen Bold", font!("familjen-bold")),
    ("Dela", font!("dela")),
    ("Atkinson", font!("atkinson-regular")),
    ("Atkinson Bold", font!("atkinson-bold")),
];

/// A colour written as "#rrggbb" or "#rrggbbaa".
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Ink(pub Color32);

impl<'de> Deserialize<'de> for Ink {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Color32::from_hex(&s)
            .map(Ink)
            .map_err(|_| serde::de::Error::custom(format!("\"{s}\" isn't a colour like \"#1f7f9c\"")))
    }
}
impl Serialize for Ink {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let [r, g, b, a] = self.0.to_srgba_unmultiplied();
        s.serialize_str(&if a == 255 { format!("#{r:02x}{g:02x}{b:02x}") } else { format!("#{r:02x}{g:02x}{b:02x}{a:02x}") })
    }
}
impl std::ops::Deref for Ink {
    type Target = Color32;
    fn deref(&self) -> &Color32 {
        &self.0
    }
}

#[derive(Deserialize, Serialize, Clone, PartialEq, Debug)]
pub struct Colors {
    pub ground: Ink,
    pub panel: Ink,
    pub raised: Ink,
    pub line: Ink,
    pub ink: Ink,
    pub soft: Ink,
    pub faint: Ink,
    pub accent: Ink,
    pub on_accent: Ink,
    pub plenty: Ink,
    pub steady: Ink,
    pub tight: Ink,
    pub critical: Ink,
    pub stale: Ink,
    pub session: Ink,
    pub bars: Ink,
    pub claude: Ink,
    pub openai: Ink,
    pub gemini: Ink,
    pub devin: Ink,
}

#[derive(Deserialize, Serialize, Clone, PartialEq, Debug)]
pub struct Type {
    pub body: String,
    pub bold: String,
    pub figures: String,
    pub aside: String,
    pub size: f32,
}

#[derive(Deserialize, Serialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Gauge {
    Staff,
    Cells,
    Blocks,
    Logs,
}
#[derive(Deserialize, Serialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Fill {
    Bands,
    Fade,
    Flat,
    Hatch,
}
#[derive(Deserialize, Serialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Marks {
    Flags,
    Letters,
}
#[derive(Deserialize, Serialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum SceneKind {
    Harbour,
    Campfire,
    Garden,
    Desk,
    Branch,
    Express,
    Race,
    None,
}

#[derive(Deserialize, Serialize, Clone, PartialEq, Debug)]
pub struct Shape {
    pub radius: f32,
    pub border: f32,
    pub gauge: Gauge,
    pub chart: Fill,
    pub marks: Marks,
    pub scene: SceneKind,
}

#[derive(Deserialize, Serialize, Clone, PartialEq, Debug)]
pub struct Scenery {
    pub day_top: Ink,
    pub day_low: Ink,
    pub dusk_top: Ink,
    pub dusk_low: Ink,
    pub night_top: Ink,
    pub night_low: Ink,
    pub far: Ink,
    pub near: Ink,
    pub fill: Ink,
    pub deep: Ink,
    pub craft: Ink,
    pub trim: Ink,
    pub glow: Ink,
}

#[derive(Deserialize, Serialize, Clone, PartialEq, Debug)]
pub struct Theme {
    #[serde(skip)]
    pub id: String,
    /// The person's own file, if it isn't built in.
    #[serde(skip)]
    pub file: Option<PathBuf>,
    pub name: String,
    pub about: String,
    pub dark: bool,
    pub colors: Colors,
    #[serde(rename = "type")]
    pub kind: Type,
    pub shape: Shape,
    pub scene: Scenery,
}

impl Theme {
    pub fn pace(&self, p: Pace) -> Color32 {
        let c = &self.colors;
        *match p {
            Pace::Plenty => c.plenty,
            Pace::Steady => c.steady,
            Pace::Tight => c.tight,
            Pace::Critical => c.critical,
            Pace::Unknown => c.stale,
        }
    }
    pub fn provider(&self, p: Provider) -> Color32 {
        let c = &self.colors;
        *match p {
            Provider::Claude => c.claude,
            Provider::Codex => c.openai,
            Provider::Gemini => c.gemini,
            Provider::Devin => c.devin,
        }
    }
    fn font(&self, family: &str, size: f32) -> FontId {
        FontId::new(size * self.kind.size, FontFamily::Name(family.into()))
    }
    pub fn body(&self, size: f32) -> FontId {
        self.font(&self.kind.body, size)
    }
    pub fn bold(&self, size: f32) -> FontId {
        self.font(&self.kind.bold, size)
    }
    pub fn figures(&self, size: f32) -> FontId {
        self.font(&self.kind.figures, size)
    }
    pub fn aside(&self, size: f32) -> FontId {
        self.font(&self.kind.aside, size)
    }
    pub fn round(&self) -> CornerRadius {
        CornerRadius::same(self.shape.radius as u8)
    }
    pub fn round_small(&self) -> CornerRadius {
        CornerRadius::same((self.shape.radius * 0.6) as u8)
    }
    pub fn edge(&self) -> Stroke {
        Stroke::new(self.shape.border, *self.colors.line)
    }
    /// A line that is always there, even in themes without borders.
    pub fn hair(&self) -> Stroke {
        Stroke::new(1.0, mix(*self.colors.panel, *self.colors.line, 0.45))
    }
    pub fn panel(&self) -> egui::Frame {
        egui::Frame::new().fill(*self.colors.panel).stroke(self.edge()).corner_radius(self.round())
    }

    /// Restyle every widget to match.
    pub fn apply(&self, ctx: &egui::Context) {
        let c = &self.colors;
        ctx.set_theme(if self.dark { egui::Theme::Dark } else { egui::Theme::Light });
        ctx.all_styles_mut(|s| {
            use egui::TextStyle::*;
            s.text_styles = [
                (Small, self.body(12.0)),
                (Body, self.body(14.0)),
                (Button, self.body(14.0)),
                (Heading, self.bold(20.0)),
                (Monospace, FontId::new(13.0, FontFamily::Monospace)),
            ]
            .into();
            s.spacing.item_spacing = egui::vec2(8.0, 6.0);
            s.spacing.button_padding = egui::vec2(11.0, 5.0);
            s.spacing.interact_size.y = 28.0;
            s.spacing.scroll = egui::style::ScrollStyle::solid();
            s.interaction.selectable_labels = false;
            let v = &mut s.visuals;
            *v = if self.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
            v.override_text_color = Some(*c.ink);
            v.panel_fill = *c.ground;
            v.window_fill = *c.panel;
            v.window_stroke = self.edge();
            v.window_corner_radius = self.round();
            v.menu_corner_radius = self.round();
            v.extreme_bg_color = mix(*c.panel, *c.ground, 0.5);
            v.faint_bg_color = mix(*c.panel, *c.ground, 0.25);
            v.hyperlink_color = *c.accent;
            v.selection.bg_fill = mix(*c.panel, *c.accent, 0.35);
            v.selection.stroke = Stroke::new(1.0, *c.ink);
            let w = &mut v.widgets;
            let line = Stroke::new(self.shape.border.max(1.0), *c.line);
            for (st, fill, stroke) in [
                (&mut w.noninteractive, *c.panel, Stroke::new(1.0, mix(*c.panel, *c.line, 0.45))),
                (&mut w.inactive, mix(*c.panel, *c.ground, 0.35), Stroke::new(1.0, mix(*c.panel, *c.line, 0.7))),
                (&mut w.hovered, mix(*c.panel, *c.accent, 0.14), line),
                (&mut w.active, mix(*c.panel, *c.accent, 0.28), Stroke::new(line.width, *c.accent)),
                (&mut w.open, mix(*c.panel, *c.accent, 0.14), line),
            ] {
                st.bg_fill = fill;
                st.weak_bg_fill = fill;
                st.bg_stroke = stroke;
                st.fg_stroke = Stroke::new(1.5, *c.ink);
                st.corner_radius = self.round_small();
                st.expansion = 0.0;
            }
        });
    }

    pub fn to_toml(&self) -> String {
        let head = "# Made in Highwater. Change anything and save: the app updates by itself.\n";
        head.to_owned() + &toml::to_string_pretty(self).unwrap_or_default()
    }
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgba_premultiplied(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()), f(a.a(), b.a()))
}
pub fn fade(c: Color32, a: f32) -> Color32 {
    c.gamma_multiply(a.clamp(0.0, 1.0))
}

fn overlay(base: &mut toml::Table, top: toml::Table) {
    for (k, v) in top {
        match (base.get_mut(&k), v) {
            (Some(toml::Value::Table(b)), toml::Value::Table(t)) => overlay(b, t),
            (_, v) => {
                base.insert(k, v);
            }
        }
    }
}

/// Everything there is to choose from, plus what went wrong with any broken file.
pub struct Shelf {
    pub all: Vec<Arc<Theme>>,
    pub broken: Vec<(String, String)>,
    pub fonts: Vec<String>,
    stamp: Vec<(PathBuf, SystemTime)>,
}

impl Shelf {
    pub fn load() -> Self {
        let mut texts: BTreeMap<String, (String, Option<PathBuf>)> =
            BUILT_IN.iter().map(|(id, t)| (id.to_string(), (t.to_string(), None))).collect();
        let files = files();
        for (path, _) in &files {
            if path.extension().is_some_and(|e| e == "toml") {
                let id = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                if let Ok(t) = std::fs::read_to_string(path) {
                    texts.insert(id, (t, Some(path.clone())));
                }
            }
        }
        let fonts = known_fonts(&files);
        let (mut all, mut broken) = (Vec::new(), Vec::new());
        for (id, (_, file)) in &texts {
            match build(id, &texts, 0).and_then(|t| Theme::deserialize(t).map_err(|e| e.to_string())) {
                Ok(mut t) => {
                    t.id = id.clone();
                    t.file = file.clone();
                    t.shape.radius = t.shape.radius.clamp(0.0, 24.0);
                    t.shape.border = t.shape.border.clamp(0.0, 4.0);
                    t.kind.size = t.kind.size.clamp(0.7, 1.5);
                    let k = &mut t.kind;
                    for (f, usual) in [
                        (&mut k.body, "Archivo"),
                        (&mut k.bold, "Archivo Bold"),
                        (&mut k.figures, "Archivo Narrow Bold"),
                        (&mut k.aside, "Archivo Italic"),
                    ] {
                        // An unknown font would stop the app, so fall back and say so.
                        if !fonts.contains(f) {
                            broken.push((id.clone(), format!("There is no font called \"{f}\".")));
                            *f = usual.into();
                        }
                    }
                    all.push(Arc::new(t));
                }
                Err(e) => broken.push((id.clone(), e.lines().next().unwrap_or("").to_owned())),
            }
        }
        let rank = |t: &Theme| BUILT_IN.iter().position(|(i, _)| *i == t.id).unwrap_or(99);
        all.sort_by(|a, b| rank(a).cmp(&rank(b)).then(a.name.cmp(&b.name)));
        Self { all, broken, fonts, stamp: files }
    }

    pub fn get(&self, id: &str) -> Arc<Theme> {
        let find = |i: &str| self.all.iter().find(|t| t.id == i).cloned();
        find(id).or_else(|| find(FALLBACK)).unwrap_or_else(|| self.all[0].clone())
    }

    /// True once a file was added, changed or removed.
    pub fn changed(&self) -> bool {
        files() != self.stamp
    }
}

fn build(id: &str, texts: &BTreeMap<String, (String, Option<PathBuf>)>, depth: usize) -> Result<toml::Table, String> {
    let (text, file) = texts.get(id).ok_or(format!("It starts from \"{id}\", which doesn't exist."))?;
    let own: toml::Table = text.parse().map_err(|e: toml::de::Error| e.message().to_owned())?;
    let base = own.get("base").and_then(|b| b.as_str()).map(str::to_owned);
    let base = base.or_else(|| file.is_some().then(|| FALLBACK.to_owned())).filter(|b| b != id);
    match base {
        Some(_) if depth > 5 => Err("Its base themes go round in a circle.".into()),
        Some(b) => {
            let mut t = build(&b, texts, depth + 1)?;
            overlay(&mut t, own);
            Ok(t)
        }
        None => Ok(own),
    }
}

fn files() -> Vec<(PathBuf, SystemTime)> {
    let dir = crate::store::themes_dir();
    let mut v = Vec::new();
    for d in [dir.clone(), dir.join("fonts")] {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            if let Ok(t) = e.metadata().and_then(|m| m.modified()) {
                if e.path().is_file() {
                    v.push((e.path(), t));
                }
            }
        }
    }
    v.sort();
    v
}

fn is_font(p: &std::path::Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ttf") || e.eq_ignore_ascii_case("otf"))
}

fn known_fonts(files: &[(PathBuf, SystemTime)]) -> Vec<String> {
    let own = files.iter().filter(|(p, _)| is_font(p)).map(|(p, _)| p.file_stem().unwrap_or_default().to_string_lossy().into_owned());
    FONTS.iter().map(|(n, _)| n.to_string()).chain(own).collect()
}

impl Shelf {
    pub fn install_fonts(&self, ctx: &egui::Context) {
        let mut defs = egui::FontDefinitions::default();
        let spare = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
        let mut add = |name: &str, data: egui::FontData| {
            defs.font_data.insert(name.to_owned(), Arc::new(data));
            let mut list = vec![name.to_owned()];
            list.extend(spare.iter().cloned());
            defs.families.insert(FontFamily::Name(name.into()), list);
        };
        for (name, bytes) in FONTS {
            add(name, egui::FontData::from_static(bytes));
        }
        for (path, _) in self.stamp.iter().filter(|(p, _)| is_font(p)) {
            if let Ok(bytes) = std::fs::read(path) {
                add(&path.file_stem().unwrap_or_default().to_string_lossy(), egui::FontData::from_owned(bytes));
            }
        }
        ctx.set_fonts(defs);
    }
}

/// Save a copy the person can change. Returns the new theme's id.
pub fn copy_of(t: &Theme, name: &str) -> std::io::Result<String> {
    let slug: String = name.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
    let slug = slug.trim_matches('-').to_owned();
    let slug = if slug.is_empty() { "my-theme".into() } else { slug };
    let dir = crate::store::themes_dir();
    std::fs::create_dir_all(dir.join("fonts"))?;
    let _ = std::fs::write(dir.join("README.md"), include_str!("../themes/README.md"));
    let taken = |s: &str| dir.join(format!("{s}.toml")).exists() || BUILT_IN.iter().any(|(b, _)| *b == s);
    let id = (1..).map(|n| if n == 1 { slug.clone() } else { format!("{slug}-{n}") }).find(|s| !taken(s)).unwrap();
    let mut t = t.clone();
    t.name = name.to_owned();
    t.about = "Your own theme.".into();
    std::fs::write(dir.join(format!("{id}.toml")), t.to_toml())?;
    Ok(id)
}

/// Delete one of the person's own theme files. A file that is already gone counts as deleted.
pub fn remove(file: &std::path::Path) -> std::io::Result<()> {
    if file.extension().is_none_or(|e| e != "toml") {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "not a theme file"));
    }
    match std::fs::remove_file(file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        r => r,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(c: Color32) -> f32 {
        let f = |v: u8| {
            let v = v as f32 / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
    }
    fn contrast(a: Color32, b: Color32) -> f32 {
        let (x, y) = (luminance(a), luminance(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn every_built_in_theme_loads_and_reads_well() {
        let s = Shelf::load();
        assert!(s.all.len() >= BUILT_IN.len(), "{:?}", s.broken);
        for t in s.all.iter().filter(|t| t.file.is_none()) {
            let c = &t.colors;
            for (what, ink, on) in [
                ("ink", c.ink, c.panel), ("ink on ground", c.ink, c.ground), ("ink on raised", c.ink, c.raised),
                ("soft", c.soft, c.panel), ("soft on ground", c.soft, c.ground), ("soft on raised", c.soft, c.raised),
                ("faint", c.faint, c.panel), ("accent", c.accent, c.panel), ("on accent", c.on_accent, c.accent),
                ("plenty", c.plenty, c.panel), ("steady", c.steady, c.panel), ("tight", c.tight, c.panel),
                ("critical", c.critical, c.panel), ("session", c.session, c.panel),
            ] {
                let r = contrast(*ink, *on);
                assert!(r >= 4.5, "{}: {what} has contrast {r:.2}", t.name);
            }
        }
    }

    #[test]
    fn every_family_has_a_light_a_dark_and_a_creative_theme_of_one_picture() {
        let laid: Vec<&str> = FAMILIES.iter().flat_map(|(_, ids)| *ids).collect();
        assert_eq!(laid, BUILT_IN.iter().map(|(id, _)| *id).collect::<Vec<_>>(), "Settings shows every built-in theme once");
        let texts: BTreeMap<String, (String, Option<PathBuf>)> =
            BUILT_IN.iter().map(|(i, t)| (i.to_string(), (t.to_string(), None))).collect();
        let mut names = std::collections::BTreeSet::new();
        for (family, ids) in FAMILIES {
            let [light, dark, creative] = ids.map(|id| Theme::deserialize(build(id, &texts, 0).unwrap()).unwrap());
            assert!(!light.dark && dark.dark, "{family}");
            assert!(light.shape.scene == dark.shape.scene && dark.shape.scene == creative.shape.scene, "{family}");
            assert!(creative.colors != light.colors && creative.colors != dark.colors, "{family}");
            names.extend([light.name, dark.name, creative.name]);
        }
        assert_eq!(names.len(), BUILT_IN.len(), "every name is its own");
    }

    #[test]
    fn a_theme_that_has_gone_falls_back() {
        // Kitchen was built in once.
        assert_eq!(Shelf::load().get("kitchen").id, FALLBACK);
    }

    #[test]
    fn a_written_copy_reads_back_the_same() {
        let t = Shelf::load().get("campfire");
        let back: Theme = toml::from_str(&t.to_toml()).unwrap();
        assert_eq!((back.colors, back.shape, back.scene), (t.colors.clone(), t.shape.clone(), t.scene.clone()));
    }

    #[test]
    fn a_theme_only_says_what_it_changes() {
        let mut texts: BTreeMap<String, (String, Option<PathBuf>)> =
            BUILT_IN.iter().map(|(i, t)| (i.to_string(), (t.to_string(), None))).collect();
        texts.insert("mine".into(), ("name = \"Mine\"\n[colors]\naccent = \"#0a7f62\"".into(), Some(PathBuf::new())));
        let t = Theme::deserialize(build("mine", &texts, 0).unwrap()).unwrap();
        assert_eq!((t.name.as_str(), t.shape.gauge), ("Mine", Gauge::Staff));
        assert_eq!(*t.colors.accent, Color32::from_rgb(10, 127, 98));
        texts.insert("loop".into(), ("base = \"ring\"".into(), None));
        texts.insert("ring".into(), ("base = \"loop\"".into(), None));
        assert!(build("loop", &texts, 0).is_err());
    }

    #[test]
    fn removing_a_theme_deletes_only_its_own_file() {
        struct Scratch(PathBuf);
        impl Drop for Scratch {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let dir = Scratch(std::env::temp_dir().join(format!("highwater-remove-{}", std::process::id())));
        std::fs::create_dir_all(&dir.0).unwrap();
        let mine = dir.0.join("my-theme.toml");
        let next = dir.0.join("next-door.toml");
        std::fs::write(&mine, "name = \"Mine\"").unwrap();
        std::fs::write(&next, "name = \"Next door\"").unwrap();
        remove(&mine).unwrap();
        assert!(!mine.exists());
        assert!(next.exists(), "other theme files stay");
        assert!(remove(&mine).is_ok(), "a file already gone counts as deleted");
        let dotted = dir.0.join("a..b.toml");
        std::fs::write(&dotted, "").unwrap();
        remove(&dotted).unwrap();
        assert!(!dotted.exists());
        let other = dir.0.join("README.md");
        std::fs::write(&other, "").unwrap();
        assert!(remove(&other).is_err(), "only theme files are deleted");
        assert!(other.exists());
    }
}
