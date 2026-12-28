# Tokenbroken Blood

Documentación técnica de la versión Blood de Tokenbroken: qué se construyó, cómo está organizada, cómo se usa, cómo se verificó y qué rendimiento ofrece frente a la implementación Rust.

Tokenbroken original permanece en `src/` (Rust + FLTK). La rama `blood-version` añade una implementación independiente en `blood/` que lee los mismos historiales, calcula los mismos totales y se instala en paralelo como `tokenbroken-blood`.

## Por qué Blood

Blood es un lenguaje compilado, con gestión de memoria propia y binarios pequeños. La prueba era comprobar si permitía reconstruir Tokenbroken sin Rust, sin usar el índice Rust y sin perder funcionalidad ni empeorar el consumo de memoria.

La interfaz se construyó con **Blood Native** (GTK4 + Libadwaita) y **Cairo** para el dibujo:

- El núcleo de negocio, los lectores de historiales, las tarifas, los filtros y los informes están escritos en Blood.
- La ventana usa controles nativos de GTK4 para menús, búsqueda, fechas, diálogos y selectores de archivo.
- El panel principal, los iconos, las barras, la tabla, la gráfica y los totales se dibujan con Cairo sobre un área propia.
- Dos ventanas secundarias independientes dibujan con Cairo la gráfica ampliada y el mapa de modelos.

Se descartó el renderizado por GPU (WGPU) porque no aportaba nada visual y añadía memoria de vídeo y dependencias (Vulkan/Wayland/XCB). Con Cairo todo el dibujo ocurre en CPU y no se reserva VRAM.

## Hitos de la implementación

| Commit | Contenido |
| --- | --- |
| `4c305e5` | Primer panel nativo Blood con barras por agente y selector de Tokens/Sesiones. |
| `31e7a47` | Prototipo Blood Native con GTK4 y lanzador ligero usando Cairo. |
| `a594901` | Cálculo de costes, filtros, desglose por modelo y exportación CSV. |
| `795f386` | Independencia completa: siete lectores de historiales, índice SQLite propio, gráficos Cairo e instalador Linux. |
| `bae7b7c` | Interfaz Cairo completa con iconos, menús nativos, gráficas, mapa, diálogos y correcciones de interacción. |

## Arquitectura

```text
Historiales de los agentes
        │
        ▼
Núcleo Blood (blood/*.blood)
  lectores, caché SQLite, tarifas, filtros, informes
        │
        │  instantánea del informe (filas, agentes, muestras, opciones)
        ▼
native.blood + GTK4/Libadwaita
        │
        ├── surface.c   Panel principal Cairo, iconos, popovers GTK, diálogo de detalle
        ├── charts.c    Ventanas Cairo de gráfica ampliada y mapa de modelos
        └── storage.c   Puente SQLite y reloj local
```

Toda la lógica y el estado de la aplicación viven en Blood. Los archivos C son una capa fina de presentación e integración con el sistema:

- `blood/surface.c` (676 líneas) dibuja el panel principal con Cairo a partir de una instantánea que envía Blood: cabecera, resumen por agente, gráfica de líneas, totales, tabla paginada, barras e iconos. También crea los popovers de menús y fechas, la fila nativa de filtros extra, el diálogo de detalle y captura los eventos de puntero y teclado.
- `blood/charts.c` (311 líneas) gestiona las ventanas GTK4 con Cairo para la gráfica ampliada (barras por día u hora) y el mapa de modelos (nodos, etiquetas, desplazamiento, zoom, selección).
- `blood/storage.c` (182 líneas) abre SQLite en modo lectura para las bases de los agentes, abre la caché privada en lectura/escritura y expone el reloj local.
- `blood/native.blood` (385 líneas) y `blood/surface.blood` (89 líneas) conectan mensajes, preferencias, ventanas, acciones y la instantánea del informe con esos archivos C.
- `blood/report.blood` (256 líneas) construye filtros, agrupaciones, totales, muestras de la gráfica y el mapa.
- El resto de módulos Blood implementa descubrimiento de rutas, lectores de cada agente, importación incremental, precios, CSV, preferencias y pruebas.

### Decisión de interacción del panel Cairo

Blood Native aloja el área de dibujo dentro de un `GtkButton`. Ese botón capturaba las pulsaciones antes que el área y hacía que ningún clic dibujado funcionara. La solución en `surface.c`:

1. Un controlador de eventos de ventana en fase de captura recibe pulsación, movimiento con botón pulsado y liberación.
2. Comprueba con `gtk_widget_pick` que el evento corresponde realmente al área Cairo; si pertenece a un diálogo, popover u otro control nativo, lo devuelve a GTK sin consumirlo.
3. Traduce la posición al sistema de coordenadas de la instantánea, resuelve el elemento pulsado y emite la acción a Blood.
4. Mantiene eventos nativos de teclado sobre el botón enfocado (`F5`, `PageDown`, `Escape`, flechas y `Enter`) y limpia los popovers al cerrarse.

Así conviven el panel Cairo y los controles GTK4 sin bloquearse entre sí. Los menús largos llevan búsqueda; los periodos personalizados usan un campo `AAAA-MM-DD` para cada límite; la opción «Más» despliega una fila nativa con búsqueda y **Limpiar**; el detalle de una fila abre un `AdwAlertDialog` modal.

## Qué incluye la aplicación

- **Siete agentes:** Codex, Pi, Oh My Pi, Antigravity, OpenCode, Command Code y Hermes Agent.
- **Seis agrupaciones:** agente, proveedor, modelo, proyecto, día y sesión.
- **Tres métricas:** Tokens, Sesiones y Coste, compartidas por panel, gráfica y mapa.
- **Filtros combinables:** búsqueda libre, agente, proveedor, modelo, proyecto, día, hora, «Sin tarifa», intervalos de 24 horas, 7, 30 o 90 días y fechas locales inclusivas.
- **Navegación:** paginación de 40 filas, orden por columna, perforación de filas (`DRILL`), **Volver** con historial y **Limpiar**.
- **Gráfica interactiva:** líneas por agente con tooltip Cairo; ampliación en ventana con barras por día u hora; clic en barra o gráfica para filtrar sesiones.
- **Mapa de modelos:** nodos conectados a proveedor o agente, tamaño según la métrica, tooltip, arrastre, rueda de zoom, clic derecho para restablecer y clic en nodo para filtrar.
- **Detalle de costes:** entrada, salida, caché y desglose por modelo al pulsar el importe de una fila.
- **Exportación CSV:** incluye todas las páginas y respeta filtros y orden; el selector de archivo es el nativo del escritorio.
- **Consola:** `tokenbroken-blood --summary` imprime el resumen o informa del error de lectura sin abrir la interfaz.

## Uso

### Instalar

Requisitos: Linux x86-64, Blood 0.0.25, Clang, Git, GTK4, Libadwaita 1.5+, SQLite con JSON, Pango, Cairo y `zstd`. En CachyOS/Arch:

```sh
sudo pacman -S --needed clang git gtk4 libadwaita sqlite cairo pango zstd
```

Desde la raíz del repositorio:

```sh
./blood/install.sh
~/.local/bin/tokenbroken-blood --summary
~/.local/bin/tokenbroken-blood
```

El instalador:

- Compila `blood/.blood/native` y la consola `blood/tokenbroken`.
- Copia los archivos en `$XDG_DATA_HOME/tokenbroken-blood` (por defecto `~/.local/share/tokenbroken-blood`).
- Crea el lanzador `~/.local/bin/tokenbroken-blood`.
- Añade la entrada **Tokenbroken Blood** al menú de aplicaciones.
- No sustituye ni modifica la instalación Rust (`tokenbroken`).

### Ejecutar sin instalar

```sh
./blood/build.sh
./blood/tokenbroken --summary
./blood/run-native.sh
```

El lanzador define `GSK_RENDERER=cairo` y dos ajustes de glibc (`MALLOC_TRIM_THRESHOLD_=0`, `MALLOC_MMAP_THRESHOLD_=131072`) para devolver memoria al sistema. Se pueden sobrescribir desde el entorno. El ejecutable permite forzar otro renderizador GSK:

```sh
GSK_RENDERER=ngl ./blood/run-native.sh
```

### Datos y rutas

- Caché: `~/.cache/tokenbroken-blood/history-v1.sqlite` (respeta `XDG_CACHE_HOME`). Guarda metadatos de uso, rutas e identificadores; no copia el contenido de las conversaciones. Es compatible con los índices v1 de Rust y Blood.
- Preferencias: `~/.config/tokenbroken-blood/view.json` (respeta `XDG_CONFIG_HOME`).
- Instalación: `$XDG_DATA_HOME/tokenbroken-blood` (respeta `XDG_DATA_HOME`).
- Catálogo de tarifas: `assets/rates.json` en la raíz o el instalado; `TOKENBROKEN_RATES` permite indicar otro.
- Rutas alternativas de agentes: `CODEX_HOME`, `PI_CODING_AGENT_DIR`, `PI_CODING_AGENT_SESSION_DIR`, `TOKENBROKEN_OMP_SESSION_DIR`, `OPENCODE_DATA_DIR`, `ANTIGRAVITY_DATA_DIR`, `T3CODE_HOME` y `HERMES_HOME`.
- Índice alternativo de solo lectura: se pasa como argumento al panel o después de `--summary`.

Las bases SQLite de los agentes se abren en modo de solo lectura. Si falla la lectura de una fuente conocida se conserva su última versión en la caché y los errores se cuentan en la salida de diagnóstico.

## Compilar y probar

```sh
cd blood
export PATH="$HOME/.blood/bin:$PATH"   # si blood no está en PATH
blood check
blood test
blood lint
./build.sh
./tests/index.sh
```

- `blood check`: análisis y tipado del proyecto Blood.
- `blood test`: 20 pruebas unitarias de lectores, importación, tarifas, panel, CSV, preferencias y acciones nativas.
- `blood lint`: reglas de estilo del lenguaje.
- `./build.sh`: compila `tokenbroken` (consola) y `.blood/native` (interfaz GTK4/Cairo).
- `./tests/index.sh`: prueba de integración con una carpeta temporal sin historiales personales: caché incremental, enlaces, privacidad, actualización y eliminación de fuentes.

La variante experimental WGPU (`./build-ui.sh` y `./.blood/panel`) se conserva solo para comparar; no forma parte del instalador ni de esta documentación de uso.

## Verificación realizada

### Núcleo y datos

- `blood check`, `blood test` (20/20), `blood lint` (0 hallazgos), `./build.sh` y `./tests/index.sh`: todos correctos.
- Paridad con Rust sobre la misma instantánea aislada de historiales:

| | Tokens | Sesiones | Coste |
| --- | ---: | ---: | ---: |
| Rust | 3.717.282.965 | 515 | 1.049,44 US$ |
| Blood | 3.717.282.965 | 515 | 1.049,44 US$ |

Los totales por agente también coinciden: Antigravity 1.392.102.624 tokens, Codex 815.464.828, Pi 829.874.819, Oh My Pi 151.610.135, OpenCode 136.991.155, Command Code 359.708.790 y Hermes 31.530.614. La salida de `--summary` cambia el formato de presentación, no los valores.

### Interfaz

Las pruebas interactivas se hicieron sobre Hyprland con entrada XWayland (`GDK_BACKEND=x11`), verificando capturas y estado de preferencias:

- Menús desplegables de proyecto, agente, proveedor, modelo y periodo; búsqueda dentro de menús largos; `Escape` cierra el popover.
- Fila nativa «Más» con búsqueda, checkboxes y **Limpiar**: se probaron la búsqueda, **Limpiar** y el cierre/reapertura.
- **Volver**, **Limpiar**, cambio de métrica, cambio de agrupación y perforación de filas.
- Orden por encabezados de Tokens, Proporción y Coste, con sentido ascendente y descendente.
- Rueda de desplazamiento y arrastre de la tabla; `F5`, `PageDown` y foco de teclado.
- Apertura de detalle con «OK» pulsado con ratón sin activar filas de debajo.
- Mapa de modelos: apertura, selección de nodo, filtro aplicado y cierre.
- Gráfica ampliada: barras, tooltip en el panel, selección de barra y filtrado por día.
- Selector de modelo con búsqueda y selección.
- Exportar CSV abre el selector de archivo nativo; el contenido CSV está cubierto por las pruebas unitarias.
- Cierre limpio de la ventana: sin advertencias de popovers huérfanos.

## Rendimiento

### Metodología

- Misma instantánea de historiales y catálogo de tarifas para las tres ejecuciones.
- Cachés precalentadas (lectura incremental; el arranque mide interfaz + consulta, no importación completa).
- Ventana acoplada de 1251×1362, historial completo, disposición en columnas, métrica Coste y orden por Tokens descendente.
- Arranque: tiempo desde el lanzamiento del proceso hasta que Hyprland registra la ventana mapeada, con sondeo cada 20 ms.
- Memoria: mediana de cuatro muestras de `/proc/<pid>/smaps_rollup` separadas 0,5 s, tomadas tras 2,5 s en reposo. RSS y PSS en MiB.
- Blood y «Rust optimizado» usan `GSK_RENDERER=cairo` y los ajustes de glibc anteriores. «Rust normal» no aplica esos ajustes.
- Sin GPU dedicada en uso (`nvidia-smi` no muestra proceso); Blood no reportó VRAM detectada.

### Resultados

| Versión | RSS | PSS | PSS anónimo | PSS archivo | VRAM | Arranque |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust normal | 94,9 MiB | 74,3 MiB | 64,7 MiB | 6,0 MiB | — | 102 ms |
| Rust optimizado | 75,2 MiB | 54,3 MiB | 44,7 MiB | 6,0 MiB | — | 104 ms |
| **Blood + Cairo** | 101,2 MiB | **63,4 MiB** | **39,4 MiB** | 20,8 MiB | Ninguna | 465 ms |

Tamaño de los ejecutables:

| Ejecutable | Bytes | MiB |
| --- | ---: | ---: |
| `target/release/tokenbroken` (Rust) | 4.226.744 | 4,03 |
| `blood/.blood/native` (Blood) | 1.190.920 | 1,14 |

El binario de Blood es un 71,8 % más pequeño (unas 3,5 veces menor).

### Interpretación

- **PSS:** Blood usa 63,4 MiB frente a 74,3 MiB de Rust normal (14,7 % menos) y 54,3 MiB de Rust optimizado (16,8 % más, 9,1 MiB de diferencia).
- **Memoria anónima:** Blood necesita 39,4 MiB, menos que Rust normal (64,7) y que Rust optimizado (44,7). La mayor parte del PSS de Blood son bibliotecas GTK4/Libadwaita compartidas mapeadas como archivo (20,8 MiB frente a 6,0 MiB de Rust).
- **RSS:** Blood marca 101,2 MiB porque incluye bibliotecas compartidas que el kernel puede recuperar; el PSS es la medida más justa para comparar y deja a Blood entre las dos configuraciones de Rust.
- **VRAM:** ninguna. El dibujo Cairo se hace en CPU; la variante WGPU anterior sí reservaba memoria de vídeo.
- **Arranque:** Blood tarda unos 465 ms frente a 102-104 ms (4,5 veces más). Es el precio de inicializar GTK4/Libadwaita y la consulta en Blood, no de la lectura de historiales.
- **Consumo en reposo:** ambos procesos midieron 0 ticks de CPU durante la observación.

## Límites y trabajo futuro

- El arranque de GTK4/Libadwaita es el principal coste frente a Rust/FLTK; reducir librerías cargadas o retrasar su inicialización es la vía natural para acercarlo.
- La memoria compartida de GTK4 marca la diferencia de PSS frente a Rust optimizado; el consumo privado de Blood ya es menor.
- La interfaz se probó sobre Hyprland; otros compositores Wayland y X11 deberían funcionar por ser GTK4 estándar, pero no se han verificado en este equipo.
- La exportación CSV se apoya en el selector de archivo del escritorio; el contenido y las reglas de exportación están cubiertos por pruebas automáticas.

## Referencias

- [`blood/README.md`](../blood/README.md): uso y funcionalidades de Tokenbroken Blood.
- [`README.md`](../README.md): documentación de Tokenbroken original en Rust.
- [`blood/package.blood`](../blood/package.blood): dependencias y fuentes C que integra la compilación.
