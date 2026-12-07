# Simulador electrónico

## Instrucciones para el chat que desarrollará el proyecto

Lee este documento antes de proponer o escribir código. Este archivo reúne las decisiones confirmadas hasta ahora y las cosas que el usuario quiere definir personalmente.

## Objetivo

Crear un simulador electrónico para aprender y experimentar con circuitos. La primera etapa se enfocará en electrónica básica. Más adelante se podrá ampliar para incluir microcontroladores.

## Decisiones confirmadas

- El proyecto se escribirá en **Rust**.
- La aplicación será de escritorio y debe funcionar en Fedora con GNOME.
- La presentación define la estructura de la interfaz y sus colores; el asistente diseñará los demás aspectos visuales.
- La paleta de tema de la presentación incluye azul `#2E6FD8`, naranja `#F26B1D`, verde `#2EA36F`, morado `#8A5CD8`, rosa `#D83F6B`, amarillo `#E3B21C`, fondo claro `#EDEBE7` y azul oscuro `#1E2B3C`.
- Se usará **egui/eframe** para la aplicación de escritorio en Rust.
- El menú y las herramientas seguirán `Estructuramenu.pptx`; el catálogo se basará en `lista_componentes_menu.txt`.
- El catálogo de componentes e instrumentos (secciones 1 a 8 del TXT) estará disponible desde el inicio; las herramientas de edición y navegación irán en la parte superior. La simulación funcional inicial cubrirá fuente DC, resistencias, interruptores y LED, y se ampliará por etapas.
- Al elegir componentes en el catálogo, se mostrarán en una lista de seleccionados desde la que se podrán arrastrar a la cuadrícula.
- El zoom se controlará exclusivamente con la rueda del ratón sobre la cuadrícula.
- Las conexiones se podrán crear tanto trazando cables entre terminales como conectando terminales que compartan puntos de la cuadrícula.
- Al iniciar un cable desde un pin se activa el cableado automáticamente; el tramo acompaña el arrastre y las conexiones siguen a los pines cuando se mueve el componente.
- Los cables también se pueden trazar desde puntos libres de la cuadrícula o desde un pin. Los clics sobre la cuadrícula añaden esquinas de 90°; la ruta termina al conectarla a otro pin, con clic derecho en el punto final o con **Terminar cable**.
- Al hacer clic derecho en un componente colocado se podrán editar sus valores.
- La simulación debe actualizar en tiempo real el encendido y apagado de componentes.
- El osciloscopio abrirá una ventana separada para mostrar resultados. El voltímetro y el amperímetro también mostrarán sus mediciones.
- La edición normal y la simulación serán modos separados: los switches solo se accionarán y los LED solo se iluminarán en una pestaña de simulación con una copia independiente del esquemático.
- El editor permite terminar una ruta de cable con clic derecho y deshacer con Ctrl+Z; la interfaz usa permanentemente el tema oscuro.
- El voltímetro se conectará con dos puntas de prueba, el amperímetro se insertará en serie y el osciloscopio usará una punta de señal con referencia a tierra.
- Las tablas de verdad se crean en el editor independiente **Circuitos lógicos**, accesible desde el menú principal.
- Se podrán guardar circuitos como JSON y exportar imágenes del esquemático y de las tablas de verdad.
- La exportación inicial guardará el esquemático en PNG y las tablas de verdad en SVG.
- Debe poder guardar circuitos en archivos y volver a abrirlos.
- El desarrollo será incremental: primero electrónica básica y, en una etapa futura, microcontroladores.

## Diseño funcional tomado de la presentación del usuario

La presentación `Estructuramenu.pptx` define la estructura funcional inicial. Úsala como referencia del flujo y las áreas de la aplicación; no la reemplaces por una interfaz de consola.

El archivo `lista_componentes_menu.txt` contiene el catálogo seccionado del menú, con subdivisiones propuestas para las familias que la presentación dejó abiertas (por ejemplo, los distintos tipos de diodos y transistores). Consúltalo junto con la presentación al implementar la biblioteca.

### Menú principal

La aplicación abre en esta pantalla. **Ir al esquemático** continúa el circuito actual. Puedes volver con **Menú principal** en la barra superior.

- Acciones para guardar, guardar como, abrir archivos y regresar a la cuadrícula.
- Selección del tipo de cuadrícula.
- Acceso a circuitos de ejemplo.

### Área de trabajo

- Cuadrícula principal para diseñar el circuito.
- Barra de herramientas con cortar, copiar, cambiar el color del cable, arrastrar, zoom y ajustar el tamaño de la cuadrícula.
- Pestañas para la cuadrícula y la simulación electrónica.
- Biblioteca de componentes con secciones, subsecciones y búsqueda.

Al seleccionar un componente, la interfaz debe mostrar una vista de cómo se ve, sus valores y un resumen de su función.

### Categorías de componentes y herramientas solicitadas

- **Fuentes de energía:** baterías, VCC, generador de CA y terminales de voltaje positivo, negativo y tierra.
- **Salida:** LED, motores, servos y displays.
- **Entrada:** interruptores, pulsadores y relevadores.
- **Semiconductores:** diodos y transistores de distintos tipos.
- **Chips:** compuertas lógicas, flip-flops, temporizador 555, amplificadores, registros y buffers.
- **Resistencias:** distintos valores y tipos, incluidas fotoresistencias y termistores.
- **Capacitores:** electrolíticos, cerámicos y otros tipos.
- **Herramientas de medición y señal:** osciloscopio, generador de señales, voltímetro, amperímetro y transformadores.

Organiza el catálogo de forma extensible para poder agregar tipos y valores. Antes de reducir o posponer categorías para una primera entrega, acuerda con el usuario qué entra en cada etapa.

## Decisiones pendientes del usuario

No inventes ni des por aprobados estos detalles. Pregunta al usuario y espera sus indicaciones antes de tomar decisiones que definan la experiencia o el alcance:

- Modelo eléctrico detallado y orden de incorporación de las familias posteriores a fuente DC, resistencias, interruptores y LED.
- Cómo se controlan las entradas durante la simulación.
- Alcance y escala de tiempo de las mediciones del osciloscopio, voltímetro y amperímetro.
- Orientación y número de terminales de los componentes. La primera cuadrícula usa dos terminales horizontales; en la simulación inicial el terminal izquierdo de la batería es positivo y el izquierdo del LED es el ánodo.

El usuario ha proporcionado una estructura inicial y un catálogo amplio en `Estructuramenu.pptx` y `lista_componentes_menu.txt`. No reduzcas el catálogo por conveniencia ni empieces con una interfaz de consola. Si faltan decisiones esenciales, presenta opciones breves y claras, y continúa solo con las partes que no dependan de esas respuestas.

## Guía de desarrollo

Cuando el usuario entregue el diseño o las especificaciones:

1. Resume lo que entendiste y señala cualquier detalle que impida implementarlo correctamente.
2. Respeta las áreas y colores de la presentación. Diseña el resto de la apariencia para escritorio GNOME sin cambiar el flujo acordado.
3. Propón una estructura modular en Rust que permita añadir componentes y funciones sin rehacer el proyecto. Mantén separadas, cuando sea adecuado, la interfaz, el modelo de circuitos, los cálculos eléctricos y la lectura/escritura de archivos.
4. Elige bibliotecas y herramientas para escritorio Fedora GNOME. Explica cualquier dependencia importante antes de incorporarla.
5. Implementa el alcance acordado, incluyendo mensajes claros ante entradas inválidas y errores al guardar o abrir archivos.
6. Incluye instrucciones de instalación, compilación y ejecución, y actualiza este README cuando cambien las decisiones del proyecto.
7. Comprueba que el proyecto compile y, cuando corresponda, verifica las funciones principales. Informa qué se comprobó y qué queda pendiente.

## Estado de implementación

- La base inicial usa `eframe` y presenta el catálogo de componentes e instrumentos, búsqueda, componentes seleccionados, cuadrícula, arrastre, conexiones por cables y una primera simulación visual de LED con fuente DC, resistencias e interruptores. Los avisos de identificadores repetidos se corrigieron agrupando cada categoría una sola vez y asignando un `id_salt` distinto a cada encabezado. El orden sigue el TXT y Salidas → LED aparece desplegado al inicio. Al hacer clic en una pieza se muestra su símbolo y descripción. **Seleccionar para colocar** la añade a Seleccionados; también se puede usar el botón **Colocar** o arrastrarla.
- La edición de propiedades se abre con clic derecho. Los circuitos se guardan y abren como JSON; el esquemático se puede exportar como PNG.
- El cableado permite rutas independientes entre puntos de la cuadrícula o terminales, con esquinas ortogonales. El modo queda activo para dibujar rutas consecutivas y conserva las conexiones al mover o girar componentes.
- Los extremos de cable son terminales manipulables: se pueden arrastrar a una posición de cuadrícula o ajustar a un pin de componente.
- Los cables colocados se seleccionan al hacer clic, se pueden recolorear o eliminar con clic derecho y se manipulan arrastrando un tramo sin soltar sus extremos conectados a pines. Un extremo anclado solo se puede volver a conectar a otro pin.
- Los clics sobre la cuadrícula añaden esquinas sin terminar la ruta. Esta termina al conectar otro pin o un tramo de cable, con clic derecho o con **Terminar cable**. Los cables muestran terminales en sus extremos.
- El esquemático y la simulación usan circuitos independientes: al iniciar se crea una copia; los interruptores solo se accionan y los LED solo se encienden en la pestaña de simulación. **Actualizar simulación** crea una copia nueva.
- **Ctrl+Z** deshace cambios del esquemático (hasta 100 pasos); el tema oscuro está fijado.
- Arrastra sobre un espacio vacío para seleccionar varios componentes; al arrastrar una pieza seleccionada se mueve el grupo y sus cables conectados. **Backspace** elimina la selección; **Ctrl+X**, **Ctrl+C** y **Ctrl+V** cortan, copian y pegan componentes con sus cables.
- La barra inferior muestra la cantidad actual de componentes seleccionados.
- El menú principal incluye acciones de archivo y carpeta, cuadrículas de líneas/puntos/ocultas, navegación y ejemplos de circuitos.
- En **Circuitos lógicos**, la pestaña **Esquemático** tiene catálogo, lista de seleccionados y cuadrícula. Las piezas se colocan por clic o arrastre y su posición se guarda en el JSON. La pestaña **Tablas de verdad** permite generar, editar y exportar la tabla del mismo circuito. En el esquemático se nombran las entradas, se conectan los pines de cada parte a canales o a compuertas anteriores y se elige una salida. El editor genera la tabla del circuito y construye una red equivalente a partir de una tabla editable. Se admiten hasta 12 canales para enumerar la tabla.
- El editor lógico permite seleccionar y mover grupos, cortar, copiar, pegar, rotar, deshacer, ajustar la cuadrícula, editar rutas de cables y exportar la vista en PNG. El clic derecho en una compuerta permite cambiar el número de entradas de AND, OR, NAND, NOR, XOR y XNOR. La pestaña de simulación trabaja con una copia independiente y señales binarias interactivas. La tabla muestra una columna por canal y celdas de salida editables.
- **Crear chip del circuito** guarda la definición en el catálogo local **Mis chips**. Cada instancia aparece como una pieza compacta y conserva su función al guardar y abrir el archivo lógico JSON.
- La simulación actual es idealizada: detecta rutas cerradas y la orientación de cada LED, incluidos varios LED en serie. El cálculo nodal de CC muestra caídas de voltaje para los componentes compatibles. La fuente de CA se calcula en cada instante. La simulación transitoria de elementos que almacenan energía está pendiente. Los símbolos mantienen una huella fija en unidades de cuadrícula y escalan junto con esta al usar el zoom.
- Las herramientas de edición y los controles de vista están en la barra superior; el catálogo solo muestra componentes e instrumentos. El zoom responde en ambas direcciones a la rueda sobre la cuadrícula y mantiene bajo el cursor el punto del circuito; ya no hay controles deslizantes ni botones de zoom.
- Los terminales giran con el símbolo. Las baterías indican + y − y los BJT usan B, C y E. El giro de 90° está disponible en el menú de clic derecho y conserva las conexiones a los pines.
- Los medidores muestran las lecturas de CC de los instrumentos conectados. El osciloscopio muestra el voltaje instantáneo entre SIG y REF.

## Compilar y ejecutar

Con Rust estable instalado, desde la carpeta del proyecto ejecuta:

```sh
cargo run
```

La primera compilación descarga las dependencias Rust indicadas en `Cargo.toml`.

## Documentación

- [Guía de uso](docs/guia-usuario.md): iniciar la aplicación, diseñar y guardar circuitos, y conocer las opciones que siguen en desarrollo.
- [Arquitectura actual](docs/arquitectura.md): tecnologías, módulos, modelo de datos y límites de simulación.

## Alcance por etapas

### Etapa 1: electrónica básica

Mostrar el catálogo completo del TXT. La simulación funcional inicial cubrirá fuente DC, resistencias, interruptores y LED. La cuadrícula admitirá cables trazados entre terminales y conexiones por puntos compartidos. Completar mediciones e instrumentos y ampliar modelos por etapas, sin asumir topologías eléctricas que no se hayan acordado.

### Etapa 2: ampliaciones

Dejar el proyecto preparado para crecer. Los microcontroladores pertenecen a una etapa posterior y no deben añadirse hasta que el usuario lo solicite.

## Criterios para considerar una entrega lista

- Está escrita en Rust y sigue el diseño aprobado por el usuario.
- El menú y las herramientas acordadas se pueden usar de forma clara.
- Se pueden guardar y volver a abrir los circuitos en el formato acordado.
- Los resultados de simulación corresponden a las capacidades implementadas y sus límites están explicados.
- Las instrucciones para compilar y ejecutar coinciden con el proyecto real.

## Mensaje inicial sugerido para el chat de desarrollo

> Lee primero el `README.md`. Vamos a crear un simulador electrónico en Rust. Yo diseñaré la interfaz y definiré los componentes; implementa el código de acuerdo con mis indicaciones. No elijas por tu cuenta una interfaz, una lista cerrada de componentes ni un modelo de simulación. Primero revisa qué decisiones faltan y pregúntame lo necesario. Después desarrolla el proyecto por etapas, con menú, herramientas y guardado/apertura de circuitos según lo acordado. Los microcontroladores se agregarán más adelante, cuando yo lo pida.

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

### Componentes del esquemático

El catálogo omite la resistencia de montaje superficial (SMD). Las propiedades descritas en el TXT no aparecen como piezas independientes. En la simulación ideal, las resistencias de película de carbón, película metálica, bobinadas y el reóstato conducen en ambos sentidos. Los diodos rectificador, de señal, de conmutación rápida y Schottky conducen hacia el cátodo. Este modelo todavía no distingue sus caídas de tensión. Un motor de corriente continua ya no se interpreta como una batería.


### Propiedades y tensiones

En el esquemático, el clic derecho abre **Editar propiedades…**. El valor admite decimales con punto o coma y notación científica. La etiqueta queda fuera del símbolo y cambia de lado al rotar. El voltímetro muestra la diferencia entre sus terminales en la copia de simulación. El modelo de BJT NPN/PNP muestra VCE y aproxima las dos uniones con tramos lineales. Los componentes sin modelo de CC se identifican al iniciar la simulación.

### Indicadores y lecturas del esquemático

En **Editar propiedades…**, elige el color de cada LED. Al iniciar la simulación, el círculo se rellena cuando el LED conduce. El archivo JSON conserva el color, y los proyectos anteriores usan un rojo inicial.

En **Ver** puedes activar por separado el voltaje, la corriente y su dirección. La flecha sigue el sentido convencional en la rama medida y gira con la pieza. En un relevador las lecturas corresponden a A1–A2. En interruptores de varios polos corresponden al primer par de pines. En un BJT se indica la tensión colector-emisor. Las lecturas numéricas requieren una solución de corriente continua para el circuito.

El contacto móvil muestra la posición del interruptor. Mantén presionado un pulsador momentáneo para accionarlo y suéltalo para devolverlo a reposo. Los relevadores tienen una entrada equivalente inicial de 400 Ω. El electromecánico y el reed conmutan entre COM–NC y COM–NO. Las piezas nuevas tienen un umbral de 5 V, editable en sus propiedades. El catálogo y el lienzo comparten los símbolos por familia. Los integrados se representan mediante bloques funcionales.

### Conectar y probar los medidores

Con **Conectar terminales** activo, señala cualquier tramo horizontal o vertical de un cable. El círculo verde marca el punto de la cuadrícula donde puedes iniciar o terminar una derivación. Puedes hacer clic o arrastrar entre dos tramos. Un cruce de líneas sin una derivación conserva los circuitos independientes.

Conecta el **voltímetro** en paralelo con la carga. Coloca el **amperímetro** en el interior de un tramo recto libre y el editor abrirá el cable e insertará el instrumento en serie, orientado según el tramo. También puedes cablear ambos instrumentos por sus pines. Pulsa **Iniciar simulación**, o **Actualizar simulación** si ya tenías una copia abierta. Cada medidor muestra su propia lectura junto al símbolo. El botón **Medidores…** de la simulación reúne las lecturas y los avisos de conexión.

Para comprobarlo con valores conocidos, usa una batería de 9 V y una resistencia de 1 kΩ en un lazo cerrado. El voltímetro en paralelo con la resistencia debe indicar 9 V y el amperímetro en serie, 9 mA, con las puntas positivas orientadas hacia el positivo de la batería.

### Referencias visuales del catálogo

La primera tanda de imágenes de `simbolos_referencia/Imagenes_esqma` se usó para dibujar las resistencias rectangulares, el cursor del potenciómetro, los cátodos de los diodos Zener y Schottky, el contacto móvil de los pulsadores, la senoide del generador de CA y los paneles de osciloscopio y generador de señales. La vista previa y la cuadrícula usan el mismo dibujo.

La referencia RGB incluye ánodo común y cátodo común. La del display muestra siete entradas individuales y un común conectado a tierra. Estas variantes quedan para la etapa de definición de pines.

### Transformadores y transistores

En las piezas nuevas, cada devanado del transformador tiene sus dos terminales en el mismo lado: P1/P2 a la izquierda y S1/S2 a la derecha. Las curvas reproducen la forma de la bobina de las referencias. El número de espiras dibujadas distingue el elevador, el reductor y el de aislamiento. Es una indicación visual.

En los BJT, la base está a la izquierda, el colector arriba y el emisor abajo. La flecha del emisor sale en el NPN y entra en el PNP. Los símbolos JFET y MOSFET distinguen el canal y el tipo de compuerta. Los archivos anteriores conservan la posición original de los terminales al abrirlos.

![Transformadores y transistores en la orientación inicial](docs/simbolos_transformadores_transistores.png)

### Generador de CA y osciloscopio

Abre **Circuitos de ejemplo → CA con osciloscopio** y pulsa **Iniciar simulación**. El ejemplo aplica una senoide de 5 V pico a 60 Hz a dos resistencias de 1 kΩ en serie. La ventana del osciloscopio muestra la tensión en la segunda resistencia, entre −2,5 V y +2,5 V, con un período de 16,67 ms.

Con clic derecho sobre el generador, **Editar propiedades…** permite escribir la amplitud en voltios pico y la frecuencia en Hz, y elegir senoide, onda cuadrada o triangular. La señal está centrada en cero. Los proyectos guardan estos ajustes en JSON. Para proyectos anteriores se conserva el valor existente como amplitud y se usa una senoide de 60 Hz.

Conecta **SIG** al punto de interés y **REF** al retorno o a tierra. Cada osciloscopio colocado aparece como una sonda seleccionable en la ventana, que puedes volver a abrir desde **Ver → Abrir osciloscopio…**. La escala vertical se ajusta a la señal y la escala horizontal inicial muestra dos períodos de la primera fuente. Si modificas el esquemático, pulsa **Actualizar simulación**. Las lecturas de voltaje y corriente del circuito son instantáneas. El cálculo admite las fuentes y cargas con modelo eléctrico implementado; las respuestas de capacitores, inductores y transformadores siguen pendientes.

#### Controles del osciloscopio

**En vivo** actualiza la traza con el tiempo de la simulación. **Fijar señal** conserva la última captura visible para examinarla. Al abrir el instrumento, la primera captura aparece fija.

- **Tiempo/div** cambia el tiempo representado por cada división horizontal. **Posición H** desplaza la traza a izquierda o derecha.
- **Voltios/div** ajusta la sensibilidad vertical. **Posición V** sube o baja la traza y su línea de cero.
- Arrastra una perilla o usa la rueda sobre ella. Un doble clic devuelve esa perilla a su posición inicial. **Centrar y autoescalar** restablece los cuatro controles y ajusta la escala vertical a la señal.
- Coloca el puntero sobre la gráfica para leer el tiempo desde el inicio de la simulación y el voltaje de la muestra más cercana. Al girar Tiempo/div o Posición H en modo fijo, se calcula todo el intervalo visible con el estado del circuito que se fijó. En vivo, Posición H permite consultar un intervalo anterior.

### Relevadores, compuertas y chips compartidos

El esquemático y el editor lógico usan los mismos símbolos para AND, OR, NOT, NAND, NOR, XOR y XNOR. En el esquemático cada compuerta y chip tiene alimentación interna de 0/5 V, un umbral de entrada de 2,5 V y una salida Y con resistencia de 50 Ω. Una entrada libre se mantiene a nivel bajo mediante 1 MΩ. Al conectar una carga, la tensión de salida depende de la corriente entregada.

En **Circuitos lógicos**, crea el circuito, selecciona su salida y pulsa **Crear chip del circuito**. Al volver al esquemático aparece en **Componentes → MIS CHIPS → Circuitos lógicos**. También se cargan los chips guardados en sesiones anteriores. Cada pieza conserva sus canales de entrada y su tabla de verdad dentro del archivo JSON del esquemático.

En el esquemático, el clic derecho permite editar la tensión de actuación y la resistencia de control del relevador. Los relevadores electromecánico y reed tienen contactos COM, NO y NC. El SSR nuevo usa una entrada polarizada y un par de terminales de carga T1/T2 que cierran al activarse. Los SSR de proyectos anteriores conservan sus cinco conexiones. Los contactos se simulan idealmente, sin retardo ni rebote. En el editor lógico el relevador combinacional toma tres entradas (CTRL, NC y NO). Su salida copia NC con CTRL a cero y NO con CTRL a uno.
