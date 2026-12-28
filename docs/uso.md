# Tokenbroken Blood

Visor local de tokens, sesiones y costes para Linux x86-64. Funciona sin Rust, sin servicio en segundo plano y sin leer el índice de la aplicación original. El núcleo en Blood descubre los historiales, interpreta los formatos, deduplica peticiones, aplica tarifas y construye los informes. La interfaz usa Blood Native con GTK4 y Libadwaita. Tres archivos C conectan SQLite, el reloj local y el dibujo Cairo de GTK4 con Blood: el panel principal, con iconos y barras propias, y las ventanas ampliadas de gráfica y mapa.

La arquitectura, las pruebas, la comparación con Rust y las mediciones de memoria y arranque están en [`docs/tokenbroken-blood.md`](tokenbroken-blood.md).

## Compilar e instalar

Se ha probado con Blood 0.0.25, Clang, Git, GTK4, Libadwaita 1.5 o posterior, SQLite con JSON, Pango y Cairo. Se necesitan los encabezados de desarrollo. En CachyOS o Arch instala `clang git gtk4 libadwaita sqlite cairo pango zstd`. El lector de sesiones comprimidas de Codex usa el ejecutable `zstd`. Usa `blood pkg fetch` para descargar las dependencias fijadas en `package.lock` antes de la primera compilación.

Desde la raíz del repositorio puedes instalar la aplicación para tu usuario.

```sh
blood pkg fetch
./install.sh
~/.local/bin/tokenbroken-blood --summary
~/.local/bin/tokenbroken-blood
```

El instalador compila el panel y la consola, instala los archivos en `$XDG_DATA_HOME/tokenbroken-blood` (por defecto `~/.local/share/tokenbroken-blood`), crea el lanzador y añade **Tokenbroken Blood** al menú. Se puede repetir para actualizar. No sustituye a `tokenbroken`.

Para usarla sin instalar, desde la raíz ejecuta lo siguiente.

```sh
./build.sh
./tokenbroken --summary
./run-native.sh
```

## Historiales e índice

Se importan sesiones y archivos de Codex, Pi, Oh My Pi (incluidas las llamadas auxiliares), Command Code, OpenCode (SQLite y JSON), Hermes (resúmenes por modelo) y Antigravity (metadatos protobuf en SQLite). Se respetan las rutas alternativas de los agentes, entre ellas `CODEX_HOME`, `PI_CODING_AGENT_DIR`, `PI_CODING_AGENT_SESSION_DIR`, `TOKENBROKEN_OMP_SESSION_DIR`, `OPENCODE_DATA_DIR`, `ANTIGRAVITY_DATA_DIR`, `T3CODE_HOME` y `HERMES_HOME`.

La primera lectura crea `~/.cache/tokenbroken-blood/history-v1.sqlite`. Los siguientes arranques y **Actualizar** vuelven a examinar los archivos, reutilizan los registros sin cambios y retiran las fuentes que ya no existen. Si falla la lectura de una fuente conocida, se conserva su última versión disponible. Los errores se cuentan en la salida de diagnóstico. La aplicación lee las bases de los agentes en modo de solo lectura. El índice guarda metadatos de uso, identificadores y rutas de proyecto, sin copiar el contenido de las conversaciones.

Para consultar una copia concreta en modo de solo lectura, añade la ruta del índice al comando del panel o después de `--summary`. Admite los índices v1 de Rust y de Blood. El catálogo predeterminado es `assets/rates.json`. Se puede sustituir con `TOKENBROKEN_RATES`.

## Consultas

- **Tokens**, **Sesiones** y **Coste** cambian la métrica de la lista, la gráfica y el mapa. El orden y el modo compacto se pueden cambiar desde el panel. El panel dibuja con Cairo las barras, los iconos, la gráfica y la tabla a partir de una instantánea de Blood; los menús, la búsqueda y las fechas usan controles nativos de GTK4.
- Agrupa por agente, proveedor, modelo, proyecto, día o sesión. **Ver** acota los resultados. **Volver** recupera la selección anterior. Al pulsar el importe o contador de una fila se ve el detalle de entrada, salida y caché.
- La búsqueda admite nombres de agentes, proveedores, modelos y rutas de proyectos. Se combina con **Sin tarifa**, los intervalos de 24 horas, 7, 30 o 90 días y las fechas locales personalizadas. Las fechas usan `AAAA-MM-DD` y ambos límites son inclusivos. **Limpiar** restablece los filtros.
- **Gráfica** muestra los días activos en orden cronológico, o las horas activas en el periodo de 24 horas. **Mapa** conecta los modelos con su proveedor o con el agente elegido mediante **Por agente**. En ambos casos pasa el puntero para consultar valores, usa la rueda para ampliar, arrastra para desplazarte y usa el botón derecho para restablecer la vista. Selecciona una barra o un modelo para abrir sus sesiones.
- La lista presenta hasta 40 filas por página. **Exportar CSV** incluye todas las páginas según los filtros y el orden visibles. Una sesión puede aparecer en varios grupos y cuenta una sola vez en el total.
- El coste prioriza el importe registrado, después la estimación del agente y por último el catálogo. Se aplican las tarifas de caché, contexto y velocidad disponibles. Los totales parciales omiten registros sin tarifa. El desglose en dólares solo incluye registros con componentes conocidos. Es una referencia de coste de API, no una factura.

Las preferencias se guardan en `~/.config/tokenbroken-blood/view.json`. Se respetan `XDG_CONFIG_HOME`, `XDG_CACHE_HOME` y `XDG_DATA_HOME`. Los lanzadores seleccionan Cairo y ajustan dos opciones de glibc para devolver memoria al sistema. Para comparar con el renderizado predeterminado ejecuta `./.blood/native` desde la raíz.

## Pruebas y alternativa WGPU

```sh
blood test
blood check
blood lint
./build.sh
./tests/index.sh
```

La prueba de integración usa una carpeta temporal sin historiales personales. Para comparar con el primer prototipo gráfico ejecuta `./scripts/build-ui.sh` y `./.blood/panel`. Esa variante experimental solo muestra tokens y sesiones por agente. Necesita Vulkan, Bubblewrap, curl, unzip y los encabezados de Wayland, XCB y xkbcommon. El script descarga y verifica wgpu-native 29.0.1.1 en `.blood/wgpu`. El instalador normal no lo utiliza.
