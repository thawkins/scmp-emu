//! Painting the virtual VDU and typing into it.
//!
//! The VDU is a fixed 64 x 16 character grid painted with a monospace font. It
//! takes keyboard focus on a click and turns the keys pressed while it has
//! focus into bytes for the emulated machine's keyboard queue.

use egui::{Align2, Color32, CornerRadius, FontId, Painter, Rect, Sense, Ui};
use scmp_core::vdu::{KeyboardBuffer, Screen};

/// The colour of the phosphor.
const INK: Color32 = Color32::from_rgb(0x7D, 0xF0, 0x7D);
/// The colour of the glass behind it.
const GLASS: Color32 = Color32::from_rgb(0x0B, 0x10, 0x0B);
/// How much of a cell the glyph may fill.
const GLYPH_FILL: f32 = 0.86;
/// The glyphs are drawn at a fraction of the room a cell has. Half size leaves
/// the 64-column screen the breathing room the original terminal had.
const GLYPH_SCALE: f32 = 0.5;

/// What the operator asked for with the VDU in focus.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct VduActions {
    /// Escape was pressed: stop the program the emulated machine is running.
    pub stop_program: bool,
}

/// Paint `screen` in the space `ui` has left, feed any keys typed while it has
/// focus into `keyboard`, and report the commands that are not bytes for the
/// machine.
pub fn show(ui: &mut Ui, screen: &Screen, keyboard: &mut KeyboardBuffer) -> VduActions {
    let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click());
    if response.clicked() {
        response.request_focus();
    }

    let label = format!("VDU, {} by {} characters", screen.cols(), screen.rows());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, ui.is_enabled(), label.clone()));
    response.widget_info(|| egui::WidgetInfo::text_edit(ui.is_enabled(), label.clone(), label.clone(), false));

    let rect = response.rect;
    painter.rect_filled(rect, CornerRadius::same(6), GLASS);

    let cols = screen.cols().max(1) as f32;
    let rows = screen.rows().max(1) as f32;
    let cell_width = rect.width() / cols;
    let cell_height = rect.height() / rows;
    let font_size = ((cell_height * GLYPH_FILL).min(cell_width * 1.7) * GLYPH_SCALE).max(6.0);

    paint_glyphs(&painter, rect, screen, cell_width, cell_height, font_size);
    if screen.cursor_visible() && response.has_focus() {
        paint_cursor(&painter, rect, screen, cell_width, cell_height);
    }

    if response.has_focus() { collect_keys(ui, keyboard) } else { VduActions::default() }
}

/// Paint every row of the screen.
fn paint_glyphs(painter: &Painter, rect: Rect, screen: &Screen, cell_width: f32, cell_height: f32, font_size: f32) {
    let font = FontId::monospace(font_size);
    for (row, line) in screen.text().iter().enumerate() {
        let top_left = egui::pos2(rect.left(), rect.top() + row as f32 * cell_height);
        painter.text(top_left, Align2::LEFT_TOP, line, font.clone(), INK);
    }
    let _ = cell_width;
}

/// Paint a block over the cell the cursor is on.
fn paint_cursor(painter: &Painter, rect: Rect, screen: &Screen, cell_width: f32, cell_height: f32) {
    let cell = Rect::from_min_size(
        egui::pos2(rect.left() + screen.cursor_x() as f32 * cell_width, rect.top() + screen.cursor_y() as f32 * cell_height),
        egui::vec2(cell_width, cell_height),
    );
    painter.rect_filled(cell, CornerRadius::ZERO, INK.gamma_multiply(0.75));
}

/// Turn this frame's key events into bytes for the machine, and report the
/// commands that are not bytes.
fn collect_keys(ui: &Ui, keyboard: &mut KeyboardBuffer) -> VduActions {
    let mut actions = VduActions::default();
    let events = ui.input(|input| input.events.clone());
    for event in events {
        match event {
            egui::Event::Text(text) => {
                for character in text.chars() {
                    if character == '\r' || character == '\n' {
                        continue;
                    }
                    if character.is_ascii() && !character.is_ascii_control() {
                        keyboard.push(character as u8);
                    }
                }
            }
            egui::Event::Key { key, pressed: true, .. } => match key {
                egui::Key::Enter => {
                    keyboard.push(b'\r');
                }
                egui::Key::Backspace => {
                    keyboard.push(0x08);
                }
                egui::Key::Tab => {
                    keyboard.push(b'\t');
                }
                egui::Key::Escape => {
                    actions.stop_program = true;
                }
                _ => {}
            },
            _ => {}
        }
    }
    actions
}
