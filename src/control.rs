//! Canal de control: permite parar o arrancar una instancia en marcha sin mirar la TUI.
//!
//! El servidor escucha en `$XDG_RUNTIME_DIR/klic.sock` con permisos 0600, así que solo
//! el propio usuario puede hablarle. El cliente es `klic ctl <acción>`, que es lo que
//! se engancha a un atajo del gestor de ventanas.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::Duration;

pub const SOCKET_NAME: &str = "klic.sock";
const POLL: Duration = Duration::from_millis(10);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Toggle,
    Start,
    Stop,
    Status,
    Quit,
}

impl Command {
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "toggle" | "t" => Ok(Self::Toggle),
            "start" | "on" => Ok(Self::Start),
            "stop" | "off" => Ok(Self::Stop),
            "status" => Ok(Self::Status),
            "quit" => Ok(Self::Quit),
            other => Err(format!("comando desconocido: {other}")),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Toggle => "toggle",
            Self::Start => "start",
            Self::Stop => "stop",
            Self::Status => "status",
            Self::Quit => "quit",
        }
    }
}

/// Foto del estado que el servidor devuelve a `klic ctl status`.
#[derive(Debug, Clone, Default)]
pub struct Status {
    pub running: bool,
    pub clicks: u64,
    pub interval_ms: u64,
    pub limit: Option<u64>,
}

impl Status {
    pub fn describe(&self) -> String {
        let estado = if self.running {
            "en marcha"
        } else {
            "detenido"
        };
        let limite = match self.limit {
            Some(n) => n.to_string(),
            None => "sin límite".to_string(),
        };
        format!(
            "{estado} | {} clics | {} ms | límite {limite}",
            self.clicks, self.interval_ms
        )
    }
}

/// Ruta del socket. Sin `XDG_RUNTIME_DIR` no hay control: preferimos no inventar
/// un directorio compartido antes que abrir un socket en /tmp.
pub fn socket_path() -> Result<PathBuf, String> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .ok_or_else(|| "sin XDG_RUNTIME_DIR; sin atajos globales".to_string())?;
    Ok(PathBuf::from(dir).join(SOCKET_NAME))
}

pub struct Server {
    path: PathBuf,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl Server {
    pub fn spawn(
        path: PathBuf,
        status: Arc<Mutex<Status>>,
    ) -> Result<(Self, mpsc::Receiver<Command>), String> {
        if path.exists() {
            // Si nadie responde, es el socket huérfano de una sesión anterior.
            match send(&path, Command::Status) {
                Ok(_) => return Err("ya hay otro klic escuchando".to_string()),
                Err(_) => {
                    let _ = fs::remove_file(&path);
                }
            }
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }

        let listener = UnixListener::bind(&path)
            .map_err(|e| format!("no se pudo abrir {}: {e}", path.display()))?;
        // bind y chmod no son atómicos; la ventana la cubre que XDG_RUNTIME_DIR
        // es 0700, pero no la damos por supuesta.
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;

        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);

        let handle = thread::spawn(move || {
            while !flag.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let _ = attend(stream, &tx, &status);
                    }
                    Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(POLL);
                    }
                    Err(_) => break,
                }
            }
        });

        Ok((
            Self {
                path,
                stop,
                handle: Some(handle),
            },
            rx,
        ))
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
        let _ = fs::remove_file(&self.path);
    }
}

fn attend(
    stream: UnixStream,
    tx: &mpsc::Sender<Command>,
    status: &Arc<Mutex<Status>>,
) -> std::io::Result<()> {
    // Un cliente que conecta y no escribe no puede colgar el bucle de aceptación
    // (ni el Drop del servidor, que espera a este hilo).
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    let mut writer = stream.try_clone()?;
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line)?;

    let reply = match Command::parse(&line) {
        Ok(Command::Status) => status
            .lock()
            .map(|snapshot| snapshot.describe())
            .unwrap_or_else(|_| "sin estado".to_string()),
        Ok(command) => {
            if tx.send(command).is_ok() {
                "ok".to_string()
            } else {
                "sin bucle de eventos".to_string()
            }
        }
        Err(err) => err,
    };

    writeln!(writer, "{reply}")?;
    writer.flush()
}

/// Habla con la instancia en marcha. Es lo que ejecuta un atajo del compositor.
pub fn send(path: &Path, command: Command) -> Result<String, String> {
    let mut stream = UnixStream::connect(path)
        .map_err(|e| format!("no hay ningún klic escuchando en {}: {e}", path.display()))?;
    writeln!(stream, "{}", command.name()).map_err(|e| e.to_string())?;
    stream.flush().map_err(|e| e.to_string())?;

    let mut reply = String::new();
    BufReader::new(stream)
        .read_line(&mut reply)
        .map_err(|e| e.to_string())?;
    Ok(reply.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_socket(nombre: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("klic-test-{}-{nombre}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir.join(SOCKET_NAME)
    }

    #[test]
    fn los_comandos_se_interpretan() {
        assert_eq!(Command::parse("toggle").unwrap(), Command::Toggle);
        assert_eq!(Command::parse(" T \n").unwrap(), Command::Toggle);
        assert_eq!(Command::parse("off").unwrap(), Command::Stop);
        assert!(Command::parse("bailar").is_err());
    }

    #[test]
    fn el_servidor_recibe_y_responde() {
        let path = temp_socket("roundtrip");
        let status = Arc::new(Mutex::new(Status {
            running: true,
            clicks: 42,
            interval_ms: 50,
            limit: None,
        }));
        let (server, rx) = Server::spawn(path.clone(), Arc::clone(&status)).unwrap();

        assert_eq!(send(&path, Command::Toggle).unwrap(), "ok");
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).unwrap(),
            Command::Toggle
        );

        let descripcion = send(&path, Command::Status).unwrap();
        assert!(descripcion.contains("en marcha"), "{descripcion}");
        assert!(descripcion.contains("42 clics"), "{descripcion}");

        drop(server);
        assert!(!path.exists(), "el socket debe limpiarse al cerrar");
    }

    #[test]
    fn un_segundo_servidor_se_niega() {
        let path = temp_socket("duplicado");
        let status = Arc::new(Mutex::new(Status::default()));
        let (_server, _rx) = Server::spawn(path.clone(), Arc::clone(&status)).unwrap();

        assert!(Server::spawn(path.clone(), status).is_err());
    }

    #[test]
    fn el_socket_es_privado_del_usuario() {
        let path = temp_socket("permisos");
        let status = Arc::new(Mutex::new(Status::default()));
        let (_server, _rx) = Server::spawn(path.clone(), status).unwrap();

        let modo = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(modo, 0o600, "permisos del socket: {modo:o}");
    }
}
