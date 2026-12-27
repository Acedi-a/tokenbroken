# Tokenbroken en Blood

Prototipo de escritorio y consola probado con Blood 0.0.25 y el ejecutable `sqlite3` en Linux.
Lee en modo de solo lectura el último índice de Tokenbroken Rust. Calcula los tokens y sesiones por agente, unifica registros por identificadores y alias y conserva el máximo de cada categoría de tokens al combinar duplicados.

El panel Native y la consola muestran el coste conocido. Se usa el importe registrado, después la estimación del agente y por último el catálogo de `assets/rates.json`. El cálculo considera la caché, los tramos de contexto y las velocidades disponibles. Los totales con registros sin tarifa se marcan como parciales. Son importes de referencia en USD. El lanzador Native localiza el catálogo desde su propia carpeta. Para ejecutar los binarios fuera de la raíz o de `blood/`, define `TOKENBROKEN_RATES` con la ruta al JSON.

## Panel WGPU en Linux x86-64

Desde la raíz del repositorio, con el índice ya generado, ejecuta lo siguiente.

```sh
cd blood
./build-ui.sh
./.blood/panel
```

Selecciona **Tokens** o **Sesiones** para ordenar los agentes por esa métrica. La barra más larga corresponde al agente con mayor consumo o más sesiones. Los porcentajes se calculan sobre el total. El panel lee el índice al arrancar. Para abrir una copia concreta usa `./.blood/panel /ruta/history-v1.sqlite`.

La compilación requiere Blood 0.0.25, Clang 19+, Bash, Bubblewrap, curl, unzip, sha256sum y las bibliotecas de desarrollo de Wayland, XCB, xkbcommon, FreeType, HarfBuzz y Fontconfig. El panel requiere Vulkan. El script descarga wgpu-native 29.0.1.1 de GitHub en la primera compilación, comprueba el SHA-256 y lo descomprime en `.blood/wgpu`. Bubblewrap presenta los encabezados en `/usr/local/include` solo durante la compilación. Si mueves el proyecto, vuelve a compilar para actualizar la ruta de la biblioteca compartida.

## Consola

Desde la raíz del repositorio, actualiza el índice con Rust si hace falta y ejecuta el resumen.

```sh
cargo run --locked --release -- --summary
cd blood
blood run -- --summary
```

Para usar un índice concreto, pasa su ruta después de `--summary`. Por defecto usa `$XDG_CACHE_HOME/tokenbroken/history-v1.sqlite` o `~/.cache/tokenbroken/history-v1.sqlite`.

```sh
blood test
blood check
blood lint
blood build -o tokenbroken
./tokenbroken --summary
```

La consulta produce una línea JSON por archivo del índice v1. El proceso captura toda la salida de SQLite en memoria. La medición del binario incluye el proceso sqlite3, la decodificación, la eliminación de duplicados y el resumen. El motor depende de Rust para importar historiales y actualizar el índice.

## Panel alternativo con Blood Native y GTK4

Esta variante Linux usa GTK4 y Libadwaita 1.5 o posterior. Usa el mismo índice, ordenamiento y cálculo de totales que el panel WGPU. Las barras se construyen con caracteres de texto. Desde `blood/` ejecuta los siguientes comandos.

```sh
mkdir -p .blood
blood build tokenbroken.gtk.main -o .blood/native
./run-native.sh
```

El lanzador selecciona Cairo y ajusta dos opciones de glibc solo para ese proceso. `MALLOC_MMAP_THRESHOLD_=131072` favorece asignaciones independientes para bloques grandes y `MALLOC_TRIM_THRESHOLD_=0` favorece devolver memoria libre al sistema. Estos ajustes pueden aumentar el trabajo del asignador. Para probar las opciones predeterminadas ejecuta `./.blood/native` directamente. Para aislar el efecto de Cairo usa `GSK_RENDERER=cairo ./.blood/native`. Los tres comandos aceptan una ruta opcional al índice SQLite.

### Consultar y exportar el historial

- Selecciona **Tokens**, **Sesiones** o **Coste** para ordenar la lista. **Por modelo** cambia la agrupación. Una misma sesión puede aparecer bajo varios modelos y cuenta una sola vez en el total.
- La búsqueda filtra por agente, modelo o ruta de proyecto. **Sin tarifa** muestra solo los registros sin importe conocido. **Limpiar** restablece la búsqueda y las casillas.
- **Recargar índice** vuelve a leer la caché SQLite y las tarifas manteniendo los filtros. Ejecuta primero el resumen Rust para incorporar sesiones nuevas.
- **Exportar CSV** guarda la lista filtrada en el orden visible. Las tres últimas columnas cuentan registros por origen del coste. El coste queda vacío si se desconoce y se exporta en dólares con punto decimal si está disponible.
