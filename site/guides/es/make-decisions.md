# Toma decisiones con condiciones

En este tutorial construyes un termostato: dos botones cambian una temperatura y el
grafo enciende la calefacción cuando hace demasiado frío y la apaga cuando ya hace
suficiente calor. Conoces [**Rama**](../nodes/core/branch/1/), que elige uno de dos
caminos de ejecución, y una comparación que le da una respuesta de sí o no. Lleva unos
diez minutos.

Debes saber colocar nodos, conectarlos y disparar un disparador. Si no, empieza por
[Cuenta las pulsaciones de un botón](../count-button-presses/).

<h2 id="declare-the-variables">Declara las variables</h2>

1. Abre el editor con un grafo vacío:

   ```sh
   cargo run -p orange-desktop --locked
   ```

2. En **Variables**, añade `Temperature` con el tipo **Entero** y el valor inicial `20`.
3. Añade `Heating` con el tipo **Booleano** y el valor inicial `false`.

<h2 id="add-the-two-buttons">Añade los dos botones</h2>

1. Coloca [**Manual**](../nodes/core/on-manual/1/) y llámalo `Warmer`. Conéctalo con
   [**Incrementar contador**](../nodes/core/increment-counter/1/), llamado
   `Add a degree`, con `Temperature` como variable.
2. Haz lo mismo para `Colder` con
   [**Decrementar contador**](../nodes/core/decrement-counter/1/), llamado
   `Take a degree`.

Pulsa **Ejecutar** bajo el grafo, luego **Disparar** en `Warmer` y `Colder`, y mira
cómo cambia `Temperature` en **Variables**:

<!-- tutorial-graph: thermostat-buttons thermostat-with-branch -->

<h2 id="ask-a-question">Haz una pregunta</h2>

Una condición es un valor de datos de tipo **Booleano**: `true` o `false`. Los nodos de
comparación la obtienen de dos números.

1. Coloca [**Leer variable**](../nodes/core/get-variable/1/) y elige `Temperature`.
2. Coloca [**Menor**](../nodes/org.orange.math/less/1/), llámalo `Below 19?`, conecta
   [**value**](../nodes/core/get-variable/1/#port-value) de **Leer variable** con su
   [**a**](../nodes/org.orange.math/less/1/#port-a) y pon
   [**b**](../nodes/org.orange.math/less/1/#port-b) en `19` en **Propiedades**.
3. Coloca [**Rama**](../nodes/core/branch/1/) y llámala `Too cold?`. Conecta
   [**result**](../nodes/org.orange.math/less/1/#port-result) de **Menor** con su
   [**condición**](../nodes/core/branch/1/#port-condition).
4. Conecta la **Salida** de `Add a degree` y de `Take a degree` con la **Entrada** de
   **Rama**. Una entrada admite varios cables de ejecución: el botón que se haya
   ejecutado continúa aquí.

<!-- tutorial-graph: thermostat-condition thermostat-with-branch -->

<h2 id="act-on-the-answer">Actúa según la respuesta</h2>

**Rama** tiene dos salidas de ejecución.
[**verdadero**](../nodes/core/branch/1/#port-true) se ejecuta cuando la condición es
`true` y [**falso**](../nodes/core/branch/1/#port-false) cuando no lo es. Cada vez se
ejecuta exactamente una.

1. Coloca [**Escribir variable**](../nodes/core/set-variable/1/), llámalo `Heating on`,
   elige `Heating` y pon el valor `true`. Conecta **verdadero** de **Rama** con él.
2. Coloca otro, `Heating off`, con `Heating` y `false`. Conecta **falso** con él.

<!-- tutorial-graph: thermostat-with-branch -->

<h2 id="run-it">Ejecútalo</h2>

1. Comprueba que **Problemas** está vacío y pulsa **Ejecutar**.
2. Dispara `Colder` dos veces. `Temperature` baja a 18 y `Heating` pasa a `true`.
3. Dispara `Warmer` una vez. Con 19 la respuesta a *¿menos de 19?* es no, y `Heating`
   vuelve a `false`.

Puedes probarlo en el grafo de arriba sin instalar nada.

<h2 id="what-you-built">Qué construiste</h2>

- **Una condición es un dato; una decisión es ejecución.** **Menor** calcula `true` o
  `false` cuando **Rama** lo pide; después **Rama** sigue un único camino.
- **Las comparaciones leen el valor más reciente.** **Leer variable** se ejecuta después
  de que el contador cambie, así que la rama ve la nueva temperatura.
- **Varios caminos pueden unirse.** Los dos botones comparten una decisión en lugar de
  tener dos copias.

Para más de dos resultados, usa [**Según caso**](../nodes/core/switch/1/), que elige un
camino según un valor. Varias condiciones se combinan con
[**Y**](../nodes/core/all-conditions/1/) y [**O**](../nodes/core/any-conditions/1/).
Después, [repite una acción con un bucle](../repeat-with-a-loop/).
