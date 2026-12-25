use crate::system::updater::{spawn_update_check, spawn_update_download, UpdateEvent};
use crate::ui::settings::{SettingsTab, UpdateUiState, APP_VERSION};
use crate::config::AppConfig;
use crate::hidpp::features::DeviceCapabilities;
use crate::hidpp::worker::{
    HardwareCommand, HardwareEvent, HardwareWorkerHandle, IncompatibleMouseInfo, WorkerPrefs,
};
use crate::system::logger::log_warn;
use crate::system::startup::set_start_with_windows;
#[cfg(windows)]
use crate::system::tray::AppTray;
use crate::system::tray::TrayAction;
use crate::ui::components::MouseTextures;
use crate::ui::theme::{apply_theme, setup_windows_fonts, AppPalette};
use crate::ui::{controls, dashboard, settings};
use crossbeam_channel::{Receiver, Sender};
use egui::{pos2, vec2, Color32, RichText, Rounding, Sense, Stroke, ViewportCommand};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Dashboard,
    DeviceTuning,
    Settings,
}

impl Page {
    const ALL: [Self; 3] = [Self::Dashboard, Self::DeviceTuning, Self::Settings];

    fn label(self) -> &'static str {
        match self {
            Self::Dashboard => "Dashboard",
            Self::DeviceTuning => "Mouse Settings",
            Self::Settings => "Settings",
        }
    }
}

fn draw_heart(painter: &egui::Painter, center: egui::Pos2, r: f32, color: Color32) {
    let left_lobe = pos2(center.x - r * 0.45, center.y - r * 0.25);
    let right_lobe = pos2(center.x + r * 0.45, center.y - r * 0.25);
    painter.circle_filled(left_lobe, r * 0.52, color);
    painter.circle_filled(right_lobe, r * 0.52, color);
    let tri = vec![
        pos2(center.x - r * 0.92, center.y - r * 0.05),
        pos2(center.x + r * 0.92, center.y - r * 0.05),
        pos2(center.x, center.y + r * 0.95),
    ];
    painter.add(egui::Shape::convex_polygon(tri, color, Stroke::NONE));
}


fn draw_app_icon(painter: &egui::Painter, center: egui::Pos2, size: f32, p: AppPalette) {
    let body_rect = egui::Rect::from_center_size(center, vec2(size * 0.72, size * 0.94));
    let body_fill = if p.is_dark {
        Color32::from_rgb(56, 56, 56)
    } else {
        Color32::from_rgb(44, 44, 44)
    };
    let border = if p.is_dark {
        Color32::from_rgb(120, 120, 120)
    } else {
        Color32::from_rgb(90, 90, 90)
    };
    painter.rect_filled(body_rect, Rounding::same(size * 0.36), body_fill);
    painter.rect_stroke(body_rect, Rounding::same(size * 0.36), Stroke::new(1.0_f32, border));
    // Rear LIGHTSYNC U-strip accent
    let arc_rect = egui::Rect::from_center_size(
        pos2(center.x, center.y + size * 0.22),
        vec2(size * 0.50, size * 0.28),
    );
    painter.rect_stroke(
        arc_rect,
        Rounding::same(size * 0.14),
        Stroke::new(1.4_f32, Color32::from_rgb(96, 205, 255)),
    );
    // Scroll wheel
    let wheel = egui::Rect::from_center_size(
        pos2(center.x, center.y - size * 0.22),
        vec2(size * 0.14, size * 0.26),
    );
    painter.rect_filled(wheel, Rounding::same(1.0_f32), Color32::from_rgb(200, 200, 200));
}

/// Neutral grey Fluent 2 sidebar item (always clickable, never greyed out or blue).
fn fluent_nav_item(ui: &mut egui::Ui, p: AppPalette, label: &str, selected: bool, enabled: bool) -> bool {
    let desired = vec2(ui.available_width(), 38.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(desired, sense);
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let hover_t = ui.ctx().animate_bool_with_time(resp.id.with("nh"), enabled && resp.hovered(), 0.14);
    let sel_t = ui.ctx().animate_bool_with_time(resp.id.with("ns"), enabled && selected, 0.18);

    if sel_t > 0.01 || hover_t > 0.01 {
        let alpha = (sel_t * 255.0).max(hover_t * 170.0).clamp(0.0, 255.0) as u8;
        let base = if selected || sel_t > 0.5 { p.nav_active } else { p.nav_hover };
        let bg = Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), alpha);
        ui.painter().rect_filled(rect, Rounding::same(6.0_f32), bg);
    }

    // Smooth Windows 11 left indicator bar growing in height on active tab
    if sel_t > 0.02 {
        let bar_h = 18.0 * sel_t;
        let bar = egui::Rect::from_min_size(
            pos2(rect.left() + 2.0, rect.center().y - bar_h * 0.5),
            vec2(3.5, bar_h),
        );
        let bar_color = if p.is_dark {
            Color32::from_rgb(176, 176, 176)
        } else {
            Color32::from_rgb(76, 76, 76)
        };
        ui.painter()
            .rect_filled(bar, Rounding::same(2.0_f32), bar_color);
    }

    let text_color = if !enabled {
        Color32::from_rgba_unmultiplied(
            p.text_secondary.r(),
            p.text_secondary.g(),
            p.text_secondary.b(),
            100,
        )
    } else if selected {
        p.text_primary
    } else {
        p.text_secondary
    };
    ui.painter().text(
        pos2(rect.left() + 16.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(14.0),
        text_color,
    );

    enabled && resp.clicked()
}

pub struct LogitechG102HubApp {
    cfg: AppConfig,
    active_page: Page,
    page_transition_time: Instant,
    textures: MouseTextures,
    app_logo: Option<egui::TextureHandle>,
    caps: Option<DeviceCapabilities>,
    incompatible: Option<IncompatibleMouseInfo>,
    worker: Option<HardwareWorkerHandle>,
    #[cfg(windows)]
    _tray: Option<AppTray>,
    tray_rx: Option<Receiver<TrayAction>>,
    allow_exit: bool,
    ghub_running: bool,
    ghub_feedback: Option<(String, bool, Instant)>,
    ghub_waiting_click: bool,
    last_status: String,
    hex_input: String,
    selected_speed_idx: usize,
    settings_tab: settings::SettingsTab,
    update_tx: Sender<UpdateEvent>,
    update_rx: Receiver<UpdateEvent>,
    update_state: UpdateUiState,
    show_update_modal: bool,
    single_instance_show: std::sync::Arc<std::sync::atomic::AtomicBool>,
    hide_on_first_frame: bool,
    needs_center_restore: bool,
    show_reset_modal: bool,
    show_exit_modal: bool,
    show_add_dpi_modal: bool,
    add_dpi_draft: u16,
    pending_win_save_at: Option<Instant>,
    last_theme: crate::config::ThemeMode,
}

impl LogitechG102HubApp {
    pub fn new(cc: &eframe::CreationContext<'_>, single_instance_show: std::sync::Arc<std::sync::atomic::AtomicBool>, start_hidden: bool) -> Self {
        setup_windows_fonts(&cc.egui_ctx);
        let textures = MouseTextures::empty();
        let app_logo = image::load_from_memory(include_bytes!("../assets/rusto_g102_logo.png"))
            .ok()
            .map(|img| {
                let rgba = img
                    .resize_exact(48, 48, image::imageops::FilterType::Lanczos3)
                    .to_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                let color_img = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                cc.egui_ctx.load_texture("rusto_g102_logo", color_img, egui::TextureOptions::LINEAR)
            });

        let cfg = AppConfig::load();
        let hex_input = cfg.rgb.hex();
        let initial_prefs = WorkerPrefs {
            dpi_speeds: cfg.dpi_speeds.clone(),
            active_dpi: cfg.active_dpi,
            polling_rate_hz: cfg.polling_rate_hz,
            notifications_enabled: cfg.notifications_enabled,
            ghub_auto_close: cfg.ghub_auto_close,
            rgb: cfg.rgb.clone(),
        };
        let worker = HardwareWorkerHandle::spawn(initial_prefs, start_hidden, false);
        let (update_tx, update_rx): (Sender<UpdateEvent>, Receiver<UpdateEvent>) =
            crossbeam_channel::unbounded();
        // Automatically check GitHub for updates on startup (respects pre-release toggle).
        spawn_update_check(
            APP_VERSION,
            cfg.get_prerelease_updates,
            false,
            update_tx.clone(),
        );

        #[cfg(windows)]
        let (tray_obj, tray_rx) = {
            crate::system::tray::apply_windows_menu_theme(cfg.theme);
            let tray = AppTray::try_create();
            let rx = if let Some(t) = tray.as_ref() {
                let (tx, rx): (Sender<TrayAction>, Receiver<TrayAction>) =
                    crossbeam_channel::unbounded();
                let show_id = t.show_id().clone();
                let dashboard_id = t.dashboard_id().clone();
                let tuning_id = t.tuning_id().clone();
                let settings_id = t.settings_id().clone();
                let exit_id = t.exit_id().clone();
                let ctx_clone = cc.egui_ctx.clone();
                std::thread::Builder::new()
                    .name("g102-tray-poller".into())
                    .spawn(move || loop {
                        if let Ok(event) = tray_icon::menu::MenuEvent::receiver().try_recv() {
                            let act = if event.id == show_id {
                                Some(TrayAction::ShowWindow)
                            } else if event.id == dashboard_id {
                                Some(TrayAction::OpenDashboard)
                            } else if event.id == tuning_id {
                                Some(TrayAction::OpenDeviceTuning)
                            } else if event.id == settings_id {
                                Some(TrayAction::OpenSettings)
                            } else if event.id == exit_id {
                                Some(TrayAction::ExitApp)
                            } else {
                                None
                            };
                            if let Some(a) = act {
                                let is_exit = a == TrayAction::ExitApp;
                                let _ = tx.send(a);
                                if is_exit {
                                    ctx_clone.send_viewport_cmd(ViewportCommand::Close);
                                    ctx_clone.request_repaint();
                                    break;
                                } else {
                                    ctx_clone.send_viewport_cmd(ViewportCommand::Visible(true));
                                    ctx_clone.send_viewport_cmd(ViewportCommand::Focus);
                                    ctx_clone.request_repaint();
                                    crate::system::single_instance::restore_window();
                                }
                            }
                        }
                        while let Ok(event) = tray_icon::TrayIconEvent::receiver().try_recv() {
                            if let tray_icon::TrayIconEvent::Click {
                                button: tray_icon::MouseButton::Left,
                                button_state: tray_icon::MouseButtonState::Up,
                                ..
                            } = event
                            {
                                let _ = tx.send(TrayAction::ShowWindow);
                                ctx_clone.send_viewport_cmd(ViewportCommand::Visible(true));
                                ctx_clone.send_viewport_cmd(ViewportCommand::Focus);
                                ctx_clone.request_repaint();
                                crate::system::single_instance::restore_window();
                            }
                        }
                        std::thread::sleep(Duration::from_millis(80));
                    })
                    .ok();
                Some(rx)
            } else {
                None
            };
            (tray, rx)
        };

        #[cfg(target_os = "linux")]
        let tray_rx: Option<Receiver<TrayAction>> = {
            let (tx, rx): (Sender<TrayAction>, Receiver<TrayAction>) =
                crossbeam_channel::unbounded();
            crate::system::tray::spawn_linux_tray(tx, cc.egui_ctx.clone());
            Some(rx)
        };

        #[cfg(not(any(windows, target_os = "linux")))]
        let tray_rx: Option<Receiver<TrayAction>> = None;

        let last_theme = cfg.theme;
        Self {
            cfg,
            active_page: match std::env::args()
                .find_map(|a| a.strip_prefix("--page=").map(str::to_string))
                .as_deref()
            {
                Some("settings") => Page::Settings,
                Some("tuning") => Page::DeviceTuning,
                _ => Page::Dashboard,
            },
            page_transition_time: Instant::now(),
            textures,
            app_logo,
            caps: None,
            incompatible: None,
            worker: Some(worker),
            #[cfg(windows)]
            _tray: tray_obj,
            tray_rx,
            allow_exit: false,
            ghub_running: false,
            ghub_feedback: None,
            ghub_waiting_click: false,
            last_status: "Looking for your Logitech G102...".into(),
            hex_input,
            selected_speed_idx: 0,
            settings_tab: settings::SettingsTab::Preferences,
            update_tx,
            update_rx,
            update_state: UpdateUiState::default(),
            show_update_modal: false,
            single_instance_show,
            hide_on_first_frame: start_hidden,
            needs_center_restore: start_hidden,
            show_reset_modal: false,
            show_exit_modal: false,
            show_add_dpi_modal: false,
            add_dpi_draft: 1600,
            pending_win_save_at: None,
            last_theme,
        }
    }

    fn send_cmd(&self, cmd: HardwareCommand) {
        if let Some(worker) = self.worker.as_ref() {
            let _ = worker.tx.send(cmd);
        }
    }

    fn sync_worker_prefs(&self) {
        self.send_cmd(HardwareCommand::UpdatePrefs(WorkerPrefs {
            dpi_speeds: self.cfg.dpi_speeds.clone(),
            active_dpi: self.cfg.active_dpi,
            polling_rate_hz: self.cfg.polling_rate_hz,
            notifications_enabled: self.cfg.notifications_enabled,
            ghub_auto_close: self.cfg.ghub_auto_close,
            rgb: self.cfg.rgb.clone(),
        }));
    }

    fn save_config(&mut self) {
        self.sync_worker_prefs();
        if let Err(err) = self.cfg.save() {
            self.last_status = format!("Could not save settings: {err}");
        }
    }

    fn pump_background_events(&mut self, ctx: &egui::Context) {
        if self.single_instance_show.swap(false, Ordering::Relaxed) {
            if let Some(w) = self.worker.as_ref() {
                w.window_hidden.store(false, Ordering::Relaxed);
            }
            if self.needs_center_restore {
                self.needs_center_restore = false;
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos2(140.0, 90.0)));
            }
            ctx.send_viewport_cmd(ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        }
        let mut pending = Vec::new();
        if let Some(worker) = self.worker.as_ref() {
            while let Ok(evt) = worker.rx.try_recv() {
                pending.push(evt);
            }
        }

        for evt in pending {
            match evt {
                HardwareEvent::Connected(dev) => {
                    self.last_status = format!("Connected: {}", dev.model_name);
                    self.incompatible = None;
                    self.caps = Some(dev);
                }
                HardwareEvent::IncompatibleMouse(info) => {
                    self.caps = None;
                    self.last_status = format!("Unsupported mouse: {}", info.name);
                    self.incompatible = Some(info);
                }
                HardwareEvent::Disconnected => {
                    self.caps = None;
                    self.incompatible = None;
                    self.last_status = "No Logitech G102 found. Looking for your mouse...".into();
                }
                HardwareEvent::DpiApplied { dpi } => {
                    if let Some(dev) = self.caps.as_mut() {
                        dev.current_dpi = Some(dpi);
                    }
                    if self.cfg.active_dpi != dpi {
                        self.cfg.active_dpi = dpi;
                        let _ = self.cfg.save();
                    }
                    if let Some(idx) = self.cfg.dpi_speeds.iter().position(|&d| d == dpi) {
                        self.selected_speed_idx = idx;
                    }
                    self.last_status = format!("DPI set to {dpi}");
                }
                HardwareEvent::PollingRateApplied(hz) => {
                    if let Some(dev) = self.caps.as_mut() {
                        dev.current_polling_rate = Some(hz);
                    }
                    self.cfg.polling_rate_hz = hz;
                    self.last_status = format!("Polling rate set to {hz} Hz");
                }
                HardwareEvent::RgbApplied(msg) => {
                    self.last_status = msg;
                }
                HardwareEvent::GhubStatus { running, note } => {
                    self.ghub_running = running;
                    if self.ghub_waiting_click {
                        self.ghub_waiting_click = false;
                        if let Some(n) = note {
                            self.ghub_feedback = Some((n, running, Instant::now()));
                        } else if !running {
                            self.ghub_feedback = Some((
                                "G HUB is not running".into(),
                                false,
                                Instant::now(),
                            ));
                        } else {
                            self.ghub_feedback = Some((
                                "G HUB is running".into(),
                                true,
                                Instant::now(),
                            ));
                        }
                    } else if let Some(n) = note {
                        self.last_status = n;
                    }
                }
                HardwareEvent::Error(err) => {
                    log_warn(&format!("UI received hardware error: {err}"));
                    self.last_status = err;
                }
                HardwareEvent::StatusNote(note) => {
                    self.last_status = note;
                }
            }
        }

        if let Some((_, _, shown_at)) = self.ghub_feedback.as_ref() {
            if shown_at.elapsed() >= Duration::from_millis(3500) {
                self.ghub_feedback = None;
            }
        }
        let mut upd_events = Vec::new();
        while let Ok(ev) = self.update_rx.try_recv() {
            upd_events.push(ev);
        }
        for ev in upd_events {
            match ev {
                UpdateEvent::CheckStarted { manual } => {
                    self.update_state.checking = true;
                    if manual {
                        self.update_state.status_text = Some("Checking for updates...".into());
                    }
                }
                UpdateEvent::UpToDate { manual } => {
                    self.update_state.checking = false;
                    self.update_state.available = None;
                    if manual {
                        self.update_state.status_text =
                            Some(format!("You have the latest version. Version {APP_VERSION}."));
                    }
                }
                UpdateEvent::UpdateAvailable { info, manual } => {
                    self.update_state.checking = false;
                    self.update_state.status_text =
                        Some(format!("Update available: {}", info.tag_name));
                    self.update_state.available = Some(info);
                    if !manual {
                        self.show_update_modal = true;
                    }
                }
                UpdateEvent::CheckFailed { message, manual } => {
                    self.update_state.checking = false;
                    if manual {
                        self.update_state.status_text = Some(message);
                    }
                }
                UpdateEvent::DownloadProgress { progress, .. } => {
                    self.update_state.downloading = true;
                    self.update_state.progress = progress;
                }
                UpdateEvent::ReadyToRestart => {
                    self.update_state.downloading = false;
                    self.update_state.progress = 1.0;
                    self.update_state.status_text = Some("Restarting to finish the update...".into());
                    self.request_full_exit(ctx);
                }
                UpdateEvent::DownloadFailed(err) => {
                    self.update_state.downloading = false;
                    self.update_state.status_text = Some(err);
                }
            }
        }

        let mut tray_actions = Vec::new();
        if let Some(rx) = self.tray_rx.as_ref() {
            while let Ok(a) = rx.try_recv() {
                tray_actions.push(a);
            }
        }
        for action in tray_actions {
            match action {
                TrayAction::ShowWindow => {
                    if let Some(w) = self.worker.as_ref() {
                        w.window_hidden.store(false, Ordering::Relaxed);
                    }
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
                TrayAction::OpenDashboard => {
                    self.active_page = Page::Dashboard;
                    self.page_transition_time = Instant::now();
                    if let Some(w) = self.worker.as_ref() {
                        w.window_hidden.store(false, Ordering::Relaxed);
                    }
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
                TrayAction::OpenDeviceTuning => {
                    self.active_page = if self.caps.is_some() {
                        Page::DeviceTuning
                    } else {
                        Page::Dashboard
                    };
                    self.page_transition_time = Instant::now();
                    if let Some(w) = self.worker.as_ref() {
                        w.window_hidden.store(false, Ordering::Relaxed);
                    }
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
                TrayAction::OpenSettings => {
                    self.active_page = Page::Settings;
                    self.page_transition_time = Instant::now();
                    if let Some(w) = self.worker.as_ref() {
                        w.window_hidden.store(false, Ordering::Relaxed);
                    }
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
                TrayAction::ExitApp => {
                    self.request_full_exit(ctx);
                }
            }
        }
    }

    fn handoff_to_daemon(&mut self, ctx: &egui::Context) {
        // Hide the window immediately BEFORE blocking on worker shutdown.
        // On Windows we call ShowWindow(SW_HIDE) directly so it doesn't collide with ViewportCommand::Close.
        #[cfg(windows)]
        crate::system::single_instance::hide_window_now();
        #[cfg(not(windows))]
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));

        let cur = ctx.screen_rect();
        let w = (cur.width() * self.cfg.ui_scale).round();
        let h = (cur.height() * self.cfg.ui_scale).round();
        if w >= 860.0 && h >= 580.0 {
            self.cfg.window_width = w;
            self.cfg.window_height = h;
        }
        let _ = self.cfg.save();
        if let Some(worker) = self.worker.take() {
            worker.handoff_shutdown();
        }
        #[cfg(windows)]
        {
            self._tray.take();
        }
        crate::system::daemon::spawn_daemon_handoff();
        self.allow_exit = true;
        #[cfg(windows)]
        {
            // Everything is saved, worker is cleanly stopped, tray is dropped, and daemon is spawned.
            // Exit immediately so winit/eframe never lingers hidden holding port 47102.
            std::process::exit(0);
        }
        #[cfg(not(windows))]
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }

    fn request_full_exit(&mut self, ctx: &egui::Context) {
        let cur = ctx.screen_rect();
        let w = (cur.width() * self.cfg.ui_scale).round();
        let h = (cur.height() * self.cfg.ui_scale).round();
        if w >= 860.0 && h >= 580.0 {
            self.cfg.window_width = w;
            self.cfg.window_height = h;
        }
        // Save user's preferences first so they are reapplied automatically on next launch!
        self.save_config();
        self.allow_exit = true;
        // Reset mouse to onboard defaults temporarily while exiting cleanly.
        if let Some(worker) = self.worker.take() {
            worker.release_and_shutdown();
        }
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }
}

impl eframe::App for LogitechG102HubApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let win_rect = ctx
            .input(|i| i.viewport().inner_rect.or(i.viewport().outer_rect))
            .unwrap_or_else(|| ctx.screen_rect());
        {
            let rect = win_rect;
            let w = (rect.width() * self.cfg.ui_scale).round();
            let h = (rect.height() * self.cfg.ui_scale).round();
            if w >= 860.0
                && h >= 580.0
                && ((w - self.cfg.window_width).abs() > 1.0
                    || (h - self.cfg.window_height).abs() > 1.0)
            {
                self.cfg.window_width = w;
                self.cfg.window_height = h;
                self.pending_win_save_at = Some(Instant::now() + Duration::from_millis(400));
            }
        }
        if let Some(save_at) = self.pending_win_save_at {
            if Instant::now() >= save_at {
                self.pending_win_save_at = None;
                self.save_config();
            }
        }

        if self.hide_on_first_frame {
            self.hide_on_first_frame = false;
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }

        self.pump_background_events(ctx);

        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_exit {
            self.handoff_to_daemon(ctx);
        }

        let desired_zoom = self.cfg.ui_scale.clamp(0.75, 1.5);
        if (ctx.zoom_factor() - desired_zoom).abs() > 0.001 {
            ctx.set_zoom_factor(desired_zoom);
        }
        let p = apply_theme(ctx, self.cfg.theme);
        if self.cfg.theme != self.last_theme {
            self.last_theme = self.cfg.theme;
            #[cfg(windows)]
            crate::system::tray::apply_windows_menu_theme(self.cfg.theme);
        }

        let is_hidden = self
            .worker
            .as_ref()
            .map(|w| w.window_hidden.load(Ordering::Relaxed))
            .unwrap_or(false);
        if is_hidden {
            // Free decoded preview textures and pause UI repaints completely while in system tray.
            self.textures.clear();
            return;
        }
        self.textures
            .ensure_loaded(ctx, self.cfg.effective_shell_color());

        let rgb_animating = self.active_page == Page::DeviceTuning
            || (self.active_page == Page::Dashboard && self.cfg.rgb.enabled);
        let repaint_ms = if rgb_animating { 33 } else { 150 };
        ctx.request_repaint_after(Duration::from_millis(repaint_ms));

        self.cfg.custom_title_bar = true;

        {
            let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            let screen = ctx.screen_rect();

            // Exact ZapFast-style 3 circular window buttons (identical on Windows & Linux)
            let btn_d = 28.0_f32;
            let gap = 6.0_f32;
            let right_pad = 16.0_f32;
            let top_pad = 10.0_f32;
            let group_w = btn_d * 3.0 + gap * 2.0;

            egui::Area::new(egui::Id::new("zapfast_window_buttons"))
                .fixed_pos(pos2(screen.right() - right_pad - group_w, screen.top() + top_pad))
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;

                        let circle_bg = if p.is_dark {
                            Color32::from_rgb(56, 56, 56)
                        } else {
                            Color32::from_rgb(224, 224, 224)
                        };
                        let circle_hover = if p.is_dark {
                            Color32::from_rgb(78, 78, 78)
                        } else {
                            Color32::from_rgb(202, 202, 202)
                        };
                        let fg = if p.is_dark {
                            Color32::from_rgb(236, 236, 236)
                        } else {
                            Color32::from_rgb(36, 36, 36)
                        };

                        let lerp_c = |a: Color32, b: Color32, t: f32| -> Color32 {
                            Color32::from_rgb(
                                (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t) as u8,
                                (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t) as u8,
                                (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t) as u8,
                            )
                        };

                        // 1. Minimize circle (crisp bottom-weighted underscore bar like ZapFast)
                        let (min_rect, min_resp) =
                            ui.allocate_exact_size(vec2(btn_d, btn_d), Sense::click());
                        let min_h = ui.ctx().animate_bool_with_time(
                            min_resp.id.with("zmh"),
                            min_resp.hovered(),
                            0.12,
                        );
                        let min_p = ui.ctx().animate_bool_with_time(
                            min_resp.id.with("zmp"),
                            min_resp.is_pointer_button_down_on(),
                            0.06,
                        );
                        if min_resp.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        let r_min = (btn_d * 0.5) - min_p * 1.2;
                        ui.painter().circle_filled(
                            min_rect.center(),
                            r_min,
                            lerp_c(circle_bg, circle_hover, min_h),
                        );
                        let nc = min_rect.center();
                        ui.painter().rect_filled(
                            egui::Rect::from_center_size(pos2(nc.x, nc.y + 3.2), vec2(8.0, 2.0)),
                            Rounding::same(1.0_f32),
                            fg,
                        );
                        if min_resp.clicked() {
                            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                        }

                        // 2. Maximize / Restore circle (2 bold filled corner triangles like ZapFast)
                        let (max_rect, max_resp) =
                            ui.allocate_exact_size(vec2(btn_d, btn_d), Sense::click());
                        let max_h = ui.ctx().animate_bool_with_time(
                            max_resp.id.with("zxh"),
                            max_resp.hovered(),
                            0.12,
                        );
                        let max_p = ui.ctx().animate_bool_with_time(
                            max_resp.id.with("zxp"),
                            max_resp.is_pointer_button_down_on(),
                            0.06,
                        );
                        if max_resp.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        let r_max = (btn_d * 0.5) - max_p * 1.2;
                        ui.painter().circle_filled(
                            max_rect.center(),
                            r_max,
                            lerp_c(circle_bg, circle_hover, max_h),
                        );
                        let mc = max_rect.center();
                        let off = 4.2_f32;
                        if is_maximized {
                            // Two inward triangles
                            let tri_tr = vec![
                                pos2(mc.x + 1.0, mc.y - 1.0),
                                pos2(mc.x + 1.0, mc.y - off - 0.6),
                                pos2(mc.x + off + 0.6, mc.y - 1.0),
                            ];
                            let tri_bl = vec![
                                pos2(mc.x - 1.0, mc.y + 1.0),
                                pos2(mc.x - 1.0, mc.y + off + 0.6),
                                pos2(mc.x - off - 0.6, mc.y + 1.0),
                            ];
                            ui.painter().add(egui::Shape::convex_polygon(tri_tr, fg, Stroke::NONE));
                            ui.painter().add(egui::Shape::convex_polygon(tri_bl, fg, Stroke::NONE));
                        } else {
                            // Two outward corner triangles (exact ZapFast style)
                            let tri_tr = vec![
                                pos2(mc.x + off, mc.y - off),
                                pos2(mc.x + 0.2, mc.y - off),
                                pos2(mc.x + off, mc.y - 0.2),
                            ];
                            let tri_bl = vec![
                                pos2(mc.x - off, mc.y + off),
                                pos2(mc.x - 0.2, mc.y + off),
                                pos2(mc.x - off, mc.y + 0.2),
                            ];
                            ui.painter().add(egui::Shape::convex_polygon(tri_tr, fg, Stroke::NONE));
                            ui.painter().add(egui::Shape::convex_polygon(tri_bl, fg, Stroke::NONE));
                        }
                        if max_resp.clicked() {
                            ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_maximized));
                        }

                        // 3. Close circle (bold crisp X like ZapFast, red hover)
                        let (close_rect, close_resp) =
                            ui.allocate_exact_size(vec2(btn_d, btn_d), Sense::click());
                        let close_h = ui.ctx().animate_bool_with_time(
                            close_resp.id.with("zch"),
                            close_resp.hovered(),
                            0.12,
                        );
                        let close_p = ui.ctx().animate_bool_with_time(
                            close_resp.id.with("zcp"),
                            close_resp.is_pointer_button_down_on(),
                            0.06,
                        );
                        if close_resp.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        let r_close = (btn_d * 0.5) - close_p * 1.2;
                        let close_bg = lerp_c(circle_bg, Color32::from_rgb(196, 43, 28), close_h);
                        let close_fg = if close_h > 0.4 { Color32::WHITE } else { fg };
                        ui.painter().circle_filled(close_rect.center(), r_close, close_bg);
                        let cc = close_rect.center();
                        let st_x = Stroke::new(2.0_f32, close_fg);
                        ui.painter().line_segment(
                            [pos2(cc.x - 3.6, cc.y - 3.6), pos2(cc.x + 3.6, cc.y + 3.6)],
                            st_x,
                        );
                        ui.painter().line_segment(
                            [pos2(cc.x + 3.6, cc.y - 3.6), pos2(cc.x - 3.6, cc.y + 3.6)],
                            st_x,
                        );
                        if close_resp.clicked() {
                            self.handoff_to_daemon(ctx);
                        }
                    });
                });
        }

        if self.cfg.custom_title_bar {
            let screen = ctx.screen_rect();
            let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            if !is_max {
                let edge = 4.0_f32;
                let corner = 8.0_f32;
                let handles = [
                    (egui::Rect::from_min_max(screen.min, pos2(screen.left() + corner, screen.top() + corner)), egui::CursorIcon::ResizeNwSe, egui::viewport::ResizeDirection::NorthWest),
                    (egui::Rect::from_min_max(pos2(screen.right() - corner, screen.top()), pos2(screen.right(), screen.top() + corner)), egui::CursorIcon::ResizeNeSw, egui::viewport::ResizeDirection::NorthEast),
                    (egui::Rect::from_min_max(pos2(screen.left(), screen.bottom() - corner), pos2(screen.left() + corner, screen.bottom())), egui::CursorIcon::ResizeNeSw, egui::viewport::ResizeDirection::SouthWest),
                    (egui::Rect::from_min_max(pos2(screen.right() - corner, screen.bottom() - corner), screen.max), egui::CursorIcon::ResizeNwSe, egui::viewport::ResizeDirection::SouthEast),
                    (egui::Rect::from_min_max(pos2(screen.left() + corner, screen.top()), pos2(screen.right() - corner, screen.top() + edge)), egui::CursorIcon::ResizeVertical, egui::viewport::ResizeDirection::North),
                    (egui::Rect::from_min_max(pos2(screen.left() + corner, screen.bottom() - edge), pos2(screen.right() - corner, screen.bottom())), egui::CursorIcon::ResizeVertical, egui::viewport::ResizeDirection::South),
                    (egui::Rect::from_min_max(pos2(screen.left(), screen.top() + corner), pos2(screen.left() + edge, screen.bottom() - corner)), egui::CursorIcon::ResizeHorizontal, egui::viewport::ResizeDirection::West),
                    (egui::Rect::from_min_max(pos2(screen.right() - edge, screen.top() + corner), pos2(screen.right(), screen.bottom() - corner)), egui::CursorIcon::ResizeHorizontal, egui::viewport::ResizeDirection::East),
                ];
                let ptr_pos = ctx.input(|i| i.pointer.hover_pos().or_else(|| i.pointer.interact_pos()));
                let primary_down = ctx.input(|i| i.pointer.primary_pressed());
                if let Some(pos) = ptr_pos {
                    for (rect, cursor, dir) in handles {
                        if rect.contains(pos) {
                            ctx.set_cursor_icon(cursor);
                            if primary_down {
                                ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
                            }
                            break;
                        }
                    }
                }
            }
        }

        egui::SidePanel::left("sidebar")
            .resizable(false)
            .exact_width(220.0)
            .show_separator_line(false)
            .frame(
                egui::Frame::none()
                    .fill(p.sidebar_bg)
                    .inner_margin(egui::Margin::same(14.0)),
            )
            .show(ctx, |ui| {
                ui.add_space(6.0);
                let title_drag = ui.horizontal(|ui| {
                    ui.add_space(2.0);
                    let (icon_rect, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
                    if let Some(logo) = self.app_logo.as_ref() {
                        ui.painter().image(
                            logo.id(),
                            icon_rect,
                            egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    } else {
                        draw_app_icon(ui.painter(), icon_rect.center(), 18.0, p);
                    }
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Rusto G102")
                            .size(17.0)
                            .strong()
                            .color(p.text_primary),
                    );
                }).response;
                if self.cfg.custom_title_bar {
                    let drag_resp = ui.interact(title_drag.rect, ui.id().with("sb_title_drag"), Sense::click_and_drag());
                    if drag_resp.drag_started() {
                        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                    }
                    if drag_resp.double_clicked() {
                        let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                        ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_max));
                    }
                }
                ui.add_space(18.0);

                if self.caps.is_none() && self.active_page == Page::DeviceTuning {
                    self.active_page = Page::Dashboard;
                }
                for page in Page::ALL {
                    let enabled = page != Page::DeviceTuning || self.caps.is_some();
                    let selected = self.active_page == page;
                    if fluent_nav_item(ui, p, page.label(), selected, enabled) && !selected {
                        self.active_page = page;
                        self.page_transition_time = Instant::now();
                    }
                    ui.add_space(2.0);
                }

            });

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(p.bg).inner_margin(egui::Margin::same(0.0)))
            .show(ctx, |ui| {
                let elapsed = self.page_transition_time.elapsed().as_secs_f32();
                let t = (elapsed / 0.18).clamp(0.0, 1.0);
                let ease = 1.0 - (1.0 - t) * (1.0 - t);
                ui.set_opacity(0.25 + 0.75 * ease);
                if t < 1.0 {
                    ui.add_space((1.0 - ease) * 8.0);
                    ctx.request_repaint();
                }

                let key_scroll = if !ctx.wants_keyboard_input() {
                    let up = ctx.input(|i| i.key_pressed(egui::Key::ArrowUp));
                    let down = ctx.input(|i| i.key_pressed(egui::Key::ArrowDown));
                    if down { -64.0 } else if up { 64.0 } else { 0.0 }
                } else {
                    0.0
                };
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .drag_to_scroll(false)
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                    .show(ui, |ui| {
                    if key_scroll != 0.0 {
                        ui.scroll_with_delta(vec2(0.0, key_scroll));
                    }
                    let full_w = ui.available_width();
                    let content_w = (full_w - 48.0).clamp(320.0, 960.0);
                    let side_pad = ((full_w - content_w) * 0.5).max(0.0);
                    ui.horizontal(|ui| {
                        if side_pad > 0.0 {
                            ui.add_space(side_pad);
                        }
                        ui.vertical(|ui| {
                            ui.set_width(content_w);
                            ui.add_space(20.0);
                            match self.active_page {
                    Page::Dashboard => {
                        let mut shell_changed = false;
                        dashboard::render(
                            ui,
                            p,
                            &mut self.cfg,
                            &self.textures,
                            self.caps.as_ref(),
                            self.incompatible.as_ref(),
                            self.ghub_running,
                            &self.last_status,
                            &mut shell_changed,
                        );
                        if shell_changed {
                            self.save_config();
                        }
                    }
                    Page::DeviceTuning => {
                        let act = controls::render(
                            ui,
                            p,
                            &mut self.cfg,
                            &mut self.hex_input,
                            &self.textures,
                            self.caps.as_ref(),
                            self.incompatible.as_ref(),
                            &mut self.selected_speed_idx,
                        );
                        if act.open_add_dpi_dialog {
                            let (min_d, max_d) = self
                                .caps
                                .as_ref()
                                .map(|c| (c.min_dpi, c.max_dpi))
                                .unwrap_or((200, 8000));
                            self.add_dpi_draft = self
                                .cfg
                                .dpi_speeds
                                .last()
                                .map(|d| d.saturating_add(400).clamp(min_d, max_d))
                                .unwrap_or(1600);
                            self.show_add_dpi_modal = true;
                        }
                        if act.config_changed {
                            self.save_config();
                        }
                        if act.apply_rgb {
                            self.send_cmd(HardwareCommand::ApplyRgb(self.cfg.rgb.clone()));
                        }
                        if let Some(dpi) = act.apply_dpi {
                            self.send_cmd(HardwareCommand::SetDpi {
                                dpi,
                                from_button: false,
                            });
                        }
                        if let Some(hz) = act.apply_polling_rate {
                            self.send_cmd(HardwareCommand::SetPollingRate(hz));
                        }
                    }
                    Page::Settings => {
                        let badge = self
                            .ghub_feedback
                            .as_ref()
                            .map(|(txt, warn, _)| (txt.as_str(), *warn));
                        let act = settings::render(
                            ui,
                            p,
                            &mut self.cfg,
                            &mut self.settings_tab,
                            badge,
                            &self.update_state,
                            self.caps.is_some(),
                        );
                        if act.check_updates_clicked || act.prerelease_toggled {
                            spawn_update_check(
                                APP_VERSION,
                                self.cfg.get_prerelease_updates,
                                true,
                                self.update_tx.clone(),
                            );
                        }
                        if act.start_update_download {
                            if let Some(info) = self.update_state.available.clone() {
                                self.update_state.downloading = true;
                                self.update_state.progress = 0.0;
                                self.update_state.status_text =
                                    Some(format!("Downloading {}...", info.tag_name));
                                spawn_update_download(
                                    info,
                                    APP_VERSION,
                                    self.update_tx.clone(),
                                );
                            }
                        }
                        if let Some(enabled) = act.startup_toggled {
                            if let Err(err) = set_start_with_windows(enabled) {
                                self.last_status = err;
                            }
                        }
                        if act.config_changed {
                            self.save_config();
                        }
                        if act.check_ghub_now {
                            self.ghub_waiting_click = true;
                            self.send_cmd(HardwareCommand::CheckGhubNow);
                        }
                        if act.open_reset_dialog {
                            self.show_reset_modal = true;
                        }
                        if act.exit_app {
                            self.show_exit_modal = true;
                        }
                    }
                            }
                            ui.add_space(22.0);
                        });
                    });
                });
            });

        // Effortless non-blocking window drag across the empty top header bar
        // (runs AFTER all panels/buttons so it NEVER blocks a button click!)
        if self.cfg.custom_title_bar {
            let screen = ctx.screen_rect();
            let drag_zone = egui::Rect::from_min_max(
                pos2(screen.left() + 8.0, screen.top() + 5.0),
                pos2((screen.right() - 122.0).max(screen.left() + 8.0), screen.top() + 50.0),
            );
            let drag_state = ctx.input(|i| {
                let pos = i.pointer.hover_pos().or_else(|| i.pointer.interact_pos());
                let down = i.pointer.button_down(egui::PointerButton::Primary);
                let delta_len = i.pointer.delta().length_sq();
                let dbl = i.pointer.button_double_clicked(egui::PointerButton::Primary);
                (pos, down, delta_len, dbl)
            });
            if let (Some(pos), down, delta_len, dbl) = drag_state {
                let widget_active = ctx.wants_pointer_input()
                    || ctx.dragged_id().is_some();
                if drag_zone.contains(pos) && !widget_active {
                    if dbl {
                        let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                        ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_max));
                    } else if down && delta_len > 2.0 {
                        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                    }
                }
            }
        }

        // True OPEN *and* CLOSE animations (150ms ease fade + slide) for all 4 modals
        {
            let anim_dur = 0.15_f32;
            let set_ease = |t: f32| {
                let ease = 1.0 - (1.0 - t) * (1.0 - t);
                ctx.data_mut(|d| d.insert_temp(egui::Id::new("active_modal_ease"), ease));
            };

            let upd_t = ctx.animate_bool_with_time(
                egui::Id::new("anim_update_modal"),
                self.show_update_modal && self.update_state.available.is_some(),
                anim_dur,
            );
            if upd_t > 0.01 {
                if let Some(info) = self.update_state.available.clone() {
                    set_ease(upd_t);
                    if let Some(download_now) =
                        settings::render_update_available_modal(ctx, p, &info)
                    {
                        if self.show_update_modal {
                            self.show_update_modal = false;
                            if download_now {
                                self.active_page = Page::Settings;
                                self.settings_tab = SettingsTab::About;
                                self.page_transition_time = Instant::now();
                            }
                        }
                    }
                } else {
                    self.show_update_modal = false;
                }
            }

            let add_t = ctx.animate_bool_with_time(
                egui::Id::new("anim_add_dpi_modal"),
                self.show_add_dpi_modal,
                anim_dur,
            );
            if add_t > 0.01 {
                let (min_d, max_d, step_d) = self
                    .caps
                    .as_ref()
                    .map(|c| (c.min_dpi, c.max_dpi, c.dpi_step))
                    .unwrap_or((200, 8000, 50));
                set_ease(add_t);
                if let Some(confirmed) = settings::render_add_dpi_modal(
                    ctx,
                    p,
                    &mut self.add_dpi_draft,
                    min_d,
                    max_d,
                    step_d,
                ) {
                    if self.show_add_dpi_modal {
                        self.show_add_dpi_modal = false;
                        if confirmed && self.cfg.dpi_speeds.len() < 6 {
                            let new_val = self.add_dpi_draft.clamp(min_d, max_d);
                            self.cfg.dpi_speeds.push(new_val);
                            self.selected_speed_idx = self.cfg.dpi_speeds.len() - 1;
                            self.save_config();
                        }
                    }
                }
            }

            let exit_t = ctx.animate_bool_with_time(
                egui::Id::new("anim_exit_modal"),
                self.show_exit_modal,
                anim_dur,
            );
            if exit_t > 0.01 {
                set_ease(exit_t);
                if let Some(confirmed) = settings::render_exit_modal(ctx, p) {
                    if self.show_exit_modal {
                        self.show_exit_modal = false;
                        if confirmed {
                            self.request_full_exit(ctx);
                        }
                    }
                }
            }

            let reset_t = ctx.animate_bool_with_time(
                egui::Id::new("anim_reset_modal"),
                self.show_reset_modal,
                anim_dur,
            );
            if reset_t > 0.01 {
                set_ease(reset_t);
                if let Some(confirmed) = settings::render_reset_modal(ctx, p) {
                    if self.show_reset_modal {
                        self.show_reset_modal = false;
                        if confirmed {
                            self.cfg.reset_mouse_settings();
                            self.hex_input = self.cfg.rgb.hex();
                            self.save_config();
                            self.send_cmd(HardwareCommand::SafeReset {
                                default_dpi: self.cfg.active_dpi,
                            });
                            self.last_status = "Mouse settings have been reset.".into();
                        }
                    }
                }
            }
        }
    }
}
