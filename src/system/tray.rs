use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    ShowWindow,
    OpenDashboard,
    OpenDeviceTuning,
    OpenSettings,
    ExitApp,
}

pub struct AppTray {
    _icon: TrayIcon,
    show_id: tray_icon::menu::MenuId,
    dashboard_id: tray_icon::menu::MenuId,
    tuning_id: tray_icon::menu::MenuId,
    settings_id: tray_icon::menu::MenuId,
    exit_id: tray_icon::menu::MenuId,
}

impl AppTray {
    pub fn try_create() -> Option<Self> {
        let menu = Menu::new();
        let show_item = MenuItem::new("Open Rusto G102", true, None);
        let dashboard_item = MenuItem::new("Dashboard", true, None);
        let tuning_item = MenuItem::new("Mouse Settings", true, None);
        let settings_item = MenuItem::new("Settings", true, None);
        let exit_item = MenuItem::new("Quit Rusto G102", true, None);

        let show_id = show_item.id().clone();
        let dashboard_id = dashboard_item.id().clone();
        let tuning_id = tuning_item.id().clone();
        let settings_id = settings_item.id().clone();
        let exit_id = exit_item.id().clone();

        let _ = menu.append(&show_item);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&dashboard_item);
        let _ = menu.append(&tuning_item);
        let _ = menu.append(&settings_item);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&exit_item);

        let icon = build_g102_tray_icon()?;

        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip("Rusto G102")
            .with_icon(icon)
            .build()
            .ok()?;

        Some(Self {
            _icon: tray,
            show_id,
            dashboard_id,
            tuning_id,
            settings_id,
            exit_id,
        })
    }

    pub fn show_id(&self) -> &tray_icon::menu::MenuId { &self.show_id }
    pub fn dashboard_id(&self) -> &tray_icon::menu::MenuId { &self.dashboard_id }
    pub fn tuning_id(&self) -> &tray_icon::menu::MenuId { &self.tuning_id }
    pub fn settings_id(&self) -> &tray_icon::menu::MenuId { &self.settings_id }
    pub fn exit_id(&self) -> &tray_icon::menu::MenuId { &self.exit_id }
}

/// Generates a crisp 32x32 RGBA G102-inspired mouse icon in pure Rust.
fn build_g102_tray_icon() -> Option<Icon> {
    let bytes = include_bytes!("../../assets/rusto_g102_logo.png");
    let img = image::load_from_memory(bytes).ok()?.resize(32, 32, image::imageops::FilterType::Lanczos3);
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    Icon::from_rgba(rgba.into_raw(), w, h).ok()
}

#[cfg(target_os = "linux")]
pub fn spawn_linux_tray(
    tx: crossbeam_channel::Sender<TrayAction>,
    ctx: eframe::egui::Context,
) {
    let _ = std::thread::Builder::new()
        .name("g102-tray-linux".into())
        .spawn(move || {
            if gtk::init().is_err() {
                tracing::warn!("GTK init failed; system tray disabled on Linux.");
                return;
            }
            let Some(tray) = AppTray::try_create() else {
                tracing::warn!("Could not create Linux system tray icon.");
                return;
            };
            let show_id = tray.show_id().clone();
            let dashboard_id = tray.dashboard_id().clone();
            let tuning_id = tray.tuning_id().clone();
            let settings_id = tray.settings_id().clone();
            let exit_id = tray.exit_id().clone();

            let _source = gtk::glib::timeout_add_local(
                std::time::Duration::from_millis(80),
                move || {
                    if let Ok(event) = MenuEvent::receiver().try_recv() {
                        let action = if event.id == show_id {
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
                        if let Some(act) = action {
                            let is_exit = act == TrayAction::ExitApp;
                            let _ = tx.send(act);
                            if is_exit {
                                ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Close);
                                ctx.request_repaint();
                                gtk::main_quit();
                                return gtk::glib::ControlFlow::Break;
                            } else {
                                ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Visible(true));
                                ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Focus);
                                ctx.request_repaint();
                            }
                        }
                    }
                    if let Ok(event) = TrayIconEvent::receiver().try_recv() {
                        if let TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } = event
                        {
                            let _ = tx.send(TrayAction::ShowWindow);
                            ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Visible(true));
                            ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Focus);
                            ctx.request_repaint();
                        }
                    }
                    gtk::glib::ControlFlow::Continue
                },
            );

            let _keep_alive = tray;
            gtk::main();
        });
}

/// Applies the selected Dark/Light theme to native Win32 popup menus (system tray)
/// so both background colors and hover highlights match the app theme on Windows 10/11.
#[cfg(windows)]
pub fn apply_windows_menu_theme(mode: crate::config::ThemeMode) {
    use crate::config::ThemeMode;
    use crate::ui::theme::resolve_theme_mode;

    type SetPreferredAppModeFn = unsafe extern "system" fn(i32) -> i32;
    type FlushMenuThemesFn = unsafe extern "system" fn();

    extern "system" {
        fn LoadLibraryA(lp_lib_file_name: *const u8) -> isize;
        fn GetProcAddress(h_module: isize, lp_proc_name: *const u8) -> *const core::ffi::c_void;
    }

    // uxtheme.dll PreferredAppMode: 0=Default, 1=AllowDark, 2=ForceDark, 3=ForceLight
    let app_mode = match resolve_theme_mode(mode) {
        ThemeMode::Dark => 2,
        ThemeMode::Light => 3,
        ThemeMode::System => 1,
    };

    unsafe {
        let uxtheme = LoadLibraryA(b"uxtheme.dll\0".as_ptr());
        if uxtheme == 0 {
            return;
        }
        let set_mode = GetProcAddress(uxtheme, 135usize as *const u8);
        if !set_mode.is_null() {
            let f: SetPreferredAppModeFn = std::mem::transmute(set_mode);
            let _ = f(app_mode);
        }
        let flush = GetProcAddress(uxtheme, 136usize as *const u8);
        if !flush.is_null() {
            let f: FlushMenuThemesFn = std::mem::transmute(flush);
            f();
        }
    }
}
