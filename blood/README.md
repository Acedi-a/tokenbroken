# Tokenbroken en Blood

Prototipo de consola probado con Blood 0.0.25 y el ejecutable `sqlite3` en Linux.
Lee en modo de solo lectura el último índice de Tokenbroken Rust. Calcula los tokens y sesiones por agente, unifica registros por identificadores y alias y conserva el máximo de cada categoría de tokens al combinar duplicados.

Desde la raíz del repositorio, actualiza el índice con Rust si hace falta y ejecuta el prototipo.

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

La consulta produce una línea JSON por archivo del índice v1. El proceso captura toda la salida de SQLite en memoria. La medición del binario incluye el proceso sqlite3, la decodificación, la eliminación de duplicados y el resumen. Todavía faltan la lectura directa de historiales, la actualización del índice, las tarifas y la interfaz gráfica.
