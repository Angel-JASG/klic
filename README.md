# klic

**Autoclicker de terminal.** Un binario de unos pocos megas, una interfaz TUI y ninguna
ventana de Electron. Intervalo configurable, jitter opcional, contador de clics en vivo y
ajustes que persisten entre sesiones.

```
┌ klic  ·  autoclicker de terminal   EN MARCHA ┐
│ intervalo  50 ms   meta 20.0 cps             │
│ botón      izquierdo                         │
│ jitter     desactivado                       │
│ límite     sin límite                        │
│                                              │
│ clics      137                               │
│ cps real   19.9                              │
└ ajustes ─────────────────────────────────────┘
```

## Instalación

```sh
cargo install --path .
```

O compilar sin instalar:

```sh
cargo build --release
./target/release/klic
```

## Uso

```sh
klic                      # abre la TUI
klic click -i 50          # 50 ms entre clics, sin interfaz
klic click -i 50 -c 200   # 200 clics y termina
klic click --button right --jitter 20
klic doctor               # ¿puede este equipo simular clics?
```

### Teclas en la TUI

| Tecla | Acción |
| --- | --- |
| `espacio` | iniciar / detener |
| `↑` `↓` | intervalo ±10 ms |
| `←` `→` | intervalo ±1 ms |
| `b` | cambiar botón (izquierdo, derecho, central) |
| `j` | jitter: 0 → 20 → 50 → 120 ms |
| `l` | límite de clics: sin límite → 100 → 1000 → 10000 |
| `q` | salir |

## Configuración

Los ajustes se guardan en `~/.config/klic/config.toml` al detener:

```toml
interval_ms = 50
jitter_ms = 0
button = "left"
```

`count` se omite cuando no hay límite.

## Plataformas

Sé honesto sobre esto porque no es lo mismo en todas partes:

| Entorno | Estado |
| --- | --- |
| Linux X11 | Funciona |
| Linux Wayland con XWayland | Funciona **solo en ventanas X11/XWayland**; las apps Wayland nativas no reciben los clics |
| Linux Wayland puro | No. Requiere `uinput` (permisos de root o regla udev) o `ydotool`. Pendiente |
| Windows | Funciona (SendInput) |

En Wayland nativo el roadmap es un backend `uinput` con regla udev:

```
KERNEL=="uinput", GROUP="input", MODE="0660"
```

## Estado

v0.1.0. Funciona y está probado en X11/XWayland; el backend Wayland nativo es el
siguiente paso. Sin telemetría, sin red, sin cuenta.

## Licencia

MIT © 2026 José Ángel Serrano Gándara
