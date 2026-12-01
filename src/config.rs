use std::fs;
use std::path::PathBuf;

use clap::ValueEnum;
use serde::{Deserialize, Serialize};

/// Botón del ratón que se pulsa en cada clic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ValueEnum, Default)]
#[serde(rename_all = "lowercase")]
pub enum MouseButton {
    #[default]
    Left,
    Right,
    Middle,
}

impl MouseButton {
    pub fn label(self) -> &'static str {
        match self {
            Self::Left => "izquierdo",
            Self::Right => "derecho",
            Self::Middle => "central",
        }
    }
}

/// Ajustes persistentes de klic.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Milisegundos entre clics.
    pub interval_ms: u64,
    /// Variación aleatoria hacia arriba del intervalo, en milisegundos.
    pub jitter_ms: u64,
    /// Botón que se pulsa.
    pub button: MouseButton,
    /// Límite de clics. `None` significa sin límite.
    pub count: Option<u64>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            interval_ms: 100,
            jitter_ms: 0,
            button: MouseButton::Left,
            count: None,
        }
    }
}

impl Config {
    /// Clics por segundo teóricos.
    pub fn cps(&self) -> f64 {
        if self.interval_ms == 0 {
            f64::INFINITY
        } else {
            1000.0 / self.interval_ms as f64
        }
    }

    /// Sube o baja el intervalo respetando un mínimo de 1 ms.
    pub fn nudge(&mut self, delta_ms: i64) {
        let next = self.interval_ms as i64 + delta_ms;
        self.interval_ms = next.clamp(1, 60_000) as u64;
    }
}

/// Ruta del archivo de configuración del usuario.
pub fn path() -> Option<PathBuf> {
    directories::ProjectDirs::from("net", "alpyr", "klic")
        .map(|dirs| dirs.config_dir().join("config.toml"))
}

/// Carga la configuración. Un archivo ausente o ilegible no es un error: se usan los valores por defecto.
pub fn load() -> Config {
    let Some(path) = path() else {
        return Config::default();
    };
    fs::read_to_string(&path)
        .ok()
        .and_then(|raw| toml::from_str(&raw).ok())
        .unwrap_or_default()
}

/// Guarda la configuración. Devuelve la ruta escrita.
pub fn save(config: &Config) -> Result<PathBuf, String> {
    let path =
        path().ok_or_else(|| "no se pudo resolver el directorio de configuración".to_string())?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("no se pudo crear {}: {e}", parent.display()))?;
    }
    let body = toml::to_string_pretty(config).map_err(|e| e.to_string())?;
    fs::write(&path, body).map_err(|e| format!("no se pudo escribir {}: {e}", path.display()))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valores_por_defecto() {
        let c = Config::default();
        assert_eq!(c.interval_ms, 100);
        assert_eq!(c.jitter_ms, 0);
        assert_eq!(c.button, MouseButton::Left);
        assert_eq!(c.count, None);
    }

    #[test]
    fn nudge_no_baja_de_un_milisegundo() {
        let mut c = Config::default();
        c.nudge(-10_000);
        assert_eq!(c.interval_ms, 1);
        c.nudge(999);
        assert_eq!(c.interval_ms, 1_000);
    }

    #[test]
    fn cps_coherente() {
        let c = Config {
            interval_ms: 50,
            ..Config::default()
        };
        assert!((c.cps() - 20.0).abs() < 1e-9);
        let zero = Config {
            interval_ms: 0,
            ..Config::default()
        };
        assert!(zero.cps().is_infinite());
    }

    #[test]
    fn config_va_y_vuelve() {
        let original = Config {
            interval_ms: 250,
            jitter_ms: 20,
            button: MouseButton::Right,
            count: Some(10),
        };
        let text = toml::to_string_pretty(&original).unwrap();
        let back: Config = toml::from_str(&text).unwrap();
        assert_eq!(back.interval_ms, 250);
        assert_eq!(back.jitter_ms, 20);
        assert_eq!(back.button, MouseButton::Right);
        assert_eq!(back.count, Some(10));
    }
}
