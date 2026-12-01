# klic

**Autoclicker de terminal.** Un binario de ~1.7 MB, una TUI densa y ninguna ventana de
Electron. Intervalo configurable, jitter opcional, contador en vivo, ajustes que persisten,
ratón en el panel y — lo importante — **un atajo global para pararlo sin mirar la terminal**.

```text
  klic  0.1.0                                              ○ detenido
  ──────────────────────────────────────────────────────────────────────
  intervalo  50 ms  20.0 cps
  botón      izquierdo  b
  jitter     hasta +20 ms  j
  límite     sin límite  l

  clics  137    cps  19.9

  ──────────────────────────────────────────────────────────────────────
   espacio  detener    ↑↓  ±10 ms    b  botón    esc  parar    q  salir
   control activo: engancha «klic ctl toggle» a una tecla
```

## Instalación

```sh
cargo install --path .
```

## Uso

```sh
klic                      # abre la TUI
klic click -i 50          # 50 ms entre clics, sin interfaz
klic click -i 50 -c 200   # 200 clics y termina
klic doctor               # backend de entrada y estado del canal de control
```

### Teclas en la TUI

| Tecla | Acción |
| --- | --- |
| `espacio` / `s` | iniciar / detener |
| `Esc` | **parar** (sale solo si ya está detenido) |
| `↑` `↓` | intervalo ±10 ms |
| `←` `→` | intervalo ±1 ms |
| `b` | botón (izquierdo, derecho, central) |
| `j` | jitter: 0 → 20 → 50 → 120 ms |
| `l` | límite: sin límite → 100 → 1000 → 10000 |
| `q` | salir |

### Ratón

Clic en `intervalo` (mitad izquierda/derecha) ajusta −10/+10 ms; clic en `botón`, `jitter`
o `límite` rota ese ajuste; clic en la cabecera o el contador inicia o detiene; la rueda
cambia el intervalo.

## Atajo global

La TUI escucha en `$XDG_RUNTIME_DIR/klic.sock` (permisos `0600`, solo tu usuario). Cualquier
cosa que ejecute un comando puede controlarla:

```sh
klic ctl toggle    # arranca si está parado, para si está en marcha
klic ctl stop      # freno de emergencia
klic ctl start
klic ctl status    # "en marcha | 137 clics | 50 ms | límite sin límite"
klic ctl quit      # cierra la TUI
```

En Hyprland, añade a `~/.config/hypr/bindings.conf`:

```
bind = , F6, exec, klic ctl toggle
bind = SHIFT, F6, exec, klic ctl stop
```

En Sway/i3 es equivalente: `bindsym F6 exec klic ctl toggle`. El binario tiene que estar en
el `PATH` del compositor (si instalaste con `cargo install`, en `~/.cargo/bin`).

## Redes de seguridad

Está pensado para no repetir el accidente de dejarlo clicando sin control:

- **Pierde el foco el terminal** → se detiene solo (evento de foco del terminal; si tu
  terminal no lo emite, no pasa nada).
- **Cierras la terminal o matas el proceso** (`SIGINT`, `SIGTERM`, `SIGHUP`) → para el
  clic y restaura la pantalla antes de salir.
- **`Esc`** en la TUI es freno, no salida.
- **`stop()` no bloquea**: si el hilo del clic se atasca escribiendo al compositor, la
  interfaz sigue respondiendo.

## Configuración

Los ajustes se guardan en `~/.config/klic/config.toml` al detener:

```toml
interval_ms = 50
jitter_ms = 0
button = "left"
count = 100
```

Se sanean al cargar: intervalo entre 1 ms y 60 s, jitter máximo 1 s, límite máximo un millón.
Un archivo corrupto no se pisa en silencio: la TUI avisa y arranca con los valores por defecto.

## Plataformas

klic elige backend al arrancar y `klic doctor` dice cuál usa:

| Entorno | Backend | Estado |
| --- | --- | --- |
| Linux Wayland con `zwlr_virtual_pointer_manager_v1` (Hyprland, Sway, wlroots) | `zwlr_virtual_pointer` | Funciona, sin root ni reglas udev |
| Linux Wayland sin ese protocolo | `enigo` | Solo alcanza ventanas XWayland |
| Linux X11 | `enigo` | Funciona |
| Windows | `enigo` (SendInput) | Funciona; el canal de control es solo Unix |
| macOS | `enigo` | Sin probar |

## Licencia

MIT © 2026 José Ángel Serrano Gándara
