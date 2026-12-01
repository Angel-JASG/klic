# klic

**Autoclicker de terminal.** Un binario de ~1.7 MB, una TUI clara y ninguna ventana de
Electron. Y lo importante: **se registra solo un atajo global**. Abres `klic`, pulsas F6
desde cualquier aplicación y arranca o para. Sin configurar nada.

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

## Instalación

```sh
cargo install --path .
```

No hace falta ponerlo en el `PATH`: el atajo se registra con la ruta absoluta del binario
que estás ejecutando. Si mueves el ejecutable, vuelve a abrir `klic` y listo.

## Uso

```sh
klic                      # abre la TUI y registra F6
klic click -i 50          # 50 ms entre clics, sin interfaz
klic click -i 50 -c 200   # 200 clics y termina
klic doctor               # backend de entrada y estado del canal de control
```

### Teclas

| Tecla | Acción |
| --- | --- |
| **F6** | **arranca o para desde cualquier aplicación** |
| **Mayús+F6** | **para siempre, aunque estés en otra ventana** |

Esas son las teclas que klic intenta usar. Si ya las tienes ocupadas en Hyprland, **no las
toca**: elige la siguiente libre (por ejemplo `Mayús+F6` y `Super+F6`) y lo muestra en
pantalla.
| `espacio` / `s` | iniciar / detener dentro de la TUI |
| `Esc` | parar (sale solo si ya está detenido) |
| `↑` `↓` | intervalo ±10 ms |
| `←` `→` | intervalo ±1 ms |
| `b` | botón (izquierdo, derecho, central) |
| `j` | jitter: 0 → 20 → 50 → 120 ms |
| `l` | límite: sin límite → 100 → 1000 → 10000 |
| `q` | salir |

### Ratón

Clic en `▶ Empezar` inicia o detiene; clic en `intervalo` (mitad izquierda/derecha) ajusta
−10/+10 ms; clic en `botón`, `jitter` o `límite` rota ese ajuste; la rueda cambia el intervalo.

## Cómo funciona el atajo global

Al arrancar, klic lee `hyprctl binds -j` para ver qué teclas están ocupadas, elige las
primeras libres de su lista y las registra con `hyprctl eval` (la API Lua del parser nuevo
de Hyprland 0.5x). **No sobrescribe un atajo tuyo.** Al salir lo desregistra, así que las
teclas solo están tomadas mientras klic está abierto.

Dos avisos honestos:

- Cerrar la terminal manda **SIGHUP** (no SIGTERM). klic escucha `SIGINT`, `SIGTERM` y
  `SIGHUP`: los tres paran el clic y limpian los binds.
- Con `kill -9` no hay forma de limpiar nada: el bind queda apuntando al binario hasta que
  vuelvas a abrir klic (que limpia y re-registra al arrancar). Si te pasa, abre y cierra
  `klic` una vez y queda resuelto.
- Si el binario vive en una ruta con comillas o barras invertidas, klic se niega a
  registrarlo y te lo dice, en vez de construir un comando mal escapado.

Por debajo hay un socket en `$XDG_RUNTIME_DIR/klic.sock` (permisos `0600`, solo tu usuario).
Eso es lo que ejecutan las teclas, y también puedes usarlo a mano:

```sh
klic ctl toggle    # arranca si está parado, para si está en marcha
klic ctl stop      # freno de emergencia
klic ctl status    # "en marcha | 137 clics | 50 ms | límite sin límite"
klic ctl quit      # cierra la TUI
```

En otros compositores (Sway, i3, GNOME…) el registro automático no existe todavía: engancha
el comando a una tecla tú mismo, por ejemplo en Sway `bindsym F6 exec klic ctl toggle`.

## Redes de seguridad

Pensado para no repetir el accidente de dejarlo clicando sin control:

- **F6 y Mayús+F6** funcionan sin tener la terminal delante.
- **Pierde el foco el terminal** → se detiene solo.
- **Cierras la terminal o matas el proceso** (`SIGINT`, `SIGTERM`, `SIGHUP`) → para el clic,
  restaura la pantalla y quita los binds. Solo `kill -9` se escapa, y se arregla reabriendo.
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
| Windows | `enigo` (SendInput) | Funciona; control y atajo global son solo Unix/Linux |
| macOS | `enigo` | Sin probar |

## Licencia

MIT © 2026 José Ángel Serrano Gándara
