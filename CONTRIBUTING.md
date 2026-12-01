# Contribuir a klic

Gracias por pasarte. Esto es un proyecto pequeño, mantenido por una persona, así que la
regla general es: **cambios pequeños, con motivo, y con la verificación hecha**.

## Entorno

```sh
git clone https://git.alpyr.net/Angel-JASG/klic
cd klic
cargo build
cargo test
```

Rust estable, edición 2024. No hay dependencias de sistema más allá de las de Wayland/X11
que ya trae tu distribución.

## Antes de abrir un PR

No hay CI en el Gitea principal, así que la verificación es tuya. Los cuatro comandos:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```

Si tocas el backend de entrada, dilo en el PR y cuenta en qué sesión lo probaste
(Wayland/Hyprland, X11, Windows). **No afirmes que funciona en una plataforma que no
compilaste y probaste.**

## Qué encaja

- Correcciones de fallos, con un test que falle antes y pase después.
- Portabilidad a otros compositores: sería especialmente bienvenido el registro automático
  de atajos fuera de Hyprland.
- Documentación: si algo te costó entender, el README está mal.
- Rendimiento, siempre con una medida antes y después.

## Qué no encaja

- Dependencias nuevas sin justificarlo en el PR.
- Reformateos masivos o renombrados que escondan el cambio real.
- Funciones que envíen datos a algún sitio: el proyecto es local-first y sin red, y eso no
  se negocia.

## Estilo

- Código, comentarios y documentación en **español**; nombres de API en inglés cuando el
  dominio lo pide.
- Commits con prefijo: `feat:`, `fix:`, `docs:`, `refactor:`, `test:`, `chore:`.
- Un commit por cambio coherente que deje el proyecto compilando.
- `thiserror` para errores de dominio, `anyhow` no se usa aquí. Nada de `unwrap` fuera de
  tests o invariantes locales.

## Licencia de las contribuciones

Al enviar un PR aceptas que tu aportación se publique bajo la licencia MIT del proyecto.
No hace falta firmar nada.
