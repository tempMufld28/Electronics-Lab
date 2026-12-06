# Guía de uso

Esta guía describe la versión actual del simulador. La aplicación todavía está en desarrollo: algunas opciones visibles son prototipos y no realizan mediciones eléctricas reales.

## Iniciar la aplicación

Se necesita una instalación estable de Rust y Cargo. En una terminal, desde la carpeta del proyecto, ejecuta:

```sh
cargo run
```

La primera compilación descarga las dependencias declaradas en `Cargo.toml`. La ventana se abre con un tamaño inicial de 1360 × 860 píxeles y un mínimo de 960 × 640; usa siempre el tema oscuro.

## Menú principal

La aplicación abre en esta pantalla. **Ir al esquemático** continúa el circuito actual. Puedes volver con **Menú principal** en la barra superior.

- **Archivo** permite crear, guardar, guardar como, abrir, elegir una carpeta de trabajo y exportar imágenes.
- **Editar** incluye deshacer con **Ctrl+Z**.
- **Cuadrícula** alterna entre líneas, puntos y cuadrícula oculta.
- **Circuitos de ejemplo** carga un circuito LED básico o dos LED en serie.
- **Ver** cambia entre Esquemático y Simulación. El botón **Menú principal** vuelve a la pantalla de inicio.

## Crear un circuito

1. Busca un elemento en el panel **Componentes**. La búsqueda revisa nombres, categorías y subsecciones. El catálogo mantiene el orden del TXT y abre inicialmente **Salidas → LED**.
2. Haz clic en una pieza para ver el símbolo y su función. Pulsa **Seleccionar para colocar** y luego haz clic en la cuadrícula.
3. Haz clic en la cuadrícula para colocarlo. También puedes pulsar **Colocar** en su fila de **Seleccionados** y luego hacer clic en la cuadrícula, o arrastrarlo desde el catálogo o la lista.
4. Arrastra los componentes colocados para moverlos.
5. Para dibujar un cable, activa **Conectar terminales** o empieza desde un pin. Los clics sobre la cuadrícula añaden esquinas de 90° sin terminar el cable. Termina al conectar otro pin, con clic derecho en el punto final o con **Terminar cable**. También puedes arrastrar de un pin a otro. Cada extremo muestra un terminal. Al mover o girar un componente, sus cables siguen unidos a los pines.
6. Haz clic sobre un tramo de cable para seleccionarlo y arrástralo para cambiar su ruta; los extremos conectados a pines permanecen anclados. Un extremo ya conectado solo se puede volver a conectar a otro pin. Haz clic en un espacio vacío para deseleccionar el cable. Con clic derecho puedes cambiar su color o eliminarlo.
7. Gira la rueda del ratón sobre la cuadrícula para acercar o alejar alrededor del cursor. El control **Cuadrícula** cambia el espaciado; el menú principal cambia el estilo entre líneas, puntos u oculto. El selector **Cable** ofrece azul, naranja y verde.
8. Las herramientas de medición están en el catálogo de componentes. Haz clic derecho en Osciloscopio, Voltímetro o Amperímetro y elige **Abrir** para mostrar su ventana.

En **Esquemático**, arrastra desde un espacio vacío para seleccionar varias piezas; luego arrastra cualquiera de las seleccionadas para mover el grupo junto con sus cables. **Backspace** elimina la selección. **Ctrl+X**, **Ctrl+C** y **Ctrl+V** cortan, copian y pegan piezas seleccionadas con sus cables. Haz clic derecho sobre un componente para editar su valor, girarlo 90° en sentido horario o eliminarlo. Usa **Ctrl+Z** para deshacer cambios del esquemático.

## Simulación disponible

Pulsa **Iniciar simulación** para abrir la pestaña **Simulación** con una copia independiente del esquemático. Ahí puedes activar interruptores y observar los LED; la pestaña **Esquemático** sigue disponible para editar el original sin cambiar la copia. **Actualizar simulación** vuelve a copiar el esquemático actual y reinicia los cambios de interruptores de la copia.

El modelo es una indicación idealizada para una fuente de corriente continua, resistencias, interruptores/pulsadores y LED: busca rutas cerradas y revisa la orientación de cada LED. Puede mostrar encendidos varios LED conectados en serie si todos están orientados en el sentido de la corriente.

Para los circuitos compatibles, la simulación calcula y muestra la tensión de corriente continua junto al nombre de cada pieza. Los símbolos mantienen su huella relativa a la cuadrícula y se escalan junto con ella al acercar o alejar. Los componentes adicionales del catálogo pueden colocarse, pero no por eso quedan simulados.

## Guardar, abrir y exportar

- **Guardar como…** permite elegir la ubicación de un circuito JSON.
- **Guardar** actualiza el archivo abierto; si aún no se ha guardado, abre el diálogo de guardado.
- **Abrir…** carga un circuito JSON.
- **Exportar esquemático PNG** guarda una imagen PNG del circuito.

El archivo JSON guarda la lista de componentes, sus propiedades, posición, rotación y los cables. Los circuitos guardados antes de añadir la rotación se abren con sus componentes en posición horizontal. La imagen PNG es una representación visual del esquemático, no un archivo editable del circuito.

## Paneles y opciones en desarrollo

- **Simulación** contiene una copia independiente del esquemático, con interruptores interactivos y estado visual de los LED.
- **Osciloscopio** y **Voltímetro / amperímetro** abren ventanas de interfaz, y el voltímetro muestra la tensión entre sus dos terminales en circuitos de CC compatibles.
- Las herramientas de edición y visualización están en la barra superior. La selección múltiple y los atajos para cortar, copiar y pegar funcionan en el esquemático; las opciones de cuadrícula y los circuitos de ejemplo están en el menú principal.

## Solución de problemas

- Si Cargo informa un error al descargar dependencias, revisa la conexión a Internet y vuelve a ejecutar `cargo run`.
- Si no abre un archivo, comprueba que sea un circuito JSON válido creado con una versión compatible de la aplicación.
- Si no se enciende un LED, revisa que estés en la pestaña **Simulación**, que haya una fuente DC, una ruta de cables cerrada, un interruptor activado y la polaridad correcta. Recuerda que la simulación es simplificada.

## Circuitos lógicos

Desde el menú principal, abre **Circuitos lógicos**. Cambia los nombres de las entradas y usa **Añadir canal** o **Quitar último canal** para ajustar la cantidad.

- Para partir de un circuito, elige una pieza del catálogo y haz clic en la cuadrícula o arrástrala desde **Seleccionados**. Mueve la pieza arrastrando su cuerpo. Para cablearla, pulsa el pin verde de un canal o una compuerta anterior y luego el pin blanco de destino. Elige la **Salida** y abre **Tablas de verdad**. Pulsa **Generar tabla del circuito**.
- Para partir de una tabla, abre **Tablas de verdad** y pulsa **Nueva tabla editable**, marca las filas cuya salida debe valer 1 y pulsa **Reemplazar circuito con esta tabla**.
- Para reutilizar el circuito, escribe un nombre y pulsa **Crear chip del circuito**. Encontrarás la pieza en **Mis chips**, con un pin por canal y una salida.
- **Guardar circuito** y **Abrir circuito** trabajan con archivos lógicos JSON. Desde la tabla puedes exportar una imagen SVG.

- En **Tablas de verdad**, cada canal ocupa una columna. Haz clic en una celda de **Salida** para alternar entre 0 y 1.
- En el esquemático, arrastra desde el fondo para seleccionar un grupo. **Editar** permite deshacer, cortar, copiar, pegar, eliminar y rotar. También puedes usar Ctrl+Z, Ctrl+X, Ctrl+C, Ctrl+V y Retroceso.
- Haz clic derecho sobre una compuerta y ajusta **Entradas**. Cada pin adicional empieza en 0 hasta que lo conectes. NOT tiene una entrada y los chips conservan los pines de su definición.
- Durante el cableado, haz clic en la cuadrícula para fijar esquinas. Con clic derecho sobre el cable puedes cambiar su color, añadir una esquina o restablecer el pin a 0. Arrastra una esquina para cambiar su posición.
- **Iniciar simulación** abre una copia del circuito. Activa o desactiva cada canal en **Señales** para observar el resultado. **Actualizar simulación** toma una nueva copia del esquemático y pone las entradas en 0.

## Recorrer circuitos y probar la ALU

Activa **Mover vista** en el esquemático electrónico o en el lógico y arrastra con el botón izquierdo. Desactiva la herramienta para volver a editar. La rueda acerca y aleja alrededor del cursor.

En **Circuitos lógicos → Circuitos de ejemplo → ALU de 1 bit**, pulsa **Iniciar simulación**. Los canales **S1** y **S0** eligen la operación.

| S1 S0 | Operación | Salida con Bandera activada |
| --- | --- | --- |
| 00 | A AND B | 0 |
| 01 | A OR B | 0 |
| 10 | A + B + Entrada C | Acarreo |
| 11 | A − B − Entrada C | Préstamo |

Con **Bandera** desactivada, la salida muestra el bit de resultado. Para probar el acarreo, selecciona suma, activa A y B y deja Entrada C en 0. El resultado es 0 y el acarreo es 1.
