//! The game menu, opened with Esc, F10 or the menu button: resume, settings, save a replay,
//! the replay vault (on the desktop), play again, and leave. Its settings pages change `Settings`, which the game applies and
//! saves (`crate::settings`). Presentation only: it never reaches the simulation, and only
//! hands back what the player chose (`MenuAction`).

use egui::{Align2, Color32, RichText, Vec2};

use crate::hud;
use crate::replay_vault::{Browser, BrowserAction, ShareSlot, Vault};
use crate::settings::{QualityChoice, Settings, PAN_SPEED_RANGE, UI_SCALE_RANGE, UI_SCALE_STEP};

/// The menu's width, in points.
const WIDTH: f32 = 340.0;
/// The replays page's width.
const REPLAYS_WIDTH: f32 = 620.0;
/// How dark the backdrop over the game is.
const BACKDROP: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 120);

/// What the player chose in the menu, for the game to carry out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuAction {
    /// Close the menu and carry on.
    Resume,
    SaveReplay,
    /// The replays page opened: the game hands it the vault (`GameMenu::set_vault`).
    OpenReplays,
    /// Something done in the replays list, for the game to carry out.
    Vault(BrowserAction),
    /// Start the match again.
    Restart,
    /// Leave: back to the site's front page in the browser, or quit on the desktop.
    Leave,
}

/// Which settings page is shown.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Sound,
    Graphics,
    Camera,
    Controls,
    Sharing,
}

impl Tab {
    pub const ALL: [Self; 5] = [Self::Sound, Self::Graphics, Self::Camera, Self::Controls, Self::Sharing];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Sound => "Sound",
            Self::Graphics => "Graphics",
            Self::Camera => "Camera",
            Self::Controls => "Keys",
            Self::Sharing => "Sharing",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
enum Page {
    #[default]
    Main,
    Settings(Tab),
    /// The replay vault's list.
    Replays,
    /// Asking whether to leave a match under way.
    ConfirmLeave,
}

/// What the menu offers here, which depends on what is being played.
#[derive(Clone, Debug, Default)]
pub struct MenuOptions {
    /// A match being recorded, which can be saved as a replay.
    pub can_save_replay: bool,
    /// A match that can start again from the beginning.
    pub can_restart: bool,
    /// A match the player is in, still going, so leaving asks first.
    pub confirm_leave: bool,
    /// Whether the graphics card can draw bloom.
    pub bloom_supported: bool,
    /// Whether there is sound to set.
    pub has_sound: bool,
    /// The game is in a browser, where leaving goes back to the front page.
    pub in_browser: bool,
    /// The replay vault can be browsed here (the desktop: the browser lists it on the front page).
    pub has_vault: bool,
}

/// The menu's state between frames.
#[derive(Debug, Default)]
pub struct GameMenu {
    open: bool,
    page: Page,
    /// The menu stopped the clock when it opened, and starts it again when it closes.
    paused_it: bool,
    /// Waiting for a key to put this game letter on.
    capturing: Option<char>,
    /// The replays page's list, and the vault it shows.
    replays: Browser,
    vault: Option<Vault>,
    /// Where the game puts what came of a share.
    share_slot: ShareSlot,
}

impl GameMenu {
    pub const fn is_open(&self) -> bool {
        self.open
    }

    /// Opens at its first page. `paused_it` says whether opening it stopped the clock.
    pub fn open(&mut self, paused_it: bool) {
        if !self.open {
            self.open = true;
            self.page = Page::Main;
            self.paused_it = paused_it;
        }
    }

    /// Closes it. Whether the clock should start again, as the menu stopped it.
    pub fn close(&mut self) -> bool {
        let resume = self.open && self.paused_it;
        self.open = false;
        self.page = Page::Main;
        self.paused_it = false;
        self.capturing = None;
        resume
    }

    /// Esc while it is open: back a page, or from the first page, closed. Whether it is still
    /// open.
    pub fn back(&mut self) -> bool {
        if self.capturing.take().is_some() {
            return true;
        }
        match self.page {
            Page::Settings(_) | Page::Replays | Page::ConfirmLeave => {
                self.page = Page::Main;
                true
            }
            Page::Main => false,
        }
    }

    /// The game letter waiting for a key, while the Keys page asks for one.
    pub const fn capturing(&self) -> Option<char> {
        self.capturing
    }

    /// The player pressed a key for the letter being set: puts it there.
    pub fn capture(&mut self, settings: &mut Settings, player: char) {
        if let Some(game) = self.capturing.take() {
            settings.bind_key(game, player);
        }
    }

    /// Gives the replays page the vault to show, as it is now.
    pub fn set_vault(&mut self, vault: Vault) {
        self.vault = Some(vault);
    }

    /// A share of the replay `id` started: what comes of it goes in the slot returned.
    pub fn start_share(&mut self, id: &str) -> ShareSlot {
        self.replays.sharing(id);
        std::sync::Arc::clone(&self.share_slot)
    }

    /// Whether the replays page is showing.
    pub fn on_replays(&self) -> bool {
        self.open && self.page == Page::Replays
    }

    /// Whether a settings page is showing.
    pub fn on_settings(&self) -> bool {
        self.open && matches!(self.page, Page::Settings(_))
    }

    /// Draws the menu if it is open, changing `settings` as the player does. What they chose.
    pub fn show(&mut self, ctx: &egui::Context, settings: &mut Settings, options: &MenuOptions) -> Vec<MenuAction> {
        let mut actions = Vec::new();
        if !self.open {
            return actions;
        }
        // A backdrop over the whole game, which takes the clicks meant for the map.
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("game menu backdrop")).fixed_pos(screen.min).order(egui::Order::Middle).interactable(true).show(ctx, |ui| {
            let (_, response) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter().rect_filled(screen, 0.0, BACKDROP);
            if response.clicked() && self.page == Page::Main {
                actions.push(MenuAction::Resume);
            }
        });
        let title = match self.page {
            Page::Main => "Menu",
            Page::Settings(_) => "Settings",
            Page::Replays => "Your replays",
            Page::ConfirmLeave => "Leave the match?",
        };
        egui::Window::new(title)
            .id(egui::Id::new("game menu"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_TOP, Vec2::new(0.0, (screen.height() * 0.3).max(60.0)))
            .collapsible(false)
            .resizable(false)
            .fixed_size(Vec2::new(if self.page == Page::Replays { REPLAYS_WIDTH } else { WIDTH }, 0.0))
            .frame(egui::Frame::window(&ctx.style()).fill(hud::PANEL_FILL))
            .show(ctx, |ui| match self.page {
                Page::Main => self.main_page(ui, options, &mut actions),
                Page::Settings(tab) => self.settings_page(ui, tab, settings, options),
                Page::Replays => self.replays_page(ui, &mut actions),
                Page::ConfirmLeave => self.confirm_page(ui, options, &mut actions),
            });
        actions
    }

    fn main_page(&mut self, ui: &mut egui::Ui, options: &MenuOptions, actions: &mut Vec<MenuAction>) {
        let wide = |ui: &mut egui::Ui, text: &str| ui.add_sized(Vec2::new(WIDTH, 30.0), egui::Button::new(RichText::new(text).size(15.0)));
        ui.spacing_mut().item_spacing.y = 6.0;
        if wide(ui, "Resume").on_hover_text("[Esc] Back to the game.").clicked() {
            actions.push(MenuAction::Resume);
        }
        if wide(ui, "Settings").on_hover_text("Sound, graphics, interface size and camera.").clicked() {
            self.page = Page::Settings(Tab::default());
        }
        if options.can_save_replay && wide(ui, "Save replay").on_hover_text("[Ctrl+S] Star the match in your replays, so that it is kept for good.").clicked() {
            actions.push(MenuAction::SaveReplay);
        }
        if options.has_vault && wide(ui, "Replays").on_hover_text("Every match you play, kept to watch again: search, star and prune them.").clicked() {
            self.page = Page::Replays;
            actions.push(MenuAction::OpenReplays);
        }
        if options.can_restart && wide(ui, "Play again").on_hover_text("Start this match again from the beginning.").clicked() {
            actions.push(MenuAction::Restart);
        }
        let leave = if options.in_browser { "Leave to the front page" } else { "Quit" };
        if wide(ui, leave).clicked() {
            if options.confirm_leave {
                self.page = Page::ConfirmLeave;
            } else {
                actions.push(MenuAction::Leave);
            }
        }
    }

    fn confirm_page(&mut self, ui: &mut egui::Ui, options: &MenuOptions, actions: &mut Vec<MenuAction>) {
        ui.label("The match is still going. Leaving ends it for you.");
        if options.can_save_replay {
            ui.label(RichText::new("It is kept in your replays either way. Save it to star it.").color(hud::DIM_TEXT));
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.button(if options.in_browser { "Leave" } else { "Quit" }).clicked() {
                actions.push(MenuAction::Leave);
            }
            if options.can_save_replay && ui.button("Save replay").clicked() {
                actions.push(MenuAction::SaveReplay);
            }
            if ui.button("Stay").clicked() {
                self.page = Page::Main;
            }
        });
    }

    fn replays_page(&mut self, ui: &mut egui::Ui, actions: &mut Vec<MenuAction>) {
        let finished = self.share_slot.lock().ok().and_then(|mut slot| slot.take());
        if let Some((id, result)) = finished {
            if let Ok(link) = &result {
                ui.ctx().output_mut(|output| output.copied_text = link.clone());
                if let Some(vault) = self.vault.as_mut() {
                    vault.set_shared(&id, link);
                }
            }
            self.replays.shared(id, result);
        }
        if self.replays.is_sharing() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
        }
        let empty = Vault::default();
        let vault = self.vault.as_ref().unwrap_or(&empty);
        let done = self.replays.show(ui, vault, crate::replay_vault::current_units(), crate::replay_vault::now_seconds());
        actions.extend(done.into_iter().map(MenuAction::Vault));
        ui.separator();
        if ui.button("Back").on_hover_text("[Esc]").clicked() {
            self.page = Page::Main;
        }
    }

    fn settings_page(&mut self, ui: &mut egui::Ui, tab: Tab, settings: &mut Settings, options: &MenuOptions) {
        ui.horizontal(|ui| {
            for each in Tab::ALL {
                if ui.selectable_label(each == tab, RichText::new(each.name()).size(14.0)).clicked() {
                    self.page = Page::Settings(each);
                }
            }
        });
        ui.separator();
        if tab == Tab::Sound && !options.has_sound {
            ui.label(RichText::new("No sound plays here: there is no sound device, or this view has none.").color(hud::DIM_TEXT));
        }
        egui::Grid::new(("settings", tab.name())).num_columns(2).spacing([14.0, 10.0]).min_col_width(96.0).show(ui, |ui| match tab {
            Tab::Sound => sound_settings(ui, settings, options),
            Tab::Graphics => graphics_settings(ui, settings, options),
            Tab::Camera => camera_settings(ui, settings),
            Tab::Sharing => sharing_settings(ui, settings),
            Tab::Controls => {}
        });
        if tab == Tab::Controls {
            self.key_settings(ui, settings);
        }
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("Back").on_hover_text("[Esc]").clicked() {
                self.page = Page::Main;
            }
            if ui.button(format!("Reset {}", tab.name().to_lowercase())).on_hover_text("Put this page's settings back as they first were.").clicked() {
                reset(settings, tab);
            }
        });
    }
}

/// Puts one page's settings back to their defaults, leaving the other pages' as they are.
pub fn reset(settings: &mut Settings, tab: Tab) {
    let defaults = Settings::default();
    match tab {
        Tab::Sound => {
            settings.volume = defaults.volume;
            settings.muted = defaults.muted;
            settings.ambience = defaults.ambience;
            settings.effects = defaults.effects;
        }
        Tab::Graphics => {
            settings.quality = defaults.quality;
            settings.bloom = defaults.bloom;
            settings.ui_scale = defaults.ui_scale;
        }
        Tab::Camera => {
            settings.pan_speed = defaults.pan_speed;
            settings.edge_scroll = defaults.edge_scroll;
            settings.screen_shake = defaults.screen_shake;
        }
        Tab::Controls => settings.keys = defaults.keys,
        Tab::Sharing => settings.world_tally = defaults.world_tally,
    }
}

impl GameMenu {
    /// The Keys page: each of the game's letter keys, the key it is on, and what it does. Click
    /// a key, then press the one to put it on; the two swap.
    fn key_settings(&mut self, ui: &mut egui::Ui, settings: &Settings) {
        let keymap = settings.keymap();
        ui.label(RichText::new("Click a key, then press the letter to move it to. The two keys swap. Ctrl shortcuts follow their letter.").color(hud::DIM_TEXT));
        egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(320.0).min_scrolled_height(320.0).show(ui, |ui| {
            egui::Grid::new("keys").num_columns(2).spacing([14.0, 6.0]).striped(true).show(ui, |ui| {
                for letter in crate::input::hotkeys::rebindable() {
                    let waiting = self.capturing == Some(letter);
                    let text = if waiting { "Press a key".to_string() } else { keymap.physical_of(letter).to_string() };
                    let moved = keymap.physical_of(letter) != letter;
                    let label = RichText::new(text).monospace().size(14.0).color(if moved { hud::GLOW } else { hud::TEXT });
                    let hint = if moved { format!("Usually {letter}. Click to change.") } else { "Click to change.".to_string() };
                    if ui.add(egui::Button::new(label).selected(waiting).min_size(Vec2::new(96.0, 22.0))).on_hover_text(hint).clicked() {
                        self.capturing = if waiting { None } else { Some(letter) };
                    }
                    ui.label(crate::input::hotkeys::uses_of(letter).join(", "));
                    ui.end_row();
                }
            });
        });
    }
}

fn percent_slider(ui: &mut egui::Ui, value: &mut u8, enabled: bool) -> egui::Response {
    ui.add_enabled(enabled, egui::Slider::new(value, 0..=100).suffix("%"))
}

fn sound_settings(ui: &mut egui::Ui, settings: &mut Settings, options: &MenuOptions) {
    let enabled = options.has_sound;
    ui.label("Volume");
    percent_slider(ui, &mut settings.volume, enabled).on_hover_text("[-] [=] Everything together.");
    ui.end_row();
    ui.label("");
    ui.add_enabled(enabled, egui::Checkbox::new(&mut settings.muted, "Mute")).on_hover_text("[N] when no build bar uses it.");
    ui.end_row();
    ui.label("Ambience");
    percent_slider(ui, &mut settings.ambience, enabled).on_hover_text("Building, factories, the sea, engines and aircraft.");
    ui.end_row();
    ui.label("Battle");
    percent_slider(ui, &mut settings.effects, enabled).on_hover_text("Guns, hits and explosions. Alarms always play at the full volume above.");
    ui.end_row();
}

fn graphics_settings(ui: &mut egui::Ui, settings: &mut Settings, options: &MenuOptions) {
    ui.label("Quality");
    ui.horizontal(|ui| {
        for choice in QualityChoice::ALL {
            let hint = match choice {
                QualityChoice::Automatic => "Low in the browser, high on the desktop.",
                QualityChoice::Low => "Simpler water and shore, for slower graphics cards.",
                QualityChoice::High => "The full sea and shore.",
            };
            ui.selectable_value(&mut settings.quality, choice, choice.name()).on_hover_text(hint);
        }
    });
    ui.end_row();
    ui.label("Bloom");
    let bloom = ui.add_enabled(options.bloom_supported, egui::Checkbox::new(&mut settings.bloom, "Glow round bright light"));
    if options.bloom_supported {
        bloom.on_hover_text("[F8] Sun glints, fire and engines glow softly. Costs some speed.");
    } else {
        bloom.on_disabled_hover_text("This graphics card cannot draw bloom.");
    }
    ui.end_row();
    ui.label("Interface size");
    ui.add(egui::Slider::new(&mut settings.ui_scale, UI_SCALE_RANGE.0..=UI_SCALE_RANGE.1).step_by(f64::from(UI_SCALE_STEP)).custom_formatter(|value, _| format!("{:.0}%", value * 100.0)))
        .on_hover_text("Panels, buttons and text, larger or smaller. Takes effect when you let go.");
    ui.end_row();
}

fn camera_settings(ui: &mut egui::Ui, settings: &mut Settings) {
    ui.label("Pan speed");
    ui.add(egui::Slider::new(&mut settings.pan_speed, PAN_SPEED_RANGE.0..=PAN_SPEED_RANGE.1).step_by(0.05).custom_formatter(|value, _| format!("{:.0}%", value * 100.0)))
        .on_hover_text("How fast the arrow keys and the window's edges move the camera.");
    ui.end_row();
    ui.label("Edge scrolling");
    ui.checkbox(&mut settings.edge_scroll, "Pan when the pointer is at the window's edge");
    ui.end_row();
    ui.label("Screen shake");
    ui.checkbox(&mut settings.screen_shake, "Heavy artillery shakes the view as it fires nearby")
        .on_hover_text("Only zoomed in, close to the gun.");
    ui.end_row();
}

fn sharing_settings(ui: &mut egui::Ui, settings: &mut Settings) {
    ui.label("World tally");
    ui.checkbox(&mut settings.world_tally, "Add my matches to the world tally").on_hover_text(
        "Every match adds what it built and destroyed to four totals across everyone's matches, shown on the website and at the end of a match. Only those four numbers are sent: nothing about you.",
    );
    ui.end_row();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_restarts_the_clock_only_if_it_stopped_it() {
        let mut menu = GameMenu::default();
        menu.open(true);
        assert!(menu.is_open());
        assert!(menu.close(), "it paused the match, so closing resumes it");
        menu.open(false);
        assert!(!menu.close(), "the match was already paused");
        assert!(!menu.close(), "closing a closed menu changes nothing");
    }

    #[test]
    fn opening_an_open_menu_keeps_who_paused() {
        let mut menu = GameMenu::default();
        menu.open(true);
        menu.open(false);
        assert!(menu.close());
    }

    #[test]
    fn esc_steps_back_a_page_then_closes() {
        let mut menu = GameMenu::default();
        menu.open(false);
        menu.page = Page::Settings(Tab::Camera);
        assert!(menu.on_settings());
        assert!(menu.back(), "from settings back to the first page");
        assert!(!menu.on_settings());
        assert!(!menu.back(), "from the first page it closes");
    }

    #[test]
    fn a_key_pressed_while_asking_moves_the_letter() {
        let mut menu = GameMenu::default();
        let mut settings = Settings::default();
        menu.open(false);
        menu.page = Page::Settings(Tab::Controls);
        menu.capturing = Some('M');
        menu.capture(&mut settings, 'H');
        assert_eq!(settings.keymap().physical_of('M'), 'H');
        assert_eq!(menu.capturing(), None);
        menu.capturing = Some('X');
        assert!(menu.back(), "Esc stops asking, and stays on the page");
        assert!(menu.on_settings());
        assert_eq!(menu.capturing(), None);
    }

    #[test]
    fn reset_puts_back_only_its_own_page() {
        let mut settings = Settings { volume: 10, muted: true, ambience: 5, effects: 7, quality: QualityChoice::Low, bloom: true, ui_scale: 1.3, pan_speed: 1.7, edge_scroll: true, screen_shake: false, world_tally: false, keys: [("M".to_string(), "H".to_string()), ("H".to_string(), "M".to_string())].into_iter().collect() };
        reset(&mut settings, Tab::Sound);
        assert_eq!((settings.volume, settings.muted, settings.ambience, settings.effects), (60, false, 100, 100));
        assert_eq!(settings.quality, QualityChoice::Low);
        reset(&mut settings, Tab::Graphics);
        assert_eq!((settings.quality, settings.bloom), (QualityChoice::Automatic, false));
        assert!((settings.pan_speed - 1.7).abs() < f32::EPSILON);
        reset(&mut settings, Tab::Camera);
        assert!(!settings.keys.is_empty());
        reset(&mut settings, Tab::Controls);
        assert!(!settings.world_tally);
        reset(&mut settings, Tab::Sharing);
        assert_eq!(settings, Settings::default());
    }

    #[test]
    fn a_closed_menu_draws_nothing() {
        let ctx = egui::Context::default();
        let mut menu = GameMenu::default();
        let mut settings = Settings::default();
        let mut actions = Vec::new();
        let _ = ctx.run(egui::RawInput::default(), |ctx| actions = menu.show(ctx, &mut settings, &MenuOptions::default()));
        assert!(actions.is_empty());
    }

    #[test]
    fn every_page_draws() {
        let ctx = egui::Context::default();
        let mut menu = GameMenu::default();
        let mut settings = Settings::default();
        let options = MenuOptions { can_save_replay: true, can_restart: true, confirm_leave: true, bloom_supported: false, has_sound: false, in_browser: true, has_vault: true };
        menu.open(false);
        for page in [Page::Main, Page::Settings(Tab::Sound), Page::Settings(Tab::Graphics), Page::Settings(Tab::Camera), Page::Settings(Tab::Controls), Page::Settings(Tab::Sharing), Page::Replays, Page::ConfirmLeave] {
            menu.page = page;
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                menu.show(ctx, &mut settings, &options);
            });
        }
        assert_eq!(settings, Settings::default(), "drawing changes nothing");
    }
}
