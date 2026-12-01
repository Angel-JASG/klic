//! Atajo global registrado en caliente, sin tocar la configuración del usuario.
//!
//! Hyprland 0.5x usa un parser nuevo, así que `hyprctl keyword` ya no sirve: se
//! habla con `hyprctl eval` y su API Lua. Antes de enganchar nada se consulta qué
//! teclas ya están ocupadas, para no robarle un atajo a nadie. Los binds se quitan
//! al salir, así que duran lo que dure el proceso.

use std::collections::HashSet;
use std::process::Command;

/// Candidatas en orden de preferencia: (nombre en Hyprland, modmask).
/// modmask: SHIFT=1, ALT=8, SUPER=64.
const CANDIDATES: [(&str, u64); 4] = [("F6", 0), ("SHIFT+F6", 1), ("SUPER+F6", 64), ("ALT+F6", 8)];

pub struct Hotkeys {
    toggle: String,
    stop: String,
    bound: Vec<String>,
}

impl Hotkeys {
    pub fn install() -> Result<Self, String> {
        if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_none() {
            return Err("el compositor no es Hyprland".to_string());
        }

        let exe = std::env::current_exe().map_err(|e| format!("sin ruta del binario: {e}"))?;
        let exe = shell_path(&exe.display().to_string())?;

        let ocupadas = occupied()?;
        if ocupadas.is_empty() {
            return Err("no se pudo leer la lista de atajos de Hyprland".to_string());
        }

        let mut libres = CANDIDATES
            .iter()
            .filter(|(key, mask)| !ocupadas.contains(&(key.to_string(), *mask)));

        let (toggle, _) = *libres
            .next()
            .ok_or_else(|| "no queda ninguna tecla libre de las candidatas".to_string())?;
        let (stop, _) = *libres
            .next()
            .ok_or_else(|| "no queda una segunda tecla libre para el freno".to_string())?;

        let mut bound = Vec::new();
        bind(toggle, &format!("{exe} ctl toggle"))?;
        bound.push(toggle.to_string());

        // Si el segundo falla, no dejamos el primero huérfano.
        if let Err(err) = bind(stop, &format!("{exe} ctl stop")) {
            for key in &bound {
                let _ = unbind(key);
            }
            return Err(err);
        }
        bound.push(stop.to_string());

        Ok(Self {
            toggle: toggle.to_string(),
            stop: stop.to_string(),
            bound,
        })
    }

    /// Texto para la interfaz: "F6 arranca o para · Mayús+F6 siempre para".
    pub fn describe(&self) -> String {
        format!(
            "{} arranca o para · {} siempre para",
            human(&self.toggle),
            human(&self.stop)
        )
    }
}

impl Drop for Hotkeys {
    fn drop(&mut self) {
        for key in &self.bound {
            let _ = unbind(key);
        }
    }
}

/// Nombres legibles para la TUI.
fn human(key: &str) -> String {
    key.replace("SHIFT+", "Mayús+")
        .replace("SUPER+", "Super+")
        .replace("ALT+", "Alt+")
}

/// Teclas ya enganchadas en el compositor, como pares (tecla, modmask).
fn occupied() -> Result<HashSet<(String, u64)>, String> {
    let output = Command::new("hyprctl")
        .args(["binds", "-j"])
        .output()
        .map_err(|e| format!("no se pudo ejecutar hyprctl: {e}"))?;
    if !output.status.success() {
        return Err("hyprctl binds falló".to_string());
    }

    let texto = String::from_utf8_lossy(&output.stdout);
    let binds: Vec<serde_json::Value> =
        serde_json::from_str(&texto).map_err(|e| format!("JSON inesperado de Hyprland: {e}"))?;

    let mut ocupadas = HashSet::new();
    for bind in binds {
        let key = bind.get("key").and_then(|v| v.as_str()).unwrap_or_default();
        let mask = bind.get("modmask").and_then(|v| v.as_u64()).unwrap_or(0);
        // Los binds con ratón no compiten con las teclas.
        if bind.get("mouse").and_then(|v| v.as_bool()).unwrap_or(false) {
            continue;
        }
        if !key.is_empty() {
            ocupadas.insert((key.to_string(), mask));
        }
    }
    Ok(ocupadas)
}

/// La ruta va dentro de una cadena Lua y de un comando de shell: si trae comillas
/// o barras invertidas, no la tocamos.
fn shell_path(ruta: &str) -> Result<String, String> {
    if ruta.contains(['\'', '"', '\\', '\n', '\r']) {
        return Err(format!("ruta con caracteres no soportados: {ruta}"));
    }
    Ok(format!("'{ruta}'"))
}

fn bind(key: &str, command: &str) -> Result<(), String> {
    eval(&format!(
        r#"hl.bind("{key}", hl.dsp.exec_cmd("{command}"))"#
    ))
}

fn unbind(key: &str) -> Result<(), String> {
    eval(&format!("hl.unbind(\"{key}\")"))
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
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn los_nombres_se_traducen_para_la_ui() {
        assert_eq!(human("F6"), "F6");
        assert_eq!(human("SHIFT+F6"), "Mayús+F6");
        assert_eq!(human("SUPER+F6"), "Super+F6");
    }

    #[test]
    fn una_ruta_rara_se_rechaza() {
        assert!(shell_path("/home/a/klic").is_ok());
        assert!(shell_path("/home/a/qu\"ote/klic").is_err());
        assert!(shell_path("/home/a/it's/klic").is_err());
    }
}
