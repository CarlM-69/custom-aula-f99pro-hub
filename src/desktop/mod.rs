mod icon;
mod keyboard_view;
mod settings;
mod views;

use std::{
    io,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

use eframe::egui::{self, ViewportCommand};
use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
};
use windows_sys::Win32::{
    Foundation::WAIT_OBJECT_0,
    System::Threading::INFINITE,
    UI::WindowsAndMessaging::{
        DispatchMessageW, MB_ICONERROR, MB_OK, MSG, MessageBoxW, MsgWaitForMultipleObjects,
        PM_REMOVE, PeekMessageW, QS_ALLINPUT, TranslateMessage, WM_QUIT,
    },
};

use crate::live::Engine;
use crate::windows_instance::{NamedHandle, SHOW_EVENT, WINDOW_MUTEX, wide};
use settings::{Appearance, AudioColors, Preferences};

const NAME: &str = "AULA Hub";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Device,
    Audio,
    Settings,
}

enum WindowAction {
    Show,
    Quit,
}

#[derive(Clone)]
struct WindowEvents {
    sender: mpsc::Sender<WindowAction>,
    context: Arc<Mutex<Option<egui::Context>>>,
}

impl WindowEvents {
    fn send(&self, action: WindowAction) {
        let _ = self.sender.send(action);
        if let Some(context) = &*self.context.lock().unwrap() {
            context.request_repaint();
        }
    }
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let start_hidden = std::env::args_os().any(|arg| arg == "--tray");
    let show_event = NamedHandle::event(SHOW_EVENT)?;
    let Some(_instance) = NamedHandle::mutex(WINDOW_MUTEX)? else {
        if !start_hidden {
            show_event.signal()?;
        }
        return Ok(());
    };

    let rgba = icon::pixels();
    let mut hub = Hub::new(rgba.clone())?;
    if start_hidden && !wait_in_tray(&show_event, &hub.actions)? {
        return Ok(());
    }

    let viewport = egui::ViewportBuilder::default()
        .with_inner_size([1080.0, 690.0])
        .with_min_inner_size([744.0, 530.0])
        .with_icon(egui::IconData {
            rgba,
            width: icon::SIZE,
            height: icon::SIZE,
        });
    let options = eframe::NativeOptions {
        viewport,
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        NAME,
        options,
        Box::new(move |context| {
            hub.attach_window(&context.egui_ctx)?;
            Ok(Box::new(hub))
        }),
    )?;
    Ok(())
}

fn wait_in_tray(event: &NamedHandle, actions: &mpsc::Receiver<WindowAction>) -> io::Result<bool> {
    // Pump tray messages without creating a desktop window during Windows startup.
    let handle = event.raw();
    loop {
        let wake = unsafe { MsgWaitForMultipleObjects(1, &handle, 0, INFINITE, QS_ALLINPUT) };
        if wake == WAIT_OBJECT_0 {
            return Ok(true);
        }
        if wake != WAIT_OBJECT_0 + 1 {
            return Err(io::Error::last_os_error());
        }
        let mut message = MSG::default();
        while unsafe { PeekMessageW(&mut message, std::ptr::null_mut(), 0, 0, PM_REMOVE) } != 0 {
            if message.message == WM_QUIT {
                return Ok(false);
            }
            unsafe {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
            if let Ok(action) = actions.try_recv() {
                return Ok(matches!(action, WindowAction::Show));
            }
        }
    }
}

pub fn show_error(message: &str) {
    let title = wide(NAME);
    let message = wide(message);
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            message.as_ptr(),
            title.as_ptr(),
            MB_ICONERROR | MB_OK,
        )
    };
}

struct Hub {
    engine: Engine,
    _tray: TrayIcon,
    events: WindowEvents,
    actions: mpsc::Receiver<WindowAction>,
    stop_watcher: Arc<AtomicBool>,
    watcher: Option<thread::JoinHandle<()>>,
    page: Page,
    connected_once: bool,
    start_enabled: bool,
    saved: AudioColors,
    appearance: Appearance,
    draft: AudioColors,
    notice: Option<(String, bool)>,
    visible: bool,
    quitting: bool,
}

impl Hub {
    fn new(rgba: Vec<u8>) -> Result<Self, Box<dyn std::error::Error>> {
        let mut notice = None;
        let saved = Preferences::load().unwrap_or_else(|error| {
            notice = Some((format!("Could not read saved preferences. {error}"), true));
            Preferences::default()
        });
        let start_enabled = settings::startup_enabled().unwrap_or_else(|error| {
            notice = Some((
                format!("Could not read Windows startup settings. {error}"),
                true,
            ));
            false
        });
        let (sender, actions) = mpsc::channel();
        let events = WindowEvents {
            sender,
            context: Arc::new(Mutex::new(None)),
        };
        let tray = make_tray(rgba, &events)?;
        let engine = Engine::start(saved.colors.desktop_palette())?;

        Ok(Self {
            engine,
            _tray: tray,
            events,
            actions,
            stop_watcher: Arc::new(AtomicBool::new(false)),
            watcher: None,
            page: Page::Device,
            connected_once: false,
            start_enabled,
            saved: saved.colors,
            appearance: saved.appearance,
            draft: saved.colors,
            notice,
            visible: true,
            quitting: false,
        })
    }

    fn attach_window(&mut self, context: &egui::Context) -> io::Result<()> {
        views::style(context, self.appearance);
        *self.events.context.lock().unwrap() = Some(context.clone());
        let stop = Arc::clone(&self.stop_watcher);
        let events = self.events.clone();
        self.watcher = Some(
            thread::Builder::new()
                .name("open hub window".into())
                .spawn(move || {
                    if let Ok(event) = NamedHandle::event(SHOW_EVENT) {
                        while !stop.load(Ordering::Relaxed) {
                            match event.wait(250) {
                                Ok(true) => events.send(WindowAction::Show),
                                Ok(false) => (),
                                Err(_) => break,
                            }
                        }
                    }
                })?,
        );
        Ok(())
    }

    fn hide(&mut self, ctx: &egui::Context) {
        self.visible = false;
        self.engine.stop_audio_preview();
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
    }

    fn save_audio_colors(&mut self) {
        match (Preferences {
            colors: self.draft,
            appearance: self.appearance,
        })
        .save()
        {
            Ok(()) => {
                self.saved = self.draft;
                self.engine.set_audio_palette(self.saved.desktop_palette());
                self.notice = Some(("Desktop audio colors saved".into(), false));
            }
            Err(error) => {
                self.notice = Some((format!("Could not save audio colors. {error}"), true))
            }
        }
    }

    fn set_appearance(&mut self, ctx: &egui::Context, appearance: Appearance) {
        if appearance == self.appearance {
            return;
        }
        match (Preferences {
            colors: self.saved,
            appearance,
        })
        .save()
        {
            Ok(()) => {
                self.appearance = appearance;
                ctx.request_repaint();
            }
            Err(error) => self.notice = Some((format!("Could not save theme. {error}"), true)),
        }
    }

    fn set_startup(&mut self, enabled: bool) {
        match settings::set_startup(enabled) {
            Ok(()) => {
                self.start_enabled = enabled;
                self.notice = Some((
                    if enabled {
                        "Windows startup enabled"
                    } else {
                        "Windows startup disabled"
                    }
                    .into(),
                    false,
                ));
            }
            Err(error) => {
                self.notice = Some((format!("Could not update Windows startup. {error}"), true))
            }
        }
    }
}

impl eframe::App for Hub {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Ok(action) = self.actions.try_recv() {
            match action {
                WindowAction::Show if !self.quitting => {
                    self.visible = true;
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
                WindowAction::Show => (),
                WindowAction::Quit => {
                    self.quitting = true;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }
        if !self.quitting && ctx.input(|input| input.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.hide(ctx);
        }
        if self.visible {
            views::style(ctx, self.appearance);
            ctx.request_repaint_after(Duration::from_millis(90));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}

impl Drop for Hub {
    fn drop(&mut self) {
        self.stop_watcher.store(true, Ordering::Relaxed);
        if let Some(watcher) = self.watcher.take() {
            let _ = watcher.join();
        }
        TrayIconEvent::set_event_handler::<fn(TrayIconEvent)>(None);
        MenuEvent::set_event_handler(None);
    }
}

fn make_tray(rgba: Vec<u8>, events: &WindowEvents) -> Result<TrayIcon, Box<dyn std::error::Error>> {
    let menu = Menu::new();
    let open = MenuItem::new("Open AULA Hub", true, None);
    let quit = MenuItem::new("Quit AULA Hub", true, None);
    menu.append_items(&[&open, &PredefinedMenuItem::separator(), &quit])?;
    let open_id = open.id().clone();
    let quit_id = quit.id().clone();
    let tray = TrayIconBuilder::new()
        .with_icon(Icon::from_rgba(rgba, icon::SIZE, icon::SIZE)?)
        .with_tooltip(NAME)
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()?;

    let icon_events = events.clone();
    TrayIconEvent::set_event_handler(Some(move |event| {
        if matches!(
            event,
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            }
        ) {
            icon_events.send(WindowAction::Show);
        }
    }));
    let menu_events = events.clone();
    MenuEvent::set_event_handler(Some(Arc::new(move |event| {
        let action = if event.id() == &open_id {
            WindowAction::Show
        } else if event.id() == &quit_id {
            WindowAction::Quit
        } else {
            return;
        };
        menu_events.send(action);
    })));
    Ok(tray)
}
