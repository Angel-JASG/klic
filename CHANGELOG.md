# Changelog

Formato basado en [Keep a Changelog](https://keepachangelog.com/es/1.1.0/) y versionado
[SemVer](https://semver.org/lang/es/).

## [Sin publicar]

## [0.1.0] - 2026-12-01

Primera versión funcional.

### Añadido

- TUI con ratatui: intervalo, botón, jitter y límite de clics, con contador y CPS en vivo.
- Modo `klic click` sin interfaz, con `--interval`, `--count`, `--button` y `--jitter`.
- `klic doctor`: informa del backend de entrada y del estado del canal de control.
- Backend Wayland nativo con `zwlr_virtual_pointer_manager_v1`, sin root ni `uinput`.
- Backend `enigo` como respaldo para X11 y Windows.
- Atajo global registrado en Hyprland al arrancar y retirado al salir, sin pisar atajos
  existentes.
- Canal de control por socket (`klic ctl toggle|start|stop|status|quit`).
- Ratón en la TUI: clic por fila y rueda para el intervalo.
- Configuración persistente en `~/.config/klic/config.toml`, saneada al cargar y guardada
  de forma atómica.
- Parada al perder el foco del terminal, con `Esc`, y ante `SIGINT`/`SIGTERM`/`SIGHUP`.

### Corregido

- Los clics se inyectaban en XWayland y no llegaban a apps Wayland nativas.
- Detener podía congelar la interfaz si el hilo del clic se atascaba escribiendo al
  compositor.
- La restauración del terminal no ocurría ante error o panic.
- Los errores del hilo del clic se perdían en silencio.
- El TOML de configuración no validaba rangos.

[Sin publicar]: https://git.alpyr.net/Angel-JASG/klic/compare/v0.1.0...main
[0.1.0]: https://git.alpyr.net/Angel-JASG/klic/releases/tag/v0.1.0
