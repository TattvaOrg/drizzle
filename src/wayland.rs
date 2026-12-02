use crate::config::{Config, DockPosition, ThemePreset};
use crate::dock::DockState;
use crate::ipc::{self, IpcCommand, IpcResponse};
use crate::niri;
use crate::renderer::Renderer;
use khronos_egl as egl;
use smithay_client_toolkit::compositor::{CompositorHandler, CompositorState, Region};
use smithay_client_toolkit::delegate_compositor;
use smithay_client_toolkit::delegate_layer;
use smithay_client_toolkit::delegate_output;
use smithay_client_toolkit::delegate_pointer;
use smithay_client_toolkit::delegate_registry;
use smithay_client_toolkit::delegate_seat;
use smithay_client_toolkit::delegate_shm;
use smithay_client_toolkit::output::{OutputHandler, OutputState};
use smithay_client_toolkit::reexports::calloop::EventLoop;
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::registry_handlers;
use smithay_client_toolkit::seat::pointer::{PointerEvent, PointerEventKind, PointerHandler};
use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState};
use smithay_client_toolkit::shell::wlr_layer::{
    Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
    LayerSurfaceConfigure,
};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shm::slot::{Buffer as ShmBuffer, SlotPool};
use smithay_client_toolkit::shm::{Shm, ShmHandler};
use std::os::unix::net::UnixStream;
use std::sync::mpsc;
use std::time::{Duration, Instant};
use wayland_client::globals::registry_queue_init;
use wayland_client::protocol::{wl_output, wl_pointer, wl_seat, wl_shm, wl_surface};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum};
use wayland_egl::WlEglSurface;
use wayland_protocols_wlr::screencopy::v1::client::{
    zwlr_screencopy_frame_v1::{self, ZwlrScreencopyFrameV1},
    zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1,
};

const SURFACE_WIDTH: u32 = 1280;
const SURFACE_HEIGHT: u32 = 210;
const BTN_LEFT: u32 = 0x110;
const BTN_RIGHT: u32 = 0x111;

struct EglContext {
    egl: egl::DynamicInstance<egl::EGL1_4>,
    display: egl::Display,
    context: egl::Context,
    surface: egl::Surface,
    wl_egl: WlEglSurface,
}

impl EglContext {
    fn new(
        conn: &Connection,
        wl_surface: &wl_surface::WlSurface,
        width: i32,
        height: i32,
    ) -> Result<Self, String> {
        let egl = unsafe {
            egl::DynamicInstance::<egl::EGL1_4>::load_required()
                .map_err(|e| format!("failed to load libEGL: {e}"))?
        };
        let display_ptr = conn.backend().display_ptr() as egl::NativeDisplayType;
        let display = unsafe {
            egl.get_display(display_ptr)
                .ok_or_else(|| "eglGetDisplay returned null".to_string())?
        };
        egl.initialize(display)
            .map_err(|e| format!("eglInitialize failed: {e}"))?;
        egl.bind_api(egl::OPENGL_ES_API)
            .map_err(|e| format!("eglBindAPI failed: {e}"))?;

        let attribs = [
            egl::SURFACE_TYPE,
            egl::WINDOW_BIT,
            egl::RENDERABLE_TYPE,
            egl::OPENGL_ES2_BIT,
            egl::RED_SIZE,
            8,
            egl::GREEN_SIZE,
            8,
            egl::BLUE_SIZE,
            8,
            egl::ALPHA_SIZE,
            8,
            egl::NONE,
        ];
        let config = egl
            .choose_first_config(display, &attribs)
            .map_err(|e| format!("eglChooseConfig failed: {e}"))?
            .ok_or_else(|| "no suitable EGLConfig found".to_string())?;

        let ctx_attribs = [egl::CONTEXT_CLIENT_VERSION, 2, egl::NONE];
        let context = egl
            .create_context(display, config, None, &ctx_attribs)
            .map_err(|e| format!("eglCreateContext failed: {e}"))?;

        let wl_egl = WlEglSurface::new(wl_surface.id(), width, height)
            .map_err(|e| format!("WlEglSurface::new failed: {e}"))?;
        let surface = unsafe {
            egl.create_window_surface(display, config, wl_egl.ptr() as egl::NativeWindowType, None)
                .map_err(|e| format!("eglCreateWindowSurface failed: {e}"))?
        };

        egl.make_current(display, Some(surface), Some(surface), Some(context))
            .map_err(|e| format!("eglMakeCurrent failed: {e}"))?;
        let _ = egl.swap_interval(display, 0);

        Ok(Self {
            egl,
            display,
            context,
            surface,
            wl_egl,
        })
    }

    fn resize(&self, width: i32, height: i32) {
        self.wl_egl.resize(width, height, 0, 0);
    }

    fn swap_buffers(&self) {
        let _ = self.egl.swap_buffers(self.display, self.surface);
    }

    fn get_proc_address(&self, name: &str) -> *const std::ffi::c_void {
        self.egl
            .get_proc_address(name)
            .map(|p| p as *const std::ffi::c_void)
            .unwrap_or(std::ptr::null())
    }
}

fn layer_namespace(theme: ThemePreset) -> &'static str {
    if theme.is_compositor_glass() {
        "drizzle-liquid"
    } else {
        "drizzle-dock"
    }
}

struct BackdropCapture {
    pool: SlotPool,
    buffer: Option<ShmBuffer>,
    width: u32,
    height: u32,
    stride: u32,
    format: wl_shm::Format,
    rgba_scratch: Vec<u8>,
}

struct App {
    conn: Connection,
    registry_state: RegistryState,
    seat_state: SeatState,
    output_state: OutputState,
    compositor_state: CompositorState,
    layer_shell: LayerShell,
    shm: Shm,
    screencopy: Option<ZwlrScreencopyManagerV1>,
    backdrop: Option<BackdropCapture>,
    pending_cap_buf: Option<(wl_shm::Format, u32, u32, u32)>,
    capture_in_flight: bool,
    last_capture: Instant,

    layer: LayerSurface,
    current_namespace: &'static str,
    current_position: DockPosition,
    pointer: Option<wl_pointer::WlPointer>,

    egl: Option<EglContext>,
    renderer: Option<Renderer>,
    dock: DockState,

    configured: bool,
    frame_pending: bool,
    need_redraw: bool,
    should_quit: bool,
    last_input_rect: (i32, i32, i32, i32),
    last_layout: (DockPosition, u32, u32, i32),
    scale_factor: i32,
}

impl App {
    fn recreate_layer_if_needed(&mut self, qh: &QueueHandle<Self>) {
        let desired_ns = layer_namespace(self.dock.config.theme);
        let pos = self.dock.config.position;
        if desired_ns == self.current_namespace && pos == self.current_position {
            return;
        }
        self.current_namespace = desired_ns;
        self.current_position = pos;
        self.renderer = None;
        self.egl = None;
        self.configured = false;
        self.frame_pending = false;
        self.last_input_rect = (0, 0, 0, 0);

        let (w, h) = self.dock.desired_surface_size();
        self.dock.surface_width = w as f32;
        self.dock.surface_height = h as f32;
        self.dock.pill_length_smoothed = 0.0;
        self.dock.tick();

        let margin = self.dock.desired_edge_margin();
        let anchor = match pos {
            DockPosition::Bottom => Anchor::BOTTOM,
            DockPosition::Top => Anchor::TOP,
            DockPosition::Left => Anchor::LEFT,
            DockPosition::Right => Anchor::RIGHT,
        };

        let surface = self.compositor_state.create_surface(qh);
        let layer = self.layer_shell.create_layer_surface(
            qh,
            surface,
            Layer::Overlay,
            Some(desired_ns),
            None,
        );
        layer.set_anchor(anchor);
        layer.set_size(w, h);
        match pos {
            DockPosition::Bottom => layer.set_margin(0, 0, margin, 0),
            DockPosition::Top => layer.set_margin(margin, 0, 0, 0),
            DockPosition::Left => layer.set_margin(0, 0, 0, margin),
            DockPosition::Right => layer.set_margin(0, margin, 0, 0),
        }
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.commit();

        self.layer = layer;
        self.last_layout = (pos, w, h, margin);
        self.need_redraw = true;
    }

    fn apply_layer_layout(&mut self) {
        let pos = self.dock.config.position;
        let (w, h) = self.dock.desired_surface_size();
        let margin = self.dock.desired_edge_margin();
        let next = (pos, w, h, margin);
        if next == self.last_layout {
            return;
        }
        let size_changed = self.last_layout.1 != w || self.last_layout.2 != h;
        self.last_layout = next;
        self.layer.set_size(w, h);
        if size_changed {
            self.dock.surface_width = w as f32;
            self.dock.surface_height = h as f32;
            if let Some(egl) = &self.egl {
                egl.resize(w as i32, h as i32);
            }
        }
        match pos {
            DockPosition::Bottom => self.layer.set_margin(0, 0, margin, 0),
            DockPosition::Top => self.layer.set_margin(margin, 0, 0, 0),
            DockPosition::Left => self.layer.set_margin(0, 0, 0, margin),
            DockPosition::Right => self.layer.set_margin(0, margin, 0, 0),
        }
        self.layer.commit();
    }

    fn draw(&mut self, qh: &QueueHandle<Self>) {
        if !self.configured || self.frame_pending {
            return;
        }
        let still_animating = self.dock.tick();
        self.apply_layer_layout();
        self.update_input_region();

        if let (Some(egl), Some(renderer)) = (&self.egl, &mut self.renderer) {
            unsafe {
                self.dock.render(renderer);
            }
            self.layer
                .wl_surface()
                .frame(qh, self.layer.wl_surface().clone());
            self.frame_pending = true;
            egl.swap_buffers();
            self.layer.commit();
        }
        self.need_redraw = still_animating;
    }

    fn update_input_region(&mut self) {
        let rect = self.dock.input_rect();
        if rect == self.last_input_rect {
            return;
        }
        self.last_input_rect = rect;
        if let Ok(region) = Region::new(&self.compositor_state) {
            region.add(rect.0, rect.1, rect.2, rect.3);
            self.layer
                .wl_surface()
                .set_input_region(Some(region.wl_region()));
        }
    }

    fn handle_ipc(&mut self, cmd: IpcCommand, stream: UnixStream) {
        let resp = match cmd {
            IpcCommand::SetTheme { theme } => {
                self.dock.config.theme = theme;
                let _ = self.dock.config.save();
                self.need_redraw = true;
                IpcResponse {
                    ok: true,
                    message: format!("theme set to {}", theme.as_str()),
                    config: None,
                }
            }
            IpcCommand::SetTransparent { border } => {
                self.dock.config.theme = ThemePreset::Transparent;
                self.dock.config.transparent_border = border;
                let _ = self.dock.config.save();
                self.need_redraw = true;
                IpcResponse {
                    ok: true,
                    message: format!(
                        "theme set to transparent ({})",
                        if border { "with border" } else { "no border" }
                    ),
                    config: None,
                }
            }
            IpcCommand::SetPosition { position } => {
                self.dock.config.position = position;
                let _ = self.dock.config.save();
                self.need_redraw = true;
                IpcResponse {
                    ok: true,
                    message: format!("position set to {}", position.as_str()),
                    config: None,
                }
            }
            IpcCommand::SetVisibility { mode } => {
                self.dock.config.visibility = mode;
                let _ = self.dock.config.save();
                self.need_redraw = true;
                IpcResponse {
                    ok: true,
                    message: format!("visibility set to {}", mode.as_str()),
                    config: None,
                }
            }
            IpcCommand::SetGrouping { mode } => {
                self.dock.config.window_grouping = mode;
                let _ = self.dock.config.save();
                self.dock.rebuild_items();
                self.need_redraw = true;
                IpcResponse {
                    ok: true,
                    message: format!("window grouping set to {}", mode.as_str()),
                    config: None,
                }
            }
            IpcCommand::SetBadgeColor { color } => {
                self.dock.config.badge_color = color.clone();
                let _ = self.dock.config.save();
                self.need_redraw = true;
                IpcResponse {
                    ok: true,
                    message: format!("badge color set to {color}"),
                    config: None,
                }
            }
            IpcCommand::SetIconSize { size } => {
                self.dock.config.icon_size = size.clamp(28.0, 96.0);
                let _ = self.dock.config.save();
                self.need_redraw = true;
                IpcResponse {
                    ok: true,
                    message: format!("icon size set to {}", self.dock.config.icon_size),
                    config: None,
                }
            }
            IpcCommand::SetMagnification { enabled, scale } => {
                self.dock.config.magnification_enabled = enabled;
                if let Some(s) = scale {
                    self.dock.config.magnification_scale = s.clamp(1.0, 2.2);
                }
                let _ = self.dock.config.save();
                self.need_redraw = true;
                IpcResponse {
                    ok: true,
                    message: format!(
                        "magnification {} (scale {:.2})",
                        if enabled { "enabled" } else { "disabled" },
                        self.dock.config.magnification_scale
                    ),
                    config: None,
                }
            }
            IpcCommand::SetBounce { enabled } => {
                self.dock.config.bounce_enabled = enabled;
                let _ = self.dock.config.save();
                IpcResponse {
                    ok: true,
                    message: format!(
                        "launch bounce {}",
                        if enabled { "enabled" } else { "disabled" }
                    ),
                    config: None,
                }
            }
            IpcCommand::SetAnimationSpeed { speed } => {
                self.dock.config.animation_speed = speed.clamp(0.25, 3.0);
                let _ = self.dock.config.save();
                IpcResponse {
                    ok: true,
                    message: format!("animation speed set to {:.2}", self.dock.config.animation_speed),
                    config: None,
                }
            }
            IpcCommand::Pin { app_id } => {
                if !self
                    .dock
                    .config
                    .pinned_apps
                    .iter()
                    .any(|p| p.eq_ignore_ascii_case(&app_id))
                {
                    self.dock.config.pinned_apps.push(app_id.clone());
                    let _ = self.dock.config.save();
                    self.dock.rebuild_items();
                    self.need_redraw = true;
                }
                IpcResponse {
                    ok: true,
                    message: format!("pinned {app_id}"),
                    config: None,
                }
            }
            IpcCommand::Unpin { app_id } => {
                self.dock
                    .config
                    .pinned_apps
                    .retain(|p| !p.eq_ignore_ascii_case(&app_id));
                let _ = self.dock.config.save();
                self.dock.rebuild_items();
                self.need_redraw = true;
                IpcResponse {
                    ok: true,
                    message: format!("unpinned {app_id}"),
                    config: None,
                }
            }
            IpcCommand::Reload => {
                self.dock.config = Config::load();
                self.dock.rebuild_items();
                self.need_redraw = true;
                IpcResponse {
                    ok: true,
                    message: "reloaded config".to_string(),
                    config: None,
                }
            }
            IpcCommand::Status => IpcResponse {
                ok: true,
                message: "running".to_string(),
                config: Some(self.dock.config.clone()),
            },
            IpcCommand::Quit => {
                self.should_quit = true;
                IpcResponse {
                    ok: true,
                    message: "stopping drizzle daemon".to_string(),
                    config: None,
                }
            }
        };
        ipc::write_response(stream, &resp);
    }
}

pub fn run_daemon() -> Result<(), String> {
    let conn = Connection::connect_to_env()
        .map_err(|e| format!("failed to connect to Wayland display: {e}"))?;
    let (globals, event_queue) =
        registry_queue_init(&conn).map_err(|e| format!("registry init failed: {e}"))?;
    let qh = event_queue.handle();

    let compositor_state =
        CompositorState::bind(&globals, &qh).map_err(|e| format!("wl_compositor missing: {e}"))?;
    let layer_shell =
        LayerShell::bind(&globals, &qh).map_err(|e| format!("wlr-layer-shell missing: {e}"))?;
    let shm = Shm::bind(&globals, &qh).map_err(|e| format!("wl_shm missing: {e}"))?;
    let screencopy: Option<ZwlrScreencopyManagerV1> = globals.bind(&qh, 1..=3, ()).ok();
    let seat_state = SeatState::new(&globals, &qh);
    let output_state = OutputState::new(&globals, &qh);
    let registry_state = RegistryState::new(&globals);

    let config = Config::load();
    let dock = DockState::new(config);
    let init_pos = dock.config.position;
    let (init_w, init_h) = dock.desired_surface_size();
    let init_margin = dock.desired_edge_margin();
    let init_anchor = match init_pos {
        DockPosition::Bottom => Anchor::BOTTOM,
        DockPosition::Top => Anchor::TOP,
        DockPosition::Left => Anchor::LEFT,
        DockPosition::Right => Anchor::RIGHT,
    };

    let init_ns = layer_namespace(dock.config.theme);
    let surface = compositor_state.create_surface(&qh);
    let layer = layer_shell.create_layer_surface(
        &qh,
        surface,
        Layer::Overlay,
        Some(init_ns),
        None,
    );
    layer.set_anchor(init_anchor);
    layer.set_size(init_w, init_h);
    match init_pos {
        DockPosition::Bottom => layer.set_margin(0, 0, init_margin, 0),
        DockPosition::Top => layer.set_margin(init_margin, 0, 0, 0),
        DockPosition::Left => layer.set_margin(0, 0, 0, init_margin),
        DockPosition::Right => layer.set_margin(0, init_margin, 0, 0),
    }
    layer.set_exclusive_zone(-1);
    layer.set_keyboard_interactivity(KeyboardInteractivity::None);
    layer.commit();

    let (ipc_tx, ipc_rx) = mpsc::channel();
    ipc::start_ipc_server(ipc_tx)?;

    let (niri_tx, niri_rx) = mpsc::channel();
    niri::start_event_stream(niri_tx);

    let mut app = App {
        conn: conn.clone(),
        registry_state,
        seat_state,
        output_state,
        compositor_state,
        layer_shell,
        shm,
        screencopy,
        backdrop: None,
        pending_cap_buf: None,
        capture_in_flight: false,
        last_capture: Instant::now() - Duration::from_secs(10),
        layer,
        current_namespace: init_ns,
        current_position: init_pos,
        pointer: None,
        egl: None,
        renderer: None,
        dock,
        configured: false,
        frame_pending: false,
        need_redraw: true,
        should_quit: false,
        last_input_rect: (0, 0, 0, 0),
        last_layout: (init_pos, init_w, init_h, init_margin),
        scale_factor: 1,
    };

    let mut event_loop: EventLoop<App> =
        EventLoop::try_new().map_err(|e| format!("calloop init failed: {e}"))?;
    WaylandSource::new(conn.clone(), event_queue)
        .insert(event_loop.handle())
        .map_err(|e| format!("WaylandSource insert failed: {e}"))?;

    loop {
        let timeout = if app.need_redraw && !app.frame_pending {
            Duration::from_millis(4)
        } else if app.need_redraw {
            Duration::from_millis(8)
        } else {
            Duration::from_millis(50)
        };

        event_loop
            .dispatch(timeout, &mut app)
            .map_err(|e| format!("event loop error: {e}"))?;

        while let Ok(ev) = niri_rx.try_recv() {
            app.dock.handle_niri_event(ev);
            app.need_redraw = true;
        }
        while let Ok((cmd, stream)) = ipc_rx.try_recv() {
            app.handle_ipc(cmd, stream);
            app.recreate_layer_if_needed(&qh);
        }

        if app.should_quit {
            break;
        }

        if app.configured && app.egl.is_none() {
            let w = app.dock.surface_width as i32;
            let h = app.dock.surface_height as i32;
            let egl = EglContext::new(&app.conn, app.layer.wl_surface(), w, h)?;
            let gl = unsafe {
                glow::Context::from_loader_function(|s| egl.get_proc_address(s))
            };
            let renderer = unsafe { Renderer::new(gl)? };
            app.egl = Some(egl);
            app.renderer = Some(renderer);
        }

        if app.need_redraw && !app.frame_pending {
            app.draw(&qh);
        }

        app.maybe_capture_backdrop(&qh);
    }

    let _ = std::fs::remove_file(ipc::socket_path());
    Ok(())
}

impl CompositorHandler for App {
    fn scale_factor_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        new_factor: i32,
    ) {
        self.scale_factor = new_factor.max(1);
    }

    fn transform_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _new_transform: wl_output::Transform,
    ) {
    }

    fn frame(
        &mut self,
        _conn: &Connection,
        qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _time: u32,
    ) {
        self.frame_pending = false;
        if self.need_redraw {
            self.draw(qh);
        }
    }

    fn surface_enter(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _output: &wl_output::WlOutput,
    ) {
    }

    fn surface_leave(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _output: &wl_output::WlOutput,
    ) {
    }
}

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }
    fn new_output(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _output: wl_output::WlOutput,
    ) {
    }
    fn update_output(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _output: wl_output::WlOutput,
    ) {
    }
    fn output_destroyed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _output: wl_output::WlOutput,
    ) {
    }
}

impl LayerShellHandler for App {
    fn closed(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, layer: &LayerSurface) {
        if layer == &self.layer {
            self.should_quit = true;
        }
    }

    fn configure(
        &mut self,
        _conn: &Connection,
        qh: &QueueHandle<Self>,
        _layer: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _serial: u32,
    ) {
        let w = if configure.new_size.0 > 0 {
            configure.new_size.0
        } else {
            SURFACE_WIDTH
        };
        let h = if configure.new_size.1 > 0 {
            configure.new_size.1
        } else {
            SURFACE_HEIGHT
        };
        self.dock.surface_width = w as f32;
        self.dock.surface_height = h as f32;
        if let Some(egl) = &self.egl {
            egl.resize(w as i32, h as i32);
        }
        self.configured = true;
        self.need_redraw = true;
        self.draw(qh);
    }
}

impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }
    fn new_seat(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _seat: wl_seat::WlSeat) {}
    fn new_capability(
        &mut self,
        _conn: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Pointer && self.pointer.is_none() {
            self.pointer = self.seat_state.get_pointer(qh, &seat).ok();
        }
    }
    fn remove_capability(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Pointer {
            if let Some(p) = self.pointer.take() {
                p.release();
            }
        }
    }
    fn remove_seat(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _seat: wl_seat::WlSeat) {}
}

impl PointerHandler for App {
    fn pointer_frame(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _pointer: &wl_pointer::WlPointer,
        events: &[PointerEvent],
    ) {
        for event in events {
            let (x, y) = (event.position.0 as f32, event.position.1 as f32);
            match event.kind {
                PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => {
                    self.dock.on_pointer_move(x, y);
                    self.need_redraw = true;
                }
                PointerEventKind::Leave { .. } => {
                    self.dock.on_pointer_leave();
                    self.need_redraw = true;
                }
                PointerEventKind::Press { button, .. } => {
                    if button == BTN_LEFT {
                        self.dock.on_left_click();
                        self.need_redraw = true;
                    } else if button == BTN_RIGHT {
                        self.dock.on_right_click();
                        self.need_redraw = true;
                    }
                }
                _ => {}
            }
        }
    }
}

impl App {
    fn maybe_capture_backdrop(&mut self, qh: &QueueHandle<Self>) {
        if self.capture_in_flight || !self.configured || self.renderer.is_none() {
            return;
        }
        if self.dock.hide_spring.value > 0.95 {
            return;
        }
        let needs_backdrop = matches!(
            self.dock.config.theme,
            ThemePreset::LiquidLight | ThemePreset::LiquidDark | ThemePreset::Blur
        );
        if !needs_backdrop || self.last_capture.elapsed() < Duration::from_millis(250) {
            return;
        }
        let Some(mgr) = &self.screencopy else {
            return;
        };
        let Some(output) = self.output_state.outputs().next() else {
            return;
        };
        let Some(info) = self.output_state.info(&output) else {
            return;
        };
        let (out_w, out_h) = info.logical_size.unwrap_or((1920, 1080));
        let (cap_x, cap_y, cap_w, cap_h) = if self.dock.config.position.is_vertical() {
            let cw = 84.min(out_w / 4).max(16);
            let ch = (self.dock.surface_height as i32).min(out_h).max(64);
            let cy = ((out_h - ch) / 2).max(0);
            let cx = if self.dock.config.position == DockPosition::Left {
                (self.dock.surface_width as i32 + 4).min(out_w - cw).max(0)
            } else {
                (out_w - self.dock.surface_width as i32 - cw - 4).max(0)
            };
            (cx, cy, cw, ch)
        } else {
            let cw = (self.dock.surface_width as i32).min(out_w).max(64);
            let ch = 84.min(out_h / 4).max(16);
            let cx = ((out_w - cw) / 2).max(0);
            let cy = if self.dock.config.position == DockPosition::Top {
                (self.dock.surface_height as i32 + 4).min(out_h - ch).max(0)
            } else {
                (out_h - self.dock.surface_height as i32 - 4).max(0)
            };
            (cx, cy, cw, ch)
        };

        self.pending_cap_buf = None;
        self.capture_in_flight = true;
        self.last_capture = Instant::now();
        let _ = mgr.capture_output_region(0, &output, cap_x, cap_y, cap_w, cap_h, qh, ());
    }
}

impl App {
    fn start_screencopy_with_buffer(
        state: &mut Self,
        frame: &ZwlrScreencopyFrameV1,
        fmt: wl_shm::Format,
        width: u32,
        height: u32,
        stride: u32,
    ) {
        let byte_size = (stride * height) as usize;
        let needs_new = state
            .backdrop
            .as_ref()
            .map(|b| {
                b.width != width || b.height != height || b.stride != stride || b.format != fmt
            })
            .unwrap_or(true);

        if needs_new {
            if let Ok(pool) = SlotPool::new(byte_size.max(4096), &state.shm) {
                state.backdrop = Some(BackdropCapture {
                    pool,
                    buffer: None,
                    width,
                    height,
                    stride,
                    format: fmt,
                    rgba_scratch: vec![0u8; (width * height * 4) as usize],
                });
            }
        }

        if let Some(cap) = &mut state.backdrop {
            if let Ok((buf, _)) =
                cap.pool
                    .create_buffer(width as i32, height as i32, stride as i32, fmt)
            {
                frame.copy(buf.wl_buffer());
                cap.buffer = Some(buf);
                return;
            }
        }
        state.capture_in_flight = false;
        frame.destroy();
    }
}

impl ShmHandler for App {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl Dispatch<ZwlrScreencopyManagerV1, ()> for App {
    fn event(
        _state: &mut Self,
        _proxy: &ZwlrScreencopyManagerV1,
        _event: <ZwlrScreencopyManagerV1 as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwlrScreencopyFrameV1, ()> for App {
    fn event(
        state: &mut Self,
        frame: &ZwlrScreencopyFrameV1,
        event: zwlr_screencopy_frame_v1::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_screencopy_frame_v1::Event::Buffer {
                format,
                width,
                height,
                stride,
            } => {
                if let WEnum::Value(fmt) = format {
                    if matches!(
                        fmt,
                        wl_shm::Format::Xrgb8888
                            | wl_shm::Format::Argb8888
                            | wl_shm::Format::Xbgr8888
                            | wl_shm::Format::Abgr8888
                    ) {
                        // Prefer Xrgb8888/Argb8888 if multiple Buffer events arrive
                        let replace = state.pending_cap_buf.is_none()
                            || matches!(fmt, wl_shm::Format::Xrgb8888 | wl_shm::Format::Argb8888);
                        if replace {
                            state.pending_cap_buf = Some((fmt, width, height, stride));
                        }
                    }
                }
                if frame.version() < 3 {
                    if let Some((fmt, w, h, s)) = state.pending_cap_buf.take() {
                        Self::start_screencopy_with_buffer(state, frame, fmt, w, h, s);
                    } else {
                        state.capture_in_flight = false;
                        frame.destroy();
                    }
                }
            }
            zwlr_screencopy_frame_v1::Event::BufferDone => {
                if let Some((fmt, w, h, s)) = state.pending_cap_buf.take() {
                    Self::start_screencopy_with_buffer(state, frame, fmt, w, h, s);
                } else {
                    state.capture_in_flight = false;
                    frame.destroy();
                }
            }
            zwlr_screencopy_frame_v1::Event::Ready { .. } => {
                if let (Some(cap), Some(renderer)) = (&mut state.backdrop, &mut state.renderer) {
                    if let Some(buf) = &cap.buffer {
                        if let Some(slice) = buf.canvas(&mut cap.pool) {
                            let w = cap.width as usize;
                            let h = cap.height as usize;
                            let stride = cap.stride as usize;
                            let is_bgr = matches!(
                                cap.format,
                                wl_shm::Format::Xrgb8888 | wl_shm::Format::Argb8888
                            );
                            for y in 0..h {
                                let row = &slice[y * stride..y * stride + w * 4];
                                let dst = &mut cap.rgba_scratch[y * w * 4..(y + 1) * w * 4];
                                for (src_px, dst_px) in row.chunks_exact(4).zip(dst.chunks_exact_mut(4))
                                {
                                    if is_bgr {
                                        dst_px[0] = src_px[2];
                                        dst_px[1] = src_px[1];
                                        dst_px[2] = src_px[0];
                                    } else {
                                        dst_px[0] = src_px[0];
                                        dst_px[1] = src_px[1];
                                        dst_px[2] = src_px[2];
                                    }
                                    dst_px[3] = 255;
                                }
                            }
                            unsafe {
                                renderer.update_backdrop(
                                    cap.width,
                                    cap.height,
                                    &cap.rgba_scratch,
                                );
                            }
                            state.need_redraw = true;
                        }
                    }
                    cap.buffer = None;
                }
                state.capture_in_flight = false;
                frame.destroy();
            }
            zwlr_screencopy_frame_v1::Event::Failed => {
                state.capture_in_flight = false;
                frame.destroy();
            }
            _ => {}
        }
    }
}

impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![OutputState, SeatState];
}

delegate_compositor!(App);
delegate_output!(App);
delegate_layer!(App);
delegate_seat!(App);
delegate_pointer!(App);
delegate_shm!(App);
delegate_registry!(App);
