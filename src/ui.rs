use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Wrap};

use crate::app::App;

const ACCENT: Color = Color::Rgb(122, 162, 247);
const DIM: Color = Color::Rgb(120, 124, 140);
const OK: Color = Color::Rgb(158, 206, 106);
const WARN: Color = Color::Rgb(224, 175, 104);

pub fn draw(frame: &mut Frame, app: &App) {
    let areas = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(10),
        Constraint::Length(3),
        Constraint::Length(4),
    ])
    .split(frame.area());

    let state = if app.is_running() {
        Span::styled(
            " EN MARCHA ",
            Style::default()
                .fg(Color::Black)
                .bg(OK)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(
            " DETENIDO ",
            Style::default()
                .fg(Color::Black)
                .bg(WARN)
                .add_modifier(Modifier::BOLD),
        )
    };

    let header = Paragraph::new(Line::from(vec![
        Span::styled(
            "klic",
            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
        ),
        Span::raw("  ·  autoclicker de terminal  "),
        state,
    ]))
    .block(Block::default().borders(Borders::ALL));
    frame.render_widget(header, areas[0]);

    let limit = match app.config.count {
        Some(n) => format!("{n}"),
        None => "sin límite".to_string(),
    };
    let jitter = if app.config.jitter_ms == 0 {
        "desactivado".to_string()
    } else {
        format!("+{} ms", app.config.jitter_ms)
    };

    let rows = vec![
        Line::from(vec![
            Span::styled("intervalo  ", Style::default().fg(DIM)),
            Span::styled(
                format!("{} ms", app.config.interval_ms),
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("   meta {:.1} cps", app.config.cps()),
                Style::default().fg(DIM),
            ),
        ]),
        Line::from(vec![
            Span::styled("botón      ", Style::default().fg(DIM)),
            Span::styled(
                app.config.button.label().to_string(),
                Style::default().fg(Color::White),
            ),
        ]),
        Line::from(vec![
            Span::styled("jitter     ", Style::default().fg(DIM)),
            Span::styled(jitter, Style::default().fg(Color::White)),
        ]),
        Line::from(vec![
            Span::styled("límite     ", Style::default().fg(DIM)),
            Span::styled(limit, Style::default().fg(Color::White)),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled("clics      ", Style::default().fg(DIM)),
            Span::styled(
                app.clicks.to_string(),
                Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            Span::styled("cps real   ", Style::default().fg(DIM)),
            Span::styled(
                format!("{:.1}", app.current_cps()),
                Style::default().fg(Color::White),
            ),
        ]),
    ];

    let body = Paragraph::new(rows)
        .wrap(Wrap { trim: false })
        .block(Block::default().borders(Borders::ALL).title(" ajustes "));
    frame.render_widget(body, areas[1]);

    let status = Paragraph::new(Line::from(Span::styled(
        format!(" {}", app.message),
        Style::default().fg(DIM),
    )))
    .block(Block::default().borders(Borders::ALL).title(" estado "));
    frame.render_widget(status, areas[2]);

    let keys = Paragraph::new(vec![
        Line::from(vec![
            key("espacio"),
            Span::raw(" iniciar/detener   "),
            key("↑ ↓"),
            Span::raw(" ±10 ms   "),
            key("← →"),
            Span::raw(" ±1 ms   "),
            key("b"),
            Span::raw(" botón   "),
            key("j"),
            Span::raw(" jitter"),
        ]),
        Line::from(vec![
            key("l"),
            Span::raw(" límite   "),
            key("q"),
            Span::raw(" salir"),
        ]),
    ])
    .block(Block::default().borders(Borders::ALL).title(" teclas "));
    frame.render_widget(keys, areas[3]);
}

fn key(label: &str) -> Span<'static> {
    Span::styled(
        format!(" {label} "),
        Style::default()
            .fg(Color::Black)
            .bg(ACCENT)
            .add_modifier(Modifier::BOLD),
    )
}
