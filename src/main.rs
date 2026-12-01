mod app;
mod clicker;
mod config;
mod ui;

use std::io::stdout;
use std::process::ExitCode;
use std::time::Duration;

use clap::{Parser, Subcommand};

use app::App;
use config::{Config, MouseButton};

#[derive(Parser, Debug)]
#[command(
    name = "klic",
    version,
    about = "Autoclicker de terminal: intervalo configurable, perfiles y contador en vivo."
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
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    let result = match cli.command.unwrap_or(Command::Tui) {
        Command::Tui => run_tui(config::load()),
        Command::Doctor => doctor(),
        Command::Click {
            interval,
            count,
            button,
            jitter,
        } => {
            let cfg = Config {
                interval_ms: interval.max(1),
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

fn doctor() -> Result<(), String> {
    println!("klic {}", env!("CARGO_PKG_VERSION"));
    println!(
        "sesión   : {}",
        std::env::var("XDG_SESSION_TYPE").unwrap_or_else(|_| "desconocida".into())
    );
    println!(
        "config   : {}",
        config::path()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "no disponible".into())
    );
    clicker::probe()?;
    println!("entrada  : ok, el backend pudo abrirse");
    Ok(())
}

fn run_tui(config: Config) -> Result<(), String> {
    use ratatui::Terminal;
    use ratatui::backend::CrosstermBackend;
    use ratatui::crossterm::cursor::Show;
    use ratatui::crossterm::execute;
    use ratatui::crossterm::terminal::{
        EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
    };

    enable_raw_mode().map_err(|e| e.to_string())?;
    execute!(stdout(), EnterAlternateScreen).map_err(|e| e.to_string())?;
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout())).map_err(|e| e.to_string())?;

    let mut app = App::new(config);
    let result = event_loop(&mut terminal, &mut app);

    disable_raw_mode().ok();
    execute!(terminal.backend_mut(), LeaveAlternateScreen, Show).ok();
    terminal.show_cursor().ok();
    result
}

fn event_loop(
    terminal: &mut ratatui::Terminal<ratatui::backend::CrosstermBackend<std::io::Stdout>>,
    app: &mut App,
) -> Result<(), String> {
    use ratatui::crossterm::event::{self, Event, KeyEventKind};

    loop {
        app.tick();
        terminal
            .draw(|frame| ui::draw(frame, app))
            .map_err(|e| e.to_string())?;

        if event::poll(Duration::from_millis(100)).map_err(|e| e.to_string())?
            && let Event::Key(key) = event::read().map_err(|e| e.to_string())?
            && key.kind == KeyEventKind::Press
        {
            handle_key(app, key.code, key.modifiers);
        }

        if app.should_quit {
            return Ok(());
        }
    }
}

fn handle_key(
    app: &mut App,
    code: ratatui::crossterm::event::KeyCode,
    modifiers: ratatui::crossterm::event::KeyModifiers,
) {
    use ratatui::crossterm::event::{KeyCode, KeyModifiers};

    if modifiers.contains(KeyModifiers::CONTROL) && code == KeyCode::Char('c') {
        app.should_quit = true;
        return;
    }

    match code {
        KeyCode::Char('q') | KeyCode::Esc => app.should_quit = true,
        KeyCode::Char(' ') => app.toggle(),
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
