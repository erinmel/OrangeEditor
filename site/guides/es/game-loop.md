# Ejecuta grafos en un bucle de juego

Un juego, una simulación o una herramienta 3D ya tienen un bucle que lee la entrada,
actualiza el mundo y dibuja un fotograma. Esta guía pone los grafos dentro de ese bucle:
el host los ejecuta solo cuando tu bucle lo pide, en tu hilo, y dos nodos propios dejan
que un grafo mueva objetos de tu escena y reaccione a las teclas. Así el diseño cambia
el comportamiento en el editor mientras el programa sigue igual.

El código es
[`examples/game_loop.rs`](@source/app/crates/platform/orange-host/examples/game_loop.rs),
que la integración continua compila y ejecuta. Pruébalo desde la raíz del repositorio:

```sh
cargo run -p orange-host --example game_loop --locked
```

Muestra el cubo subiendo media unidad cada vez que el jugador simulado pulsa espacio.

<h2 id="own-the-scene-in-your-program">La escena es de tu programa</h2>

La escena sigue siendo tuya. Los grafos solo llegan a ella mediante los nodos que les
das, así que no pueden tocar nada más. Aquí es una lista de posiciones y los grafos que
escuchan las teclas; en un motor real sería tu almacén de entidades o tu grafo de escena.

<!-- snippet: app/crates/platform/orange-host/examples/game_loop.rs scene -->

[`Listeners`](@shared/api/orange_sdk/struct.Listeners.html) guarda un manejador de
disparo por cada grafo que usa el disparador y olvida los grafos que se cierran.

<h2 id="give-graphs-nodes-for-it">Da a los grafos nodos para ella</h2>

Un [`ServicePackage`](@shared/api/orange_sdk/struct.ServicePackage.html) añade nodos al
host. Cada nodo tiene una definición, que es lo que muestra el editor, y una
implementación en Rust:

- Una acción, [`ServiceNode`](@shared/api/orange_sdk/trait.ServiceNode.html), recibe
  sus entradas de datos en el orden declarado y devuelve sus salidas. `Move object` suma
  un desplazamiento a la posición de un objeto y devuelve la nueva altura.
- Un disparador, [`ServiceSource`](@shared/api/orange_sdk/trait.ServiceSource.html),
  empieza cuando se abre un grafo y lo dispara mediante un
  [`Emitter`](@shared/api/orange_sdk/struct.Emitter.html). `On key` se dispara con el
  nombre de la tecla.

<!-- snippet: app/crates/platform/orange-host/examples/game_loop.rs nodes -->

Un fallo devuelto por `run` sigue la ruta **Falló** del nodo en el grafo, así que una
entrada incorrecta nunca detiene tu programa. El mismo paquete puede compilarse como
[complemento](../custom-nodes/) para que otros programas también lo carguen.

<h2 id="create-the-host-without-threads">Crea el host sin hilos</h2>

[`HostOptions::effect_workers`](@shared/api/orange_host/struct.HostOptions.html) en `0`
significa sin hilos en segundo plano: el host trabaja en los grafos solo dentro de
[`Host::pump`](@shared/api/orange_host/struct.Host.html#method.pump), en el hilo que lo
llama. Tus nodos se ejecutan entre fotogramas y nunca compiten con el resto del
programa.

<!-- snippet: app/crates/platform/orange-host/examples/game_loop.rs host -->

<h2 id="load-or-build-the-graph">Carga o construye el grafo</h2>

Normalmente alguien dibuja el grafo en el editor y tú abres el archivo guardado, como en
[Ejecuta un grafo desde Rust](../run-a-graph-from-rust/). Tu paquete también debe estar
en el host del editor, para que `Move object` y `On key` aparezcan en **Nodos**: consulta
[Integra el editor](../egui/).

También puedes construir un grafo en código con las mismas operaciones que usa el
editor. Cada paso se comprueba, y `problems` informa de lo que mostraría **Problemas**:

<!-- snippet: app/crates/platform/orange-host/examples/game_loop.rs graph -->

<h2 id="pump-once-per-frame">Bombea una vez por fotograma</h2>

En cada fotograma, entrega la entrada a tus fuentes, llama a `pump`, lee lo que cambió y
dibuja:

<!-- snippet: app/crates/platform/orange-host/examples/game_loop.rs loop -->

`pump` trabaja unos milisegundos como mucho y después devuelve cuándo quiere volver a
ejecutarse: `Some(Duration::ZERO)` si queda trabajo, el tiempo hasta el siguiente
temporizador o **Esperar**, o `None` si ningún grafo lo necesita. Un bucle que duerme
entre fotogramas puede usarlo para despertar antes; un juego que dibuja cada fotograma
puede ignorarlo.

<h2 id="choose-threads-or-the-loop">Elige hilos o el bucle</h2>

| | Trabajadores de efectos (predeterminado) | `effect_workers: 0` y `pump` |
| --- | --- | --- |
| Dónde se ejecutan los nodos | Hilos en segundo plano | Tu hilo, dentro de `pump` |
| Nodos lentos | Se ejecutan en paralelo | Retrasan el fotograma |
| Estado compartido | Necesita bloqueos | Solo se toca entre fotogramas |
| Encaja con | Servidores, automatización, herramientas | Juegos, simulaciones, el navegador |

Los grafos en vivo de esta documentación usan el bucle: en un navegador no hay hilos, así
que cada fotograma de animación bombea el host. Deja los nodos que esperan a la red en
un host con trabajadores, o haz que vuelvan enseguida e informen después mediante un
disparador.
