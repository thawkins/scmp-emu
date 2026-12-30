#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

//! SC/MP II (INS8060) emulator: a menu bar, a custom-painted text VDU, a
//! machine panel and a status bar, on egui with the Craft UI libraries.

mod session;
mod vdu_view;

use std::path::PathBuf;
use std::time::Instant;

use craft_settings::{Location, SaveStatus, Settings, SettingsStore};
use craft_ui::theme::WidgetPalette;
use egui::{Color32, CornerRadius, RichText, Stroke};
use scmp_core::config::RomSource;
use scmp_core::tape::TapeState;
use serde::{Deserialize, Serialize};

use session::Session;

/// The application id, which names the settings folder and its environment variable.
const APP_ID: &str = "scmp-emu";
/// The frame rate the emulated clock is budgeted against.
const FRAMES_PER_SECOND: u32 = 60;
/// The RAM sizes the panel offers, in kibibytes.
const RAM_CHOICES_KB: &[u32] = &[1, 2, 4, 8, 16, 32, 48, 64];
/// The emulated clock speeds the panel offers.
const CLOCK_CHOICES: &[(&str, u32)] = &[("1 MHz", 1_000_000), ("2 MHz", 2_000_000), ("4 MHz", 4_000_000), ("8 MHz", 8_000_000)];
/// The most instructions one frame may run, so a runaway program cannot stall the window.
const INSTRUCTIONS_PER_FRAME: u32 = 400_000;

/// Everything the application keeps between runs.
#[derive(Serialize, Deserialize, Default, Clone, PartialEq)]
#[serde(default)]
struct Prefs {
    machine: MachinePrefs,
    view: ViewPrefs,
}

/// The emulated machine's settings.
#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
struct MachinePrefs {
    /// RAM fitted, in kibibytes.
    ram_kb: u32,
    /// The emulated clock in hertz.
    clock_hz: u32,
    /// The file the BASIC program store saves to and loads from.
    program_path: String,
    /// A ROM image to load in place of the built-in one; empty means the built-in ROM.
    rom_path: String,
}

impl Default for MachinePrefs {
    fn default() -> Self {
        Self { ram_kb: 8, clock_hz: 1_000_000, program_path: String::new(), rom_path: String::new() }
    }
}

/// What the window shows.
#[derive(Serialize, Deserialize, Default, Clone, PartialEq)]
#[serde(default)]
struct ViewPrefs {
    show_debug: bool,
    running: bool,
}

impl Settings for Prefs {
    const APP_ID: &'static str = APP_ID;
    const SCHEMA_VERSION: u32 = 1;
}

/// The application.
struct App {
    store: SettingsStore<Prefs>,
    session: Session,
    running: bool,
    show_debug: bool,
    program_path_edit: String,
    rom_path_edit: String,
}

impl App {
    /// Build the application inside an already-created egui context.
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        apply_theme(&cc.egui_ctx);

        let (store, report) = SettingsStore::<Prefs>::open(Location::Auto);
        if report.has_problems() {
            log::warn!("settings could not be read cleanly: {report:?}");
        }

        let prefs = store.get().clone();
        let program_path = if prefs.machine.program_path.trim().is_empty() {
            default_program_path().display().to_string()
        } else {
            prefs.machine.program_path.clone()
        };
        let ram_bytes = prefs.machine.ram_kb.max(1) * 1024;
        let mut session = Session::new(ram_bytes, program_path.clone());
        if !prefs.machine.rom_path.trim().is_empty() {
            let path = PathBuf::from(&prefs.machine.rom_path);
            match session.load_rom(&path) {
                Ok(message) => session.set_message(message),
                Err(error) => session.set_message(format!("ROM not loaded: {error}")),
            }
        }

        Self {
            store,
            session,
            running: prefs.view.running,
            show_debug: prefs.view.show_debug,
            program_path_edit: program_path,
            rom_path_edit: prefs.machine.rom_path.clone(),
        }
    }

    /// The microcycles one frame may spend at the chosen clock speed.
    fn frame_budget(&self) -> u32 {
        let clock = self.store.get().machine.clock_hz.max(100_000);
        (clock / FRAMES_PER_SECOND).max(1_000)
    }

    /// Apply a program file the operator typed into the panel.
    fn apply_program_path(&mut self, path: &str) {
        self.session.set_message(format!("program file: {path}"));
        self.store.update(|prefs| prefs.machine.program_path = path.to_string());
        let mut session = Session::new(self.session.ram_bytes(), path);
        session.set_message(format!("program file: {path}"));
        self.session = session;
    }
}

/// Install the application's colours and widget palette.
fn apply_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = Color32::from_rgb(0x18, 0x1C, 0x20);
    visuals.window_fill = Color32::from_rgb(0x20, 0x25, 0x2A);
    let text_color = visuals.text_color();
    let palette = WidgetPalette {
        noninteractive: Color32::from_rgb(0x20, 0x25, 0x2A),
        inactive: Color32::from_rgb(0x2A, 0x31, 0x38),
        hovered: Color32::from_rgb(0x35, 0x3D, 0x46),
        active: Color32::from_rgb(0x40, 0x4A, 0x55),
        open: Color32::from_rgb(0x2F, 0x37, 0x40),
    };
    palette.apply_to(&mut visuals.widgets, CornerRadius::same(4), Stroke::new(1.0, text_color));
    ctx.set_visuals(visuals);
}

/// Where a program is kept when the operator has not chosen a file.
fn default_program_path() -> PathBuf {
    craft_settings::paths::data_dir(APP_ID).unwrap_or_else(|| PathBuf::from(".")).join("program.bas")
}

impl eframe::App for App {
    /// Runs before `ui`, and also while the window is hidden: this is where the
    /// emulated machine is stepped.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.running {
            let budget = self.frame_budget();
            self.session.run(budget, INSTRUCTIONS_PER_FRAME);
            self.session.poll_tape();
            ctx.request_repaint();
        } else {
            self.session.poll_tape();
        }
        craft_quit::on_close_request(ctx);

        let tick = self.store.tick(Instant::now());
        if let SaveStatus::Failed(error) = &tick.status {
            log::warn!("settings save failed, retrying: {error}");
        }
        if let Some(deadline) = tick.next_deadline {
            ctx.request_repaint_after(deadline.saturating_duration_since(Instant::now()));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let mut quit = false;
        let mut toggle_run = false;
        let mut reset = false;
        let mut toggle_debug = false;
        let mut chosen_ram: Option<u32> = None;
        let mut chosen_clock: Option<u32> = None;
        let mut load_rom = false;
        let mut builtin_rom = false;
        let mut stop_program = false;
        let mut vdu_actions = vdu_view::VduActions::default();

        let ram_kb = self.store.get().machine.ram_kb;

        egui::Panel::top("menu-bar").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("Open program into BASIC").clicked() {
                        let path = PathBuf::from(self.program_path_edit.clone());
                        match self.session.open_program(&path) {
                            Ok(message) => self.session.set_message(message),
                            Err(error) => self.session.set_message(format!("open failed: {error}")),
                        }
                        ui.close();
                    }
                    if ui.button("Save program from BASIC").clicked() {
                        match self.session.save_program() {
                            Ok(message) => self.session.set_message(message),
                            Err(error) => self.session.set_message(error),
                        }
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Quit").clicked() {
                        quit = true;
                        ui.close();
                    }
                });
                ui.menu_button("Machine", |ui| {
                    if ui.button(if self.running { "Pause" } else { "Run" }).clicked() {
                        toggle_run = true;
                        ui.close();
                    }
                    if ui.button("Reset").clicked() {
                        reset = true;
                        ui.close();
                    }
                    if ui.button("Stop program (Esc)").clicked() {
                        stop_program = true;
                        ui.close();
                    }
                    ui.separator();
                    for kilobytes in RAM_CHOICES_KB {
                        if ui.radio(*kilobytes == ram_kb, format!("{kilobytes} KiB RAM")).clicked() {
                            chosen_ram = Some(*kilobytes);
                            ui.close();
                        }
                    }
                });
                ui.menu_button("View", |ui| {
                    if ui.button(if self.show_debug { "Hide machine panel" } else { "Show machine panel" }).clicked() {
                        toggle_debug = true;
                        ui.close();
                    }
                });
            });
        });

        if toggle_run {
            self.running = !self.running;
            let running = self.running;
            self.store.update(|prefs| prefs.view.running = running);
        }
        if reset {
            self.session.reset();
        }
        if toggle_debug {
            self.show_debug = !self.show_debug;
            let show = self.show_debug;
            self.store.update(|prefs| prefs.view.show_debug = show);
        }
        if let Some(kilobytes) = chosen_ram {
            self.session.set_ram_bytes(kilobytes * 1024);
            self.store.update(|prefs| prefs.machine.ram_kb = kilobytes);
        }
        if let Some(clock) = chosen_clock {
            self.store.update(|prefs| prefs.machine.clock_hz = clock);
        }
        if quit {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }

        self.status_bar(ui);
        if self.show_debug {
            self.machine_panel(ui, &mut chosen_clock, &mut load_rom, &mut builtin_rom);
        }

        egui::CentralPanel::default().show(ui, |ui| {
            let machine = self.session.machine_mut();
            let (screen, keyboard) = machine.screen_and_keyboard_mut();
            vdu_actions = vdu_view::show(ui, screen, keyboard);
        });
        if vdu_actions.stop_program {
            stop_program = true;
        }
        if stop_program {
            self.session.machine_mut().request_break();
            self.session.set_message("stopping the running program");
        }

        if load_rom {
            let path = PathBuf::from(self.rom_path_edit.clone());
            match self.session.load_rom(&path) {
                Ok(message) => {
                    self.session.set_message(message);
                    let rom_path = self.rom_path_edit.clone();
                    self.store.update(|prefs| prefs.machine.rom_path = rom_path);
                }
                Err(error) => self.session.set_message(format!("ROM not loaded: {error}")),
            }
        }
        if builtin_rom {
            self.session.load_builtin_rom();
            self.store.update(|prefs| prefs.machine.rom_path.clear());
            self.rom_path_edit.clear();
        }
    }

    fn on_exit(&mut self) {
        if let Err(error) = self.store.flush() {
            log::warn!("settings could not be saved: {error}");
        }
    }
}

impl App {
    /// The bottom strip: what the machine is doing.
    fn status_bar(&mut self, ui: &mut egui::Ui) {
        let cpu = self.session.machine().cpu();
        let pc = cpu.pc();
        let halted = cpu.halted;
        let running = self.running;
        let ram = self.session.ram_bytes();
        let cycles = self.session.machine().cycles();
        let message = self.session.message().to_string();

        egui::Panel::bottom("status-bar").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("SC/MP II").strong());
                ui.separator();
                ui.label(if running { "running" } else { "paused" });
                ui.separator();
                ui.label(format!("PC {pc:04X}"));
                ui.separator();
                ui.label(format!("{} KiB RAM", ram / 1024));
                ui.separator();
                ui.label(format!("{cycles} cycles"));
                if halted {
                    ui.separator();
                    ui.label(RichText::new("HALT").strong());
                }
            });
            if !message.is_empty() {
                ui.label(RichText::new(message).small());
            }
        });
    }

    /// The left panel: the machine's settings and its registers.
    fn machine_panel(&mut self, ui: &mut egui::Ui, chosen_clock: &mut Option<u32>, load_rom: &mut bool, builtin_rom: &mut bool) {
        let clock_hz = self.store.get().machine.clock_hz;
        let section_frame = |ui: &egui::Ui| {
            egui::Frame::new()
                .fill(ui.visuals().window_fill.lerp_to_gamma(ui.visuals().text_color(), 0.04))
                .stroke(ui.visuals().window_stroke)
                .corner_radius(CornerRadius::same(6))
                .inner_margin(egui::Margin::symmetric(10, 8))
        };

        egui::Panel::left("machine-panel").default_size(260.0).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                craft_ui::layout::Section::new(section_frame(ui)).heading(RichText::new("Machine").strong()).show(ui, |ui| {
                    ui.label("Clock");
                    for (name, hertz) in CLOCK_CHOICES {
                        if ui.radio(*hertz == clock_hz, *name).clicked() {
                            *chosen_clock = Some(*hertz);
                        }
                    }
                    ui.add_space(4.0);
                    let rom = match self.session.rom_source() {
                        RomSource::BuiltIn => "built-in BASIC".to_string(),
                        RomSource::File(path) => format!("file {path}"),
                    };
                    ui.label(format!("ROM: {rom}"));
                });

                ui.add_space(8.0);
                craft_ui::layout::Section::new(section_frame(ui)).heading(RichText::new("Program file").strong()).show(ui, |ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.program_path_edit).desired_width(f32::INFINITY));
                    if ui.button("Use this file").clicked() {
                        let path = self.program_path_edit.clone();
                        self.apply_program_path(&path);
                    }
                    if ui.button("Open into BASIC").clicked() {
                        let path = PathBuf::from(self.program_path_edit.clone());
                        match self.session.open_program(&path) {
                            Ok(message) => self.session.set_message(message),
                            Err(error) => self.session.set_message(format!("open failed: {error}")),
                        }
                    }
                    if ui.button("Save from BASIC").clicked() {
                        match self.session.save_program() {
                            Ok(message) => self.session.set_message(message),
                            Err(error) => self.session.set_message(error),
                        }
                    }
                });

                ui.add_space(8.0);
                craft_ui::layout::Section::new(section_frame(ui)).heading(RichText::new("ROM image").strong()).show(ui, |ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.rom_path_edit).hint_text("path to a NIBL ROM").desired_width(f32::INFINITY));
                    if ui.button("Load ROM file").clicked() {
                        *load_rom = true;
                    }
                    if ui.button("Use the built-in ROM").clicked() {
                        *builtin_rom = true;
                    }
                    ui.label(
                        RichText::new("A NIBL ROM you supply is booted as-is: it talks to the VDU over the serial line on Flag 0 and Sense B.")
                            .small(),
                    );
                });

                ui.add_space(8.0);
                let cpu = self.session.machine().cpu().clone();
                let tape = self.session.machine().tape().state();
                craft_ui::layout::Section::new(section_frame(ui)).heading(RichText::new("Registers").strong()).show(ui, |ui| {
                    ui.monospace(format!("PC  {:04X}   ACC {:02X}  E {:02X}", cpu.pc(), cpu.acc, cpu.e));
                    ui.monospace(format!("SR  {:02X}    P1 {:04X}", cpu.sr, cpu.p[1]));
                    ui.monospace(format!("P2  {:04X}  P3 {:04X}", cpu.p[2], cpu.p[3]));
                    ui.monospace(format!(
                        "tape {}",
                        match tape {
                            TapeState::Idle => "idle",
                            TapeState::Saving => "saving",
                            TapeState::Loading => "loading",
                            TapeState::Failed => "failed",
                        }
                    ));
                });
            });
        });
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1120.0, 760.0]).with_title("SC/MP II Emulator"),
        ..Default::default()
    };
    eframe::run_native("SC/MP II Emulator", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
