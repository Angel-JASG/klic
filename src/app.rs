use std::time::Instant;

use crate::clicker::Clicker;
use crate::config::{self, Config, MouseButton};

#[cfg(unix)]
pub struct ControlChannel {
    pub rx: std::sync::mpsc::Receiver<crate::control::Command>,
    pub status: std::sync::Arc<std::sync::Mutex<crate::control::Status>>,
}

pub struct App {
    pub config: Config,
    pub clicker: Option<Clicker>,
    pub clicks: u64,
    pub measured_cps: f64,
    pub message: String,
    pub should_quit: bool,
    /// Atajos globales registrados, ya formateados para la interfaz.
    pub hotkeys: Option<String>,
    last_sample: Instant,
    last_count: u64,
    #[cfg(unix)]
    control: Option<ControlChannel>,
}

impl App {
    pub fn new(config: Config, warning: Option<String>) -> Self {
        Self {
            config: config.sanitized(),
            clicker: None,
            clicks: 0,
            measured_cps: 0.0,
            message: warning.unwrap_or_else(|| "listo. espacio para empezar".to_string()),
            should_quit: false,
            hotkeys: None,
            last_sample: Instant::now(),
            last_count: 0,
            #[cfg(unix)]
            control: None,
        }
    }

    pub fn note(&mut self, text: String) {
        self.message = text;
    }

    /// Conecta el canal de control: `klic ctl toggle` desde un atajo del compositor.
    #[cfg(unix)]
    pub fn attach_control(
        &mut self,
        rx: std::sync::mpsc::Receiver<crate::control::Command>,
        status: std::sync::Arc<std::sync::Mutex<crate::control::Status>>,
    ) {
        self.control = Some(ControlChannel { rx, status });
    }

    /// Ejecuta una orden llegada por el socket.
    #[cfg(unix)]
    pub fn apply(&mut self, command: crate::control::Command) {
        use crate::control::Command;
        match command {
            Command::Toggle => self.toggle(),
            Command::Start => {
                if !self.is_running() {
                    self.start();
                }
            }
            Command::Stop => {
                if self.is_running() {
                    self.stop();
                }
            }
            Command::Status => {
                let estado = if self.is_running() {
                    "en marcha"
                } else {
                    "detenido"
                };
                self.message = format!("{estado} · {} clics", self.clicks);
            }
            Command::Quit => self.should_quit = true,
        }
    }

    #[cfg(unix)]
    fn poll_control(&mut self) {
        let mut pendientes = Vec::new();
        if let Some(channel) = &self.control {
            while let Ok(command) = channel.rx.try_recv() {
                pendientes.push(command);
            }
        }
        for command in pendientes {
            self.apply(command);
        }
    }

    #[cfg(unix)]
    fn publish_status(&self) {
        let Some(channel) = &self.control else {
            return;
        };
        if let Ok(mut status) = channel.status.lock() {
            status.running = self.is_running();
            status.clicks = self.clicks;
            status.interval_ms = self.config.interval_ms;
            status.limit = self.config.count;
        }
    }

    pub fn is_running(&self) -> bool {
        self.clicker.is_some()
    }

    pub fn toggle(&mut self) {
        if self.is_running() {
            self.stop()
        } else {
            self.start()
        }
    }

    fn start(&mut self) {
        match Clicker::start(self.config.clone()) {
            Ok(clicker) => {
                self.clicker = Some(clicker);
                self.clicks = 0;
                self.last_count = 0;
                self.measured_cps = 0.0;
                self.last_sample = Instant::now();
                self.message = format!(
                    "haciendo clic cada {} ms ({:.1} cps) con el botón {}",
                    self.config.interval_ms,
                    self.config.cps(),
                    self.config.button.label()
                );
            }
            Err(err) => {
                self.message = format!("no se pudo iniciar: {err}");
            }
        }
    }

    pub fn stop(&mut self) {
        if let Some(mut clicker) = self.clicker.take() {
            // Primero se para el hilo y después se lee el contador: al revés se pierde
            // el clic que estaba en vuelo.
            clicker.stop();
            self.clicks = clicker.clicks();
            self.measured_cps = 0.0;
            self.message = format!("detenido tras {} clics", self.clicks);
            self.persist();
        }
    }

    /// Refresca contadores y detecta el final por límite, por parada o por error.
    pub fn tick(&mut self) {
        #[cfg(unix)]
        self.poll_control();

        self.refresh();

        #[cfg(unix)]
        self.publish_status();
    }

    fn refresh(&mut self) {
        let Some(clicker) = &self.clicker else {
            return;
        };
        self.clicks = clicker.clicks();
        if clicker.is_running() {
            let elapsed = self.last_sample.elapsed().as_secs_f64();
            if elapsed >= 0.5 {
                self.measured_cps = (self.clicks - self.last_count) as f64 / elapsed;
                self.last_sample = Instant::now();
                self.last_count = self.clicks;
            }
            return;
        }

        let error = clicker.error();
        let total = self.clicks;
        self.clicker = None;
        self.measured_cps = 0.0;
        self.message = match error {
            Some(err) => format!("detenido por error: {err}"),
            None => format!("terminado: {total} clics"),
        };
        self.persist();
    }

    pub fn nudge(&mut self, delta_ms: i64) {
        self.config.nudge(delta_ms);
        self.message = format!(
            "intervalo {} ms ({:.1} cps)",
            self.config.interval_ms,
            self.config.cps()
        );
    }

    pub fn cycle_button(&mut self) {
        self.config.button = match self.config.button {
            MouseButton::Left => MouseButton::Right,
            MouseButton::Right => MouseButton::Middle,
            MouseButton::Middle => MouseButton::Left,
        };
        self.message = format!("botón {}", self.config.button.label());
    }

    pub fn cycle_jitter(&mut self) {
        self.config.jitter_ms = match self.config.jitter_ms {
            0 => 20,
            20 => 50,
            50 => 120,
            _ => 0,
        };
        self.message = if self.config.jitter_ms == 0 {
            "jitter desactivado".to_string()
        } else {
            format!("jitter hasta +{} ms", self.config.jitter_ms)
        };
    }

    pub fn cycle_limit(&mut self) {
        self.config.count = match self.config.count {
            None => Some(100),
            Some(100) => Some(1_000),
            Some(1_000) => Some(10_000),
            _ => None,
        };
        self.message = match self.config.count {
            None => "sin límite de clics".to_string(),
            Some(n) => format!("límite de {n} clics"),
        };
    }

    pub fn persist(&mut self) {
        if let Err(err) = config::save(&self.config) {
            self.message = err;
        }
    }

    pub fn current_cps(&self) -> f64 {
        if self.is_running() {
            self.measured_cps
        } else {
            0.0
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arranca_mostrando_el_aviso_de_config_rota() {
        let app = App::new(Config::default(), Some("config inválida".to_string()));
        assert_eq!(app.message, "config inválida");
        assert!(!app.is_running());
    }

    #[test]
    fn el_intervalo_no_baja_de_un_milisegundo_desde_la_ui() {
        let mut app = App::new(Config::default(), None);
        for _ in 0..500 {
            app.nudge(-10);
        }
        assert_eq!(app.config.interval_ms, 1);
    }

    #[test]
    fn el_boton_rota_por_los_tres_y_vuelve() {
        let mut app = App::new(Config::default(), None);
        app.cycle_button();
        assert_eq!(app.config.button, MouseButton::Right);
        app.cycle_button();
        assert_eq!(app.config.button, MouseButton::Middle);
        app.cycle_button();
        assert_eq!(app.config.button, MouseButton::Left);
    }

    #[test]
    fn el_limite_rota_y_termina_en_sin_limite() {
        let mut app = App::new(Config::default(), None);
        app.cycle_limit();
        assert_eq!(app.config.count, Some(100));
        app.cycle_limit();
        assert_eq!(app.config.count, Some(1_000));
        app.cycle_limit();
        assert_eq!(app.config.count, Some(10_000));
        app.cycle_limit();
        assert_eq!(app.config.count, None);
    }

    #[cfg(unix)]
    #[test]
    fn una_orden_del_socket_cierra_la_aplicacion() {
        use crate::control::{Command, Status};
        use std::sync::{Arc, Mutex, mpsc};

        let (tx, rx) = mpsc::channel();
        let mut app = App::new(Config::default(), None);
        app.attach_control(rx, Arc::new(Mutex::new(Status::default())));

        tx.send(Command::Quit).unwrap();
        app.tick();
        assert!(app.should_quit);
    }

    #[cfg(unix)]
    #[test]
    fn el_estado_publicado_refleja_la_configuracion() {
        use crate::control::Status;
        use std::sync::{Arc, Mutex, mpsc};

        let (_tx, rx) = mpsc::channel();
        let status = Arc::new(Mutex::new(Status::default()));
        let config = Config {
            interval_ms: 250,
            count: Some(7),
            ..Config::default()
        };

        let mut app = App::new(config, None);
        app.attach_control(rx, Arc::clone(&status));
        app.tick();

        let foto = status.lock().unwrap().clone();
        assert_eq!(foto.interval_ms, 250);
        assert_eq!(foto.limit, Some(7));
        assert!(!foto.running);
        assert_eq!(foto.clicks, 0);
    }
}
