use std::fs;
use std::io::Read;
use std::path::PathBuf;

use clap::ValueEnum;
use serde::{Deserialize, Serialize};

/// Tope duro del archivo de configuración: nada de leer un gist de 2 GB.
const MAX_CONFIG_BYTES: u64 = 64 * 1024;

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

    /// Acota los valores a rangos seguros. Se aplica siempre al leer de disco y al arrancar.
    pub fn sanitized(mut self) -> Self {
        self.interval_ms = self.interval_ms.clamp(1, 60_000);
        self.jitter_ms = self.jitter_ms.min(1_000);
        self.count = self.count.map(|c| c.min(1_000_000));
        self
    }

    /// Sube o baja el intervalo respetando un mínimo de 1 ms.
    pub fn nudge(&mut self, delta_ms: i64) {
        let next = self.interval_ms as i64 + delta_ms;
        self.interval_ms = next.clamp(1, 60_000) as u64;
    }
}

/// Resultado de leer el archivo de configuración. Distingue "no hay" de "está roto":
/// solo el segundo caso merece un aviso, y evita pisar la configuración del usuario en silencio.
pub enum Load {
    Found(Config),
    Missing,
    Invalid(String),
}

/// Ruta del archivo de configuración del usuario.
pub fn path() -> Option<PathBuf> {
    directories::ProjectDirs::from("net", "alpyr", "klic")
        .map(|dirs| dirs.config_dir().join("config.toml"))
}

/// Lee la configuración del usuario sin bloquearse ni salirse del directorio esperado.
pub fn load() -> Load {
    let Some(path) = path() else {
        return Load::Missing;
    };
    // Solo archivos regulares: abrir un FIFO bloquearía la TUI para siempre.
    if !fs::metadata(&path)
        .map(|meta| meta.is_file())
        .unwrap_or(false)
    {
        return Load::Missing;
    }
    let Ok(file) = fs::File::open(&path) else {
        return Load::Missing;
    };
    let mut raw = String::new();
    if file
        .take(MAX_CONFIG_BYTES)
        .read_to_string(&mut raw)
        .is_err()
    {
        return Load::Invalid("no se pudo leer como texto".to_string());
    }
    match parse(&raw) {
        Ok(config) => Load::Found(config),
        Err(err) => Load::Invalid(err),
    }
}

/// Interpreta y sanea el TOML. Separado de `load` para poder probarlo sin tocar disco.
fn parse(raw: &str) -> Result<Config, String> {
    toml::from_str(raw)
        .map(Config::sanitized)
        .map_err(|e| e.to_string())
}

/// Guarda la configuración de forma atómica. Devuelve la ruta escrita.
pub fn save(config: &Config) -> Result<PathBuf, String> {
    let path =
        path().ok_or_else(|| "no se pudo resolver el directorio de configuración".to_string())?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("no se pudo crear {}: {e}", parent.display()))?;
    }
    let body = toml::to_string_pretty(&config.clone().sanitized()).map_err(|e| e.to_string())?;

    // Temporal + rename: nunca queda un config a medias, y no sigue symlinks
    // (rename sustituye el enlace, no su destino).
    let tmp = path.with_extension("toml.tmp");
    fs::write(&tmp, body).map_err(|e| format!("no se pudo escribir {}: {e}", tmp.display()))?;
    fs::rename(&tmp, &path)
        .map_err(|e| format!("no se pudo reemplazar {}: {e}", path.display()))?;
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
    fn sanear_acota_los_extremos() {
        let cero = Config {
            interval_ms: 0,
            ..Config::default()
        }
        .sanitized();
        assert_eq!(cero.interval_ms, 1);
        assert!(cero.cps().is_finite());

        let enorme = Config {
            interval_ms: u64::MAX,
            jitter_ms: u64::MAX,
            count: Some(u64::MAX),
            ..Config::default()
        }
        .sanitized();
        assert_eq!(enorme.interval_ms, 60_000);
        assert_eq!(enorme.jitter_ms, 1_000);
        assert_eq!(enorme.count, Some(1_000_000));
    }

    #[test]
    fn un_toml_con_intervalo_cero_no_produce_infinito() {
        let c = parse("interval_ms = 0\ncount = 0\n").unwrap();
        assert_eq!(c.interval_ms, 1);
        assert!(c.cps().is_finite());
    }

    #[test]
    fn un_toml_roto_no_es_un_config_valido() {
        assert!(parse("interval_ms = ").is_err());
        assert!(parse("interval_ms = \"cien\"").is_err());
    }

    #[test]
    fn el_formato_en_disco_va_y_vuelve() {
        let original = Config {
            interval_ms: 250,
            jitter_ms: 20,
            button: MouseButton::Right,
            count: Some(10),
        };
        let text = toml::to_string_pretty(&original).unwrap();
        assert!(
            text.contains("button = \"right\""),
            "el botón debe serializarse en minúsculas"
        );
        let back: Config = toml::from_str(&text).unwrap();
        assert_eq!(back.interval_ms, 250);
        assert_eq!(back.jitter_ms, 20);
        assert_eq!(back.button, MouseButton::Right);
        assert_eq!(back.count, Some(10));
    }
}
