# Automatiza un jardín

Este tutorial lo junta todo en una automatización. Cada segundo el grafo lee el informe
JSON de un sensor de suelo y guarda la humedad en una variable. Cuando el suelo está
demasiado seco, enciende una bomba, riega en tres pulsos cortos, cuenta el riego y
apaga la bomba. Usas un temporizador, JSON, una condición, un bucle, contadores y
variables. Lleva unos veinte minutos.

Debes haber hecho [Toma decisiones con condiciones](../make-decisions/),
[Lee valores de JSON](../read-json/) y
[Reacciona al tiempo y a los eventos](../time-and-events/), o dominar lo que cubren.

<h2 id="the-plan">El plan</h2>

| Parte | Nodos |
| --- | --- |
| Un sensor simulado que controlas con dos botones | **Manual**, **Escribir variable** |
| Leer el sensor cada segundo | **Con temporizador**, **Leer variable**, **Leer JSON**, **Leer entero JSON** |
| Decidir si regar | **Menor**, **Rama** |
| Regar en pulsos y contar | **Incrementar contador**, **Bucle por rango**, **Esperar** |

Un jardín real recibiría el informe de un [mensaje MQTT](../mqtt/) o de una
[petición HTTP](../call-an-http-api/) en lugar de una variable; el resto del grafo no
cambia.

<h2 id="declare-the-variables">Declara las variables</h2>

| Nombre | Tipo | Valor inicial |
| --- | --- | --- |
| `Sensor reading` | **Texto** | `{"sensor": "bed-1", "moisture": 45}` |
| `Moisture` | **Entero** | `45` |
| `Pump on` | **Booleano** | `false` |
| `Waterings` | **Entero** | `0` |
| `Pulses` | **Entero** | `0` |

<h2 id="simulate-the-sensor">Simula el sensor</h2>

1. Coloca [**Manual**](../nodes/core/on-manual/1/) llamado `Soil dries out` y conéctalo
   con un [**Escribir variable**](../nodes/core/set-variable/1/) que escribe
   `{"sensor": "bed-1", "moisture": 18}` en `Sensor reading`.
2. Coloca `Rain falls`, que escribe `{"sensor": "bed-1", "moisture": 70}`.

<!-- tutorial-graph: garden-sensor plant-watering -->

<h2 id="read-it-every-second">Léelo cada segundo</h2>

1. Coloca [**Con temporizador**](../nodes/core/on-timer/1/), llamado `Every second`. Su
   intervalo es de un segundo por defecto.
2. Lee `Sensor reading` con [**Leer variable**](../nodes/core/get-variable/1/),
   interprétalo con [**Leer JSON**](../nodes/org.orange.json/parse/1/) y lee `moisture`
   con [**Leer entero JSON**](../nodes/org.orange.json/read-int/1/). Usa `100` como
   valor alternativo, para que un informe roto se lea como suelo húmedo y nunca
   encienda la bomba.
3. Conecta el temporizador con un **Escribir variable**, `Keep moisture`, que guarda el
   número en `Moisture`.

<!-- tutorial-graph: garden-timer plant-watering -->

<h2 id="decide">Decide</h2>

1. Compara la humedad con `30` usando [**Menor**](../nodes/org.orange.math/less/1/).
2. Continúa desde `Keep moisture` hasta una [**Rama**](../nodes/core/branch/1/),
   `Too dry?`.
3. En **falso**, pon `Pump on` en `false` (`Pump stays off`).
4. En **verdadero**, pon `Pump on` en `true`.

<!-- tutorial-graph: garden-decision plant-watering -->

<h2 id="water-in-pulses">Riega en pulsos</h2>

1. Después de `Pump on`, añade [**Incrementar contador**](../nodes/core/increment-counter/1/)
   para `Waterings`.
2. Continúa hasta [**Bucle por rango**](../nodes/core/for-range/1/), llamado
   `Water in 3 pulses`, con [**start**](../nodes/core/for-range/1/#port-start) `0` y
   [**end**](../nodes/core/for-range/1/#port-end) `3`. Su
   [**body**](../nodes/core/for-range/1/#port-body) se ejecuta tres veces.
3. En **body**, incrementa `Pulses` y después [**Esperar**](../nodes/core/wait/1/)
   200 ms para que el agua empape.
4. En [**completed**](../nodes/core/for-range/1/#port-completed), pon `Pump on` en
   `false`.

<!-- tutorial-graph: plant-watering -->

<h2 id="run-it">Ejecútalo</h2>

1. Pulsa **Ejecutar**. Cada segundo se vuelve a leer `Moisture`; con 45 no pasa nada.
2. Dispara `Soil dries out`. En menos de un segundo `Pump on` pasa a `true`, `Pulses`
   sube tres, `Pump on` vuelve a `false` y `Waterings` aumenta. Mientras el suelo siga
   seco, vuelve a regar cada segundo.
3. Dispara `Rain falls`. `Moisture` vale 70 y el riego se detiene.

<h2 id="make-it-yours">Hazlo tuyo</h2>

- **Riega con menos frecuencia.** Sube el intervalo del temporizador a un minuto en
  **Propiedades**.
- **Conecta un sensor real.** Sustituye los dos botones y la variable por
  [**Al mensaje MQTT**](../nodes/org.orange.net/mqtt-message/2/), como en
  [Envía y recibe mensajes MQTT](../mqtt/), y publica el estado de la bomba en lugar de
  solo guardarlo.
- **Ejecútalo sin el editor.** Carga el grafo desde tu propio programa con
  [Ejecuta un grafo desde Rust](../run-a-graph-from-rust/), o desde la terminal con
  `orange run`.

<h2 id="what-you-built">Qué construiste</h2>

Una automatización completa: un horario inicia el trabajo, el JSON trae los datos, una
condición elige qué hacer, un bucle repite una acción y las variables guardan un estado
que puedes ver y probar. Todo grafo más grande está hecho de estas mismas piezas.
