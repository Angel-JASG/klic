use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use enigo::{Button as EnigoButton, Direction, Enigo, Mouse, Settings};

use crate::config::{Config, MouseButton};

/// Máximo tiempo que el hilo duerme sin revisar la señal de parada.
const SLEEP_STEP: Duration = Duration::from_millis(10);

fn to_enigo(button: MouseButton) -> EnigoButton {
    match button {
        MouseButton::Left => EnigoButton::Left,
        MouseButton::Right => EnigoButton::Right,
        MouseButton::Middle => EnigoButton::Middle,
    }
}

/// Quien pulsa el botón. Existe para poder probar el motor sin servidor gráfico.
pub trait Emitter: Send {
    fn click(&mut self, button: MouseButton) -> Result<(), String>;
}

/// Emisor real, basado en enigo (X11/XWayland en Linux, SendInput en Windows).
pub struct EnigoEmitter {
    enigo: Enigo,
}

impl EnigoEmitter {
    pub fn open() -> Result<Self, String> {
        Enigo::new(&Settings::default())
            .map(|enigo| Self { enigo })
            .map_err(|e| {
                format!(
                    "{e}\n  pista: en Wayland nativo enigo no inyecta eventos; \
                 funciona en X11 y en ventanas XWayland."
                )
            })
    }
}

impl Emitter for EnigoEmitter {
    fn click(&mut self, button: MouseButton) -> Result<(), String> {
        self.enigo
            .button(to_enigo(button), Direction::Click)
            .map_err(|e| e.to_string())
    }
}

/// Comprueba que el backend de entrada pueda abrirse en esta sesión.
pub fn probe() -> Result<(), String> {
    EnigoEmitter::open().map(|_| ())
}

/// Desfase pseudoaleatorio acotado a `[0, max_ms]`, sin dependencias extra.
fn jitter(max_ms: u64) -> u64 {
    if max_ms == 0 {
        return 0;
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as u64)
        .unwrap_or(0);
    now.wrapping_mul(2654435761) % (max_ms + 1)
}

/// Duerme en rebanadas cortas para que la parada no espere al intervalo completo.
fn sleep_unless_stopped(flag: &AtomicBool, total: Duration) {
    let deadline = Instant::now() + total;
    while flag.load(Ordering::SeqCst) {
        let now = Instant::now();
        if now >= deadline {
            return;
        }
        thread::sleep((deadline - now).min(SLEEP_STEP));
    }
}

/// Hilo que emite los clics. Se detiene al soltarlo o al llamar a `stop`.
pub struct Clicker {
    running: Arc<AtomicBool>,
    clicks: Arc<AtomicU64>,
    error: Arc<Mutex<Option<String>>>,
    handle: Option<JoinHandle<()>>,
}

impl Clicker {
    /// Arranca con el emisor real. Abre el backend antes de lanzar el hilo, así el
    /// error se ve de inmediato y no se pierde dentro del hilo.
    pub fn start(config: Config) -> Result<Self, String> {
        let emitter = EnigoEmitter::open()?;
        Self::start_with(config, || Ok(Box::new(emitter)))
    }

    /// Arranca con un emisor arbitrario. Es el punto de entrada para los tests.
    pub fn start_with<F>(config: Config, make: F) -> Result<Self, String>
    where
        F: FnOnce() -> Result<Box<dyn Emitter>, String> + Send + 'static,
    {
        let config = config.sanitized();
        let running = Arc::new(AtomicBool::new(true));
        let clicks = Arc::new(AtomicU64::new(0));
        let error = Arc::new(Mutex::new(None));

        let flag = Arc::clone(&running);
        let counter = Arc::clone(&clicks);
        let error_slot = Arc::clone(&error);
        let wait = Duration::from_millis(config.interval_ms);
        let jitter_ms = config.jitter_ms;
        let button = config.button;
        let limit = config.count;

        let handle = thread::spawn(move || {
            let mut emitter = match make() {
                Ok(emitter) => emitter,
                Err(err) => {
                    record(&error_slot, err);
                    flag.store(false, Ordering::SeqCst);
                    return;
                }
            };

            while flag.load(Ordering::SeqCst) {
                if let Some(limit) = limit {
                    if counter.load(Ordering::SeqCst) >= limit {
                        break;
                    }
                }

                if let Err(err) = emitter.click(button) {
                    record(&error_slot, err);
                    break;
                }
                counter.fetch_add(1, Ordering::SeqCst);

                let extra = Duration::from_millis(jitter(jitter_ms));
                sleep_unless_stopped(&flag, wait.saturating_add(extra));
            }

            flag.store(false, Ordering::SeqCst);
        });

        Ok(Self {
            running,
            clicks,
            error,
            handle: Some(handle),
        })
    }

    pub fn clicks(&self) -> u64 {
        self.clicks.load(Ordering::SeqCst)
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    /// Motivo por el que el hilo se detuvo solo, si lo hubo.
    pub fn error(&self) -> Option<String> {
        self.error.lock().ok().and_then(|slot| slot.clone())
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

fn record(slot: &Mutex<Option<String>>, err: String) {
    if let Ok(mut slot) = slot.lock() {
        *slot = Some(err);
    }
}

/// Hace clics en el hilo actual, bloqueando hasta terminar.
pub fn run_blocking(config: Config) -> Result<u64, String> {
    let config = config.sanitized();
    let mut emitter = EnigoEmitter::open()?;
    let never = AtomicBool::new(true);
    let mut done = 0u64;

    loop {
        if let Some(limit) = config.count {
            if done >= limit {
                break;
            }
        }

        emitter
            .click(config.button)
            .map_err(|e| format!("falló el clic {}: {e}", done + 1))?;
        done += 1;

        if config.count == Some(done) {
            break;
        }

        let extra = Duration::from_millis(jitter(config.jitter_ms));
        sleep_unless_stopped(
            &never,
            Duration::from_millis(config.interval_ms).saturating_add(extra),
        );
    }

    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    struct MockEmitter {
        fired: Arc<AtomicUsize>,
        fail_on: Option<usize>,
    }

    impl Emitter for MockEmitter {
        fn click(&mut self, _button: MouseButton) -> Result<(), String> {
            let n = self.fired.fetch_add(1, Ordering::SeqCst) + 1;
            if let Some(fail_on) = self.fail_on {
                if n > fail_on {
                    return Err("fallo simulado".to_string());
                }
            }
            Ok(())
        }
    }

    fn wait_until_stopped(clicker: &Clicker, budget: Duration) {
        let start = Instant::now();
        while clicker.is_running() {
            if start.elapsed() > budget {
                panic!("el clicker no se detuvo en {budget:?}");
            }
            thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn respeta_el_limite_de_clics() {
        let config = Config {
            interval_ms: 1,
            count: Some(5),
            ..Config::default()
        };
        let fired = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&fired);

        let clicker = Clicker::start_with(config, || {
            Ok(Box::new(MockEmitter {
                fired: counter,
                fail_on: None,
            }))
        })
        .unwrap();

        wait_until_stopped(&clicker, Duration::from_secs(5));
        assert_eq!(clicker.clicks(), 5);
        assert_eq!(fired.load(Ordering::SeqCst), 5);
        assert_eq!(clicker.error(), None);
    }

    #[test]
    fn stop_no_espera_al_intervalo_completo() {
        let config = Config {
            interval_ms: 60_000,
            count: None,
            ..Config::default()
        };
        let mut clicker = Clicker::start_with(config, || {
            Ok(Box::new(MockEmitter {
                fired: Arc::new(AtomicUsize::new(0)),
                fail_on: None,
            }))
        })
        .unwrap();

        let start = Instant::now();
        clicker.stop();
        assert!(
            start.elapsed() < Duration::from_millis(500),
            "stop tardó {:?} con un intervalo de 60 s",
            start.elapsed()
        );
    }

    #[test]
    fn el_error_del_emisor_se_expone() {
        let config = Config {
            interval_ms: 1,
            count: Some(10),
            ..Config::default()
        };
        let clicker = Clicker::start_with(config, || {
            Ok(Box::new(MockEmitter {
                fired: Arc::new(AtomicUsize::new(0)),
                fail_on: Some(3),
            }))
        })
        .unwrap();

        wait_until_stopped(&clicker, Duration::from_secs(5));
        assert_eq!(clicker.clicks(), 3);
        assert_eq!(clicker.error().as_deref(), Some("fallo simulado"));
    }

    #[test]
    fn un_emisor_que_no_abre_no_deja_el_hilo_vivo() {
        let config = Config {
            interval_ms: 1,
            ..Config::default()
        };
        let clicker = Clicker::start_with(config, || Err("sin backend".to_string())).unwrap();

        wait_until_stopped(&clicker, Duration::from_secs(2));
        assert_eq!(clicker.error().as_deref(), Some("sin backend"));
    }

    #[test]
    fn jitter_cabe_en_el_tope() {
        assert_eq!(jitter(0), 0);
        for _ in 0..300 {
            assert!(jitter(30) <= 30);
        }
    }
}
