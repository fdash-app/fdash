//! The page as a surface of its own below the app's window. The compositor joins them, so a new picture of the page does
//! not make GPUI draw, and everything GPUI draws lies above it. The window must be transparent in its place.
//!
//! It uses GPUI's connection (a surface belongs to one) with a queue and a thread of its own.

use std::os::fd::{AsFd as _, OwnedFd};
use std::sync::mpsc;

use fdash_web_engine::{Memory, Sender, ToEngine};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use wayland_backend::client::{Backend, ObjectId};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{
    wl_buffer::{self, WlBuffer},
    wl_callback::{self, WlCallback},
    wl_compositor::WlCompositor,
    wl_region::WlRegion,
    wl_registry::WlRegistry,
    wl_shm::{Format, WlShm},
    wl_shm_pool::WlShmPool,
    wl_subcompositor::WlSubcompositor,
    wl_subsurface::WlSubsurface,
    wl_surface::WlSurface,
};
use wayland_client::{Connection, Dispatch, Proxy as _, QueueHandle, delegate_noop};
use wayland_protocols::wp::viewporter::client::{
    wp_viewport::WpViewport, wp_viewporter::WpViewporter,
};

use crate::Place;

pub enum Act {
    Memory((u32, u32, u32, u32), OwnedFd),
    Picture(u32, Vec<[u32; 4]>),
}

struct Layer {
    surface: WlSurface,
    sub: WlSubsurface,
    viewport: WpViewport,
}

impl Drop for Layer {
    fn drop(&mut self) {
        self.viewport.destroy();
        self.sub.destroy();
        self.surface.destroy();
    }
}

pub struct Below {
    connection: Connection,
    parent: WlSurface,
    /// One colour below the page, seen where the page has no picture yet.
    ground: Layer,
    page: Layer,
    shm: WlShm,
    queue: QueueHandle<Told>,
    acts: mpsc::Sender<Act>,
}

struct Told {
    sender: Sender,
}

impl Below {
    pub fn new(
        parent: &(impl HasWindowHandle + HasDisplayHandle),
        background: [u8; 3],
        sender: Sender,
    ) -> Result<Self, String> {
        let text = |error: &dyn std::fmt::Display| error.to_string();
        let display = parent.display_handle().map_err(|error| text(&error))?;
        let window = parent.window_handle().map_err(|error| text(&error))?;
        let (RawDisplayHandle::Wayland(display), RawWindowHandle::Wayland(window)) =
            (display.as_raw(), window.as_raw())
        else {
            return Err("The page can lie below the window only on Wayland.".to_owned());
        };
        // SAFETY: GPUI's connection, which it keeps until the program ends.
        let backend = unsafe { Backend::from_foreign_display(display.display.as_ptr().cast()) };
        let connection = Connection::from_backend(backend);
        // SAFETY: the surface of GPUI's window, which is open: it is borrowed right now.
        let parent =
            unsafe { ObjectId::from_ptr(WlSurface::interface(), window.surface.as_ptr().cast()) };
        let parent = parent.and_then(|id| WlSurface::from_id(&connection, id));
        let parent = parent.map_err(|error| text(&error))?;
        let (globals, mut events) =
            registry_queue_init::<Told>(&connection).map_err(|error| text(&error))?;
        let queue = events.handle();
        let missing = |error: wayland_client::globals::BindError| error.to_string();
        let compositor: WlCompositor = globals.bind(&queue, 4..=6, ()).map_err(missing)?;
        let subcompositor: WlSubcompositor = globals.bind(&queue, 1..=1, ()).map_err(missing)?;
        let shm: WlShm = globals.bind(&queue, 1..=1, ()).map_err(missing)?;
        let viewporter: WpViewporter = globals.bind(&queue, 1..=1, ()).map_err(missing)?;
        let layer = |above: &WlSurface| {
            let surface = compositor.create_surface(&queue, ());
            let sub = subcompositor.get_subsurface(&surface, &parent, &queue, ());
            sub.place_below(above);
            sub.set_desync();
            // The mouse goes to the app's window, which passes it on.
            let nothing = compositor.create_region(&queue, ());
            surface.set_input_region(Some(&nothing));
            nothing.destroy();
            Layer {
                viewport: viewporter.get_viewport(&surface, &queue, ()),
                surface,
                sub,
            }
        };
        let page = layer(&parent);
        let ground = layer(&page.surface);
        let (acts, inbox) = mpsc::channel();
        let drawer = Drawer {
            surface: page.surface.clone(),
            shm: shm.clone(),
            queue: queue.clone(),
            connection: connection.clone(),
            buffers: Vec::new(),
        };
        std::thread::spawn(move || drawer.run(&inbox));
        let mut told = Told { sender };
        std::thread::spawn(move || while events.blocking_dispatch(&mut told).is_ok() {});
        let below = Self {
            connection,
            parent,
            ground,
            page,
            shm,
            queue,
            acts,
        };
        below.color(background);
        Ok(below)
    }

    pub fn drawer(&self) -> mpsc::Sender<Act> {
        self.acts.clone()
    }

    /// Takes effect with the next drawing of the window, so that both move together.
    pub fn place(&self, place: Place, scale: f64) {
        #[expect(clippy::cast_possible_truncation, reason = "a place on the screen")]
        let units = |pixels: i32| (f64::from(pixels) / scale).round() as i32;
        let (width, height) = (units(place.width).max(1), units(place.height).max(1));
        for layer in [&self.ground, &self.page] {
            layer.sub.set_position(units(place.x), units(place.y));
        }
        self.page.viewport.set_destination(width, height);
        self.ground.viewport.set_destination(width, height);
        self.ground.surface.commit();
        let _ = self.connection.flush();
    }

    /// Above the other pages, but still below the window. Takes effect as [`Self::place`] does.
    pub fn raise(&self) {
        self.page.sub.place_below(&self.parent);
        self.ground.sub.place_below(&self.page.surface);
        let _ = self.connection.flush();
    }

    pub fn color(&self, [red, green, blue]: [u8; 3]) {
        let Ok(mut memory) = Memory::new(4) else {
            return;
        };
        memory.bytes_mut().copy_from_slice(&[blue, green, red, 255]);
        let pool = self.shm.create_pool(memory.fd(), 4, &self.queue, ());
        let buffer = pool.create_buffer(0, 1, 1, 4, Format::Xrgb8888, &self.queue, None);
        pool.destroy();
        self.ground.surface.attach(Some(&buffer), 0, 0);
        self.ground.surface.damage_buffer(0, 0, 1, 1);
        self.ground.surface.commit();
        let _ = self.connection.flush();
    }
}

struct Drawer {
    surface: WlSurface,
    shm: WlShm,
    queue: QueueHandle<Told>,
    connection: Connection,
    buffers: Vec<WlBuffer>,
}

impl Drawer {
    fn run(mut self, inbox: &mpsc::Receiver<Act>) {
        for act in inbox {
            match act {
                Act::Memory(sizes, fd) => self.remember(sizes, &fd),
                Act::Picture(slot, damage) => self.draw(slot, &damage),
            }
            let _ = self.connection.flush();
        }
    }

    fn remember(&mut self, (width, height, stride, parts): (u32, u32, u32, u32), fd: &OwnedFd) {
        for buffer in self.buffers.drain(..) {
            buffer.destroy();
        }
        let sizes = || {
            let [width, height, stride, parts] = [width, height, stride, parts].map(i32::try_from);
            let (width, height, stride, parts) =
                (width.ok()?, height.ok()?, stride.ok()?, parts.ok()?);
            let part = stride.checked_mul(height)?;
            Some((width, height, stride, part, part.checked_mul(parts)?))
        };
        let Some((width, height, stride, part, length)) = sizes() else {
            return;
        };
        let pool = self.shm.create_pool(fd.as_fd(), length, &self.queue, ());
        self.buffers = (0..parts)
            .map(|slot| {
                let start = part * i32::try_from(slot).unwrap_or(0);
                pool.create_buffer(
                    start,
                    width,
                    height,
                    stride,
                    Format::Argb8888,
                    &self.queue,
                    Some(slot),
                )
            })
            .collect();
        pool.destroy();
    }

    fn draw(&self, slot: u32, damage: &[[u32; 4]]) {
        let Some(buffer) = self.buffers.get(slot as usize) else {
            return;
        };
        self.surface.attach(Some(buffer), 0, 0);
        for part in damage {
            let [x, y, width, height] = part.map(|n| i32::try_from(n).unwrap_or(0));
            self.surface.damage_buffer(x, y, width, height);
        }
        if damage.is_empty() {
            self.surface.damage_buffer(0, 0, i32::MAX, i32::MAX);
        }
        self.surface.frame(&self.queue, ());
        self.surface.commit();
    }
}

impl Dispatch<WlCallback, ()> for Told {
    fn event(
        told: &mut Self,
        _: &WlCallback,
        event: wl_callback::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_callback::Event::Done { callback_data } = event {
            let _ = told
                .sender
                .send_to_engine(&ToEngine::Drawn(callback_data), None);
        }
    }
}

/// A buffer is a part of the memory of the pictures, or the one colour of the ground.
impl Dispatch<WlBuffer, Option<u32>> for Told {
    fn event(
        told: &mut Self,
        buffer: &WlBuffer,
        event: wl_buffer::Event,
        slot: &Option<u32>,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_buffer::Event::Release = event {
            match slot {
                Some(slot) => {
                    let _ = told.sender.send_to_engine(&ToEngine::Free(*slot), None);
                }
                None => buffer.destroy(),
            }
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for Told {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as wayland_client::Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(Told: WlCompositor);
delegate_noop!(Told: WlSubcompositor);
delegate_noop!(Told: WlSubsurface);
delegate_noop!(Told: WlRegion);
delegate_noop!(Told: WlShmPool);
delegate_noop!(Told: WpViewporter);
delegate_noop!(Told: WpViewport);
delegate_noop!(Told: ignore WlShm);
delegate_noop!(Told: ignore WlSurface);
