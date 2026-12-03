//! Keyboard shortcuts.

use super::*;

impl Studio {
    pub(crate) fn shortcuts(&mut self, ctx: &egui::Context) {
        let typing = ctx.text_edit_focused();
        let pressed = |modifiers, key| ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(modifiers, key)));
        if pressed(Modifiers::COMMAND | Modifiers::SHIFT, Key::S) {
            self.save_work(true);
        }
        if pressed(Modifiers::COMMAND, Key::S) {
            self.save_work(false);
        }
        if pressed(Modifiers::COMMAND, Key::O) {
            self.ask_open(ctx);
        }
        if pressed(Modifiers::COMMAND, Key::N) {
            if self.in_video_mode() {
                self.ask_new_video(ctx);
            } else {
                self.ask_new_scene();
            }
        }
        // F11: fully fullscreen (no title bar), and back to the window.
        if pressed(Modifiers::NONE, Key::F11) {
            let full = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!full));
        }
        if typing {
            return;
        }
        if self.in_video_mode() {
            self.video_shortcuts(ctx);
            return;
        }
        if pressed(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || pressed(Modifiers::COMMAND, Key::Y) {
            self.redo();
        }
        if pressed(Modifiers::COMMAND, Key::Z) {
            self.undo();
        }
        // Over a Water scene's whole course or an Army scene's field, Space held with a drag pans it
        // (Water part 9d): there Space plays or pauses on its release, and only if it didn't pan.
        let space_down = ctx.input(|i| {
            i.events.iter().any(|e| matches!(e, egui::Event::Key { key: Key::Space, pressed: true, repeat: false, .. }))
        });
        let pans = (self.water() && self.water_stage.over_course)
            || (self.army() && self.army_stage.over_field)
            || (self.sand() && self.sand_stage.over_course)
            || (self.light() && self.light_stage.over_table);
        if space_down && pans {
            self.water_stage.space_hold = Some(false);
        } else if ctx.input(|i| i.key_pressed(Key::Space)) && self.water_stage.space_hold.is_none() {
            self.set_playing(!self.playing);
        }
        if ctx.input(|i| i.key_released(Key::Space))
            && let Some(panned) = self.water_stage.space_hold.take()
            && !panned
        {
            self.set_playing(!self.playing);
        }
        // Other keys belong to a slider or button that has the keyboard focus.
        if ctx.memory(|m| m.focused().is_some()) {
            return;
        }
        // D switches between Build and Grade; in Grade mode \ shows Before, Y the Split, O the overlay,
        // J the clipping, and Esc stops the targeted tool.
        if pressed(Modifiers::NONE, Key::D) {
            self.mode = match self.mode {
                crate::grade_mode::EditorMode::Build => crate::grade_mode::EditorMode::Grade,
                crate::grade_mode::EditorMode::Grade => crate::grade_mode::EditorMode::Build,
                crate::grade_mode::EditorMode::Video => crate::grade_mode::EditorMode::Video,
            };
        }
        if self.mode == crate::grade_mode::EditorMode::Grade {
            if pressed(Modifiers::NONE, Key::Backslash) {
                self.grade.toggle_before();
            }
            if pressed(Modifiers::NONE, Key::Y) {
                self.grade.toggle_split();
            }
            if pressed(Modifiers::NONE, Key::O) {
                self.grade.overlay = !self.grade.overlay;
            }
            if pressed(Modifiers::NONE, Key::J) {
                self.grade.clipping = !self.grade.clipping;
            }
            if self.grade.targeted.is_some() && pressed(Modifiers::NONE, Key::Escape) {
                self.grade.targeted = None;
                self.grade.target_drag = None;
            }
        }
        if ctx.input(|i| i.key_pressed(Key::Home)) {
            self.seek(0.0);
        }
        if ctx.input(|i| i.key_pressed(Key::End)) {
            self.set_playing(false);
            self.seek(self.duration());
        }
        // In a Light scene with things picked, the arrows move them and [ ] turn them.
        if self.light()
            && self.mode == crate::grade_mode::EditorMode::Build
            && crate::light_mode::arrange::keys(self, ctx)
        {
            return;
        }
        // Left and Right step one frame; with Shift, one beat. (Shift first: the plain shortcut
        // matches with Shift held too.)
        if pressed(Modifiers::SHIFT, Key::ArrowLeft) {
            self.step(-1.0, true);
        } else if pressed(Modifiers::NONE, Key::ArrowLeft) {
            self.step(-1.0, false);
        }
        if pressed(Modifiers::SHIFT, Key::ArrowRight) {
            self.step(1.0, true);
        } else if pressed(Modifiers::NONE, Key::ArrowRight) {
            self.step(1.0, false);
        }
    }

    /// The keys that act on what is selected, read after the panels so a panel that used one
    /// (the timeline's Delete on a selected key) keeps it: Ctrl+D, Ctrl+C, Ctrl+V, and Delete
    /// from the Lights or Mixer tab (the Things tab's tree reads Delete itself).
    pub(crate) fn late_shortcuts(&mut self, ctx: &egui::Context) {
        if let Some(note) = self.copied_note.take() {
            ctx.copy_text(note);
        }
        if ctx.text_edit_focused() || self.confirm.is_some() || self.offer.is_some() || self.ask_stop_export {
            return;
        }
        let pressed = |modifiers, key| ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(modifiers, key)));
        // egui-winit sends Ctrl+C and Ctrl+V as copy and paste events instead of keys, and Ctrl+V
        // only when the system clipboard holds text (or a picture): a copy here puts a note there.
        let event = |f: fn(&egui::Event) -> bool| ctx.input(|i| i.events.iter().any(f));
        let copy = pressed(Modifiers::COMMAND, Key::C) | event(|e| matches!(e, egui::Event::Copy));
        let paste = pressed(Modifiers::COMMAND, Key::V)
            | event(|e| matches!(e, egui::Event::Paste(_) | egui::Event::PasteImage(_)));
        if self.in_video_mode() {
            self.video_late_shortcuts(ctx, copy, paste);
            return;
        }
        // Grade mode shows no things: only the timeline's keys are copied there, and nothing is
        // pasted (keys could land on settings it doesn't show).
        let building = self.mode == crate::grade_mode::EditorMode::Build;
        if building && pressed(Modifiers::COMMAND, Key::D) {
            self.duplicate_selection();
        }
        if copy && !timeline::copy_keys(self) && building {
            let ids = self.selection.all(&self.scene);
            self.copy_things(&ids);
        }
        if paste && building {
            match &self.clipboard {
                crate::things::Clipboard::Keys(_) => _ = timeline::paste_keys(self),
                crate::things::Clipboard::Things(_) => _ = self.paste_things(None),
                crate::things::Clipboard::Empty => {}
            }
        }
        if building && self.left != LeftPanel::Things && pressed(Modifiers::NONE, Key::Delete) {
            self.delete_selection();
        }
    }
}
