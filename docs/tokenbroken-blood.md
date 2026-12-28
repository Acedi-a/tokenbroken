# Tokenbroken Blood

[Instalación rápida](../README.md) · [Guía de uso](uso.md) · [Arquitectura](#arquitectura) · [Verificación](#verificación-realizada) · [Rendimiento](#rendimiento)

Esta guía describe la implementación de `src/` en la rama `blood-version`. El programa se instala como `tokenbroken-blood` y mantiene su propio índice. La implementación Rust con FLTK de la rama `main` sirve como referencia para comparar los informes y el consumo de recursos.

## Por qué Blood

Blood es un lenguaje compilado, con gestión de memoria propia y binarios pequeños. La prueba era comprobar si permitía reconstruir Tokenbroken sin Rust, sin usar el índice Rust y sin perder funcionalidad ni empeorar el consumo de memoria.

La interfaz se construyó con **Blood Native** (GTK4 + Libadwaita) y **Cairo** para el dibujo:

- El núcleo de negocio, los lectores de historiales, las tarifas, los filtros y los informes están escritos en Blood.
- La ventana usa controles nativos de GTK4 para menús, búsqueda, fechas, diálogos y selectores de archivo.
- El panel principal, los iconos, las barras, la tabla, la gráfica y los totales se dibujan con Cairo sobre un área propia.
- Dos ventanas secundarias independientes dibujan con Cairo la gráfica ampliada y el mapa de modelos.

Se descartó el renderizado por GPU (WGPU) porque no aportaba nada visual y añadía memoria de vídeo y dependencias (Vulkan/Wayland/XCB). Cairo dibuja en CPU y en las pruebas no se detectó VRAM atribuida al proceso.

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
Núcleo Blood (src/history y src/usage)
  lectores, caché SQLite, tarifas, filtros, informes
        │
        │  instantánea del informe (filas, agentes, muestras, opciones)
        ▼
src/ui/native.blood + GTK4/Libadwaita
        │
        ├── surface.c   Panel principal Cairo, iconos, popovers GTK, diálogo de detalle
        ├── charts.c    Ventanas Cairo de gráfica ampliada y mapa de modelos
        └── storage.c   Puente SQLite y reloj local
```

Toda la lógica y el estado de la aplicación viven en Blood. Los archivos C son una capa fina de presentación e integración con el sistema:

- [`src/ffi/surface.c`](../src/ffi/surface.c) dibuja el panel principal con Cairo a partir de una instantánea que envía Blood: cabecera, resumen por agente, gráfica de líneas, totales, tabla paginada, barras e iconos. También crea los popovers de menús y fechas, la fila nativa de filtros extra, el diálogo de detalle y captura los eventos de puntero y teclado.
- [`src/ffi/charts.c`](../src/ffi/charts.c) gestiona las ventanas GTK4 con Cairo para la gráfica ampliada (barras por día u hora) y el mapa de modelos (nodos, etiquetas, desplazamiento, zoom, selección).
- [`src/ffi/storage.c`](../src/ffi/storage.c) abre SQLite en modo lectura para las bases de los agentes, abre la caché privada en lectura/escritura y expone el reloj local.
- [`src/ui/native.blood`](../src/ui/native.blood) y [`src/ui/surface.blood`](../src/ui/surface.blood) conectan mensajes, preferencias, ventanas, acciones y la instantánea del informe con esos archivos C.
- [`src/usage/report.blood`](../src/usage/report.blood) construye filtros, agrupaciones, totales, muestras de la gráfica y el mapa.
- El resto de módulos Blood implementa descubrimiento de rutas, lectores de cada agente, importación incremental, precios, CSV, preferencias y pruebas.

### Decisión de interacción del panel Cairo

Blood Native aloja el área de dibujo dentro de un `GtkButton`. Ese botón capturaba las pulsaciones antes que el área y hacía que ningún clic dibujado funcionara. La solución en [`src/ffi/surface.c`](../src/ffi/surface.c):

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
blood pkg fetch
./install.sh
~/.local/bin/tokenbroken-blood --summary
~/.local/bin/tokenbroken-blood
```

El instalador:

- Compila `.blood/native` y la consola `tokenbroken`.
- Copia los archivos en `$XDG_DATA_HOME/tokenbroken-blood` (por defecto `~/.local/share/tokenbroken-blood`).
- Crea el lanzador `~/.local/bin/tokenbroken-blood`.
- Añade la entrada **Tokenbroken Blood** al menú de aplicaciones.
- No sustituye ni modifica la instalación Rust (`tokenbroken`).

### Ejecutar sin instalar

```sh
./build.sh
./tokenbroken --summary
./run-native.sh
```

El lanzador define `GSK_RENDERER=cairo` y dos ajustes de glibc (`MALLOC_TRIM_THRESHOLD_=0`, `MALLOC_MMAP_THRESHOLD_=131072`) para devolver memoria al sistema. Se pueden sobrescribir desde el entorno. El ejecutable permite forzar otro renderizador GSK:

```sh
GSK_RENDERER=ngl ./run-native.sh
```

### Datos y rutas

- Caché: `~/.cache/tokenbroken-blood/history-v1.sqlite` (respeta `XDG_CACHE_HOME`). Guarda metadatos de uso, rutas e identificadores; no copia el contenido de las conversaciones. Es compatible con los índices v1 de Rust y Blood.
- Preferencias: `~/.config/tokenbroken-blood/view.json` (respeta `XDG_CONFIG_HOME`).
- Instalación: `$XDG_DATA_HOME/tokenbroken-blood` (respeta `XDG_DATA_HOME`).
- Catálogo de tarifas: `assets/rates.json` en la raíz o el instalado. Para probar otro catálogo, usa `TOKENBROKEN_RATES=/ruta/tarifas.json ./run-native.sh`. El lanzador instalado fija su propia ruta.
- Rutas alternativas de agentes: `CODEX_HOME`, `PI_CODING_AGENT_DIR`, `PI_CODING_AGENT_SESSION_DIR`, `TOKENBROKEN_OMP_SESSION_DIR`, `OPENCODE_DATA_DIR`, `ANTIGRAVITY_DATA_DIR`, `T3CODE_HOME` y `HERMES_HOME`.
- Índice alternativo de solo lectura: se pasa como argumento al panel o después de `--summary`.

Las bases SQLite de los agentes se abren en modo de solo lectura. Si falla la lectura de una fuente conocida se conserva su última versión en la caché y los errores se cuentan en la salida de diagnóstico.

## Compilar y probar

```sh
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

La variante experimental WGPU (`./scripts/build-ui.sh` y `./.blood/panel`) se conserva solo para comparar; no forma parte del instalador ni de esta documentación de uso.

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

Las dos pruebas responden a preguntas distintas. Para estimar la memoria en reposo, usa la medición del 28 de diciembre. Para comparar el tiempo hasta que aparece la ventana, usa la prueba original. Las dos parten de una caché ya creada. Ninguna mide cuánto tarda Blood en importar por primera vez todo el historial.


### Consumo en reposo del 28 de diciembre de 2026

**Blood usó 2,6 MiB más de RAM proporcional que Rust normal y 12,0 MiB más que Rust optimizado.** El PSS reparte las páginas compartidas entre los procesos que las usan. El RSS las cuenta completas en cada proceso.

| Configuración | RSS | PSS | PSS anónimo | CPU en 2 s (ticks, mediana) | VRAM detectada por proceso |
| --- | ---: | ---: | ---: | ---: | --- |
| Rust + FLTK | 81,6 MiB | 61,0 MiB | 51,5 MiB | 5 | Ninguna |
| Rust + FLTK optimizado | 71,3 MiB | **51,6 MiB** | 43,0 MiB | 1 | Ninguna |
| Blood + GTK4/Cairo | 100,2 MiB | 63,6 MiB | **40,5 MiB** | 0 | Ninguna |

Blood tuvo el menor PSS anónimo, unos 11 MiB por debajo de Rust normal. Las dos configuraciones de Rust usaron el mismo binario de lanzamiento. La optimizada aplicó los ajustes de glibc del lanzador de Blood (`MALLOC_TRIM_THRESHOLD_=0` y `MALLOC_MMAP_THRESHOLD_=131072`). FLTK siguió a cargo del dibujo en ambas.

Se hicieron tres ejecuciones por configuración en Hyprland, con copias de las cachés precalentadas, 517 sesiones, vista en columnas y métrica Tokens. La tabla muestra la mediana de las tres ejecuciones. En cada una se esperaron 2,5 s y se tomó la mediana de cuatro lecturas de `smaps_rollup` separadas 0,5 s. Se midió la CPU con `/proc/<pid>/stat` a 100 ticks por segundo. La ventana flotante midió 1251 × 940 en siete ejecuciones, 1349 × 766 en una de Rust normal y 1252 × 940 en una de Rust optimizado. Estas diferencias y el cambio de vista limitan la comparación con la prueba original.

#### Memoria de vídeo y redimensionamiento

En la GeForce GTX 1060 de 6 GB, `nvidia-smi` no mostró ninguno de los tres procesos de la tabla. En dos pruebas separadas de Blood con OpenGL y ventana de 931 × 1002, sí registró **27 MiB de VRAM** por ejecución. Estas mediciones excluyen el consumo del compositor.

Con Cairo, el PSS pasó de 61,87 MiB a 65,36 MiB tras 120 redimensionamientos y bajó a 63,77 MiB después de 20 s en reposo. GDK emitió avisos de sincronización de fotogramas. La prueba fue breve y no permite descartar fugas a largo plazo.

### Cómo medir la memoria de Blood en Linux

Compila con `./build.sh` y abre `./run-native.sh` una vez para crear el índice. Cierra la ventana cuando termine la importación. Desde la raíz del repositorio, ejecuta este bloque y deja el panel en reposo.

```sh
./run-native.sh &
pid=$!
sleep 2.5
for muestra in 1 2 3 4; do
    awk '/^(Rss|Pss|Pss_Anon|Pss_File):/ {printf "%s %.2f MiB  ", $1, $2 / 1024}
         END {print ""}' "/proc/$pid/smaps_rollup"
    sleep 0.5
done
```

Cada línea corresponde a una lectura del proceso de la interfaz. Si la ventana aún estaba cargando, repite el muestreo cuando se estabilice. Para comparar configuraciones, mantén iguales el historial, la vista, el tamaño de ventana y las demás aplicaciones abiertas. Calcula la mediana de cada columna y repite el procedimiento en tres arranques. Compara las medianas de esos tres resultados.

### Metodología de la prueba original

- Misma instantánea de historiales y catálogo de tarifas para las tres ejecuciones.
- Cachés precalentadas (lectura incremental; el arranque mide interfaz + consulta, no importación completa).
- Ventana acoplada de 1251×1362, historial completo, disposición en columnas, métrica Coste y orden por Tokens descendente.
- Arranque: tiempo desde el lanzamiento del proceso hasta que Hyprland registra la ventana mapeada, con sondeo cada 20 ms.
- Memoria: mediana de cuatro muestras de `/proc/<pid>/smaps_rollup` separadas 0,5 s, tomadas tras 2,5 s en reposo. RSS y PSS en MiB.
- Blood usa `GSK_RENDERER=cairo`. Blood y «Rust optimizado» aplican los dos ajustes de glibc anteriores. Las dos variantes de Rust dibujan con FLTK.
- Sin GPU dedicada en uso (`nvidia-smi` no muestra proceso); Blood no reportó VRAM detectada.

### Resultados de la prueba original

| Versión | RSS | PSS | PSS anónimo | PSS archivo | VRAM | Arranque |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust normal | 94,9 MiB | 74,3 MiB | 64,7 MiB | 6,0 MiB | — | 102 ms |
| Rust optimizado | 75,2 MiB | 54,3 MiB | 44,7 MiB | 6,0 MiB | — | 104 ms |
| **Blood + Cairo** | 101,2 MiB | **63,4 MiB** | **39,4 MiB** | 20,8 MiB | Ninguna | 465 ms |

Tamaño de los ejecutables:

| Ejecutable | Bytes | MiB |
| --- | ---: | ---: |
| `target/release/tokenbroken` (Rust) | 4.226.744 | 4,03 |
| `.blood/native` (Blood) | 1.190.920 | 1,14 |

El ejecutable gráfico de Blood ocupa un 71,8 % menos. La comparación excluye la consola de Blood, las bibliotecas dinámicas, los recursos y el índice SQLite.

### Interpretación de la prueba original

- **PSS:** Blood usa 63,4 MiB frente a 74,3 MiB de Rust normal (14,7 % menos) y 54,3 MiB de Rust optimizado (16,8 % más, 9,1 MiB de diferencia).
- **Memoria anónima:** Blood necesita 39,4 MiB, menos que Rust normal (64,7) y que Rust optimizado (44,7). Blood tiene un PSS de archivos mayor, que incluye bibliotecas compartidas de GTK4/Libadwaita (20,8 MiB frente a 6,0 MiB de Rust).
- **RSS:** Blood marca 101,2 MiB porque incluye bibliotecas compartidas que el kernel puede recuperar; el PSS es la medida más justa para comparar y deja a Blood entre las dos configuraciones de Rust.
- **VRAM:** ninguna detectada por proceso. El dibujo Cairo se hace en CPU; la variante WGPU anterior sí reservaba memoria de vídeo.
- **Arranque:** Blood tarda unos 465 ms frente a 102-104 ms (4,5 veces más). La medición incluye la consulta y la inicialización de la interfaz. No se cronometró cada etapa por separado.
- **Consumo en reposo:** ambos procesos midieron 0 ticks de CPU durante la observación.

## Límites y trabajo futuro

- Para localizar el origen de la diferencia de arranque falta medir por separado la lectura del índice, la construcción del informe y la creación de la ventana.
- El PSS anónimo de Blood fue menor en ambas pruebas. Para cuantificar la memoria privada habría que medir también las páginas privadas de cada proceso.
- La interfaz se probó sobre Hyprland; otros compositores Wayland y X11 deberían funcionar por ser GTK4 estándar, pero no se han verificado en este equipo.
- La exportación CSV se apoya en el selector de archivo del escritorio; el contenido y las reglas de exportación están cubiertos por pruebas automáticas.

## Referencias

- [`uso.md`](uso.md): uso y funcionalidades de Tokenbroken Blood.
- [`README.md`](../README.md): instalación rápida y ejemplo de consulta en Blood.
- [`package.blood`](../package.blood): dependencias y fuentes C que integra la compilación.
