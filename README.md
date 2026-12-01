# klic

**Autoclicker de terminal.** Un binario de ~1.8 MB, una TUI clara y ninguna ventana de
Electron. Intervalo configurable, jitter, contador en vivo, ajustes persistentes, ratón en
el panel y **un atajo global que se registra solo**: abres `klic`, pulsas F6 desde cualquier
aplicación y arranca o para.

```text
  klic  0.1.0                                                               ○ parado
  ──────────────────────────────────────────────────────────────────────────────────
    ▶  Empezar                                                           [ espacio ]
     F6 arranca o para · Mayús+F6 siempre para, desde cualquier aplicación

  intervalo  50 ms  20.0 cps
  botón      izquierdo  b
  jitter     desactivado  j
  límite     sin límite  l

  clics  0      cps  0.0

  ──────────────────────────────────────────────────────────────────────────────────
   espacio  empezar    ↑↓  ±10 ms    b  botón    esc  parar    q  salir
   listo. espacio para empezar
```

**Estado:** v0.1.0, funcional y en uso diario. Ver [CHANGELOG.md](CHANGELOG.md).

## Por qué existe

El autoclicker típico es un `.exe` de 90 MB con una ventana que no necesitas. Este es un
binario pequeño, sin instalador, sin telemetría y sin red, que se controla desde el teclado
y no se queda clicando cuando te olvidas de él.

## Instalación

```sh
git clone https://git.alpyr.net/Angel-JASG/klic
cd klic
cargo install --path .
```

Requiere Rust estable (edición 2024). No hace falta ponerlo en el `PATH`: el atajo global
se registra con la ruta absoluta del binario que ejecutas.

## Uso

```sh
klic                      # abre la TUI y registra el atajo global
klic click -i 50          # 50 ms entre clics, sin interfaz
klic click -i 50 -c 200   # 200 clics y termina
klic doctor               # backend de entrada y estado del canal de control
```

### Teclas

| Tecla | Acción |
| --- | --- |
| **F6** | **arranca o para desde cualquier aplicación** |
| **Mayús+F6** | **para siempre, aunque estés en otra ventana** |
| `espacio` / `s` | iniciar / detener dentro de la TUI |
| `Esc` | parar (sale solo si ya está detenido) |
| `↑` `↓` | intervalo ±10 ms |
| `←` `→` | intervalo ±1 ms |
| `b` | botón (izquierdo, derecho, central) |
| `j` | jitter: 0 → 20 → 50 → 120 ms |
| `l` | límite: sin límite → 100 → 1000 → 10000 |
| `q` | salir |

Esas son las teclas que klic intenta usar. Si ya están ocupadas en Hyprland, **no las toca**:
elige la siguiente libre (por ejemplo `Mayús+F6` y `Super+F6`) y lo muestra en pantalla.

### Ratón

Clic en `▶ Empezar` inicia o detiene; clic en `intervalo` (mitad izquierda/derecha) ajusta
−10/+10 ms; clic en `botón`, `jitter` o `límite` rota ese ajuste; la rueda cambia el
intervalo.

## Atajo global

Al arrancar, klic lee `hyprctl binds -j` para ver qué teclas están ocupadas, elige las
primeras libres de su lista y las registra con `hyprctl eval` (la API Lua del parser nuevo
de Hyprland 0.5x). Al salir las desregistra: las teclas solo están tomadas mientras klic
está abierto.

Por debajo hay un socket en `$XDG_RUNTIME_DIR/klic.sock` (permisos `0600`, solo tu usuario).
Eso es lo que ejecutan las teclas, y también puedes usarlo a mano:

```sh
klic ctl toggle    # arranca si está parado, para si está en marcha
klic ctl stop      # freno de emergencia
klic ctl status    # "en marcha | 137 clics | 50 ms | límite sin límite"
klic ctl quit      # cierra la TUI
```

En otros compositores (Sway, i3, GNOME…) el registro automático no existe: engancha el
comando a una tecla tú mismo, por ejemplo en Sway `bindsym F6 exec klic ctl toggle`.

### Limitaciones conocidas

- Con `kill -9` no hay forma de limpiar nada: el atajo queda apuntando al binario hasta que
  vuelvas a abrir klic, que limpia y re-registra al arrancar.
- Dos instancias a la vez: la segunda no toca el socket ni los atajos, y lo dice en pantalla.
- Si el binario vive en una ruta con comillas o barras invertidas, klic se niega a
  registrarlo en vez de construir un comando mal escapado.

## Redes de seguridad

- **F6 y Mayús+F6** funcionan sin tener la terminal delante.
- **Pierde el foco el terminal** → se detiene solo.
- **Cierras la terminal o matas el proceso** (`SIGINT`, `SIGTERM`, `SIGHUP`) → para el clic,
  restaura la pantalla y quita los atajos.
- **`Esc`** en la TUI es freno, no salida.
- **`stop()` no bloquea**: si el clic se atasca escribiendo al compositor, la interfaz sigue
  respondiendo.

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

## Arquitectura

| Módulo | Responsabilidad |
| --- | --- |
| `main.rs` | CLI, arranque, ciclo de eventos del terminal y guardas de restauración |
| `app.rs` | Estado de la aplicación: qué corre, cuántos clics, qué mensaje se muestra |
| `clicker.rs` | Hilo que emite los clics, contador y propagación de errores |
| `backends.rs` | Emisores: `zwlr_virtual_pointer` en Wayland, enigo en X11/Windows |
| `control.rs` | Socket de control (`klic ctl …`) para el atajo global |
| `hotkeys.rs` | Registro y limpieza de atajos en Hyprland |
| `config.rs` | Carga, saneado y guardado atómico del TOML |
| `ui.rs` | Dibujo con ratatui y zonas clicables |

El motor no depende del servidor gráfico: `Emitter` es una trait, así que los tests cubren
el límite de clics, la parada y los errores sin abrir una sesión.

## Plataformas

klic elige backend al arrancar y `klic doctor` dice cuál usa:

| Entorno | Backend | Estado |
| --- | --- | --- |
| Linux Wayland con `zwlr_virtual_pointer_manager_v1` (Hyprland, Sway, wlroots) | `zwlr_virtual_pointer` | Funciona, sin root ni reglas udev |
| Linux Wayland sin ese protocolo | `enigo` | Solo alcanza ventanas XWayland |
| Linux X11 | `enigo` | Funciona |
| Windows | `enigo` (SendInput) | Funciona; control y atajo global son solo Unix/Linux |
| macOS | `enigo` | Sin probar |

## Contribuir

Se aceptan parches, informes de fallo y críticas. Lee [CONTRIBUTING.md](CONTRIBUTING.md)
antes de abrir un PR. Para vulnerabilidades, [SECURITY.md](SECURITY.md).

## Licencia

MIT © 2026 José Ángel Serrano Gándara. Ver [LICENSE](LICENSE).
