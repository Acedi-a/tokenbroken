# Tokenbroken

Tokenbroken es un visor de escritorio para consultar **cuántos tokens consumen tus agentes de código y cuál es su coste equivalente de API**. Lee el historial que ya tienes en el equipo, sin cuenta, conexión de red ni servicio en segundo plano. Está hecho con Rust y FLTK para Linux (Wayland y X11).

## Versión independiente en Blood

Esta rama también incluye [Tokenbroken Blood](blood/README.md), con GTK4, Libadwaita, Cairo y un índice SQLite propio. Puedes instalar ambas versiones en paralelo. La arquitectura, las verificaciones y las mediciones de rendimiento están en [`docs/tokenbroken-blood.md`](docs/tokenbroken-blood.md). Desde la raíz del proyecto ejecuta estos comandos para compilar e iniciar la versión Blood en Linux.

```sh
./blood/install.sh
~/.local/bin/tokenbroken-blood
```

El comando `~/.local/bin/tokenbroken-blood --summary` imprime el resumen sin abrir la interfaz. Las instrucciones que siguen corresponden a la implementación Rust.

## Qué puedes consultar

- **Consumo y coste** por agente, proveedor, modelo, proyecto y periodo, con desglose por modelo o por día.
- **Sesiones de un tramo de la gráfica**: pulsa la gráfica para abrirlas sin perder los filtros activos.
- **Detalle de tarifas**: pulsa una celda de «Coste» para ver los importes de entrada, salida y caché cuando estén disponibles. «Sin tarifa» permite aislar los registros sin coste conocido.
- **Exportación a CSV** del desglose actual con sus filtros y orden.
- **Panel con dos disposiciones**: pulsa «Vista: horizontal» para poner las métricas y la gráfica a la izquierda (40 % del ancho) y el desglose a la derecha (60 %). Vuelve a pulsar el botón para colocar el desglose debajo. La disposición del panel se recuerda al cerrar.
- **Mapa de modelos**: pulsa «Mapa» para ver los modelos como nodos conectados a su proveedor o agente. Su tamaño refleja los tokens o el coste conocido, según la métrica seleccionada. El mapa respeta los filtros del panel; pasa el cursor sobre un nodo para ver los valores y su porcentaje. Arrastra para moverte, usa la rueda para acercarte o alejarte y haz clic derecho para restablecer la vista.

## Instalación en Linux

Necesitas Rust con Cargo (edición 2024), un compilador C++, CMake, Ninja y las bibliotecas de desarrollo de SQLite, X11, Wayland, Cairo y Pango. Instala también `zstd` si quieres importar los historiales comprimidos de Codex.

Desde la raíz del repositorio:

```sh
bash scripts/install.sh
```

El instalador compila con `Cargo.lock`, deja el ejecutable en `~/.local/bin/tokenbroken` y añade **Tokenbroken** al menú de aplicaciones de tu usuario. Para actualizarlo, vuelve a ejecutar el mismo comando con el código actualizado.

Puedes probarlo sin instalarlo o sacar un resumen de todo el historial desde la terminal:

```sh
cargo run --locked --release
cargo run --locked --release -- --summary
```

## Agentes compatibles

| Agente | Historial que se lee |
| --- | --- |
| Codex | Sesiones actuales y archivadas, incluidas las comprimidas con Zstandard. |
| Pi | Sesiones JSONL. |
| Oh My Pi (OMP) | Sesiones JSONL de `~/.omp/agent/sessions` y `~/.omp/profiles/*/agent/sessions`, incluidas las llamadas auxiliares registradas, como la generación de títulos. Aparece separado de Pi. |
| Antigravity | Bases SQLite de conversación de CLI, IDE y ACP. |
| OpenCode | Base SQLite e historial JSON de versiones anteriores. |
| Command Code | Sesiones JSONL de proyectos y sesiones. |
| Hermes Agent | Resúmenes acumulados por modelo. Las fechas corresponden al inicio del uso de cada resumen. |

La cobertura depende del formato y de los metadatos que conserve cada agente. Para añadir un directorio de sesiones personalizado de OMP:

```sh
TOKENBROKEN_OMP_SESSION_DIR="$HOME/ruta/a/sesiones" ~/.local/bin/tokenbroken
```

## Cómo se calculan los costes

Cuando el historial trae un importe utilizable, se muestra como registrado. En los demás casos, Tokenbroken intenta estimarlo con el [catálogo de tarifas de LiteLLM](https://github.com/BerriAI/litellm/blob/main/model_prices_and_context_window.json) incluido en la aplicación. Para Codex tiene en cuenta el nivel de velocidad y los tramos de contexto disponibles; para Antigravity utiliza la tarifa del modelo base para las variantes de esfuerzo y enrutamiento.

Si no hay coste ni tarifa aplicable, la vista muestra **«Sin tarifa»**. Si un total combina registros con y sin coste conocido, se marca como **«Parcial»**. Los importes no sustituyen la factura del proveedor ni reflejan necesariamente el precio de una suscripción.

## Datos locales y preferencias

- El índice se guarda en `~/.cache/tokenbroken/history-v1.sqlite` (o en `XDG_CACHE_HOME`). Contiene metadatos de uso, como rutas, fechas, modelos, contadores y costes; **no copia el contenido de las conversaciones**.
- Los filtros, el periodo, la métrica y el orden del desglose se guardan en `~/.config/tokenbroken/view.json` (o en `XDG_CONFIG_HOME`). El filtro de proyectos incluye «Sin proyecto» para el historial que no contiene una ruta.

## Desarrollo

```sh
cargo fmt --check
cargo test --locked
```

Para actualizar el catálogo, descarga el JSON de LiteLLM, ejecuta el siguiente comando y vuelve a compilar:

```sh
python3 scripts/build_rates.py model_prices_and_context_window.json assets/rates.json
```

## Créditos

La lectura de formatos de Codex, OpenCode y Antigravity toma como referencia [T3 Code](https://github.com/pingdotgg/t3code/tree/bf6c5dfd556b7ff9556eb730f1d686d7de12646b). Los iconos de Codex, Pi, OpenCode y Antigravity proceden de sus recursos de contexto; su licencia está en [assets/T3-LICENSE](assets/T3-LICENSE). Los iconos de Command Code y Hermes proceden de sus aplicaciones. El de Oh My Pi es el [favicon de su sitio oficial](https://omp.sh/favicon-180x180.png).

Los logotipos de proveedores proceden de [Lobe Icons](https://github.com/lobehub/lobe-icons) (`@lobehub/icons-static-svg` 1.106.0); el aviso está en [assets/providers/LOBE-LICENSE](assets/providers/LOBE-LICENSE).
