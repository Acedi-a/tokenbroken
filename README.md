# Tokenbroken Blood

¿Cuánto te costaría por API el trabajo de tus agentes de código? Tokenbroken Blood lee los historiales locales de **Codex, Pi, Oh My Pi, Antigravity, OpenCode, Command Code y Hermes Agent**. Puedes comparar tokens, sesiones y costes en el escritorio de Linux o consultar un resumen desde la terminal.

Esta rama (`blood-version`) contiene la versión experimental en **Blood**. Usa GTK4 y Libadwaita para la interfaz, Cairo para las gráficas y SQLite para su propio índice. Puedes instalarla junto a la versión de Rust de `main`. Para compilar y usar Blood no necesitas Rust ni Cargo.

[Guía de uso](docs/uso.md) · [Arquitectura](docs/tokenbroken-blood.md#arquitectura) · [Pruebas](docs/tokenbroken-blood.md#compilar-y-probar) · [Rendimiento frente a Rust](docs/tokenbroken-blood.md#rendimiento)

## Clonar esta versión

```sh
git clone --branch blood-version --single-branch --depth 1 https://github.com/Acedi-a/tokenbroken.git tokenbroken-blood
cd tokenbroken-blood
```

Para usar la versión Rust, clona la [rama principal](https://github.com/Acedi-a/tokenbroken/tree/main) en otro directorio.

## Organización del proyecto

| Ruta | Contenido |
| --- | --- |
| [src/main.blood](src/main.blood) | Entrada de la consola |
| [src/history/](src/history/) | Descubrimiento de historiales, lectores e índice local |
| [src/usage/](src/usage/) | Tarifas, filtros, agrupaciones e informes |
| [src/ui/](src/ui/) | Panel GTK, gráficas, preferencias y exportación CSV |
| [src/ffi/](src/ffi/) | Integración en C con GTK, Cairo y SQLite |
| [assets/](assets/) | Iconos y catálogo de tarifas |
| [scripts/](scripts/) | Generación del catálogo y prototipo WGPU |
| [tests/](tests/) | Pruebas de integración con historiales temporales |

Las pruebas unitarias `*_tests.blood` se guardan junto a los módulos que verifican. Ejecuta los comandos de compilación y prueba desde la raíz del repositorio.

## Instalación en Linux x86-64

Necesitas el compilador Blood (probado con 0.0.25), Clang, Git, las bibliotecas de desarrollo de GTK4, Libadwaita 1.5 o posterior, SQLite con JSON, Cairo y Pango. Para leer sesiones comprimidas de Codex se usa `zstd`.

Si ya tienes Blood, en Arch Linux o CachyOS puedes instalar el resto con este comando.

```sh
sudo pacman -S --needed clang git gtk4 libadwaita sqlite cairo pango zstd
```

Desde la raíz de la rama `blood-version`, compila e instala para tu usuario. En un equipo nuevo, descarga primero las dependencias fijadas en [package.lock](package.lock) con `blood pkg fetch`.

```sh
blood pkg fetch
./install.sh
~/.local/bin/tokenbroken-blood
```

También puedes abrir **Tokenbroken Blood** desde el menú de aplicaciones. Para actualizar, repite la instalación con el código nuevo. Para consultar los totales sin abrir la ventana, ejecuta `~/.local/bin/tokenbroken-blood --summary`.

### Probar sin instalar

```sh
./build.sh
./tokenbroken --summary
./run-native.sh
```

## Del consumo total a una sesión

1. Elige **Coste** y los últimos **7 días**. Agrupa por proyecto y ordena por importe para localizar el que más gastó.
2. Pulsa **Ver** en ese proyecto y agrupa por modelo. Pulsa un importe para revisar cuánto corresponde a entrada, salida y caché.
3. Abre **Gráfica** y selecciona una barra para consultar las sesiones de ese día. En **Mapa** puedes explorar los modelos por proveedor o agente.
4. Usa **Exportar CSV** para guardar todas las páginas con los filtros y el orden actuales.

**Cómo interpretar el coste.** La aplicación prioriza el importe registrado, después la estimación del agente y por último el [catálogo de tarifas](assets/rates.json). Los registros sin precio quedan fuera de la suma. Usa **Sin tarifa** para identificarlos antes de comparar proyectos. El total es una referencia del coste equivalente de API y puede diferir de tu factura.

## Datos locales

La primera lectura crea `~/.cache/tokenbroken-blood/history-v1.sqlite`. Al pulsar **Actualizar** o volver a abrir la aplicación, Blood reutiliza los registros sin cambios. El índice guarda rutas, identificadores y métricas de uso sin copiar el contenido de las conversaciones. Las preferencias se guardan en `~/.config/tokenbroken-blood/view.json`.

Consulta las [rutas configurables](docs/tokenbroken-blood.md#datos-y-rutas) para cambiar el origen de los historiales o abrir un índice existente en modo de solo lectura.

## Rendimiento

Con **517 sesiones** y la caché ya creada, Blood registró **63,6 MiB de memoria proporcional (PSS)** en reposo. En la misma prueba, Rust con FLTK registró 61,0 MiB y Rust con ajustes de glibc, 51,6 MiB. El PSS reparte la memoria compartida entre los procesos que la usan.

En una prueba anterior, la ventana de Blood apareció en **465 ms** frente a 102–104 ms en Rust. Esa prueba también usó una caché preparada. La primera importación de historiales queda fuera de esos tiempos.

La [guía de rendimiento](docs/tokenbroken-blood.md#rendimiento) detalla las condiciones, el uso de CPU y vídeo, el tamaño de los ejecutables y cómo medir la memoria en tu equipo.

## Créditos

La lectura de formatos de Codex, OpenCode y Antigravity toma como referencia [T3 Code](https://github.com/pingdotgg/t3code/tree/bf6c5dfd556b7ff9556eb730f1d686d7de12646b). Los iconos de Codex, Pi, OpenCode y Antigravity proceden de sus recursos de contexto; su licencia está en [assets/T3-LICENSE](assets/T3-LICENSE). Los iconos de Command Code y Hermes proceden de sus aplicaciones. El de Oh My Pi es el [favicon de su sitio oficial](https://omp.sh/favicon-180x180.png).

Los logotipos de proveedores proceden de [Lobe Icons](https://github.com/lobehub/lobe-icons) (`@lobehub/icons-static-svg` 1.106.0); el aviso está en [assets/providers/LOBE-LICENSE](assets/providers/LOBE-LICENSE).
