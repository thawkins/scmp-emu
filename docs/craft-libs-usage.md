# craft-libs usage guide for an eframe app

Implementation-ready reference for writing the SC/MP II emulator's egui/eframe desktop app
against the pinned `storytold/craft-libs` revision.

Everything below is quoted from (or verified against) the local cargo checkout only — no network
was used.

| What | Value |
|---|---|
| Checkout path | `/home/thawkins/.cargo/git/checkouts/craft-libs-d830b991a08c6c3d/d15bf1f` |
| `craft-libs` rev (full) | `d15bf1f35b17b759870f9e5111b9a5d243f64888` (from `.cargo/git/db/craft-libs-d830b991a08c6c3d/FETCH_HEAD`) |
| `storytold/egui` fork rev | `6d518fc799681571963842f95b55a6b68431b15a` (local checkout `egui-057e9a0485eda407/6d518fc`) |
| `storytold/winit` fork rev | `a517b3846ee8457d84ee4975110bfda6797c44dc` (local checkout `winit-0b02aa607dc0343f/a517b38`) |
| egui / eframe version | **0.37** (`eframe 0.37.0` in `Cargo.lock:3458-3460`) |
| Rust | edition 2024, `rust-version = "1.95"` (`Cargo.toml:8`, `Cargo.toml:10`) |
| Workspace license | `MIT OR Apache-2.0` (`Cargo.toml:9`) |

> **Tooling note.** The sandbox `read`/`Grep`/`Glob` tools reject paths outside the project root, so
> the sources were read with the workspace `mcp_craft_anything_core_text_read` tool plus
> `ls`/`grep -n ""` over the absolute checkout path. Line numbers in citations are real file line
> numbers of that revision.

---

## 1. `crates/ui` — craft-ui at this rev

### 1.1 What it exports

`crates/ui/src/lib.rs:1-29` (the whole file):

```rust
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

//! Small, reusable egui components for the Craft frontends.
//!
//! Applications own their assets, themes, layouts, commands and document semantics. Components
//! accept focused style values and return egui responses; no application engine is required.

pub mod backdrop;
pub mod buttons;
pub mod capture;
pub mod combo;
pub mod direction;
pub mod docking;
mod focus;
pub mod fonts;
pub mod icons;
pub mod ime;
pub mod layout;
pub mod localized;
pub mod panes;
pub mod printing;
pub mod shapes;
pub mod tabs;
#[cfg(all(feature = "screen-testing", not(target_arch = "wasm32")))]
pub mod testing;
pub mod text;
pub mod theme;

pub use combo::ComboBox;
```

`crates/ui/src/layout/mod.rs:12-16` re-exports the layout surface:

```rust
pub use geometry::{SplitAxis, SplitLayout, SplitSize, split_rect};
pub use resize::{ResizeHandle, ResizeHandleStyle, ResizeResponse};
pub use section::Section;
pub use toolbar::{ToolbarFit, fit_toolbar};
```

`crates/ui/README.md:3-13` states the scope in one paragraph:

```markdown
`craft-ui` provides small egui components with application-supplied styles. `icons` prepares
embedded SVG catalogs; `buttons` paints accessible icon buttons; `tabs` handles tab fitting and
interaction; `layout` provides toolbar fitting, split geometry and resize handles; `theme` shares widget-state styling.
`layout::Section` groups dialog or inspector settings in caller-styled frames with optional headings.
`docking` supplies transactional panel moves and an optional docking surface.
`printing` supplies printer/job controls and asynchronous feedback used by WordCraft and GridCraft.
`fonts` installs the UI font stack, the same fallback order in every app.
`localized` supplies number fields that write and read the user's region's numbers.
```

**There is no application engine, no theme schema and no `run_native` in craft-ui.** The crate
gives you widgets; the app owns `main()`, the theme, the fonts and the windowing.

### 1.2 `crates/ui/Cargo.toml` — dependencies and features

`crates/ui/Cargo.toml:13-21`:

```toml
[dependencies]
craft-fonts-build = { workspace = true }
craft-i18n = { workspace = true }
egui = { workspace = true }
epaint = { version = "0.37", default-features = false }
log = "0.4"
serde = { version = "1", features = ["derive"], optional = true }
# Same version as epaint's, for reading a face's character map.
skrifa = { version = "0.44", default-features = false, features = ["std"] }
```

`crates/ui/Cargo.toml:43-56`:

```toml
[features]
default = []
serde = ["dep:serde"]
# Floating windows may move to their own OS windows (desktop egui backends with viewports).
native-windows = []
# Draw colour glyphs (COLR, sbix, CBDT), e.g. colour emoji.
color_fonts = ["epaint/color_fonts"]
# Find installed fonts for characters the app's faces lack (desktop only).
system_fonts = ["dep:fontique", "dep:unicode-script"]
# `docking::testing`: a headless driver for application docking tests.
testing = []
# craft_ui::testing: per-language screenshot tests and IME smoke tests with egui_kittest
# (desktop only).
screen-testing = ["dep:egui_kittest"]
```

So a plain `craft-ui` dependency gives you everything (`icons`, `theme`, `layout`, `docking`,
`localized`, `text`, `shapes`, `tabs`, `panes`, `buttons`, `combo`, `fonts`) with **no default
features needed**. `system_fonts` / `screen-testing` need extra `[patch.crates-io]` entries (see
§5.3).

### 1.3 The examples in `crates/ui/examples/`

Only two files:

| File | What it is |
|---|---|
| `crates/ui/examples/docking_native.rs` (64 lines) | The one small, complete eframe app in the repo. Quoted in full below. Needs the `native-windows` feature. |
| `crates/ui/examples/ui_hotpaths.rs` (37 KB) | A headless performance harness, not an app example. `crates/ui/examples/ui_hotpaths.rs:1`: `//! Test-only headless performance harness for craft-ui hot paths.` |

`crates/ui/examples/docking_native.rs:1-64`, complete and verbatim:

```rust
//! Docking with floating panels in their own OS windows. Run with
//! `cargo run -p craft-ui --example docking_native --features native-windows`.
//!
//! Prints every action it applies and every native window's place, for checking moves by
//! hand or under a headless X server.

use craft_ui::docking::{DockArea, DockContent, DockStyle, Floating, Layout, Node};
use craft_ui::layout::{SplitAxis, SplitSize};

struct Panels;

impl DockContent<u32> for Panels {
    fn body(&mut self, ui: &mut egui::Ui, panel: &u32) {
        ui.label(format!("Body of panel {panel}"));
    }

    /// Return the example content's logical and accessibility label, `Panel {panel}`.
    fn logical_label(&self, panel: &u32) -> String {
        format!("Panel {panel}")
    }
}

struct App {
    layout: Layout<u32>,
}

impl eframe::App for App {
    /// Render the dock, apply every returned action with default permissions, print floating
    /// window places, and forward residual native-window events to the host.
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let style = DockStyle::from_ui(ui);
        let out = DockArea::new(egui::Id::unique("dock")).show_content(ui, &self.layout, &style, &mut Panels);
        if !out.actions.is_empty() {
            println!("actions {:?}", out.actions);
            if let Err(error) = self.layout.apply_all(out.actions, |_| Default::default()) {
                println!("rejected {error:?}");
            }
            for window in &self.layout.floating {
                println!("window {} panels {:?} native {:?}", window.id, window.panels().collect::<Vec<_>>(), window.native);
            }
        }
        if !out.forwarded_events.is_empty() {
            println!("forwarded {:?} {:?}", out.forwarded_events, out.forwarded_modifiers);
        }
    }
}

fn main() -> eframe::Result {
    let tabs = |panels: &[u32]| Node::Tabs { panels: panels.to_vec(), active: 0 };
    let layout = Layout {
        root: Some(Node::Split {
            axis: SplitAxis::Horizontal,
            size: SplitSize::Ratio(0.5),
            first: Box::new(tabs(&[1, 2])),
            second: Box::new(tabs(&[3, 4])),
        }),
        floating: vec![Floating::single(vec![5, 6], 0, [300.0, 200.0, 320.0, 260.0]), Floating::single(vec![7], 0, [700.0, 300.0, 260.0, 200.0])],
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1000.0, 700.0]).with_position([0.0, 0.0]),
        ..Default::default()
    };
    eframe::run_native("Docking", options, Box::new(|_| Ok(Box::new(App { layout }))))
}
```

Note the shape of it, because **this is the fork's API, not upstream egui 0.37**:
`fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame)` (not `update(&mut self, ctx, frame)`),
and `main() -> eframe::Result` with `Box::new(|_| Ok(Box::new(app)))`.

### 1.4 The eframe entry point

Searching the whole checkout for `run_native` and `fn main()`:

```
$ grep -rln "run_native" crates/
crates/quit/src/lib.rs                    <- doc comment only
crates/ui/examples/docking_native.rs:63   <- the only real call
```

So **craft-libs has no app entry point**; the app writes its own `main`. The pieces it must match
come from the pinned fork checkout —
`/home/thawkins/.cargo/git/checkouts/egui-057e9a0485eda407/6d518fc/crates/eframe/src/lib.rs:303-312`:

```rust
#[cfg(not(target_arch = "wasm32"))]
#[cfg(any(feature = "glow", feature = "wgpu_no_default_features"))]
#[allow(clippy::allow_attributes, clippy::needless_pass_by_value)]
pub fn run_native(
    app_name: &str,
    native_options: NativeOptions,
    app_creator: AppCreator<'_>,
) -> Result {
    run_native_ext(app_name, native_options, None, app_creator)
}
```

`crates/eframe/src/lib.rs:637`: `pub type Result<T = (), E = Error> = core::result::Result<T, E>;`

`crates/eframe/src/epi.rs:49-50`:

```rust
pub type AppCreator<'app> =
    Box<dyn 'app + FnOnce(&CreationContext<'_>) -> Result<Box<dyn 'app + App>, DynError>>;
```

`crates/eframe/src/epi.rs:152-185` (the `App` trait — the two methods you implement):

```rust
pub trait App {
    /// Called once before each call to [`Self::ui`],
    /// ...
    fn logic(&mut self, ctx: &egui::Context, frame: &mut Frame) {
        _ = (ctx, frame);
    }

    /// Called each time the UI needs repainting, which may be many times per second.
    ///
    /// The given [`egui::Ui`] has no margin or background color.
    /// You can wrap your UI code in [`egui::CentralPanel`] or a [`egui::Frame::central_panel`] to remedy this.
    /// ...
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut Frame);
```

`crates/eframe/src/epi.rs:224-231` — **`on_exit` has two different signatures depending on the
`glow` feature**:

```rust
    #[cfg(feature = "glow")]
    fn on_exit(&mut self, _gl: Option<&glow::Context>) {}
...
    #[cfg(not(feature = "glow"))]
    fn on_exit(&mut self) {}
```

With `default-features = false` and no `glow` feature (the wgpu setup used everywhere in craft-libs),
it is `fn on_exit(&mut self)`. `CreationContext` (`crates/eframe/src/epi.rs:53-58`) exposes
`pub egui_ctx: egui::Context` — that is where you install fonts/theme in the app creator.

#### Fork-specific panel/menu API (important)

`eframe::App::ui` hands you a root `&mut egui::Ui`, so panels are shown **inside a `Ui`**, not
against the `Context`.

`crates/egui/src/containers/panel.rs:249-279`:

```rust
    /// Create a left panel.
    ///
    /// The `id_salt` only needs to be unique among the panels of the same parent [`Ui`], e.g. `"my_left_panel"`.
    pub fn left(id_salt: impl AsIdSalt) -> Self {
        Self::new(PanelSide::Left, id_salt)
    }

    /// Create a right panel.
    ...
    pub fn right(id_salt: impl AsIdSalt) -> Self { ... }

    /// Create a top panel.
    ///
    /// By default this is NOT resizable.
    pub fn top(id_salt: impl AsIdSalt) -> Self {
        Self::new(PanelSide::Top, id_salt).resizable(false)
    }
    ...
```

`crates/egui/src/containers/panel.rs:1376-1379`:

```rust
    /// Show the panel inside a [`Ui`].
    pub fn show<R>(self, ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        self.show_inside_dyn(ui, Box::new(add_contents))
    }
```

`panel.rs:1351-1354` confirms `CentralPanel` derives `Default` (`#[derive(Default)] pub struct
CentralPanel { frame: Option<Frame> }`). The fork's canonical panel doc example (`panel.rs:1341-1348`):

```rust
egui::Panel::top("my_panel").show(ui, |ui| {
   ui.label("Hello World! From `Panel`, that must be before `CentralPanel`!");
});
egui::CentralPanel::default().show(ui, |ui| {
   ui.label("Hello World!");
});
```

Useful `Panel` builders (`panel.rs:325-424`): `resizable(bool)`, `drag_to_open(bool)`,
`show_separator_line(bool)`, `default_size(f32)`, `min_size(f32)`, `max_size(f32)`,
`size_range(impl Into<Rangef>)`, `exact_size(f32)`, `frame(Frame)`.
`show_inside`/`show_animated_inside` are deprecated aliases of `show`/`show_collapsible`
(`panel.rs:430`, `499`, `662`, `1382`).

Menu bar in the same style (`crates/egui/src/containers/menu.rs:302-319` doc comment and `:361`):

```rust
/// Horizontal menu bar where you can add [`MenuButton`]s.
///
/// The menu bar goes well in a [`crate::Panel::top`],
/// but can also be placed in a [`crate::Window`].
/// ...
/// egui::MenuBar::new().ui(ui, |ui| {
///     ui.menu_button("File", |ui| {
///         if ui.button("Quit").clicked() {
///             ui.send_viewport_cmd(egui::ViewportCommand::Close);
///         }
///     });
/// });
...
    pub fn ui<R>(self, ui: &mut Ui, content: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
```

`crates/egui/src/ui.rs:2958-2962`:

```rust
    pub fn menu_button<'a, R>(
        &mut self,
        atoms: impl IntoAtoms<'a>,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> InnerResponse<Option<R>> {
```

### 1.5 Theme / tokens

There is **no `crates/theme` package** (`ls crates/theme` → no such directory). The theme surface is
`craft_ui::theme`, and it is deliberately one small mechanism, not a theme schema —
`crates/ui/src/theme/mod.rs:1-42`:

```rust
//! Theme mechanisms for egui widgets, with palettes and theme selection owned by applications.
//!
//! This module does not store a theme or change global visuals; [`crate::fonts`] installs fonts.
//! Applications decide their colors, borders, typography, spacing and saved preferences independently.

use egui::{Color32, CornerRadius, Stroke, style::Widgets};

/// Background colors for egui's five widget interaction states.
///
/// These are rendering inputs, not a theme schema: applications construct them from their own
/// tokens. In particular, `noninteractive` describes egui's noninteractive widget state, not a
/// disabled control palette. egui and the application retain their disabled-state behavior.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WidgetPalette {
    pub noninteractive: Color32,
    pub inactive: Color32,
    pub hovered: Color32,
    pub active: Color32,
    pub open: Color32,
}

impl WidgetPalette {
    /// Set each state's strong and weak background fill, with a common radius and foreground.
    ///
    /// Borders, expansion and every other widget property are retained. Apply per-state
    /// exceptions afterward, e.g. transparent weak fill for outline-only inactive buttons.
    /// This deliberately does not choose selection colors, surfaces, shadows or text styles.
    pub fn apply_to(self, widgets: &mut Widgets, radius: CornerRadius, foreground: Stroke) {
        for (widget, fill) in [
            (&mut widgets.noninteractive, self.noninteractive),
            (&mut widgets.inactive, self.inactive),
            (&mut widgets.hovered, self.hovered),
            (&mut widgets.active, self.active),
            (&mut widgets.open, self.open),
        ] {
            widget.bg_fill = fill;
            widget.weak_bg_fill = fill;
            widget.corner_radius = radius;
            widget.fg_stroke = foreground;
        }
    }
}
```

Usage, `crates/ui/README.md:294-303`:

```rust
use craft_ui::theme::WidgetPalette;
use egui::{Color32, CornerRadius, Stroke};

fn style_widgets(visuals: &mut egui::Visuals, palette: WidgetPalette, text: Color32) {
    palette.apply_to(&mut visuals.widgets, CornerRadius::same(4), Stroke::new(1.0, text));
    // Optional app-specific exceptions belong after the shared operation.
    visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
}
```

`crates/ui/README.md:305-310` spells out the boundary:

```markdown
This is a mechanism for coloring widgets, not a shared theme schema. Complete palettes,
selection colors, shadows, spacing, context storage and preference serialization remain in each
application; fonts are installed by `fonts`, below.
```

So the app does: `ctx.set_visuals(my_visuals)` (or `ctx.style_mut`) then
`WidgetPalette { .. }.apply_to(&mut visuals.widgets, radius, Stroke::new(1.0, text))`.
craft-ui never installs a theme itself (`crates/ui/README.md:126`: "The library does not install
loaders or an egui theme.").

#### UI fonts (optional, `craft_ui::fonts`)

`crates/ui/README.md:370-389` — the whole-repo recipe, needs `craft-fonts-build` in a `build.rs`
and a `fonts/manifest.txt` from `storytold/craft-fonts`:

```rust
use craft_fonts_build::EmbeddedFace;
use craft_ui::fonts::{CraftFace, Family, I18nScripts, UiFonts};
use egui::{FontData, FontFamily};

pub static CRAFT_FONTS: &[EmbeddedFace] = include!(concat!(env!("OUT_DIR"), "/craft_fonts.rs"));

fn install_fonts(ctx: &egui::Context, ui_language: &str) {
    let craft_faces: Vec<CraftFace> = CRAFT_FONTS.iter().copied().map(CraftFace::from).collect();
    UiFonts::new(&I18nScripts)
        .app_face("ui", FontData::from_static(UI_FONT), &[FontFamily::Proportional])
        .app_face("ui-semibold", FontData::from_static(UI_SEMIBOLD), &[FontFamily::Name("semibold".into())])
        .app_face("mono", FontData::from_static(MONO_FONT), &[FontFamily::Monospace])
        .family(Family::named("semibold").weight(600))
        .craft_faces(&craft_faces)
        .languages(OFFERED_LANGUAGES)
        .ui_language(ui_language)
        .install(ctx);
}
```

`crates/ui/README.md:390-391`: "Call `install` again when the UI language changes." A small app can
skip this entirely and use egui's bundled `default_fonts`; a monospace VDU wants a
`FontFamily::Monospace` face, which egui ships by default.

### 1.6 Translation (`craft-i18n`)

craft-i18n is a **plain lookup library**: the app owns the catalogs (embedded by its own `build.rs`
from `CRAFT_I18N_DIR`), the current language, and a `tl!`-style macro. `crates/i18n/README.md:15-31`:

```rust
use std::cell::Cell;
use std::sync::LazyLock;

include!(concat!(env!("OUT_DIR"), "/craft_i18n.rs")); // pub static CRAFT_I18N: &craft_i18n::Embedded

pub static I18N: LazyLock<craft_i18n::I18n> = LazyLock::new(|| {
    let offered: Vec<&str> = LANGUAGES.iter().map(|l| l.code).collect(); // the app's own list
    let (i18n, problems) = craft_i18n::I18n::new(CRAFT_I18N, &offered); // parses nothing yet
    problems.iter().for_each(|p| log::warn!("translation catalog: {p}"));
    i18n
});

thread_local! { static CURRENT: Cell<craft_i18n::Lang> = const { Cell::new(craft_i18n::Lang::EN) }; }

macro_rules! tl { ($s:expr) => { $crate::I18N.t($crate::CURRENT.get(), $s) }; }
```

`crates/i18n/README.md:33-34`: "The app keeps its `tl!` macro, its language setting (`"auto"` →
`I18N.system_lang()`, otherwise `I18N.from_code`) and its picker (`I18N.languages()`,
`I18N.name(lang)`)."

Lookup API (`crates/i18n/README.md:47-51`): `t` (plain), `tc` (with a context), `tid` (an `@id`
command id), `trn` / `trn_decimal` (count + `@plural`), `get` (one context along the chain), `fmt`
(`{name}` placeholders). `CRAFT_I18N` is empty when `CRAFT_I18N_DIR` is unset, so **the app builds
and runs untranslated with no catalog at all** — English source strings are the fallback.

**How craft-ui widgets take translated text:** every label parameter is `impl Into<WidgetText>` (or
a plain `&str`/`String`), so the app passes the already-translated string. craft-ui itself only
calls i18n for its own error strings — `crates/ui/src/localized/mod.rs:67-70`:

```rust
    /// The error tooltips from `i18n`'s catalog in `lang`: the plain rows keyed by the English
    /// text ([`message`]), English where a row is missing.
    pub fn with_catalog(self, i18n: &I18n, lang: Lang) -> LocaleNumbers {
        let rows: Vec<(&'static str, String)> = MESSAGES.iter().map(|&english| (english, i18n.t(lang, english).to_owned())).collect();
```

and the localized-number panel example, `crates/ui/README.md:579-584`:

```rust
let label = ui.label(i18n.t(lang, "Width"));
let frame = Recessed { fill: t.input, stroke: Stroke::new(1.0, t.input_border), ..Recessed::from_style(ui.style()) };
let r = ui.add(NumberField::new(&mut width, &numbers).range(0.0..=1e4).step(1.0).unit(Unit::translated(&i18n, lang, "{n} px"))
    .recessed(frame).scrub_label(&label).mixed(widths_differ));
```

### 1.7 The accessibility idiom (there is **no** `contract` symbol at this rev)

`grep -rn "\bcontract\b" crates/ui/src` returns exactly one hit, a comment about an API contract
(`crates/ui/src/capture.rs:53`). There is no `contract` module, trait, function or macro anywhere in
`crates/` at this revision — nothing named `contract` exists to call. What craft-ui actually does for
accessibility is the egui/AccessKit idiom:

1. report the role + label on the returned `Response`:

`crates/ui/src/buttons/mod.rs:80-87`:

```rust
    pub fn show(self, ui: &mut Ui, paint_icon: impl FnOnce(&Ui, Rect, Color32)) -> Response {
        let valid = self.size.is_finite() && self.size.x > 0.0 && self.size.y > 0.0 && self.size.x <= 4096.0 && self.size.y <= 4096.0;
        let (rect, response) =
            ui.allocate_exact_size(if valid { self.size } else { Vec2::ZERO }, if valid { Sense::click() } else { Sense::hover() });
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, valid && ui.is_enabled(), self.selected, self.label));
        if !valid {
            return response;
        }
```

2. and, when a stock role is wrong or extra actions are needed, build the AccessKit node itself:

`crates/ui/src/layout/resize.rs:167-194`:

```rust
        response.widget_info(|| {
            if let Some((value, _)) = &self.value
                && valid
            {
                egui::WidgetInfo::slider(enabled, f64::from(*value), self.label)
            } else {
                egui::WidgetInfo::labeled(egui::Role::Unknown, enabled, self.label)
            }
        });
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_role(accesskit::Role::Splitter);
            // Orientation describes the divider itself, perpendicular to its movement axis.
            node.set_orientation(match self.axis {
                SplitAxis::Horizontal => accesskit::Orientation::Vertical,
                SplitAxis::Vertical => accesskit::Orientation::Horizontal,
            });
            if enabled {
                node.add_action(accesskit::Action::Increment);
                node.add_action(accesskit::Action::Decrement);
                if let Some((value, range)) = &self.value {
                    node.set_numeric_value(f64::from(*value));
                    node.set_min_numeric_value(f64::from(*range.start()));
                    node.set_max_numeric_value(f64::from(*range.end()));
                    node.set_numeric_value_step(f64::from(self.step));
                    node.add_action(accesskit::Action::SetValue);
                }
            }
        });
```

and the action requests are drained from input (`crates/ui/src/layout/resize.rs:138-157`):
`input.consume_accesskit_action_requests(response.id, |request| match request.action { accesskit::Action::Increment => .. })`.

`crates/ui/src/combo.rs:344` shows the labelling idiom for a composite widget:
`Some((label_response, true)) => button_response.labelled_by(label_response.id) | label_response,`.

So, for a custom-painted widget (your VDU), the "contract" to copy is:

- give the widget a `Sense` and allocate it (`ui.allocate_painter(size, Sense::hover())`);
- attach `response.widget_info(|| WidgetInfo::labeled(Role::Image, ui.is_enabled(), label))` (or
  `Role::TextInput`/`Role::Label` as appropriate);
- use `ui.ctx().accesskit_node_builder(response.id, |node| ...)` for role/actions/value;
- keep the accessible label independent of the painted glyphs, and pass a stable `Id` via `ui.push_id`.

Relevant README statements: `crates/ui/README.md:177` ("applies to painting, interaction and
accessibility. The library reports label and selection to ..."), `:219` ("Supply a stable ID
independent of the translated label. The component reports the accessible ..."), `:245`
("`value(current, range)` adds accessible numeric bounds and SetValue support.").

### 1.8 Widgets worth knowing for this app

- **`layout::Section`** (dialog/inspector grouping) — `crates/ui/README.md:71-85`:

```rust
use craft_ui::layout::Section;
use egui::{CornerRadius, Frame, Margin, RichText};

fn display_settings(ui: &mut egui::Ui, show_grid: &mut bool) {
    let frame = Frame::new()
        .fill(ui.visuals().window_fill.lerp_to_gamma(ui.visuals().text_color(), 0.04))
        .stroke(ui.visuals().window_stroke)
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(10, 8));
    Section::new(frame).heading(RichText::new("Display").strong()).show(ui, |ui| {
        ui.checkbox(show_grid, "Show grid");
    });
}
```

Signatures (`crates/ui/src/layout/section.rs:25-59`): `Section::new(frame: Frame)`,
`.heading(impl Into<WidgetText>)`, `.heading_gap(f32)`, `.fill_width(bool)`,
`.show(ui, |ui| ..) -> InnerResponse<R>`.

- **`ComboBox`** is re-exported as `craft_ui::ComboBox` because `egui::ComboBox` is banned by
  `clippy.toml` (see §6).
- **`icons::SvgIconSet`** — `crates/ui/README.md:102-122` (needs
  `egui_extras::install_image_loaders` with its `svg` feature):
  `SvgIconSet::new(icons, SvgStyle { .. }, uri_prefix, fallback)` (`crates/ui/src/icons/mod.rs:44`),
  then `.source(name) -> ImageSource<'static>`; `contains` and `canonical_name` also exist
  (`icons/mod.rs:60`, `65`).
- **`buttons::IconButton`** — `IconButton::new(label, size, &style)`, `.selected(bool)`,
  `.show(ui, |ui, rect, tint| ..)` (`crates/ui/src/buttons/mod.rs:57-80`).
- **`text::align_galley_rows`** — for a fixed-width reading area (`crates/ui/src/text.rs:90`), useful
  if you shape VDU rows with a shaper rather than painting glyph by glyph.
- **`shapes::{ShapePreset, menu, paint_preset}`** (`crates/ui/src/shapes/mod.rs:13`, `:125`,
  `crates/ui/src/shapes/paint.rs:8`) — small painter presets.
- **`docking::{DockArea, DockContent, DockStyle, Layout, Node, Floating, SplitAxis, SplitSize}`** —
  the dockable-panel surface used by `docking_native.rs`; `DockContent<P>` is
  `fn body(&mut self, ui: &mut Ui, panel: &P)` plus `logical_label` and a dozen defaulted
  host-ownership hooks (`crates/ui/src/docking/surface.rs:837-867`).

---

## 2. `crates/settings` — craft-settings

### 2.1 The `Settings` trait, in full

`crates/settings/src/lib.rs:60-91`, verbatim (the whole trait, including the wasm-safe defaults):

```rust
/// Suite-default portable names, kept here so the trait also compiles on wasm.
mod paths_default {
    pub const MARKERS: &[&str] = &["portable"];
    pub const DIR: &str = "config";
}

/// An application's settings type.
///
/// Derive `Serialize`, `Deserialize`, `Default`, `Clone` and `PartialEq`, and put
/// `#[serde(default)]` on every struct so missing keys fall back to defaults. Do not use
/// `#[serde(deny_unknown_fields)]`: unknown keys are kept in the file on purpose.
pub trait Settings: Serialize + DeserializeOwned + Default + Clone + PartialEq {
    /// Lowercase application id, used for the folder name and the `<APP>_CONFIG_DIR` variable.
    const APP_ID: &'static str;

    /// Version written as `schema_version` at the top of `config.toml`.
    const SCHEMA_VERSION: u32;

    /// File names next to the executable that turn on portable mode (any one; contents ignored).
    /// Override to keep an existing portable layout, e.g. `&["portable.txt", "PhotoCraft.portable"]`.
    const PORTABLE_MARKERS: &'static [&'static str] = paths_default::MARKERS;

    /// Folder beside the executable that holds settings in portable mode.
    const PORTABLE_DIR: &'static str = paths_default::DIR;

    /// Upgrade a document from `from` to `from + 1`. Called once per step for files whose
    /// `schema_version` is older than [`Settings::SCHEMA_VERSION`], before typed parsing.
    fn migrate(from: u32, doc: &mut DocumentMut) -> Result<(), MigrateError> {
        let _ = (from, doc);
        Ok(())
    }
}
```

Rules for the type (`crates/settings/README.md:52-57`):

```markdown
- Put `#[serde(default)]` on every struct, so a missing key falls back to its default.
- Do not use `#[serde(deny_unknown_fields)]`: keys the application does not know are kept in
  the file on purpose.
- Each top-level field becomes a `[section]`. A value that does not fit resets only its section.
```

### 2.2 Store API

Exports, `crates/settings/src/lib.rs:38-55`:

```rust
pub mod document;
pub mod error;
pub mod migrate;

#[cfg(not(target_arch = "wasm32"))]
pub mod paths;
#[cfg(not(target_arch = "wasm32"))]
pub mod recovery;
#[cfg(not(target_arch = "wasm32"))]
pub mod store;

pub use error::{LoadReport, MigrateError, ReadOnlyReason, SaveStatus, SectionError, SettingsError, Source, TickResult};
pub use migrate::LegacyFile;
#[cfg(not(target_arch = "wasm32"))]
pub use paths::{Location, Portable, Probe, Resolved, Rule};
#[cfg(not(target_arch = "wasm32"))]
pub use store::{OpenOptions, SettingsStore};
pub use toml_edit::DocumentMut;
```

Signatures with line numbers (`crates/settings/src/store.rs`):

| Item | Line | Signature |
|---|---|---|
| `CONFIG_FILE` | 17 | `pub const CONFIG_FILE: &str = "config.toml";` |
| `DEFAULT_DEBOUNCE` | 20 | `pub const DEFAULT_DEBOUNCE: Duration = Duration::from_millis(500);` |
| `OpenOptions<T>` | 29-38 | `pub struct OpenOptions<T> { pub location: Location, pub legacy: Vec<LegacyFile<T>>, pub debounce: Duration, pub probe: Probe }` |
| `OpenOptions::new` | 48 | `pub fn new(location: Location) -> Self` |
| `SettingsStore::open` | 106 | `pub fn open(location: Location) -> (Self, LoadReport)` |
| `SettingsStore::open_at` | 111 | `pub fn open_at(dir: impl Into<PathBuf>) -> (Self, LoadReport)` |
| `SettingsStore::open_with` | 116 | `pub fn open_with(options: OpenOptions<T>) -> (Self, LoadReport)` |
| `dir` / `path` | 174 / 179 | `pub fn dir(&self) -> Option<&Path>` / `pub fn path(&self) -> Option<&Path>` |
| `is_persistent` | 184 | `pub fn is_persistent(&self) -> bool` |
| `get` | 189 | `pub fn get(&self) -> &T` |
| `is_read_only` | 194 | `pub fn is_read_only(&self) -> bool` |
| `take_moved_aside` | 201 | `pub fn take_moved_aside(&mut self) -> Vec<PathBuf>` |
| `is_dirty` | 206 | `pub fn is_dirty(&self) -> bool` |
| `update` | 211 | `pub fn update(&mut self, f: impl FnOnce(&mut T)) -> bool` |
| `set` | 218 | `pub fn set(&mut self, value: T) -> bool` |
| `update_at` | 228 | `pub fn update_at(&mut self, now: Instant, f: impl FnOnce(&mut T)) -> bool` |
| `tick` | 240 | `pub fn tick(&mut self, now: Instant) -> TickResult` |
| `flush` | 266 | `pub fn flush(&mut self) -> Result<(), SettingsError>` |

Verbatim doc comments for the two you call every frame / on exit
(`crates/settings/src/store.rs:239-241`, `264-266`):

```rust
    /// Saves pending changes once the debounce or retry delay has passed. Call every frame
    /// and again at `next_deadline`, so an idle application still saves.
    pub fn tick(&mut self, now: Instant) -> TickResult {
...
    /// Saves now. Writes the file even when nothing changed if it does not exist yet, so users
    /// can find it. Call on exit.
    pub fn flush(&mut self) -> Result<(), SettingsError> {
```

`TickResult` / `SaveStatus` (`crates/settings/src/error.rs:142-163`):

```rust
/// Outcome of one [`crate::SettingsStore::tick`].
#[derive(Debug)]
pub enum SaveStatus {
    /// Nothing to save.
    Idle,
    /// Changes are waiting for the debounce or retry delay.
    Pending,
    /// A save just succeeded.
    Saved,
    /// A save just failed; it will be retried.
    Failed(SettingsError),
}

/// What [`crate::SettingsStore::tick`] returns.
#[derive(Debug)]
pub struct TickResult {
    /// What happened this tick.
    pub status: SaveStatus,
    /// When to call `tick` again so a pending save happens even if the app is idle.
    /// Pass it to `egui::Context::request_repaint_after`.
    pub next_deadline: Option<Instant>,
}
```

`LoadReport` (`crates/settings/src/error.rs:88-111`) is never fatal; it carries `dir`, `rule`,
`source`, `broken_moved_to`, `section_errors`, `migrated_from`, `read_only` and
`has_problems() -> bool`. `SaveStatus::Failed(SettingsError)` carries the displayable error
(`SettingsError: Display`, `error.rs:124-134`).

The canonical call pattern, `crates/settings/README.md:61-88`:

```rust
use craft_settings::{Location, SaveStatus, SettingsStore};

// Once at startup. Never fails; look at the report for anything to show the user.
let (mut store, report) = SettingsStore::<Prefs>::open(Location::Auto);
if report.has_problems() {
    // report.broken_moved_to, report.section_errors, report.read_only
}

// Every frame: read is in-memory.
let scale = store.get().appearance.ui_scale;

// On change: only marks the store dirty if the value actually changed.
store.update(|p| p.appearance.theme = "dark".into());

// Every frame: saves 500 ms after the last change, retries failures with backoff.
let tick = store.tick(std::time::Instant::now());
if let SaveStatus::Failed(err) = &tick.status {
    // show it; the store keeps retrying
}
if let Some(deadline) = tick.next_deadline {
    // eframe only repaints on input, so ask for one at the deadline or an idle app never saves:
    ctx.request_repaint_after(deadline.saturating_duration_since(std::time::Instant::now()));
}

// On exit.
let _ = store.flush();
```

### 2.3 Where `config.toml` lands on Linux

`Location::Auto` applies these rules in order (`crates/settings/README.md:98-113`):

```markdown
1. `Location::Dir(path)`: an application override, such as a `--config-dir` flag.
2. `<APP>_CONFIG_DIR` (`PHOTOCRAFT_CONFIG_DIR`). Set but **empty** means isolated: the store
   is in memory only and nothing is read or written, so tests and agents never touch the real
   profile.
3. A portable marker next to the executable (next to the `.app` bundle on macOS): by default a
   file named `portable`, with settings in `config/` beside it. ...
4. The platform config folder: `$XDG_CONFIG_HOME/<app>/` or `~/.config/<app>/` on Linux,
   `~/Library/Application Support/<app>/` on macOS, `%APPDATA%\<app>\` on Windows.
```

The implementation is `crates/settings/src/paths.rs:116-136`: the folder is
`probe.platform_config_dir.join(app_id)` where `platform_config_dir: dirs::config_dir()`
(`paths.rs:97`). So for `APP_ID = "scmp-emu"`:

- **Linux (XDG): `~/.config/scmp-emu/config.toml`** (or `$XDG_CONFIG_HOME/scmp-emu/config.toml`);
- env override: `SCMP_EMU_CONFIG_DIR` — `paths.rs:108-113`:

```rust
/// The `<APP>_CONFIG_DIR` variable name for an app id (`photo-craft` → `PHOTO_CRAFT_CONFIG_DIR`).
pub fn env_var_name(app_id: &str) -> String {
    let mut name: String = app_id.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_uppercase() } else { '_' }).collect();
    name.push_str("_CONFIG_DIR");
    name
}
```

(so `scmp-emu` → `SCMP_EMU_CONFIG_DIR`; `SCMP_EMU_CONFIG_DIR=` empty means in-memory only).
With no folder at all, `store.dir()`/`path()` are `None` and `is_persistent()` is false.

Files beside it (`crates/settings/README.md:123-130`):

```markdown
- `config.toml`: the settings, starting with `schema_version = N`. Written on the first
  `flush()` even when nothing changed, so users can find it. Created `0600` on Unix; a mode the
  user changes by hand is kept on later saves.
- `config.toml.bak`: the previous version, refreshed before each save. ...
- `config.broken-<unix-ts>.toml`: a file that was not valid TOML, moved aside. Never deleted.
```

Concurrency contract (`crates/settings/README.md:160-167`): best effort, last writer wins; no file
locking. Saves merge into the loaded `toml_edit::DocumentMut` so hand edits, comments and unknown
keys survive.

Companion folders: `paths::cache_dir(app_id)` and `paths::data_dir(app_id)` (`paths.rs:162-170`).

`craft-settings` has **no feature flags** (`crates/settings/Cargo.toml:13-19`: deps are
`craft-atomic`, `serde`, `toml_edit`, and `dirs = "7"` on non-wasm).

---

## 3. `crates/atomic` — craft-atomic

The three free functions, verbatim with line numbers from `crates/atomic/src/lib.rs`:

`lib.rs:263-281`:

```rust
/// Atomically writes `bytes` to `path`, replacing any existing content.
///
/// New files use normal OS creation permissions. Use [`WriteOptions`] for private data.
/// If write or rename fails, the target file is untouched and any temporary staging file is removed.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    atomic_write_custom(&RealFs, RenameRetry::platform(), path, bytes)
}

/// Atomically writes to `path` using a streaming writer callback `F`.
///
/// On Unix, a new destination is staged with mode `0666`, subject to umask/default ACL.
/// Replacements stage privately (`0600`) and restore the existing mode after the callback.
/// New files keep callback-selected modes. Use [`WriteOptions`] for private new files.
pub fn atomic_write_with<F>(path: &Path, write_fn: F) -> io::Result<()>
where
    F: FnOnce(&mut File) -> io::Result<()>,
{
    replace(&RealFs, RenameRetry::platform(), path, write_fn)
}
```

`lib.rs:401-405`:

```rust
/// Exclusively creates and writes `path` with normal OS permissions, without replacing existing files.
/// Use [`WriteOptions`] for private data.
pub fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    write_new_with(path, |f| f.write_all(bytes))
}
```

Related, if you need private permissions (`lib.rs:176-213`):

```rust
#[non_exhaustive]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum NewFilePermissions {
    /// Keep the private staging mode (`0600`, subject to umask/default ACL), unless the streaming
    /// callback selects another mode. Use this for settings, credentials and recovery data.
    Private,
    /// Use the permissions normal creation with mode `0666` would receive in the destination
    /// directory. ...
    #[default]
    PlatformDefault,
}
...
#[non_exhaustive]
#[derive(Debug, Clone, Copy, Default)]
pub struct WriteOptions {
    /// Final permissions for new files; ignored when replacing an existing Unix file.
    pub new_file_permissions: NewFilePermissions,
}
```

with `WriteOptions::default().with_new_file_permissions(NewFilePermissions::Private)` then
`.atomic_write(path, bytes)` / `.atomic_write_with(path, |file| ..)` / `.write_new(path, bytes)`
(`lib.rs:210-260`).

Others available: `atomic_write_custom(fs: &dyn AtomicFs, retry: RenameRetry, path, bytes)`,
`atomic_write_with_custom`, `write_new_with`, `write_new_custom`, `sync_file(&File)`,
`retry_rename(RenameRetry, impl FnMut() -> io::Result<()>)`, `temp_name(&str) -> String`,
`RenameRetry::platform()`, `RealFs` (`lib.rs:56-557`).

Usage (`crates/atomic/README.md:25-35`, `:46-50`, `:55-63`):

```rust
use std::path::Path;
use craft_atomic::atomic_write;

let path = Path::new("project.craft");
let data = b"precious document state";

// Atomically replaces project.craft. If writing fails, project.craft retains
// its prior bytes and temporary staging files are unlinked in user space.
atomic_write(path, data).expect("safe atomic write");
```

```rust
atomic_write_with(path, |file| {
    file.write_all(b"header...")?;
    file.write_all(b"payload...")?;
    Ok(())
}).expect("streaming atomic write");
```

```rust
// Writes only if the destination does not already exist; fails with AlreadyExists
// without modifying existing content.
write_new(path, b"png bytes...").expect("exclusive write");
```

Staging files are `.<stem>.<pid>-<n>.craft_tmp` beside the destination
(`crates/atomic/README.md:9`); sweeping the ones an abnormal exit leaves behind is the app's job.
`craft-atomic` has no features and one apple-only dependency (`crates/atomic/Cargo.toml:13-14`).

---

## 4. `crates/quit` — craft-quit

`crates/quit/src/lib.rs:86-105`:

```rust
/// Quit through the platform's own path, where leaving by closing the window is not safe.
///
/// macOS: schedules `-[NSApplication terminate:]` and returns `true`; the caller keeps its window
/// open and the process ends shortly after, once the current event has been handled. Must be
/// called while the app's event loop is running (any eframe callback is). Return to the event loop
/// before blocking: a blocking native dialog opened in the same callback would run the quit while
/// winit is still handling the event, which panics.
///
/// Other platforms: does nothing and returns `false`; the caller closes its window as usual.
pub fn quit() -> bool {
    #[cfg(target_os = "macos")]
    {
        macos::terminate_later();
        true
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}
```

`crates/quit/src/close.rs:20-39` (the `egui` feature):

```rust
/// The id of a Quit menu item that asks the app first.
///
/// An app that builds its own native app menu (muda, any version) gives its Quit item this id,
/// instead of using muda's `PredefinedMenuItem::quit`, which ends the process without asking, and
/// passes its menu events to [`on_menu_event`]. Apps without their own menu use
/// [`crate::install_app_menu`], which does both.
pub const QUIT_MENU_ID: &str = "craft-quit.quit";

/// Handle a native menu event by the id of the item chosen. For [`QUIT_MENU_ID`], asks the root
/// window to close (`ViewportCommand::Close`), so the app's unsaved-changes check runs as it does
/// for the close button and [`on_close_request`] then quits. Returns whether the item was Quit;
/// other items are left to the caller. Safe to call from a menu-event handler between frames:
/// egui keeps the command for the next frame.
pub fn on_menu_event(ctx: &Context, id: &str) -> bool {
```

`crates/quit/src/close.rs:5-18`:

```rust
/// Call once per frame at the end of `eframe::App::logic`, after the app's own close decision.
/// Move that decision out of `ui` as well: `logic` runs first, and `ui` does not run while the
/// window is minimized or hidden. See the crate example for keeping a save prompt in app state.
/// When the root window was asked
/// to close (close button, the app's own `ViewportCommand::Close`, the OS) and this platform has
/// its own quit (see [`crate::quit`]), cancels the close and quits that way instead. The window
/// stays for the quit to close.
///
/// Returns whether it took the close over. `false` means there was no close request, the app had
/// already cancelled it this frame, or the platform has no quit of its own, and eframe goes on as
/// it would without this call.
pub fn on_close_request(ctx: &Context) -> bool {
```

> **There is no `intercept_close` at this rev.** `grep -rn "intercept_close" crates/` finds nothing;
> the function is `on_close_request(ctx: &Context) -> bool`. If you have notes naming
> `intercept_close`, that was an older name.

Signature summary (`crates/quit/src/close.rs`):

| Item | Line | Signature |
|---|---|---|
| `QUIT_MENU_ID` | 26 | `pub const QUIT_MENU_ID: &str = "craft-quit.quit";` |
| `on_close_request` | 16 | `pub fn on_close_request(ctx: &Context) -> bool` |
| `on_menu_event` | 33 | `pub fn on_menu_event(ctx: &Context, id: &str) -> bool` |
| `quit` | `lib.rs:95` | `pub fn quit() -> bool` |
| `install_app_menu` | `lib.rs:78` | **deprecated**: `#[deprecated(note = "use craft_menu::mac::install_app_menu")] pub fn install_app_menu(ctx: &egui::Context, app_name: &str) -> Result<(), Box<dyn std::error::Error + Send + Sync>>` |

Features (`crates/quit/Cargo.toml:10-14`):

```toml
[features]
# `on_close_request`: route an egui/eframe window close through the platform quit.
egui = ["dep:egui"]
# `install_app_menu`: a macOS app menu whose Quit (⌘Q) asks the app first, like the close button.
menu = ["egui", "dep:muda"]
```

So `on_close_request` / `on_menu_event` / `QUIT_MENU_ID` need `features = ["egui"]`. `quit()` needs
no feature. `menu` exists only to install a muda app menu on macOS and is deprecated in favour of
`craft_menu::mac::install_app_menu` (`lib.rs:65-70`, `76-84`).

The prescribed wiring (`crates/quit/src/lib.rs:19-34`):

```rust
fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
    if ctx.input(|i| i.viewport().close_requested())
        && self.has_unsaved_changes()
        && !self.discard_confirmed
    {
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        self.show_save_prompt = true;
    }
    craft_quit::on_close_request(ctx); // last, so it sees the app's `CancelClose`
}

fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
    // ... the app's UI, including the prompt when show_save_prompt is true ...
}
```

and `crates/quit/src/lib.rs:42-44`: "The app still saves what it keeps in `eframe::App::on_exit` ...
The process ends there, so code after `eframe::run_native` in `main` does not run; move it to
`on_exit`."

---

## 5. `[patch.crates-io]` requirements

### 5.1 The root manifest, verbatim

`Cargo.toml:193-217` (everything from `[patch.crates-io]` to the winit line):

```toml
[patch.crates-io]
krilla = { path = "vendor/krilla" }

hayro = { path = "vendor/hayro" }
hayro-interpret = { path = "vendor/hayro-interpret" }
hayro-syntax = { path = "vendor/hayro-syntax" }
hayro-jbig2 = { path = "vendor/hayro-jbig2" }
hayro-cmap = { path = "vendor/hayro-cmap" }
hayro-postscript = { path = "vendor/hayro-postscript" }
linesweeper = { path = "vendor/linesweeper" }
ecolor = { git = "https://github.com/storytold/egui.git", rev = "6d518fc799681571963842f95b55a6b68431b15a" }
emath = { git = "https://github.com/storytold/egui.git", rev = "6d518fc799681571963842f95b55a6b68431b15a" }
epaint = { git = "https://github.com/storytold/egui.git", rev = "6d518fc799681571963842f95b55a6b68431b15a" }
epaint_default_fonts = { git = "https://github.com/storytold/egui.git", rev = "6d518fc799681571963842f95b55a6b68431b15a" }
egui = { git = "https://github.com/storytold/egui.git", rev = "6d518fc799681571963842f95b55a6b68431b15a" }
egui-winit = { git = "https://github.com/storytold/egui.git", rev = "6d518fc799681571963842f95b55a6b68431b15a" }
egui-wgpu = { git = "https://github.com/storytold/egui.git", rev = "6d518fc799681571963842f95b55a6b68431b15a" }
egui_glow = { git = "https://github.com/storytold/egui.git", rev = "6d518fc799681571963842f95b55a6b68431b15a" }
egui_extras = { git = "https://github.com/storytold/egui.git", rev = "6d518fc799681571963842f95b55a6b68431b15a" }
egui_kittest = { git = "https://github.com/storytold/egui.git", rev = "6d518fc799681571963842f95b55a6b68431b15a" }
egui_system_font_provider = { git = "https://github.com/storytold/egui.git", rev = "6d518fc799681571963842f95b55a6b68431b15a" }
eframe = { git = "https://github.com/storytold/egui.git", rev = "6d518fc799681571963842f95b55a6b68431b15a" }
egui_demo_lib = { git = "https://github.com/storytold/egui.git", rev = "6d518fc799681571963842f95b55a6b68431b15a" }
egui_inspection = { git = "https://github.com/storytold/egui.git", rev = "6d518fc799681571963842f95b55a6b68431b15a" }
winit = { git = "https://github.com/storytold/winit.git", rev = "a517b3846ee8457d84ee4975110bfda6797c44dc" }
```

(the `krilla`/`hayro*`/`linesweeper` block and the egui block are contiguous in the file; the blank
line after `krilla` is verbatim, `Cargo.toml:194-196`.)

### 5.2 Two distinct groups — do **not** copy the vendor lines

- `krilla`, `hayro*`, `linesweeper` are **path patches into `craft-libs/vendor/`**, needed only by
  `craft-pdf`-family crates (`Cargo.toml:4` excludes them from the workspace; they are vendored
  forks). A `path` in `[patch]` resolves relative to **your** workspace root, so copying these into
  SCMPEmu fails with "path not found". Do not add them.
- The **egui family + winit** lines are what any app built on `craft-ui` needs, for one reason:
  craft-libs builds against the storytold egui fork, and cargo unifies a crate by its source. If the
  app's `egui = "0.37"` resolved to crates.io while craft-ui's resolved to the fork, you would get
  two egui crates and every `craft_ui::*` API taking `&mut egui::Ui` would fail to typecheck.
  `[patch.crates-io]` is only honoured from the **workspace root** manifest.

### 5.3 What SCMPEmu already has, and what to add

`/home/thawkins/Projects/SCMPEmu/Cargo.toml:23-37` already carries the egui-family + winit patches
with a comment saying exactly this:

```toml
# The Craft UI libraries are built on the storytold egui fork; an app that uses
# craft-ui has to point the same crates at the same revision so cargo keeps one
# copy of egui in the graph.
[patch.crates-io]
ecolor = { git = "https://github.com/storytold/egui.git", rev = "6d518fc799681571963842f95b55a6b68431b15a" }
...
eframe = { git = "https://github.com/storytold/egui.git", rev = "6d518fc799681571963842f95b55a6b68431b15a" }
winit = { git = "https://github.com/storytold/winit.git", rev = "a517b3846ee8457d84ee4975110bfda6797c44dc" }
```

Present: `ecolor`, `emath`, `epaint`, `epaint_default_fonts`, `egui`, `egui-winit`, `egui-wgpu`,
`egui_glow`, `egui_extras`, `eframe`, `winit`. **Missing** (add only if you enable the feature that
needs them): `egui_kittest` (craft-ui `screen-testing`), `egui_system_font_provider` (craft-ui
`system_fonts`), `egui_demo_lib`, `egui_inspection` (eframe `inspection`). Each must use the same
egui rev.

Dependency declarations must therefore be **version requirements, not `git =`**, so the patch
applies (`Cargo.toml:167`: `egui = { version = "0.37", default-features = false }`).

---

## 6. App-level conventions a new repo copies

### 6.1 `rustfmt.toml` (identical in both repos)

`rustfmt.toml:1-2`:

```toml
max_width = 150
use_small_heuristics = "Max"
```

The `max_width = 150` is why craft-libs code has long single-line calls; SCMPEmu's own
`rustfmt.toml` already matches.

### 6.2 `clippy.toml`

`clippy.toml:1-8`:

```toml
allow-unwrap-in-tests = true
allow-expect-in-tests = true
allow-panic-in-tests = true
allow-indexing-slicing-in-tests = true
cognitive-complexity-threshold = 30
disallowed-types = [
    { path = "egui::ComboBox", reason = "use craft_ui::ComboBox: egui's combo box menu can't grow back while open (egui#5225)" },
]
```

SCMPEmu's `clippy.toml` currently lacks the `disallowed-types` entry — add it when you add craft-ui,
otherwise `egui::ComboBox` compiles but misbehaves.

### 6.3 `[workspace.lints]`

`Cargo.toml:180-191`:

```toml
[workspace.lints.rust]
unsafe_code = "forbid"
unused_workspace_dependencies = "allow"
unexpected_cfgs = { level = "warn", check-cfg = ["cfg(craft_pdf_unicode_fixtures)"] }

[workspace.lints.clippy]
cognitive_complexity = "deny"
too_many_arguments = "deny"
unused_workspace_dependencies = "allow"
wildcard_imports = "deny"
dbg_macro = "warn"
todo = "warn"
```

`unused_workspace_dependencies` is cargo's workspace-dependency lint; the `allow` entries keep the
table valid. The `craft_pdf_unicode_fixtures` cfg is craft-pdf specific and not needed by an app.
SCMPEmu already carries the same table minus those two (`SCMPEmu Cargo.toml:13-21`).

Every new production crate root also copies the deny attribute — `crates/ui/src/lib.rs:1`:

```rust
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
```

### 6.4 Licence files

craft-libs ships at the repo root: `LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE`, `ATTRIBUTION.md`,
plus `licenses/` for third-party material (`ls`: `dwg`, `pdf-backend`, `pdf-writer`, `prc-rs`,
`ui-test-fonts`).

`LICENSE-MIT:1-3`:

```text
MIT License

Copyright (c) 2026 ArtCraft Team and the craft-libs contributors
```

`NOTICE:1-4`:

```text
craft-libs
Copyright (c) 2026 ArtCraft Team and the craft-libs contributors.
Licensed under the MIT License or the Apache License, Version 2.0, at your option
(LICENSE-MIT, LICENSE-APACHE).
```

`NOTICE:19-20` explains the `ATTRIBUTION.md` pairing: "This product bundles third-party material
under its own licenses, listed below. The per-file list (author, source, license) is in
ATTRIBUTION.md."

### 6.5 What `AGENTS.md` requires for a new app repo

Two embedded house-rule blocks (source `standards/house-rules-core.md` and
`standards/house-rules-rust.md` in `storytold/craft-contrib`) plus a repo-specific section.

Core rules that shape the work (`AGENTS.md:6-20`), the ones that bite in practice:

```markdown
7. **Report only what ran.** Say what you tested and what you could not run. Without a local build or test, say so and rely on CI before marking ready.
8. **`main` changes through a pull request.** Do not push to it. Branch protection enforces this. There is no exception.
10. **Keep secrets and personal details out** of the repository, logs and requests.
11. **CI stays shared.** Workflows call `storytold/craft-common-actions`. Do not change CI in a feature or fix pull request. If CI cannot cover a change, open an issue there.
15. **No agent attribution.** A pull request does not say an agent wrote it. A repository rule may not require that.
```

Rust rules (`AGENTS.md:27-32`):

```markdown
1. **Never crash.** Non-test code does not panic and has no `unsafe`, except where the repository file names an exception. Return errors, treat input as hostile, and bound recursion and allocations. New production crate roots copy the `deny` attribute from an existing crate: `clippy::unwrap_used`, `clippy::expect_used`, `clippy::panic`, `clippy::unimplemented`, `clippy::todo`, `clippy::unreachable`. Every crash fix comes with a test that panicked before the fix.
2. **Clean room.** Learn from observed behaviour and public specifications. Do not copy another product's code, assets, strings or artwork. Check a dependency's licence before adding it.
3. **Assets and fonts.** Every asset is original or suitably licensed, and is recorded in `ATTRIBUTION.md` in the same change. Font files live in [storytold/craft-fonts](https://github.com/storytold/craft-fonts), not in the app repository.
4. **Rust only for native Craft apps.** No handwritten JavaScript or TypeScript, and no Tauri, Electron or webview shell, in those apps. ...
5. **Time goes through `chrono`.** Do not hand-roll calendar conversion. ...
6. **Contributor credits.** Add or edit only your own person's entry in `contributors/people.toml`, and only after asking them. Never guess a name or hand-edit `contributors.json`.
```

Licence allowlist (`AGENTS.md:34-51`): `ISC`, `MIT`, `BSD-2-Clause`, `BSD-3-Clause`, `Apache-2.0`,
`OFL-1.1`, `Ubuntu-font-1.0`, `Bitstream-Vera`, `CC0-1.0`, `CC-BY-4.0`, `CC-BY-SA-4.0`,
`LicenseRef-Public-Domain`. (`LicenseRef-Storyteller-Trademark` is not in it.)

The crate-level conventions (`AGENTS.md:58-63`):

```markdown
- **New crates** go in `crates/<name>`, named `craft-<name>`, inherit the workspace package fields
  and lints, and are listed in `[workspace.dependencies]`. A new crate's `Cargo.toml` includes
  `[lints] workspace = true`.
- **No app code.** A crate here must be useful to more than one app and must not depend on any app.
- **Before merging:** `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace`.
```

`CLAUDE.md:1` is just `@AGENTS.md`.

Also note the `[profile.dev.package.*]` overrides in craft-libs' root (`Cargo.toml:219-233`) exist for
craft-pdf/audio/affinity; an app needs none of them.

---

## 7. egui version, and where `eframe` appears

- `Cargo.toml:167` (workspace dependency): `egui = { version = "0.37", default-features = false }`.
- `crates/ui/Cargo.toml:16-17`: `egui = { workspace = true }`,
  `epaint = { version = "0.37", default-features = false }`.
- `crates/ui/README.md:678-683` (abridged; the last line continues with the suite-audit link):

```markdown
The crate uses egui 0.37 and Rust 1.95 or later. Its production dependency disables egui's default
features, so egui's bundled fonts and rendering features remain the application's choice. It has
no default features; see [UI fonts](#ui-fonts) for `color_fonts` and `system_fonts`, and
[Testing screens in each language](#testing-screens-in-every-language) for `screen-testing`;
`testing` adds the headless docking driver `docking::testing`. …
```

- `Cargo.lock:3458-3460` pins `eframe 0.37.0` from
  `git+https://github.com/storytold/egui.git?rev=6d518fc799681571963842f95b55a6b68431b15a#6d518fc...`;
  `Cargo.lock:2621-2623` pins `craft-ui 0.1.0`.
- **`eframe` is a dev-dependency of `craft-ui` only.** The single occurrence in any crate manifest,
  `crates/ui/Cargo.toml:73-75`:

```toml
[target.'cfg(not(target_arch = "wasm32"))'.dev-dependencies]
egui_kittest = { version = "0.37", features = ["wgpu"] }
eframe = { version = "0.37", default-features = false, features = ["wgpu", "x11", "default_fonts"] }
```

The workspace `[workspace.dependencies]` has **no** `eframe` entry. So the app declares its own.
`eframe`'s own feature set at this rev
(`egui-057e9a0485eda407/6d518fc/crates/eframe/Cargo.toml:27-39`, `56`, `69`, `72`, `77-83`, `107`,
`116`, `119-127`, `144`): the default list is `accesskit`, `clipboard`, `default_fonts`, `links`,
`system_fonts`, `wayland`, `web_screen_reader`, `wgpu`, `winit/default`, `x11`; the individual names
are `accesskit`, `clipboard`, `default_fonts`, `glow`, `persistence`, `wayland`, `system_fonts`,
`web_screen_reader`, `wgpu`, `wgpu_no_default_features`, `x11`, `links`, `inspection`, `experimental`,
`android-game-activity`, `android-native-activity`, `__screenshot`.

---

## 8. Minimal but complete "hello world" skeleton

Verified against the exact sources above. Structure assumed: SCMPEmu is already a workspace with
`members = ["crates/core", "crates/app"]` (`SCMPEmu Cargo.toml:3`), so this adds `crates/app`.

### 8.1 Root `Cargo.toml` — additions

Add to `[workspace.dependencies]` (keeps the rev in one place):

```toml
craft-ui = { git = "https://github.com/storytold/craft-libs", rev = "d15bf1f35b17b759870f9e5111b9a5d243f64888" }
craft-settings = { git = "https://github.com/storytold/craft-libs", rev = "d15bf1f35b17b759870f9e5111b9a5d243f64888" }
craft-quit = { git = "https://github.com/storytold/craft-libs", rev = "d15bf1f35b17b759870f9e5111b9a5d243f64888", features = ["egui"] }
eframe = { version = "0.37", default-features = false, features = ["accesskit", "default_fonts", "wayland", "wgpu", "x11"] }
egui = { version = "0.37", default-features = false }
log = "0.4"
serde = { version = "1", features = ["derive"] }
```

Leave the existing `[patch.crates-io]` as it is — it is what makes those version requirements
resolve to the fork.

### 8.2 `crates/app/Cargo.toml`

```toml
[package]
name = "scmp-app"
version.workspace = true
edition.workspace = true
license.workspace = true
repository.workspace = true
rust-version.workspace = true
authors.workspace = true
description = "SC/MP II (INS8060) emulator desktop app"

[lints]
workspace = true

[dependencies]
scmp-core = { path = "../core" }
craft-ui = { workspace = true }
craft-settings = { workspace = true }
craft-quit = { workspace = true }
eframe = { workspace = true }
egui = { workspace = true }
log = { workspace = true }
serde = { workspace = true }
```

(`scmp-core` is the package name in `crates/core/Cargo.toml:2`; drop that line if the app does not
use it yet. Add `env_logger = "0.11"` if you want the `log` records on screen.)

### 8.3 `crates/app/src/main.rs`

```rust
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

//! SC/MP II emulator app: menu bar, custom-painted text VDU, settings panel, status bar.

use std::time::Instant;

use craft_settings::{Location, SaveStatus, Settings, SettingsStore};
use craft_ui::theme::WidgetPalette;
use egui::{Align2, Color32, CornerRadius, FontId, RichText, Sense, Stroke};
use serde::{Deserialize, Serialize};

const VDU_COLS: usize = 32;
const VDU_ROWS: usize = 16;

#[derive(Serialize, Deserialize, Default, Clone, PartialEq)]
#[serde(default)]
struct Prefs {
    display: Display,
}

#[derive(Serialize, Deserialize, Default, Clone, PartialEq)]
#[serde(default)]
struct Display {
    show_help: bool,
}

impl Settings for Prefs {
    const APP_ID: &'static str = "scmp-emu";
    const SCHEMA_VERSION: u32 = 1;
}

struct App {
    store: SettingsStore<Prefs>,
    screen: Vec<String>,
    pc: u16,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;

        // Theme: the app owns its tokens; craft-ui only paints them onto egui's widget states.
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = Color32::from_rgb(0x18, 0x1c, 0x20);
        visuals.window_fill = Color32::from_rgb(0x20, 0x25, 0x2a);
        let palette = WidgetPalette {
            noninteractive: Color32::from_rgb(0x20, 0x25, 0x2a),
            inactive: Color32::from_rgb(0x2a, 0x31, 0x38),
            hovered: Color32::from_rgb(0x35, 0x3d, 0x46),
            active: Color32::from_rgb(0x40, 0x4a, 0x55),
            open: Color32::from_rgb(0x2f, 0x37, 0x40),
        };
        palette.apply_to(&mut visuals.widgets, CornerRadius::same(4), Stroke::new(1.0, visuals.text_color()));
        ctx.set_visuals(visuals);

        let (store, report) = SettingsStore::<Prefs>::open(Location::Auto);
        if report.has_problems() {
            log::warn!("settings: {:?}", report);
        }

        let mut screen = vec![" ".repeat(VDU_COLS); VDU_ROWS];
        screen[0] = "SC/MP II READY".to_string();
        Self { store, screen, pc: 0 }
    }
}

impl eframe::App for App {
    /// Runs before `ui`, and also while the window is minimized or hidden.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Any unsaved-changes check belongs here, above `on_close_request`.
        craft_quit::on_close_request(ctx); // last: it must see the app's own CancelClose

        let tick = self.store.tick(Instant::now());
        if let SaveStatus::Failed(error) = &tick.status {
            log::warn!("settings save failed, retrying: {error}");
        }
        if let Some(deadline) = tick.next_deadline {
            // eframe repaints on input only; without this an idle app never saves.
            ctx.request_repaint_after(deadline.saturating_duration_since(Instant::now()));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let mut quit = false;
        let mut toggle_help = false;

        egui::Panel::top("menu-bar").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("Quit").clicked() {
                        quit = true;
                        ui.close();
                    }
                });
                ui.menu_button("View", |ui| {
                    if ui.button("Help").clicked() {
                        toggle_help = true;
                        ui.close();
                    }
                });
            });
        });

        if quit {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if toggle_help {
            self.store.update(|p| p.display.show_help = !p.display.show_help);
        }

        // Read the setting once, edit a local copy in the panel, then write it back:
        // the store is borrowed mutably by `update`, so it cannot be touched inside the closure.
        let mut show_help = self.store.get().display.show_help;
        let mut show_help_changed = false;
        let pc = self.pc;

        egui::Panel::bottom("status-bar").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("SC/MP II").strong());
                ui.separator();
                ui.label(format!("PC {pc:04X}"));
                ui.separator();
                ui.label(format!("{VDU_COLS}x{VDU_ROWS}"));
            });
        });

        egui::Panel::left("settings").default_size(220.0).show(ui, |ui| {
            let frame = egui::Frame::new()
                .fill(ui.visuals().window_fill.lerp_to_gamma(ui.visuals().text_color(), 0.04))
                .stroke(ui.visuals().window_stroke)
                .corner_radius(CornerRadius::same(6))
                .inner_margin(egui::Margin::symmetric(10, 8));
            craft_ui::layout::Section::new(frame)
                .heading(RichText::new("Display").strong())
                .show(ui, |ui| {
                    show_help_changed = ui.checkbox(&mut show_help, "Show help").changed();
                });
            if show_help {
                ui.separator();
                ui.label("F1 - help\nCtrl+Q - quit");
            }
        });

        if show_help_changed {
            self.store.update(|p| p.display.show_help = show_help);
        }

        egui::CentralPanel::default().show(ui, |ui| {
            paint_vdu(ui, &self.screen, self.pc);
        });
    }

    fn on_exit(&mut self) {
        if let Err(error) = self.store.flush() {
            log::warn!("settings could not be saved: {error}");
        }
    }
}

/// A custom-painted fixed-cell text VDU with an accessibility label.
fn paint_vdu(ui: &mut egui::Ui, screen: &[String], pc: u16) {
    let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::hover());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Image, ui.is_enabled(), format!("VDU, PC {pc:04X}"))
    });

    let rect = response.rect;
    painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgb(0x0b, 0x10, 0x0b));

    let font = FontId::monospace(16.0);
    let cell_h = 20.0;
    let ink = Color32::from_rgb(0x7d, 0xf0, 0x7d);
    for (row, line) in screen.iter().enumerate() {
        painter.text(
            egui::pos2(rect.left() + 8.0, rect.top() + 8.0 + row as f32 * cell_h),
            Align2::LEFT_TOP,
            line,
            font.clone(),
            ink,
        );
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1000.0, 700.0]),
        ..Default::default()
    };
    eframe::run_native("SC/MP II", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
```

### 8.4 Notes on that listing

- **The `settings` panel uses the borrow pattern the store forces on you:** read the value into a
  local, edit the local inside the closure, and call `store.update(..)` *after* the panel closure.
  `SettingsStore::update(&mut self, ..)` cannot be called from inside a closure that also borrows
  `self`, and `store.get()` returns `&Prefs`, so it cannot be held across the `update`.
- The menu bar's `View > Help` also goes through the same `store.update(..)` after its closure
  (`toggle_help`), so the setting is persisted either way; the checkbox just reflects the current
  value.
- `egui::Margin::symmetric(10, 8)` and `ui.visuals().window_fill.lerp_to_gamma(..)` are copied
  verbatim from `crates/ui/README.md:76-80` (the `Section` example), so they exist in the fork.
- `egui::pos2` / `Align2::LEFT_TOP` / `FontId::monospace` are standard egui and unchanged in the
  fork; `Painter::text` returns the painted `Rect` (`painter.rs:469-476`), which is what you would
  use to place a caret in a real VDU.
- `Panel::top("menu-bar")` is not resizable by default (`panel.rs:268-270`); `Panel::left("settings")`
  is resizable and starts at `default_size(220.0)`.

Everything in §8.3 is API-verified against the sources cited in this guide:

- `eframe::App` methods `logic(&mut self, &egui::Context, &mut Frame)`,
  `ui(&mut self, &mut egui::Ui, &mut Frame)`, `on_exit(&mut self)` — `eframe/src/epi.rs:170-231`
  (non-`glow` signature);
- `eframe::run_native(&str, NativeOptions, AppCreator) -> eframe::Result` —
  `eframe/src/lib.rs:306-312`, `epi.rs:49-50`; the example's own call is
  `crates/ui/examples/docking_native.rs:63`;
- `NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([..]), ..Default::default() }`
  — `crates/ui/examples/docking_native.rs:59-62`;
- `egui::Panel::top/bottom/left(..).show(ui, ..)`, `default_size(f32)`,
  `egui::CentralPanel::default().show(ui, ..)` — `panel.rs:252-279`, `372`, `1377`, `1351`;
- `egui::MenuBar::new().ui(ui, ..)`, `ui.menu_button(..)`, `ui.close()` —
  `containers/menu.rs:311-319`, `361`; `ui.rs:2958-2962`; the `ui.close()` call appears in the
  `menu_button` doc at `ui.rs:2950`;
- `ui.allocate_painter(Vec2, Sense) -> (Response, Painter)` — `ui.rs:1516`;
  `Painter::rect_filled`, `Painter::text(pos, anchor, text, FontId, Color32) -> Rect` —
  `painter.rs:397`, `469-476`;
- `Response::widget_info(|| WidgetInfo::labeled(Role, enabled, label))` —
  `craft_ui/src/buttons/mod.rs:84`, `layout/resize.rs:167-175`;
- `craft_ui::theme::WidgetPalette { .. }.apply_to(&mut widgets, CornerRadius, Stroke)` —
  `crates/ui/src/theme/mod.rs:28-41`;
- `craft_ui::layout::Section::new(Frame).heading(RichText).show(ui, ..)` —
  `crates/ui/src/layout/section.rs:26-59`, README `:71-85`;
- `SettingsStore::<Prefs>::open(Location::Auto) -> (SettingsStore, LoadReport)`,
  `.get()`, `.update(|p| ..)`, `.tick(Instant) -> TickResult { status, next_deadline }`,
  `.flush() -> Result<(), SettingsError>` — `crates/settings/src/store.rs:106, 189, 211, 240, 266`;
- `craft_quit::on_close_request(&Context) -> bool` — `crates/quit/src/close.rs:16`.

---

## 9. API gotchas

1. **`App::ui`, not `App::update`.** The fork's `eframe::App` has `fn ui(&mut self, ui: &mut egui::Ui,
   frame: &mut Frame)` and `fn logic(&mut self, ctx: &egui::Context, frame: &mut Frame)`
   (`eframe/src/epi.rs:170`, `185`). Upstream egui 0.37 tutorials use `update(ctx, frame)` — they will
   not compile here, and there is no `update` method to fall back on.
2. **Panels take `&mut Ui`, not `&Context`.** `egui::Panel::top/left/right/bottom(salt).show(ui, ..)`
   and `egui::CentralPanel::default().show(ui, ..)` (`panel.rs:425`, `1377`). `SidePanel` /
   `TopBottomPanel` in the upstream form are gone — there is a single `Panel` type. `show_inside` and
   `show_animated_inside` are deprecated aliases.
3. `CentralPanel` must be added **last** (`panel.rs:14`, `1334`).
4. **`on_exit`'s signature depends on the `glow` feature** (`eframe/src/epi.rs:224-231`). With the
   `default-features = false` + `wgpu` setup used everywhere in craft-libs: `fn on_exit(&mut self)`.
   Enabling `glow` changes it to `fn on_exit(&mut self, _gl: Option<&glow::Context>)`.
5. **`run_native` only exists with a renderer feature.** `eframe/src/lib.rs:304` gates it on
   `#[cfg(any(feature = "glow", feature = "wgpu_no_default_features"))]`; with
   `default-features = false` you must name `wgpu` (or `glow`) yourself. Craft-ui's own dev-dependency
   is `features = ["wgpu", "x11", "default_fonts"]`; add `wayland` on Linux if you want native Wayland
   (eframe's own default set includes both).
6. **`[patch.crates-io]` must be in the workspace root and must cover every egui-family crate you
   pull in.** If any of `egui`, `epaint`, `emath`, `ecolor`, `epaint_default_fonts`, `egui-winit`,
   `egui-wgpu`, `egui_glow`, `eframe`, `egui_extras`, `egui_kittest`, `egui_system_font_provider`
   resolves from crates.io while another resolves from the fork, you get two egui crates and the
   `craft_ui` signatures stop matching. Same for `winit`.
7. **Do not copy the `vendor/...` patch lines** (`krilla`, `hayro*`, `linesweeper`) from craft-libs'
   root — those paths exist only inside craft-libs, and `[patch]` paths are relative to your root.
8. **`intercept_close` does not exist at this rev** — it is `craft_quit::on_close_request(ctx)`
   (`crates/quit/src/close.rs:16`). And `craft_quit::install_app_menu` is deprecated in favour of
   `craft_menu::mac::install_app_menu` (`crates/quit/src/lib.rs:77-78`).
9. **Put close handling in `logic`, not `ui`.** `ui` does not run while the window is minimized or
   hidden; `on_close_request` must be the **last** statement of `logic` so it sees the app's own
   `ViewportCommand::CancelClose` (`crates/quit/src/lib.rs:13-18`, `close.rs:5-15`).
10. **Code after `eframe::run_native` in `main` never runs on macOS** — save in
    `eframe::App::on_exit` (`crates/quit/src/lib.rs:42-44`).
11. **`Settings::APP_ID` must be lowercase** and is used verbatim as the folder name and to build
    the env var: `"scmp-emu"` → `~/.config/scmp-emu/config.toml` and `SCMP_EMU_CONFIG_DIR`
    (`crates/settings/src/lib.rs:72-73`, `paths.rs:108-113`).
12. **Never `#[serde(deny_unknown_fields)]`** on the settings type, and `#[serde(default)]` on every
    struct — otherwise a hand-edited `config.toml` with extra keys resets the section
    (`crates/settings/src/lib.rs:68-70`).
13. **Settings are written only by `tick`/`flush`.** `update()` just marks the store dirty and
    schedules a save 500 ms out; if you never call `tick(Instant::now())` and never honour
    `next_deadline` with `ctx.request_repaint_after`, an idle app never saves (README `:76-84`).
14. **`update` returns `bool`** (whether the value actually changed) and `tick` returns `TickResult`
    whose `status` is `SaveStatus::{Idle,Pending,Saved,Failed(SettingsError)}`. Do not `unwrap` the
    `flush()` result — the crate denies `unwrap`/`expect` in non-test code
    (`crates/settings/src/lib.rs:1`).
15. **`NewFilePermissions::PlatformDefault` is the default** for `atomic_write`/`write_new`. Settings
    and other private payloads must opt into `NewFilePermissions::Private` via `WriteOptions`
    (`crates/atomic/README.md:75-77`). `craft-settings` already does this for `config.toml`.
16. **`egui::ComboBox` is on the disallowed list.** `clippy.toml:6-8` bans it in favour of
    `craft_ui::ComboBox`; add the same `disallowed-types` entry to SCMPEmu's `clippy.toml` or the
    lint simply never fires.
17. **`craft-ui`'s production `egui` has default features off** (`crates/ui/README.md:678-680`), and
    the library installs neither fonts nor a theme nor image loaders
    (`crates/ui/README.md:124-126`). "My text renders as boxes / my SVG icon is blank" means the app
    never called `ctx.set_fonts(..)`, `egui_extras::install_image_loaders(ctx)` (with the `svg`
    feature) or `ctx.set_visuals(..)`.
18. **craft-ui widgets take already-translated text.** craft-ui has no translation state; you pass
    `i18n.t(lang, "Display")` (or your `tl!` macro) into `heading`/`label`, and only the localized
    number field needs the catalog object (`LocaleNumbers::with_catalog(&i18n, lang)`,
    `crates/ui/src/localized/mod.rs:69`).
19. **AccessKit actions must be drained from input.** If you give a custom widget `Increment`/
    `SetValue` actions via `accesskit_node_builder`, also call
    `input.consume_accesskit_action_requests(response.id, ..)` in `ui.input_mut`
    (`crates/ui/src/layout/resize.rs:137-158`), or the actions do nothing.
20. **A custom-painted widget needs an explicit accessible name.** `allocate_painter` reports
    nothing on its own; call `response.widget_info(|| WidgetInfo::labeled(Role::Image,
    ui.is_enabled(), label))` like `buttons/mod.rs:84` does, and supply a stable id with `ui.push_id`
    so the node keeps identity across repaints.
21. **`#[non_exhaustive]` on `NewFilePermissions` and `WriteOptions`** (`lib.rs:179`, `201`) means
    you cannot construct them with a struct literal from outside the crate — use
    `WriteOptions::default().with_new_file_permissions(..)`.
22. **Craft crates deny `unwrap`/`expect`/`panic`** and the workspace forbids `unsafe`
    (`crates/ui/src/lib.rs:1`, `Cargo.toml:181`, `AGENTS.md:27`). Copy the deny attribute into the
    app's `main.rs` so `cargo clippy --workspace --all-targets -- -D warnings` enforces it.
23. **`craft-ui` needs Rust 1.95 / edition 2024** (`crates/ui/README.md:678`, `Cargo.toml:8`, `10`).
    SCMPEmu already matches; a toolchain older than 1.95 fails before compiling anything.
24. **The `menu` feature of `craft-quit` pulls `muda`** (macOS only) and is deprecated. For the
    in-window menu bar use `egui::MenuBar` (as in §8.3) or `craft_menu::MenuBarUi` +
    `craft_menu::layout`; the native macOS app menu comes from
    `craft_menu::mac::install_app_menu` (`crates/quit/src/lib.rs:65-70`,
    `crates/menu/README.md:66-83`).
