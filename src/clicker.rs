use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use enigo::{Button as EnigoButton, Direction, Enigo, Mouse, Settings};

use crate::config::{Config, MouseButton};

fn to_enigo(button: MouseButton) -> EnigoButton {
    match button {
        MouseButton::Left => EnigoButton::Left,
        MouseButton::Right => EnigoButton::Right,
        MouseButton::Middle => EnigoButton::Middle,
    }
}

/// Comprueba que el backend de entrada pueda abrirse en esta sesión.
pub fn probe() -> Result<(), String> {
    Enigo::new(&Settings::default()).map(|_| ()).map_err(|e| {
        format!(
            "{e}\n  pista: en Wayland nativo enigo no inyecta eventos; \
                 funciona en X11 y en ventanas XWayland."
        )
    })
}

/// Desfase pseudoaleatorio sin dependencias extra, para el jitter.
fn jitter(seed_ms: u64) -> u64 {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as u64)
        .unwrap_or(0);
    if seed_ms == 0 {
        0
    } else {
        (now.wrapping_mul(2654435761)) % seed_ms
    }
}

/// Hilo que emite los clics. Se detiene al soltarlo o llamar a `stop`.
pub struct Clicker {
    running: Arc<AtomicBool>,
    clicks: Arc<AtomicU64>,
    handle: Option<JoinHandle<()>>,
}

impl Clicker {
    pub fn start(config: Config) -> Result<Self, String> {
        probe()?;

        let running = Arc::new(AtomicBool::new(true));
        let clicks = Arc::new(AtomicU64::new(0));
        let (flag, counter) = (Arc::clone(&running), Arc::clone(&clicks));

        let handle = thread::spawn(move || {
            let mut enigo = match Enigo::new(&Settings::default()) {
                Ok(enigo) => enigo,
                Err(_) => {
                    flag.store(false, Ordering::SeqCst);
                    return;
                }
            };

            let button = to_enigo(config.button);
            while flag.load(Ordering::SeqCst) {
                if let Some(limit) = config.count {
                    if counter.load(Ordering::SeqCst) >= limit {
                        flag.store(false, Ordering::SeqCst);
                        break;
                    }
                }

                if enigo.button(button, Direction::Click).is_err() {
                    flag.store(false, Ordering::SeqCst);
                    break;
                }
                counter.fetch_add(1, Ordering::SeqCst);

                let wait = config.interval_ms + jitter(config.jitter_ms);
                thread::sleep(Duration::from_millis(wait));
            }
        });

        Ok(Self {
            running,
            clicks,
            handle: Some(handle),
        })
    }

    pub fn clicks(&self) -> u64 {
        self.clicks.load(Ordering::SeqCst)
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    pub fn stop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for Clicker {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Hace clics en el hilo actual, bloqueando hasta terminar.
pub fn run_blocking(config: Config) -> Result<u64, String> {
    probe()?;
    let mut enigo = Enigo::new(&Settings::default()).map_err(|e| e.to_string())?;
    let button = to_enigo(config.button);
    let mut done = 0u64;

    loop {
        if let Some(limit) = config.count {
            if done >= limit {
                break;
            }
        }

        enigo
            .button(button, Direction::Click)
            .map_err(|e| format!("falló el clic {}: {e}", done + 1))?;
        done += 1;

        if config.count == Some(done) {
            break;
        }
        thread::sleep(Duration::from_millis(
            config.interval_ms + jitter(config.jitter_ms),
        ));
    }

    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jitter_respeta_el_tope() {
        assert_eq!(jitter(0), 0);
        for _ in 0..200 {
            assert!(jitter(30) < 30);
        }
    }

    #[test]
    fn mapeo_de_botones() {
        assert_eq!(to_enigo(MouseButton::Left), EnigoButton::Left);
        assert_eq!(to_enigo(MouseButton::Right), EnigoButton::Right);
        assert_eq!(to_enigo(MouseButton::Middle), EnigoButton::Middle);
    }
}
