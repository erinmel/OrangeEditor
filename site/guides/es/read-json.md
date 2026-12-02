# Lee valores de JSON

La mayoría de los servicios responden en JSON. En este tutorial tomas un informe del
tiempo como texto JSON, lees la ciudad y una temperatura anidada, las guardas en
variables y das un consejo que depende de la temperatura. Conoces
[**Leer JSON**](../nodes/org.orange.json/parse/1/) y los nodos que leen un campo con un
valor alternativo. Lleva unos quince minutos.

Debes saber declarar variables y usar [**Rama**](../nodes/core/branch/1/). Si no,
empieza por [Toma decisiones con condiciones](../make-decisions/).

<h2 id="the-report">El informe</h2>

El grafo lee este texto. En una automatización real llegaría de una
[petición HTTP](../call-an-http-api/) o de un [mensaje MQTT](../mqtt/); aquí es el valor
inicial de una variable, para que puedas cambiarlo y volver a probar.

```json
{"city": "Lima", "temperature": {"now": 31.5, "unit": "C"}, "alerts": ["sun"]}
```

<h2 id="declare-the-variables">Declara las variables</h2>

En **Variables**, añade:

| Nombre | Tipo | Valor inicial |
| --- | --- | --- |
| `Report` | **Texto** | el JSON de arriba |
| `City` | **Texto** | ninguno |
| `Temperature` | **Decimal** | ninguno |
| `Advice` | **Texto** | ninguno |

<h2 id="parse-the-text-once">Interpreta el texto una vez</h2>

1. Coloca [**Leer variable**](../nodes/core/get-variable/1/) y elige `Report`.
2. Coloca [**Leer JSON**](../nodes/org.orange.json/parse/1/) y conecta **value** con su
   [**text**](../nodes/org.orange.json/parse/1/#port-text). Su
   [**result**](../nodes/org.orange.json/parse/1/#port-result) es un valor JSON que
   pueden compartir todos los lectores que quieras.

<h2 id="read-the-city">Lee la ciudad</h2>

1. Coloca [**Leer texto JSON**](../nodes/org.orange.json/read-text/1/), llámalo
   `City name` y conecta **result** de **Leer JSON** con su
   [**value**](../nodes/org.orange.json/read-text/1/#port-value).
2. En **Propiedades**, pon [**path**](../nodes/org.orange.json/read-text/1/#port-path)
   en `city` y [**fallback**](../nodes/org.orange.json/read-text/1/#port-fallback) en
   `somewhere`. El valor alternativo se usa cuando el campo falta o no es texto, así que
   un informe incorrecto nunca detiene el grafo.
3. Coloca [**Manual**](../nodes/core/on-manual/1/) llamado `Read the report` y conéctalo
   con un [**Escribir variable**](../nodes/core/set-variable/1/) para `City` cuyo
   **valor** viene de `City name`.

Selecciona un lector para ver su ruta y su valor alternativo en **Propiedades**:

<!-- tutorial-graph: weather-parse weather-from-json -->

<h2 id="read-a-nested-number">Lee un número anidado</h2>

Una ruta entra en el documento: `temperature.now` es el campo `now` dentro de
`temperature`. Las listas usan un índice, como `alerts[0]`.

1. Coloca [**Leer número JSON**](../nodes/org.orange.json/read-number/1/), llámalo
   `Temperature now`, conecta con él **result** de **Leer JSON** y pon la ruta
   `temperature.now` y el valor alternativo `0`.
2. Continúa el cable de ejecución hasta un **Escribir variable** para `Temperature` que
   tome este número.

Para números enteros usa [**Leer entero JSON**](../nodes/org.orange.json/read-int/1/), y
para `true` o `false`,
[**Leer verdadero o falso JSON**](../nodes/org.orange.json/read-bool/1/).

<h2 id="decide-on-the-value">Decide según el valor</h2>

1. Coloca [**Mayor o igual**](../nodes/org.orange.math/greater-or-equal/1/), conecta la
   temperatura con **a** y pon **b** en `30`.
2. Continúa hasta una [**Rama**](../nodes/core/branch/1/) llamada `Is it hot?` cuya
   condición sea esa comparación.
3. En **verdadero**, pon `Advice` en `Hot: stay in the shade`; en **falso**, en
   `Mild: good for a walk`.

<!-- tutorial-graph: weather-from-json -->

<h2 id="run-it">Ejecútalo</h2>

Pulsa **Ejecutar** y dispara `Read the report`. **Variables** muestra `City = Lima`,
`Temperature = 31.5` y el consejo para el calor. Detén el grafo, cambia `31.5` por `22`
en `Report`, vuelve a ejecutarlo y dispara: el consejo cambia. Quita el campo `city` y
`City` pasa a ser `somewhere`.

<h2 id="what-you-built">Qué construiste</h2>

- **Interpreta una vez, lee muchas.** Un solo **Leer JSON** alimenta a todos los
  lectores.
- **Toda lectura tiene un valor alternativo.** Los campos ausentes o de otro tipo dan el
  valor alternativo en lugar de un fallo, así que tú decides qué significa un mensaje
  incorrecto.
- **El JSON se convierte en valores con tipo.** Después de un lector, el valor es un
  **Texto** o un **Decimal** normal que entienden las comparaciones y las variables.

Después, [reacciona al tiempo y a los eventos](../time-and-events/), o une JSON,
condiciones y un bucle en [Automatiza un jardín](../automate-a-garden/).
