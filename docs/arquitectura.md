# Arquitectura actual

## Tecnologías

- **Rust 2024** como lenguaje.
- **eframe/egui** para la aplicación de escritorio y sus ventanas.
- **Serde y serde_json** para serializar y cargar circuitos.
- **rfd** para los diálogos nativos de selección de archivos.
- **image** para generar la exportación PNG del esquemático y escritura SVG para exportar tablas de verdad.

## Organización del código

```text
src/
├── main.rs        Interfaz, estado de la aplicación, archivos y exportaciones PNG/SVG
├── model.rs       Estructuras de circuito, componente, cable y punto
└── simulation.rs  Regla idealizada para determinar el estado de los LED
```

El catálogo de componentes e instrumentos se incluye durante la compilación desde las secciones 1 a 8 de `lista_componentes_menu.txt`; las entradas de edición y navegación de las secciones 9 y 10 se presentan en la parte superior de la interfaz. La presentación `Estructuramenu.pptx` y el README recogen las decisiones de producto y de diseño.

## Modelo de datos

- `Point`: coordenadas enteras sobre la cuadrícula.
- `Component`: identificador, tipo, etiqueta, posición, rotación, valor y estado habilitado.
- `Wire`: dos extremos, esquinas ortogonales opcionales y color RGB.
- `Circuit`: componentes, cables e identificador siguiente.

Los extremos de cada cable se pueden arrastrar y encajar en pines de componente; mover un componente conserva los extremos conectados y reajusta el trazado ortogonal.

Las piezas se mueven en pasos de cuadrícula conservando el punto de agarre del cursor. Durante el arrastre, los cables se reconstruyen desde el trazado original y acompañan a sus pines sin acumular segmentos.

El tema oscuro está fijado. El zoom de la cuadrícula responde a la rueda del ratón y conserva bajo el cursor la posición del circuito. El menú principal incluye archivo, edición, tipo de cuadrícula, circuitos de ejemplo y navegación entre vistas.

Estas estructuras derivan `Serialize` y `Deserialize`; por eso el circuito se puede guardar y cargar como JSON.

## Simulación

`simulation::led_states` construye un grafo de conexiones a partir de los tramos de cable y de componentes que el modelo trata como conductores (resistencias y switches cerrados). La pestaña de simulación trabaja sobre una copia separada del circuito de edición; el resultado se usa para colorear los LED en esa pestaña. El esquema editado permanece sin cambios.

El módulo dc.rs resuelve el punto de operación de corriente continua por análisis nodal modificado, con iteración de las regiones de conducción para diodos y BJT.

## Límites conocidos

- Las familias del catálogo no implican que estén implementadas eléctricamente.
- Osciloscopio y multímetros son ventanas de interfaz sin lecturas calculadas.
- El editor lógico representa una red combinacional de una salida. Cada pin referencia un canal, una constante o una pieza anterior. La síntesis usa una suma de productos.
- La exportación PNG dibuja cuadrícula, cables y marcadores sencillos de componentes.
- Los circuitos de ejemplo son demostraciones iniciales; el menú de archivo todavía no incluye gestión de proyectos múltiples.

## Añadir funciones

Al ampliar el simulador, mantén el catálogo, el modelo de datos, la simulación y la interfaz separados cuando sea posible. Cada comportamiento eléctrico nuevo debe documentar sus supuestos y límites, y la guía de usuario debe reflejar lo que realmente se puede hacer.
