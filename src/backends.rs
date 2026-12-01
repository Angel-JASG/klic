use std::time::Instant;

use enigo::{Button as EnigoButton, Direction, Enigo, Mouse, Settings};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_pointer::ButtonState, wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols_wlr::virtual_pointer::v1::client::{
    zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1,
    zwlr_virtual_pointer_v1::{self, ZwlrVirtualPointerV1},
};

use crate::config::MouseButton;

/// Quien pulsa el botón. Existe para poder probar el motor sin servidor gráfico.
pub trait Emitter: Send {
    fn click(&mut self, button: MouseButton) -> Result<(), String>;
    /// Nombre del backend, para `klic doctor`.
    fn name(&self) -> &'static str;
}

/// Códigos de botón de Linux (`linux/input-event-codes.h`).
fn evdev_code(button: MouseButton) -> u32 {
    match button {
        MouseButton::Left => 0x110,
        MouseButton::Right => 0x111,
        MouseButton::Middle => 0x112,
    }
}

fn to_enigo(button: MouseButton) -> EnigoButton {
    match button {
        MouseButton::Left => EnigoButton::Left,
        MouseButton::Right => EnigoButton::Right,
        MouseButton::Middle => EnigoButton::Middle,
    }
}

/// Emisor para X11 y Windows.
pub struct EnigoEmitter {
    enigo: Enigo,
}

impl EnigoEmitter {
    pub fn open() -> Result<Self, String> {
        Enigo::new(&Settings::default())
            .map(|enigo| Self { enigo })
            .map_err(|e| e.to_string())
    }
}

impl Emitter for EnigoEmitter {
    fn click(&mut self, button: MouseButton) -> Result<(), String> {
        self.enigo
            .button(to_enigo(button), Direction::Click)
            .map_err(|e| e.to_string())
    }

    fn name(&self) -> &'static str {
        "enigo (X11 / Windows)"
    }
}

/// Emisor Wayland nativo mediante `zwlr_virtual_pointer_manager_v1`.
/// No necesita root ni `/dev/uinput`: habla con el compositor por el socket.
pub struct WaylandEmitter {
    connection: Connection,
    pointer: ZwlrVirtualPointerV1,
    started: Instant,
}

struct State;

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for State {
    fn event(
        _: &mut Self,
        _: &wl_seat::WlSeat,
        _: wl_seat::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwlrVirtualPointerManagerV1, ()> for State {
    fn event(
        _: &mut Self,
        _: &ZwlrVirtualPointerManagerV1,
        _: <ZwlrVirtualPointerManagerV1 as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwlrVirtualPointerV1, ()> for State {
    fn event(
        _: &mut Self,
        _: &ZwlrVirtualPointerV1,
        _: zwlr_virtual_pointer_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl WaylandEmitter {
    pub fn open() -> Result<Self, String> {
        let connection = Connection::connect_to_env()
            .map_err(|e| format!("no se pudo conectar al compositor: {e}"))?;
        let (globals, mut queue) = registry_queue_init::<State>(&connection)
            .map_err(|e| format!("no se pudo leer el registro: {e}"))?;
        let handle = queue.handle();

        let manager: ZwlrVirtualPointerManagerV1 = globals
            .bind(&handle, 1..=2, ())
            .map_err(|_| "el compositor no expone zwlr_virtual_pointer_manager_v1".to_string())?;
        let seat: wl_seat::WlSeat = globals
            .bind(&handle, 1..=9, ())
            .map_err(|_| "el compositor no expone wl_seat".to_string())?;

        let pointer = manager.create_virtual_pointer(Some(&seat), &handle, ());
        queue
            .roundtrip(&mut State)
            .map_err(|e| format!("el compositor rechazó el puntero virtual: {e}"))?;

        Ok(Self {
            connection,
            pointer,
            started: Instant::now(),
        })
    }

    fn now_ms(&self) -> u32 {
        self.started.elapsed().as_millis() as u32
    }
}

impl Emitter for WaylandEmitter {
    fn click(&mut self, button: MouseButton) -> Result<(), String> {
        let code = evdev_code(button);
        let time = self.now_ms();

        self.pointer.button(time, code, ButtonState::Pressed);
        self.pointer.frame();
        self.connection.flush().map_err(|e| e.to_string())?;

        self.pointer.button(time, code, ButtonState::Released);
        self.pointer.frame();
        self.connection.flush().map_err(|e| e.to_string())
    }

    fn name(&self) -> &'static str {
        "wayland (zwlr_virtual_pointer)"
    }
}

/// Elige el mejor backend disponible: Wayland nativo si existe, si no enigo.
pub fn open_default() -> Result<Box<dyn Emitter>, String> {
    let mut problemas = Vec::new();

    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        match WaylandEmitter::open() {
            Ok(emitter) => return Ok(Box::new(emitter)),
            Err(err) => problemas.push(format!("wayland: {err}")),
        }
    }

    match EnigoEmitter::open() {
        Ok(emitter) => Ok(Box::new(emitter)),
        Err(err) => {
            problemas.push(format!("enigo: {err}"));
            Err(problemas.join("\n  "))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn los_botones_tienen_codigo_evdev() {
        assert_eq!(evdev_code(MouseButton::Left), 0x110);
        assert_eq!(evdev_code(MouseButton::Right), 0x111);
        assert_eq!(evdev_code(MouseButton::Middle), 0x112);
    }
}
