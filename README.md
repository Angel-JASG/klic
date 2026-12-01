# klic

**Autoclicker de terminal.** Un binario de ~1.5 MB, una TUI densa y ninguna ventana de
Electron. Intervalo configurable, jitter opcional, contador en vivo, ajustes que persisten
y ratón: puedes clicar el propio panel para cambiar los ajustes.

```text
  klic  0.1.0                                              ○ detenido
  ──────────────────────────────────────────────────────────────────────
  intervalo  50 ms  20.0 cps
  botón      izquierdo  b
  jitter     hasta +20 ms  j
  límite     sin límite  l

  clics  137    cps  19.9

  ──────────────────────────────────────────────────────────────────────
   espacio  detener    ↑↓  ±10 ms    b  botón    q  salir
   haciendo clic cada 50 ms (20.0 cps) con el botón izquierdo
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

### Teclas

| Tecla | Acción |
| --- | --- |
| `espacio` | iniciar / detener |
| `↑` `↓` | intervalo ±10 ms |
| `←` `→` | intervalo ±1 ms |
| `b` | cambiar botón (izquierdo, derecho, central) |
| `j` | jitter: 0 → 20 → 50 → 120 ms |
| `l` | límite: sin límite → 100 → 1000 → 10000 |
| `q` / `Esc` | salir |

### Ratón

| Acción | Efecto |
| --- | --- |
| clic en `intervalo` (mitad izquierda / derecha) | −10 / +10 ms |
| clic en `botón`, `jitter` o `límite` | rota ese ajuste |
| clic en la cabecera o en el contador | iniciar / detener |
| rueda | ±10 ms |

## Configuración

Los ajustes se guardan en `~/.config/klic/config.toml` al detener:

```toml
interval_ms = 50
jitter_ms = 0
button = "left"
count = 100
```

Se sanean al cargar: el intervalo nunca baja de 1 ms ni sube de 60 s, el jitter se corta en
1 s y el límite en un millón. Un archivo corrupto no se pisa en silencio: la TUI avisa y
arranca con los valores por defecto.

## Plataformas

klic elige el backend al arrancar y `klic doctor` dice cuál usa:

| Entorno | Backend | Estado |
| --- | --- | --- |
| Linux Wayland con `zwlr_virtual_pointer_manager_v1` (Hyprland, Sway, wlroots) | `zwlr_virtual_pointer` | Funciona, sin root ni reglas udev |
| Linux Wayland sin ese protocolo | `enigo` | Solo alcanza ventanas XWayland |
| Linux X11 | `enigo` | Funciona |
| Windows | `enigo` (SendInput) | Funciona |
| macOS | `enigo` | Sin probar |

En Wayland nativo se habla con el compositor por el socket: no hace falta `/dev/uinput`,
ni `sudo`, ni meterte en el grupo `input`. Ese camino queda como plan B si algún
compositor no expone el protocolo.

## Estado

v0.1.0. Probado en Hyprland (Wayland nativo) y en X11. Sin telemetría, sin red, sin cuenta.

## Licencia

MIT © 2026 José Ángel Serrano Gándara
