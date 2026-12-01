use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::app::App;

const ACCENT: Color = Color::Rgb(122, 162, 247);
const TEXT: Color = Color::Rgb(192, 202, 245);
const DIM: Color = Color::Rgb(110, 118, 150);
const FAINT: Color = Color::Rgb(50, 56, 84);
const OK: Color = Color::Rgb(158, 206, 106);
const STOP_COLOR: Color = Color::Rgb(224, 108, 117);

/// Acción que dispara un clic del ratón en la interfaz.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Toggle,
    IntervalUp,
    IntervalDown,
    CycleButton,
    CycleJitter,
    CycleLimit,
}

struct Rows {
    header: Rect,
    rule_top: Rect,
    action: Rect,
    global: Rect,
    interval: Rect,
    button: Rect,
    jitter: Rect,
    limit: Rect,
    counter: Rect,
    rule_bottom: Rect,
    hints: Rect,
}

fn inset(area: Rect, x: u16) -> Rect {
    Rect {
        x: area.x.saturating_add(x),
        y: area.y,
        width: area.width.saturating_sub(x.saturating_mul(2)),
        height: area.height,
    }
}

fn rows(area: Rect) -> Rows {
    let inner = inset(area, 2);
    let [
        header,
        rule_top,
        action,
        global,
        _,
        settings,
        _,
        counter,
        _filler,
        rule_bottom,
        hints,
    ] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(4),
        Constraint::Length(1),
        Constraint::Length(2),
        Constraint::Min(0),
        Constraint::Length(1),
        Constraint::Length(2),
    ])
    .areas(inner);

    let [interval, button, jitter, limit] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(settings);

    Rows {
        header,
        rule_top,
        action,
        global,
        interval,
        button,
        jitter,
        limit,
        counter,
        rule_bottom,
        hints,
    }
}

/// Traduce un clic a una acción según la fila en la que cayó.
pub fn hit(area: Rect, column: u16, row: u16) -> Option<Action> {
    let layout = rows(area);
    let inside = |r: Rect| {
        column >= r.x
            && column < r.x.saturating_add(r.width)
            && row >= r.y
            && row < r.y.saturating_add(r.height)
    };

    if inside(layout.action) || inside(layout.header) || inside(layout.counter) {
        return Some(Action::Toggle);
    }
    if inside(layout.interval) {
        let midpoint = layout.interval.x + layout.interval.width / 2;
        return Some(if column < midpoint {
            Action::IntervalDown
        } else {
            Action::IntervalUp
        });
    }
    if inside(layout.button) {
        return Some(Action::CycleButton);
    }
    if inside(layout.jitter) {
        return Some(Action::CycleJitter);
    }
    if inside(layout.limit) {
        return Some(Action::CycleLimit);
    }
    None
}

pub fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();
    if area.width < 44 || area.height < 14 {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                format!(
                    "terminal pequeña ({}x{}); mínimo 44x14",
                    area.width, area.height
                ),
                Style::default().fg(STOP_COLOR),
            ))),
            area,
        );
        return;
    }

    let layout = rows(area);
    draw_header(frame, app, layout.header);
    draw_rule(frame, layout.rule_top);
    draw_action(frame, app, layout.action);
    draw_global(frame, app, layout.global);
    draw_settings(frame, app, &layout);
    draw_counter(frame, app, layout.counter);
    draw_rule(frame, layout.rule_bottom);
    draw_hints(frame, app, layout.hints);
}

fn draw_header(frame: &mut Frame, app: &App, area: Rect) {
    let (texto, color) = if app.is_running() {
        ("● haciendo clic", OK)
    } else {
        ("○ parado", DIM)
    };

    let left = Line::from(vec![
        Span::styled(
            "klic",
            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("  {}", env!("CARGO_PKG_VERSION")),
            Style::default().fg(FAINT),
        ),
    ]);
    let right = Line::from(Span::styled(texto, Style::default().fg(color))).right_aligned();

    let [l, r] = Layout::horizontal([Constraint::Min(0), Constraint::Length(16)]).areas(area);
    frame.render_widget(Paragraph::new(left), l);
    frame.render_widget(Paragraph::new(right), r);
}

fn draw_rule(frame: &mut Frame, area: Rect) {
    let line = "─".repeat(area.width as usize);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(line, Style::default().fg(FAINT)))),
        area,
    );
}

/// El botón principal: lo primero que se ve y lo que cualquiera sabría pulsar.
fn draw_action(frame: &mut Frame, app: &App, area: Rect) {
    let (simbolo, texto, color, atajo) = if app.is_running() {
        ("■", "Detener", STOP_COLOR, "espacio")
    } else {
        ("▶", "Empezar", OK, "espacio")
    };

    let [left, right] =
        Layout::horizontal([Constraint::Min(0), Constraint::Length(12)]).areas(area);

    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!("  {simbolo}  "),
                Style::default().fg(color).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                texto,
                Style::default().fg(color).add_modifier(Modifier::BOLD),
            ),
        ])),
        left,
    );
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            format!("[ {atajo} ]"),
            Style::default().fg(DIM),
        )))
        .right_aligned(),
        right,
    );
}

fn draw_global(frame: &mut Frame, app: &App, area: Rect) {
    let (texto, color) = match &app.hotkeys {
        Some(atajos) => (format!("   {atajos}, desde cualquier aplicación"), ACCENT),
        None => (
            "   sin atajo global: usa espacio aquí o «klic ctl toggle»".to_string(),
            DIM,
        ),
    };
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(texto, Style::default().fg(color)))),
        area,
    );
}

fn draw_settings(frame: &mut Frame, app: &App, layout: &Rows) {
    let label = |text: &'static str| Span::styled(format!("{text:<11}"), Style::default().fg(DIM));
    let value = |text: String| Span::styled(text, Style::default().fg(TEXT));
    let key = |text: String| Span::styled(format!("  {text}"), Style::default().fg(FAINT));

    let jitter = if app.config.jitter_ms == 0 {
        "desactivado".to_string()
    } else {
        format!("hasta +{} ms", app.config.jitter_ms)
    };
    let limite = match app.config.count {
        Some(n) => format!("{n} clics"),
        None => "sin límite".to_string(),
    };

    let lineas = [
        (
            layout.interval,
            Line::from(vec![
                label("intervalo"),
                value(format!("{} ms", app.config.interval_ms)),
                key(format!("{:.1} cps", app.config.cps())),
            ]),
        ),
        (
            layout.button,
            Line::from(vec![
                label("botón"),
                value(app.config.button.label().to_string()),
                key("b".to_string()),
            ]),
        ),
        (
            layout.jitter,
            Line::from(vec![label("jitter"), value(jitter), key("j".to_string())]),
        ),
        (
            layout.limit,
            Line::from(vec![label("límite"), value(limite), key("l".to_string())]),
        ),
    ];

    for (rect, line) in lineas {
        frame.render_widget(Paragraph::new(line), rect);
    }
}

fn draw_counter(frame: &mut Frame, app: &App, area: Rect) {
    let line = Line::from(vec![
        Span::styled("clics  ", Style::default().fg(DIM)),
        Span::styled(
            format!("{}", app.clicks),
            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
        ),
        Span::styled("      cps  ", Style::default().fg(DIM)),
        Span::styled(
            format!("{:.1}", app.current_cps()),
            Style::default().fg(TEXT),
        ),
    ]);
    frame.render_widget(Paragraph::new(line), area);
}

fn draw_hints(frame: &mut Frame, app: &App, area: Rect) {
    let hint = |k: &'static str, t: &'static str| {
        vec![
            Span::styled(
                format!(" {k} "),
                Style::default().fg(Color::Black).bg(ACCENT),
            ),
            Span::styled(format!(" {t}   "), Style::default().fg(DIM)),
        ]
    };

    let mut spans = Vec::new();
    spans.extend(hint(
        "espacio",
        if app.is_running() {
            "detener"
        } else {
            "empezar"
        },
    ));
    spans.extend(hint("↑↓", "±10 ms"));
    spans.extend(hint("b", "botón"));
    spans.extend(hint("esc", "parar"));
    spans.extend(hint("q", "salir"));

    let [first, second] =
        Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).areas(area);

    frame.render_widget(Paragraph::new(Line::from(spans)), first);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            format!(" {}", app.message),
            Style::default().fg(DIM),
        ))),
        second,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pantalla() -> Rect {
        Rect::new(0, 0, 80, 24)
    }

    #[test]
    fn el_boton_principal_alterna_la_marcha() {
        let area = pantalla();
        let layout = rows(area);
        assert_eq!(
            hit(area, layout.action.x + 3, layout.action.y),
            Some(Action::Toggle)
        );
    }

    #[test]
    fn el_clic_en_intervalo_baja_a_la_izquierda_y_sube_a_la_derecha() {
        let area = pantalla();
        let layout = rows(area);
        let mitad = layout.interval.x + layout.interval.width / 2;
        assert_eq!(
            hit(area, layout.interval.x, layout.interval.y),
            Some(Action::IntervalDown)
        );
        assert_eq!(
            hit(area, mitad + 1, layout.interval.y),
            Some(Action::IntervalUp)
        );
    }

    #[test]
    fn cada_fila_de_ajuste_responde() {
        let area = pantalla();
        let layout = rows(area);
        assert_eq!(
            hit(area, layout.button.x + 1, layout.button.y),
            Some(Action::CycleButton)
        );
        assert_eq!(
            hit(area, layout.jitter.x + 1, layout.jitter.y),
            Some(Action::CycleJitter)
        );
        assert_eq!(
            hit(area, layout.limit.x + 1, layout.limit.y),
            Some(Action::CycleLimit)
        );
    }

    #[test]
    fn un_clic_en_zona_muerta_no_hace_nada() {
        let area = pantalla();
        let layout = rows(area);
        assert_eq!(hit(area, 20, layout.global.y), None);
    }
}
