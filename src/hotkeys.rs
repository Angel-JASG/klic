//! Atajo global registrado en caliente, sin tocar la configuración del usuario.
//!
//! Hyprland 0.5x usa un parser nuevo, así que `hyprctl keyword` ya no sirve: se
//! habla con `hyprctl eval` y su API Lua. Los binds se quitan al salir, de modo
//! que las teclas solo están secuestradas mientras klic está abierto.

use std::process::Command;

/// Arranca o para.
pub const TOGGLE: &str = "F6";
/// Freno de emergencia, siempre para.
pub const STOP: &str = "SHIFT+F6";

pub struct Hotkeys {
    keys: Vec<&'static str>,
}

impl Hotkeys {
    pub fn install() -> Result<Self, String> {
        if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_none() {
            return Err("el compositor no es Hyprland".to_string());
        }

        let exe = std::env::current_exe().map_err(|e| format!("sin ruta del binario: {e}"))?;
        let exe = format!("'{}'", exe.display());

        // Idempotente: limpia restos de una ejecución anterior antes de registrar.
        for key in [TOGGLE, STOP] {
            let _ = eval(&format!("hl.unbind(\"{key}\")"));
        }

        bind(TOGGLE, &format!("{exe} ctl toggle"))?;
        bind(STOP, &format!("{exe} ctl stop"))?;

        Ok(Self {
            keys: vec![TOGGLE, STOP],
        })
    }
}

impl Drop for Hotkeys {
    fn drop(&mut self) {
        for key in &self.keys {
            let _ = eval(&format!("hl.unbind(\"{key}\")"));
        }
    }
}

fn bind(key: &str, command: &str) -> Result<(), String> {
    eval(&format!(
        r#"hl.bind("{key}", hl.dsp.exec_cmd("{command}"))"#
    ))
}

fn eval(code: &str) -> Result<(), String> {
    let output = Command::new("hyprctl")
        .arg("eval")
        .arg(code)
        .output()
        .map_err(|e| format!("no se pudo ejecutar hyprctl: {e}"))?;

    if output.status.success() {
        Ok(())
    } else {
        let detalle = String::from_utf8_lossy(&output.stderr);
        Err(detalle.trim().to_string())
    }
}
