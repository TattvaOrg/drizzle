use crate::config::{BarAlignment, Config, DockPosition, ThemePreset};
use crate::dock::DockState;
use crate::ipc::{self, IpcCommand, IpcResponse};
use crate::niri;
use crate::renderer::Renderer;
use crate::shm_renderer::ShmRenderer;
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
use smithay_client_toolkit::shm::slot::{Buffer as ShmBuffer, SlotPool};
use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState};
use smithay_client_toolkit::shell::wlr_layer::{
    Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
    LayerSurfaceConfigure,
};
use smithay_client_toolkit::shell::WaylandSurface;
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

const BTN_LEFT: u32 = 0x110;
const BTN_RIGHT: u32 = 0x111;

#[cfg(target_env = "gnu")]
fn trim_heap() {
    extern "C" {
        fn malloc_trim(pad: usize) -> i32;
    }
    unsafe {
        malloc_trim(0);
    }
}

#[cfg(not(target_env = "gnu"))]
fn trim_heap() {}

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

        let wl_egl = WlEglSurface::new(wl_surface.id(), width.max(1), height.max(1))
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

    fn make_current(&self) {
        let _ = self.egl.make_current(
            self.display,
            Some(self.surface),
            Some(self.surface),
            Some(self.context),
        );
    }

    fn resize(&self, width: i32, height: i32) {
        self.wl_egl.resize(width.max(1), height.max(1), 0, 0);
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

fn anchor_for_pos(pos: DockPosition, align: BarAlignment) -> Anchor {
    match (pos, align) {
        (DockPosition::Bottom, BarAlignment::Center) => Anchor::BOTTOM,
        (DockPosition::Bottom, BarAlignment::Start) => Anchor::BOTTOM | Anchor::LEFT,
        (DockPosition::Bottom, BarAlignment::End) => Anchor::BOTTOM | Anchor::RIGHT,
        (DockPosition::Top, BarAlignment::Center) => Anchor::TOP,
        (DockPosition::Top, BarAlignment::Start) => Anchor::TOP | Anchor::LEFT,
        (DockPosition::Top, BarAlignment::End) => Anchor::TOP | Anchor::RIGHT,
        (DockPosition::Left, BarAlignment::Center) => Anchor::LEFT,
        (DockPosition::Left, BarAlignment::Start) => Anchor::LEFT | Anchor::TOP,
        (DockPosition::Left, BarAlignment::End) => Anchor::LEFT | Anchor::BOTTOM,
        (DockPosition::Right, BarAlignment::Center) => Anchor::RIGHT,
        (DockPosition::Right, BarAlignment::Start) => Anchor::RIGHT | Anchor::TOP,
        (DockPosition::Right, BarAlignment::End) => Anchor::RIGHT | Anchor::BOTTOM,
    }
}

fn apply_margin(layer: &LayerSurface, pos: DockPosition, align: BarAlignment, margin: i32) {
    let corner = 12;
    let (top, right, bottom, left) = match (pos, align) {
        (DockPosition::Bottom, BarAlignment::Center) => (0, 0, margin, 0),
        (DockPosition::Bottom, BarAlignment::Start) => (0, 0, margin, corner),
        (DockPosition::Bottom, BarAlignment::End) => (0, corner, margin, 0),
        (DockPosition::Top, BarAlignment::Center) => (margin, 0, 0, 0),
        (DockPosition::Top, BarAlignment::Start) => (margin, 0, 0, corner),
        (DockPosition::Top, BarAlignment::End) => (margin, corner, 0, 0),
        (DockPosition::Left, BarAlignment::Center) => (0, 0, 0, margin),
        (DockPosition::Left, BarAlignment::Start) => (corner, 0, 0, margin),
        (DockPosition::Left, BarAlignment::End) => (0, 0, corner, margin),
        (DockPosition::Right, BarAlignment::Center) => (0, margin, 0, 0),
        (DockPosition::Right, BarAlignment::Start) => (corner, margin, 0, 0),
        (DockPosition::Right, BarAlignment::End) => (0, margin, corner, 0),
    };
    layer.set_margin(top, right, bottom, left);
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

struct BarInstance {
    layer: LayerSurface,
    current_namespace: &'static str,
    current_position: DockPosition,
    egl: Option<EglContext>,
    renderer: Option<Renderer>,
    shm_pool: Option<SlotPool>,
    shm_renderer: Option<ShmRenderer>,
    dock: DockState,
    configured: bool,
    frame_pending: bool,
    need_redraw: bool,
    last_input_rect: (i32, i32, i32, i32),
    last_layout: (DockPosition, BarAlignment, u32, u32, i32),
    backdrop: Option<BackdropCapture>,
    pending_cap_buf: Option<(wl_shm::Format, u32, u32, u32)>,
    capture_in_flight: bool,
    last_capture: Instant,
    hidden_since: Option<Instant>,
}

impl BarInstance {
    fn new(
        compositor_state: &CompositorState,
        layer_shell: &LayerShell,
        qh: &QueueHandle<App>,
        config: Config,
        allow_default_pins: bool,
    ) -> Self {
        let mut dock = if allow_default_pins {
            DockState::new(config)
        } else {
            DockState::new_without_default_pins(config)
        };
        let init_pos = dock.config.position;
        let init_align = dock.config.alignment;
        let (init_w, init_h) = dock.desired_surface_size();
        dock.surface_width = init_w as f32;
        dock.surface_height = init_h as f32;
        dock.tick();
        let init_margin = dock.desired_edge_margin();
        let init_ns = layer_namespace(dock.config.theme);

        let surface = compositor_state.create_surface(qh);
        let layer = layer_shell.create_layer_surface(
            qh,
            surface,
            Layer::Overlay,
            Some(init_ns),
            None,
        );
        layer.set_anchor(anchor_for_pos(init_pos, init_align));
        layer.set_size(init_w, init_h);
        apply_margin(&layer, init_pos, init_align, init_margin);
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.commit();

        Self {
            layer,
            current_namespace: init_ns,
            current_position: init_pos,
            egl: None,
            renderer: None,
            shm_pool: None,
            shm_renderer: None,
            dock,
            configured: false,
            frame_pending: false,
            need_redraw: true,
            last_input_rect: (0, 0, 0, 0),
            last_layout: (init_pos, init_align, init_w, init_h, init_margin),
            backdrop: None,
            pending_cap_buf: None,
            capture_in_flight: false,
            last_capture: Instant::now() - Duration::from_secs(10),
            hidden_since: None,
        }
    }

    fn recreate_layer_if_needed(
        &mut self,
        compositor_state: &CompositorState,
        layer_shell: &LayerShell,
        qh: &QueueHandle<App>,
    ) {
        let desired_ns = layer_namespace(self.dock.config.theme);
        let pos = self.dock.config.position;
        if desired_ns == self.current_namespace && pos == self.current_position {
            return;
        }
        self.current_namespace = desired_ns;
        self.current_position = pos;
        self.renderer = None;
        self.egl = None;
        self.shm_renderer = None;
        self.configured = false;
        self.frame_pending = false;
        self.last_input_rect = (0, 0, 0, 0);

        let (w, h) = self.dock.desired_surface_size();
        self.dock.surface_width = w as f32;
        self.dock.surface_height = h as f32;
        self.dock.pill_length_smoothed = 0.0;
        self.dock.tick();

        let align = self.dock.config.alignment;
        let margin = self.dock.desired_edge_margin();
        let surface = compositor_state.create_surface(qh);
        let layer = layer_shell.create_layer_surface(
            qh,
            surface,
            Layer::Overlay,
            Some(desired_ns),
            None,
        );
        layer.set_anchor(anchor_for_pos(pos, align));
        layer.set_size(w, h);
        apply_margin(&layer, pos, align, margin);
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.commit();

        self.layer = layer;
        self.last_layout = (pos, align, w, h, margin);
        self.need_redraw = true;
    }

    fn apply_layer_layout(&mut self) {
        let pos = self.dock.config.position;
        let align = self.dock.config.alignment;
        let (w, h) = self.dock.desired_surface_size();
        let margin = self.dock.desired_edge_margin();
        let next = (pos, align, w, h, margin);
        if next == self.last_layout {
            return;
        }
        let align_changed = self.last_layout.1 != align;
        let size_changed = self.last_layout.2 != w || self.last_layout.3 != h;
        self.last_layout = next;
        if align_changed {
            self.layer.set_anchor(anchor_for_pos(pos, align));
        }
        self.layer.set_size(w, h);
        if size_changed {
            self.dock.surface_width = w as f32;
            self.dock.surface_height = h as f32;
            if let Some(egl) = &self.egl {
                egl.resize(w as i32, h as i32);
            }
        }
        apply_margin(&self.layer, pos, align, margin);
        self.layer.commit();
    }

    fn update_input_region(&mut self, compositor_state: &CompositorState) {
        let rect = self.dock.input_rect();
        if rect == self.last_input_rect {
            return;
        }
        self.last_input_rect = rect;
        if let Ok(region) = Region::new(compositor_state) {
            region.add(rect.0, rect.1, rect.2, rect.3);
            self.layer
                .wl_surface()
                .set_input_region(Some(region.wl_region()));
        }
    }

    fn ensure_backend(&mut self, conn: &Connection, shm: &Shm) -> Result<(), String> {
        if !self.configured {
            return Ok(());
        }
        if self.dock.config.uses_gpu() {
            if self.egl.is_none() {
                let w = self.dock.surface_width as i32;
                let h = self.dock.surface_height as i32;
                let egl = EglContext::new(conn, self.layer.wl_surface(), w, h)?;
                let gl = unsafe { glow::Context::from_loader_function(|s| egl.get_proc_address(s)) };
                let renderer = unsafe { Renderer::new(gl)? };
                self.egl = Some(egl);
                self.renderer = Some(renderer);
            }
        } else if self.shm_renderer.is_none() {
            let w = (self.dock.surface_width as usize).max(1);
            let h = (self.dock.surface_height as usize).max(1);
            let pool = SlotPool::new((w * h * 4).max(4096), shm)
                .map_err(|e| format!("wl_shm SlotPool failed: {e}"))?;
            self.shm_pool = Some(pool);
            self.shm_renderer = Some(ShmRenderer::new());
        }
        Ok(())
    }

    fn draw(&mut self, compositor_state: &CompositorState, qh: &QueueHandle<App>) {
        if !self.configured || self.frame_pending {
            return;
        }
        let still_animating = self.dock.tick();
        self.apply_layer_layout();
        self.update_input_region(compositor_state);

        if let (Some(egl), Some(renderer)) = (&self.egl, &mut self.renderer) {
            egl.make_current();
            self.dock.render(renderer);
            self.layer
                .wl_surface()
                .frame(qh, self.layer.wl_surface().clone());
            self.frame_pending = true;
            egl.swap_buffers();
            self.layer.commit();
        } else if let (Some(pool), Some(shm_renderer)) = (&mut self.shm_pool, &mut self.shm_renderer) {
            self.dock.render(shm_renderer);
            let w = (self.dock.surface_width as i32).max(1);
            let h = (self.dock.surface_height as i32).max(1);
            let stride = w * 4;
            if let Ok((buffer, canvas)) = pool.create_buffer(w, h, stride, wl_shm::Format::Argb8888)
            {
                shm_renderer.copy_to_argb8888(canvas, stride as usize);
                let surface = self.layer.wl_surface();
                if buffer.attach_to(surface).is_ok() {
                    surface.damage_buffer(0, 0, w, h);
                    surface.frame(qh, surface.clone());
                    self.frame_pending = true;
                    surface.commit();
                }
            }
        }
        self.need_redraw = still_animating;
    }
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
    pointer: Option<wl_pointer::WlPointer>,

    root_config: Config,
    bars: Vec<BarInstance>,
    active_pointer_bar: Option<usize>,
    should_quit: bool,
    reexec_daemon: bool,
    scale_factor: i32,
}

impl App {
    fn sync_bars_from_config(&mut self, qh: &QueueHandle<Self>) {
        let effective = self.root_config.runtime_effective_bars();
        if effective.len() != self.bars.len() {
            self.bars.clear();
            self.active_pointer_bar = None;
            for (idx, cfg) in effective.into_iter().enumerate() {
                self.bars.push(BarInstance::new(
                    &self.compositor_state,
                    &self.layer_shell,
                    qh,
                    cfg,
                    idx == 0,
                ));
            }
            return;
        }
        for (bar, cfg) in self.bars.iter_mut().zip(effective.into_iter()) {
            bar.dock.config = cfg;
            bar.dock.rebuild_items();
            bar.need_redraw = true;
            bar.recreate_layer_if_needed(&self.compositor_state, &self.layer_shell, qh);
        }
    }

    fn handle_ipc(&mut self, cmd: IpcCommand, stream: UnixStream, qh: &QueueHandle<Self>) {
        let resp = match cmd {
            IpcCommand::SetTheme { theme } => {
                self.root_config.theme = theme;
                let _ = self.root_config.save();
                if let Some(bar) = self.bars.first_mut() {
                    bar.dock.config.theme = theme;
                    bar.need_redraw = true;
                    bar.recreate_layer_if_needed(&self.compositor_state, &self.layer_shell, qh);
                }
                IpcResponse {
                    ok: true,
                    message: format!("theme set to {}", theme.as_str()),
                    config: None,
                }
            }
            IpcCommand::SetTransparent { border } => {
                self.root_config.theme = ThemePreset::Transparent;
                self.root_config.transparent_border = border;
                let _ = self.root_config.save();
                if let Some(bar) = self.bars.first_mut() {
                    bar.dock.config.theme = ThemePreset::Transparent;
                    bar.dock.config.transparent_border = border;
                    bar.need_redraw = true;
                    bar.recreate_layer_if_needed(&self.compositor_state, &self.layer_shell, qh);
                }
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
                self.root_config.position = position;
                let _ = self.root_config.save();
                if let Some(bar) = self.bars.first_mut() {
                    bar.dock.config.position = position;
                    bar.need_redraw = true;
                    bar.recreate_layer_if_needed(&self.compositor_state, &self.layer_shell, qh);
                }
                IpcResponse {
                    ok: true,
                    message: format!("position set to {}", position.as_str()),
                    config: None,
                }
            }
            IpcCommand::SetVisibility { mode } => {
                self.root_config.visibility = mode;
                let _ = self.root_config.save();
                if let Some(bar) = self.bars.first_mut() {
                    bar.dock.config.visibility = mode;
                    bar.need_redraw = true;
                }
                IpcResponse {
                    ok: true,
                    message: format!("visibility set to {}", mode.as_str()),
                    config: None,
                }
            }
            IpcCommand::SetGrouping { mode } => {
                self.root_config.window_grouping = mode;
                let _ = self.root_config.save();
                if let Some(bar) = self.bars.first_mut() {
                    bar.dock.config.window_grouping = mode;
                    bar.dock.rebuild_items();
                    bar.need_redraw = true;
                }
                IpcResponse {
                    ok: true,
                    message: format!("window grouping set to {}", mode.as_str()),
                    config: None,
                }
            }
            IpcCommand::SetBadgeColor { color } => {
                self.root_config.badge_color = color.clone();
                let _ = self.root_config.save();
                if let Some(bar) = self.bars.first_mut() {
                    bar.dock.config.badge_color = color.clone();
                    bar.need_redraw = true;
                }
                IpcResponse {
                    ok: true,
                    message: format!("badge color set to {color}"),
                    config: None,
                }
            }
            IpcCommand::SetIconSize { size } => {
                let sz = size.clamp(28.0, 96.0);
                self.root_config.icon_size = sz;
                let _ = self.root_config.save();
                if let Some(bar) = self.bars.first_mut() {
                    bar.dock.config.icon_size = sz;
                    bar.need_redraw = true;
                }
                IpcResponse {
                    ok: true,
                    message: format!("icon size set to {sz}"),
                    config: None,
                }
            }
            IpcCommand::SetMagnification { enabled, scale } => {
                self.root_config.magnification_enabled = enabled;
                if let Some(s) = scale {
                    self.root_config.magnification_scale = s.clamp(1.0, 2.2);
                }
                let _ = self.root_config.save();
                if let Some(bar) = self.bars.first_mut() {
                    bar.dock.config.magnification_enabled = enabled;
                    bar.dock.config.magnification_scale = self.root_config.magnification_scale;
                    bar.need_redraw = true;
                }
                IpcResponse {
                    ok: true,
                    message: format!(
                        "magnification {} (scale {:.2})",
                        if enabled { "enabled" } else { "disabled" },
                        self.root_config.magnification_scale
                    ),
                    config: None,
                }
            }
            IpcCommand::SetBounce { enabled } => {
                self.root_config.bounce_enabled = enabled;
                let _ = self.root_config.save();
                if let Some(bar) = self.bars.first_mut() {
                    bar.dock.config.bounce_enabled = enabled;
                }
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
                let sp = speed.clamp(0.25, 3.0);
                self.root_config.animation_speed = sp;
                let _ = self.root_config.save();
                if let Some(bar) = self.bars.first_mut() {
                    bar.dock.config.animation_speed = sp;
                }
                IpcResponse {
                    ok: true,
                    message: format!("animation speed set to {sp:.2}"),
                    config: None,
                }
            }
            IpcCommand::Pin { app_id } => {
                if !self
                    .root_config
                    .pinned_apps
                    .iter()
                    .any(|p| p.eq_ignore_ascii_case(&app_id))
                {
                    self.root_config.pinned_apps.push(app_id.clone());
                    let _ = self.root_config.save();
                }
                if let Some(bar) = self.bars.first_mut() {
                    if !bar
                        .dock
                        .config
                        .pinned_apps
                        .iter()
                        .any(|p| p.eq_ignore_ascii_case(&app_id))
                    {
                        bar.dock.config.pinned_apps.push(app_id.clone());
                        bar.dock.rebuild_items();
                        bar.need_redraw = true;
                    }
                }
                IpcResponse {
                    ok: true,
                    message: format!("pinned {app_id}"),
                    config: None,
                }
            }
            IpcCommand::Unpin { app_id } => {
                self.root_config
                    .pinned_apps
                    .retain(|p| !p.eq_ignore_ascii_case(&app_id));
                let _ = self.root_config.save();
                if let Some(bar) = self.bars.first_mut() {
                    bar.dock
                        .config
                        .pinned_apps
                        .retain(|p| !p.eq_ignore_ascii_case(&app_id));
                    bar.dock.rebuild_items();
                    bar.need_redraw = true;
                }
                IpcResponse {
                    ok: true,
                    message: format!("unpinned {app_id}"),
                    config: None,
                }
            }
            IpcCommand::SetLiquidGlass { bar_index, params } => {
                if let Some(bar) = self.bars.get_mut(bar_index) {
                    bar.dock.config.liquid_glass = params;
                    bar.need_redraw = true;
                }
                IpcResponse {
                    ok: true,
                    message: "updated liquid glass".to_string(),
                    config: None,
                }
            }
            IpcCommand::SetLowRam { enabled, options } => {
                let was_gpu = self.root_config.uses_gpu();
                let prev_icon_size = self.root_config.icon_raster_size();
                self.root_config.low_ram_mode = enabled;
                self.root_config.low_ram_options = options;
                let _ = self.root_config.save();
                let now_gpu = self.root_config.uses_gpu();
                let new_icon_size = self.root_config.icon_raster_size();
                if was_gpu != now_gpu {
                    self.reexec_daemon = true;
                } else {
                    self.sync_bars_from_config(qh);
                    if prev_icon_size != new_icon_size {
                        for bar in &mut self.bars {
                            bar.dock.clear_icon_cache();
                        }
                    }
                    trim_heap();
                }
                IpcResponse {
                    ok: true,
                    message: if enabled {
                        "low RAM mode enabled".to_string()
                    } else {
                        "low RAM mode disabled".to_string()
                    },
                    config: None,
                }
            }
            IpcCommand::Reload => {
                let was_gpu = self.root_config.uses_gpu();
                let prev_icon_size = self.root_config.icon_raster_size();
                self.root_config = Config::load();
                if was_gpu != self.root_config.uses_gpu() {
                    self.reexec_daemon = true;
                } else {
                    self.sync_bars_from_config(qh);
                    if prev_icon_size != self.root_config.icon_raster_size() {
                        for bar in &mut self.bars {
                            bar.dock.clear_icon_cache();
                        }
                    }
                    trim_heap();
                }
                IpcResponse {
                    ok: true,
                    message: "reloaded config".to_string(),
                    config: None,
                }
            }
            IpcCommand::Status => IpcResponse {
                ok: true,
                message: "running".to_string(),
                config: Some(self.root_config.clone()),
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

    fn release_bar_backdrop(bar: &mut BarInstance) {
        if bar.backdrop.is_some() || bar.renderer.as_ref().is_some_and(|r| r.has_backdrop()) {
            bar.backdrop = None;
            bar.pending_cap_buf = None;
            if let Some(egl) = &bar.egl {
                egl.make_current();
            }
            if let Some(renderer) = &mut bar.renderer {
                unsafe {
                    renderer.clear_backdrop();
                }
            }
            bar.need_redraw = true;
            trim_heap();
        }
    }

    fn maybe_capture_backdrops(&mut self, qh: &QueueHandle<Self>) {
        if !self.root_config.uses_gpu() {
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

        for (idx, bar) in self.bars.iter_mut().enumerate() {
            if bar.capture_in_flight || !bar.configured || bar.renderer.is_none() {
                continue;
            }
            if bar.dock.hide_spring.value > 0.95 {
                let since = *bar.hidden_since.get_or_insert_with(Instant::now);
                if since.elapsed() >= Duration::from_secs(3) {
                    Self::release_bar_backdrop(bar);
                }
                continue;
            }
            bar.hidden_since = None;
            let needs_backdrop = matches!(
                bar.dock.config.theme,
                ThemePreset::LiquidGlass | ThemePreset::Blur
            );
            if !needs_backdrop {
                Self::release_bar_backdrop(bar);
                continue;
            }
            if bar.last_capture.elapsed() < Duration::from_millis(250) {
                continue;
            }

            let (cap_x, cap_y, cap_w, cap_h) = if bar.dock.config.position.is_vertical() {
                let cw = 84.min(out_w / 4).max(16);
                let ch = (bar.dock.surface_height as i32).min(out_h).max(64);
                let cy = match bar.dock.config.alignment {
                    BarAlignment::Start => 12.min((out_h - ch).max(0)),
                    BarAlignment::End => (out_h - ch - 12).max(0),
                    BarAlignment::Center => ((out_h - ch) / 2).max(0),
                };
                let cx = if bar.dock.config.position == DockPosition::Left {
                    (bar.dock.surface_width as i32 + 4).min(out_w - cw).max(0)
                } else {
                    (out_w - bar.dock.surface_width as i32 - cw - 4).max(0)
                };
                (cx, cy, cw, ch)
            } else {
                let cw = (bar.dock.surface_width as i32).min(out_w).max(64);
                let ch = 84.min(out_h / 4).max(16);
                let cx = match bar.dock.config.alignment {
                    BarAlignment::Start => 12.min((out_w - cw).max(0)),
                    BarAlignment::End => (out_w - cw - 12).max(0),
                    BarAlignment::Center => ((out_w - cw) / 2).max(0),
                };
                let cy = if bar.dock.config.position == DockPosition::Top {
                    (bar.dock.surface_height as i32 + 4).min(out_h - ch).max(0)
                } else {
                    (out_h - bar.dock.surface_height as i32 - 4).max(0)
                };
                (cx, cy, cw, ch)
            };

            bar.pending_cap_buf = None;
            bar.capture_in_flight = true;
            bar.last_capture = Instant::now();
            let _ = mgr.capture_output_region(0, &output, cap_x, cap_y, cap_w, cap_h, qh, idx);
        }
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

    let (ipc_tx, ipc_rx) = mpsc::channel();
    ipc::start_ipc_server(ipc_tx)?;

    let (niri_tx, niri_rx) = mpsc::channel();
    niri::start_event_stream(niri_tx);

    let root_config = Config::load();
    let effective = root_config.runtime_effective_bars();
    let mut bars = Vec::with_capacity(effective.len());
    for (idx, cfg) in effective.into_iter().enumerate() {
        bars.push(BarInstance::new(
            &compositor_state,
            &layer_shell,
            &qh,
            cfg,
            idx == 0,
        ));
    }

    let mut app = App {
        conn: conn.clone(),
        registry_state,
        seat_state,
        output_state,
        compositor_state,
        layer_shell,
        shm,
        screencopy,
        pointer: None,
        root_config,
        bars,
        active_pointer_bar: None,
        should_quit: false,
        reexec_daemon: false,
        scale_factor: 1,
    };

    let mut event_loop: EventLoop<App> =
        EventLoop::try_new().map_err(|e| format!("calloop init failed: {e}"))?;
    WaylandSource::new(conn, event_queue)
        .insert(event_loop.handle())
        .map_err(|e| format!("WaylandSource insert failed: {e}"))?;

    let mut did_initial_trim = false;
    loop {
        let any_need = app.bars.iter().any(|b| b.need_redraw);
        let any_ready = app.bars.iter().any(|b| b.need_redraw && !b.frame_pending);
        let timeout = if any_ready {
            Duration::from_millis(4)
        } else if any_need {
            Duration::from_millis(8)
        } else {
            Duration::from_millis(50)
        };

        event_loop
            .dispatch(timeout, &mut app)
            .map_err(|e| format!("event loop error: {e}"))?;

        while let Ok(ev) = niri_rx.try_recv() {
            for bar in &mut app.bars {
                bar.dock.handle_niri_event(ev.clone());
                bar.need_redraw = true;
            }
        }
        while let Ok((cmd, stream)) = ipc_rx.try_recv() {
            app.handle_ipc(cmd, stream, &qh);
        }

        if app.should_quit || app.reexec_daemon {
            break;
        }

        let conn_ref = app.conn.clone();
        for bar in &mut app.bars {
            bar.ensure_backend(&conn_ref, &app.shm)?;
            if bar.need_redraw && !bar.frame_pending {
                bar.draw(&app.compositor_state, &qh);
            }
        }
        if !did_initial_trim && app.bars.iter().all(|b| b.configured) {
            did_initial_trim = true;
            trim_heap();
        }

        app.maybe_capture_backdrops(&qh);
    }

    let _ = std::fs::remove_file(ipc::socket_path());
    if app.reexec_daemon {
        use std::os::unix::process::CommandExt;
        if let Ok(exe) = std::env::current_exe() {
            let err = std::process::Command::new(exe).arg("daemon").exec();
            return Err(format!("failed to re-exec daemon: {err}"));
        }
    }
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
        surface: &wl_surface::WlSurface,
        _time: u32,
    ) {
        if let Some(bar) = self
            .bars
            .iter_mut()
            .find(|b| b.layer.wl_surface() == surface)
        {
            bar.frame_pending = false;
            if bar.need_redraw {
                bar.draw(&self.compositor_state, qh);
            }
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
        if self.bars.len() <= 1 && self.bars.first().map(|b| &b.layer) == Some(layer) {
            self.should_quit = true;
        }
    }

    fn configure(
        &mut self,
        _conn: &Connection,
        qh: &QueueHandle<Self>,
        layer: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _serial: u32,
    ) {
        if let Some(bar) = self.bars.iter_mut().find(|b| &b.layer == layer) {
            let w = if configure.new_size.0 > 0 {
                configure.new_size.0
            } else {
                bar.dock.desired_surface_size().0
            };
            let h = if configure.new_size.1 > 0 {
                configure.new_size.1
            } else {
                bar.dock.desired_surface_size().1
            };
            bar.dock.surface_width = w as f32;
            bar.dock.surface_height = h as f32;
            if let Some(egl) = &bar.egl {
                egl.resize(w as i32, h as i32);
            }
            bar.configured = true;
            bar.need_redraw = true;
            bar.draw(&self.compositor_state, qh);
        }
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
            let target_idx = self
                .bars
                .iter()
                .position(|b| *b.layer.wl_surface() == event.surface)
                .or(self.active_pointer_bar);

            let (x, y) = (event.position.0 as f32, event.position.1 as f32);
            match event.kind {
                PointerEventKind::Enter { .. } => {
                    if let Some(idx) = self
                        .bars
                        .iter()
                        .position(|b| *b.layer.wl_surface() == event.surface)
                    {
                        self.active_pointer_bar = Some(idx);
                        self.bars[idx].dock.on_pointer_move(x, y);
                        self.bars[idx].need_redraw = true;
                    }
                }
                PointerEventKind::Motion { .. } => {
                    if let Some(idx) = target_idx {
                        self.bars[idx].dock.on_pointer_move(x, y);
                        self.bars[idx].need_redraw = true;
                    }
                }
                PointerEventKind::Leave { .. } => {
                    if let Some(idx) = target_idx {
                        self.bars[idx].dock.on_pointer_leave();
                        self.bars[idx].need_redraw = true;
                    }
                    if self.active_pointer_bar == target_idx {
                        self.active_pointer_bar = None;
                    }
                }
                PointerEventKind::Press { button, .. } => {
                    if let Some(idx) = target_idx {
                        if button == BTN_LEFT {
                            self.bars[idx].dock.on_left_press();
                            self.bars[idx].need_redraw = true;
                        } else if button == BTN_RIGHT {
                            self.bars[idx].dock.on_right_click();
                            self.bars[idx].need_redraw = true;
                        }
                    }
                }
                PointerEventKind::Release { button, .. } => {
                    if let Some(idx) = target_idx {
                        if button == BTN_LEFT {
                            self.bars[idx].dock.on_left_release();
                            self.bars[idx].need_redraw = true;
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

impl App {
    fn start_screencopy_with_buffer(
        state: &mut Self,
        bar_idx: usize,
        frame: &ZwlrScreencopyFrameV1,
        fmt: wl_shm::Format,
        width: u32,
        height: u32,
        stride: u32,
    ) {
        let Some(bar) = state.bars.get_mut(bar_idx) else {
            frame.destroy();
            return;
        };
        let byte_size = (stride * height) as usize;
        let needs_new = bar
            .backdrop
            .as_ref()
            .map(|b| {
                b.width != width || b.height != height || b.stride != stride || b.format != fmt
            })
            .unwrap_or(true);

        if needs_new {
            if let Ok(pool) = SlotPool::new(byte_size.max(4096), &state.shm) {
                bar.backdrop = Some(BackdropCapture {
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

        if let Some(cap) = &mut bar.backdrop {
            if let Ok((buf, _)) =
                cap.pool
                    .create_buffer(width as i32, height as i32, stride as i32, fmt)
            {
                frame.copy(buf.wl_buffer());
                cap.buffer = Some(buf);
                return;
            }
        }
        bar.capture_in_flight = false;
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

impl Dispatch<ZwlrScreencopyFrameV1, usize> for App {
    fn event(
        state: &mut Self,
        frame: &ZwlrScreencopyFrameV1,
        event: zwlr_screencopy_frame_v1::Event,
        bar_idx: &usize,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        let idx = *bar_idx;
        let Some(bar) = state.bars.get_mut(idx) else {
            frame.destroy();
            return;
        };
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
                        let replace = bar.pending_cap_buf.is_none()
                            || matches!(fmt, wl_shm::Format::Xrgb8888 | wl_shm::Format::Argb8888);
                        if replace {
                            bar.pending_cap_buf = Some((fmt, width, height, stride));
                        }
                    }
                }
                if frame.version() < 3 {
                    if let Some((fmt, w, h, s)) = bar.pending_cap_buf.take() {
                        Self::start_screencopy_with_buffer(state, idx, frame, fmt, w, h, s);
                    } else {
                        bar.capture_in_flight = false;
                        frame.destroy();
                    }
                }
            }
            zwlr_screencopy_frame_v1::Event::BufferDone => {
                if let Some((fmt, w, h, s)) = bar.pending_cap_buf.take() {
                    Self::start_screencopy_with_buffer(state, idx, frame, fmt, w, h, s);
                } else {
                    bar.capture_in_flight = false;
                    frame.destroy();
                }
            }
            zwlr_screencopy_frame_v1::Event::Ready { .. } => {
                if let (Some(cap), Some(renderer)) = (&mut bar.backdrop, &mut bar.renderer) {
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
                            if let Some(egl) = &bar.egl {
                                egl.make_current();
                            }
                            unsafe {
                                renderer.update_backdrop(
                                    cap.width,
                                    cap.height,
                                    &cap.rgba_scratch,
                                );
                            }
                            bar.need_redraw = true;
                        }
                    }
                    cap.buffer = None;
                }
                bar.capture_in_flight = false;
                frame.destroy();
            }
            zwlr_screencopy_frame_v1::Event::Failed => {
                bar.capture_in_flight = false;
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
