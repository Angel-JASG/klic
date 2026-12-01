# Política de seguridad

## Qué es klic

Un autoclicker local. Su función **es** inyectar clics del ratón en tu sesión. Que un
programa pueda hacer eso no es una vulnerabilidad: es el producto.

## Cómo reportar

Abre un **issue privado** en el repositorio (Security → Report a vulnerability) o escríbeme
por el canal de contacto que figura en mi perfil. No abras un issue público con detalles
explotables.

Incluye: versión (`klic --version`), entorno (`klic doctor`), pasos y qué esperabas.

## Alcance

Lo que sí me interesa:

- Escalada de privilegios o escritura fuera de `~/.config/klic` y `$XDG_RUNTIME_DIR`.
- Que el socket de control acepte conexiones de otros usuarios del sistema.
- Inyección de comandos a través de la ruta del binario, del TOML de configuración o del
  protocolo del socket.
- Que klic siga clicando después de pedirle que pare (`ctl stop`, `Esc`, `SIGTERM`).

Lo que no considero vulnerabilidad:

- Que klic pueda clicar donde no quieres. Para eso están el atajo global y `ctl stop`.
- Que otro proceso **de tu mismo usuario** pueda hablar con el socket. En un escritorio
  monousuario, quien controla tu sesión ya controla todo.
- Que el compositor conceda `zwlr_virtual_pointer_manager_v1` a cualquier cliente. Es el
  diseño del protocolo, no un fallo de klic.
- Dependencias desactualizadas sin un CVE con impacto real: manda el aviso igualmente y lo
  miro.

## Versiones soportadas

Solo la última publicada. El proyecto está en 0.x y no mantengo ramas antiguas.
