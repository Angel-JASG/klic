mod app;
mod backends;
mod clicker;
mod config;
#[cfg(unix)]
mod control;
#[cfg(target_os = "linux")]
mod hotkeys;
mod ui;

use std::io::stdout;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use clap::{Parser, Subcommand, ValueEnum};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::crossterm::cursor::Show;
use ratatui::crossterm::event::{
    self, DisableFocusChange, DisableMouseCapture, EnableFocusChange, EnableMouseCapture, Event,
    KeyCode, KeyEventKind, KeyModifiers, MouseButton as MouseBtn, MouseEvent, MouseEventKind,
};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::layout::Rect;

use app::App;
use config::{Config, MouseButton};

#[derive(Parser, Debug)]
#[command(
    name = "klic",
    version,
    about = "Autoclicker de terminal: intervalo configurable, contador en vivo y atajo global."
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Abre la interfaz de terminal (comando por defecto).
    Tui,
    /// Hace clics sin interfaz.
    Click {
        /// Milisegundos entre clics.
        #[arg(short, long, default_value_t = 100)]
        interval: u64,
        /// Número total de clics. Sin este flag, no termina.
        #[arg(short, long)]
        count: Option<u64>,
        /// Botón que se pulsa.
        #[arg(short, long, value_enum, default_value_t = MouseButton::Left)]
        button: MouseButton,
        /// Variación aleatoria hacia arriba del intervalo, en milisegundos.
        #[arg(long, default_value_t = 0)]
        jitter: u64,
    },
    /// Comprueba si este equipo puede simular clics.
    Doctor,
    /// Controla la instancia que ya está corriendo. Pensado para un atajo del compositor.
    Ctl {
        #[arg(value_enum)]
        action: CtlAction,
    },
}

#[derive(ValueEnum, Clone, Copy, Debug)]
enum CtlAction {
    Toggle,
    Start,
    Stop,
    Status,
    Quit,
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    let result = match cli.command.unwrap_or(Command::Tui) {
        Command::Tui => {
            let (config, warning) = stored();
            run_tui(config, warning)
        }
        Command::Doctor => doctor(),
        Command::Ctl { action } => ctl(action),
        Command::Click {
            interval,
            count,
            button,
            jitter,
        } => {
            let cfg = Config {
                interval_ms: interval,
                jitter_ms: jitter,
                button,
                count,
            };
            clicker::run_blocking(cfg).map(|done| println!("{done} clics"))
        }
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("klic: {err}");
            ExitCode::FAILURE
        }
    }
}

/// Configuración guardada, con aviso si el archivo existe pero no se puede interpretar.
fn stored() -> (Config, Option<String>) {
    match config::load() {
        config::Load::Found(found) => (found, None),
        config::Load::Missing => (Config::default(), None),
        config::Load::Invalid(err) => (
            Config::default(),
            Some(format!(
                "config inválida ({err}); usando valores por defecto"
            )),
        ),
    }
}

fn doctor() -> Result<(), String> {
    println!("klic {}", env!("CARGO_PKG_VERSION"));
    let session = std::env::var("XDG_SESSION_TYPE").unwrap_or_else(|_| "desconocida".into());
    println!("sesión   : {session}");
    println!(
        "config   : {}",
        config::path()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "no disponible".into())
    );

    let backend = clicker::probe()?;
    println!("entrada  : {backend}");

    #[cfg(unix)]
    match control::socket_path() {
        Ok(path) => {
            let estado = if control::send(&path, control::Command::Status).is_ok() {
                "hay una instancia escuchando"
            } else {
                "libre"
            };
            println!("control  : {} ({estado})", path.display());
        }
        Err(err) => println!("control  : {err}"),
    }

    if session.eq_ignore_ascii_case("wayland") && backend.starts_with("enigo") {
        eprintln!();
        eprintln!("aviso: estás en Wayland y solo se encontró el backend X11. Los clics");
        eprintln!("       llegarán a ventanas XWayland, no a las nativas. Comprueba que");
        eprintln!("       el compositor exponga zwlr_virtual_pointer_manager_v1.");
    }

    Ok(())
}

#[cfg(unix)]
fn ctl(action: CtlAction) -> Result<(), String> {
    use control::Command as Ctl;
    let path = control::socket_path()?;
    let command = match action {
        CtlAction::Toggle => Ctl::Toggle,
        CtlAction::Start => Ctl::Start,
        CtlAction::Stop => Ctl::Stop,
        CtlAction::Status => Ctl::Status,
        CtlAction::Quit => Ctl::Quit,
    };
    println!("{}", control::send(&path, command)?);
    Ok(())
}

#[cfg(not(unix))]
fn ctl(_action: CtlAction) -> Result<(), String> {
    Err("el socket de control solo existe en Unix".to_string())
}

fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        disable_raw_mode().ok();
        execute!(
            stdout(),
            LeaveAlternateScreen,
            DisableMouseCapture,
            DisableFocusChange,
            Show
        )
        .ok();
        previous(info);
    }));
}

/// Restaura el terminal pase lo que pase: error, panic o salida normal.
struct TuiGuard;

impl TuiGuard {
    fn enter() -> Result<Self, String> {
        enable_raw_mode().map_err(|e| format!("no se pudo activar el modo crudo: {e}"))?;
        if let Err(err) = execute!(
            stdout(),
            EnterAlternateScreen,
            EnableMouseCapture,
            EnableFocusChange
        ) {
            disable_raw_mode().ok();
            return Err(format!("no se pudo abrir la pantalla alternativa: {err}"));
        }
        Ok(Self)
    }
}

impl Drop for TuiGuard {
    fn drop(&mut self) {
        disable_raw_mode().ok();
        execute!(
            stdout(),
            LeaveAlternateScreen,
            DisableMouseCapture,
            DisableFocusChange,
            Show
        )
        .ok();
    }
}

#[cfg(unix)]
fn start_control(app: &mut App) -> Option<control::Server> {
    use std::sync::Mutex;

    let path = match control::socket_path() {
        Ok(path) => path,
        Err(err) => {
            app.note(format!("sin atajos globales: {err}"));
            return None;
        }
    };

    let status = Arc::new(Mutex::new(control::Status::default()));
    match control::Server::spawn(path, Arc::clone(&status)) {
        Ok((server, rx)) => {
            app.attach_control(rx, status);
            Some(server)
        }
        Err(err) => {
            app.note(format!("sin atajos globales: {err}"));
            None
        }
    }
}

/// Registra F6 y Mayús+F6 en el compositor, sin tocar su configuración.
#[cfg(target_os = "linux")]
fn start_hotkeys(app: &mut App) -> Option<hotkeys::Hotkeys> {
    match hotkeys::Hotkeys::install() {
        Ok(guard) => {
            app.hotkeys = Some(guard.describe());
            Some(guard)
        }
        Err(err) => {
            app.note(format!(
                "sin atajo global ({err}); usa espacio o «klic ctl toggle»"
            ));
            None
        }
    }
}

/// Cierra el clic y el terminal si el proceso recibe SIGINT, SIGTERM o SIGHUP.
fn install_signal_flag() -> Arc<AtomicBool> {
    let flag = Arc::new(AtomicBool::new(false));
    #[cfg(unix)]
    for signal in [
        signal_hook::consts::SIGINT,
        signal_hook::consts::SIGTERM,
        signal_hook::consts::SIGHUP,
    ] {
        let _ = signal_hook::flag::register(signal, Arc::clone(&flag));
    }
    flag
}

fn run_tui(config: Config, warning: Option<String>) -> Result<(), String> {
    install_panic_hook();
    let _guard = TuiGuard::enter()?;
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout())).map_err(|e| e.to_string())?;
    let mut app = App::new(config, warning);

    #[cfg(unix)]
    let control = start_control(&mut app);

    // Sin canal de control no hay a quién avisar: enganchar F6 sería mentir en pantalla
    // y robarle la tecla al escritorio para nada.
    #[cfg(target_os = "linux")]
    let _hotkeys = match &control {
        Some(_) => start_hotkeys(&mut app),
        None => None,
    };

    let terminate = install_signal_flag();
    event_loop(&mut terminal, &mut app, &terminate)
}

fn event_loop(
    terminal: &mut Terminal<CrosstermBackend<std::io::Stdout>>,
    app: &mut App,
    terminate: &AtomicBool,
) -> Result<(), String> {
    loop {
        if terminate.load(Ordering::SeqCst) {
            app.stop();
            return Ok(());
        }

        app.tick();
        terminal
            .draw(|frame| ui::draw(frame, app))
            .map_err(|e| e.to_string())?;

        let size = terminal.size().map_err(|e| e.to_string())?;
        let area = Rect::new(0, 0, size.width, size.height);

        if event::poll(std::time::Duration::from_millis(100)).map_err(|e| e.to_string())? {
            match event::read().map_err(|e| e.to_string())? {
                Event::Key(key) if key.kind == KeyEventKind::Press => {
                    handle_key(app, key.code, key.modifiers);
                }
                Event::Mouse(mouse) => handle_mouse(app, area, mouse),
                Event::FocusLost if app.is_running() => {
                    app.stop();
                    app.note("parado al perder el foco del terminal".to_string());
                }
                _ => {}
            }
        }

        if app.should_quit {
            return Ok(());
        }
    }
}

fn handle_mouse(app: &mut App, area: Rect, mouse: MouseEvent) {
    match mouse.kind {
        MouseEventKind::ScrollUp => app.nudge(10),
        MouseEventKind::ScrollDown => app.nudge(-10),
        MouseEventKind::Down(MouseBtn::Left) => match ui::hit(area, mouse.column, mouse.row) {
            Some(ui::Action::Toggle) => app.toggle(),
            Some(ui::Action::IntervalUp) => app.nudge(10),
            Some(ui::Action::IntervalDown) => app.nudge(-10),
            Some(ui::Action::CycleButton) => app.cycle_button(),
            Some(ui::Action::CycleJitter) => app.cycle_jitter(),
            Some(ui::Action::CycleLimit) => app.cycle_limit(),
            None => {}
        },
        _ => {}
    }
}

fn handle_key(app: &mut App, code: KeyCode, modifiers: KeyModifiers) {
    if modifiers.contains(KeyModifiers::CONTROL) && code == KeyCode::Char('c') {
        app.should_quit = true;
        return;
    }

    match code {
        KeyCode::Char('q') => app.should_quit = true,
        KeyCode::Esc => {
            // Esc es el freno: si está corriendo, para; si no, sale.
            if app.is_running() {
                app.stop();
                app.note("parado con Esc".to_string());
            } else {
                app.should_quit = true;
            }
        }
        KeyCode::Char(' ') | KeyCode::Char('s') => app.toggle(),
        KeyCode::Up | KeyCode::Char('+') | KeyCode::Char('=') => app.nudge(10),
        KeyCode::Down | KeyCode::Char('-') => app.nudge(-10),
        KeyCode::Right => app.nudge(1),
        KeyCode::Left => app.nudge(-1),
        KeyCode::Char('b') => app.cycle_button(),
        KeyCode::Char('j') => app.cycle_jitter(),
        KeyCode::Char('l') => app.cycle_limit(),
        _ => {}
    }
}
