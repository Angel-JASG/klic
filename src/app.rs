use std::time::Instant;

use crate::clicker::Clicker;
use crate::config::{self, Config, MouseButton};

pub struct App {
    pub config: Config,
    pub clicker: Option<Clicker>,
    pub clicks: u64,
    pub measured_cps: f64,
    pub message: String,
    pub should_quit: bool,
    last_sample: Instant,
    last_count: u64,
}

impl App {
    pub fn new(config: Config) -> Self {
        Self {
            config,
            clicker: None,
            clicks: 0,
            measured_cps: 0.0,
            message: String::from("listo. espacio para empezar"),
            should_quit: false,
            last_sample: Instant::now(),
            last_count: 0,
        }
    }

    pub fn is_running(&self) -> bool {
        self.clicker.is_some()
    }

    pub fn toggle(&mut self) {
        if self.is_running() {
            self.stop();
        } else {
            self.start();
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
            self.clicks = clicker.clicks();
            clicker.stop();
            self.measured_cps = 0.0;
            self.message = format!("detenido tras {} clics", self.clicks);
            self.persist();
        }
    }

    /// Refresca contadores y detecta el final por límite o por error del backend.
    pub fn tick(&mut self) {
        let Some(clicker) = &self.clicker else {
            return;
        };
        self.clicks = clicker.clicks();
        let alive = clicker.is_running();
        if alive {
            let elapsed = self.last_sample.elapsed().as_secs_f64();
            if elapsed >= 0.5 {
                self.measured_cps = (self.clicks - self.last_count) as f64 / elapsed;
                self.last_sample = Instant::now();
                self.last_count = self.clicks;
            }
            return;
        }

        let total = self.clicks;
        self.clicker = None;
        self.measured_cps = 0.0;
        self.message = format!("terminado: {total} clics");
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
