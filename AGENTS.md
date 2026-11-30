# Rustium

## Reglas de trabajo

- No crear versiones, releases ni cambiar el motor sin pedido explícito del usuario.
- Antes de afirmar qué hace una versión, verificarla en `git tag`/GitHub o en el código; no fiarse de memoria.
- Preservar los datos de usuario de `%APPDATA%\Rustium` (mundos, `instances.txt`, `config.txt`): hacer copia antes de desinstalar.
- Para probar otra versión, desinstalar antes y dejar limpio el directorio de programa; no instalar encima de restos de otra versión.

## Versiones

- **0.2.5**: última versión que el usuario recuerda como buena (la de su vídeo).
- **0.3.7**: último instalador grande, 122.677.459 bytes.
- **0.3.8**: 10.075.284 bytes; introdujo `profile.pequeno`. La caída de tamaño no es una fusión de motores.

## Controles (según `src/legacy/juego.rs`)

- **RubyDung legacy** (`rd-160052`, `rd-20090515`, `rd-161348`): clic derecho rompe, clic izquierdo coloca. No hay alternancia de modo.
- **Classic `c0.0.11a` y posteriores**: clic izquierdo rompe o pinta según `editMode`; clic derecho alterna el modo (el "quitar/poner" que recuerda el usuario).
- **Reconstruidas `mc-161607` a `c0.0.3a`**: clic izquierdo coloca, clic derecho rompe; sin alternancia.
