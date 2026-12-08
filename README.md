# Electronics Lab

**Laboratorio virtual de electrónica analógica y digital.**

Electronics Lab es una aplicación de escritorio de código abierto desarrollada en Rust para diseñar, simular y explorar circuitos electrónicos de manera interactiva. Está dirigida a estudiantes, docentes y aficionados que desean experimentar con electrónica sin necesidad de disponer de un laboratorio físico.

El proyecto se encuentra en desarrollo activo y está orientado inicialmente a Linux (Fedora con GNOME).

## Características

### Diseño de circuitos

- Editor gráfico de esquemáticos con cuadrícula, zoom y desplazamiento.
- Biblioteca de componentes con búsqueda, símbolos y propiedades editables.
- Cableado ortogonal, derivaciones y conexiones entre terminales.
- Selección múltiple, rotación, copiar, pegar y deshacer cambios.
- Modos independientes de edición y simulación.

### Simulación electrónica

- Análisis nodal de corriente continua para componentes compatibles.
- Fuentes de alimentación, resistencias, LED, diodos, interruptores y modelos simplificados de transistores y relevadores.
- Visualización de voltaje, corriente y sentido convencional de circulación.
- Generación de señales senoidales, cuadradas y triangulares.
- Voltímetro, amperímetro y osciloscopio virtual con controles de escala y posición.

### Electrónica digital

- Editor independiente de circuitos lógicos.
- Compuertas AND, OR, NOT, NAND, NOR, XOR y XNOR.
- Generación y edición de tablas de verdad de hasta 12 entradas.
- Simulación interactiva de señales binarias.
- Creación de chips personalizados reutilizables en otros circuitos.
- Circuitos de ejemplo, incluida una ALU de 1 bit.

### Archivos y exportación

- Guardado y apertura de circuitos en formato JSON.
- Exportación de esquemáticos en PNG y tablas de verdad en SVG.

## Instalación y ejecución

### Requisitos

- Linux (entorno objetivo: Fedora con GNOME).
- Rust estable y Cargo. Consulta [rustup.rs](https://rustup.rs/) para instalar las herramientas.
- Git para descargar el código fuente.

Clona el repositorio y ejecuta la aplicación:

```bash
git clone https://github.com/RustyGalaxy734/Electronics-Lab.git
cd Electronics-Lab
cargo run
```

La primera compilación descarga las dependencias y puede tardar varios minutos. Mientras el repositorio sea privado, necesitarás acceso autorizado para clonarlo.

Para compilar una versión optimizada:

```bash
cargo build --release
```

El ejecutable se genera en `target/release/simulador-electronico`.

## Primeros pasos

1. Abre la aplicación y entra en **Ir al esquemático**.
2. Selecciona los componentes desde el catálogo y colócalos en la cuadrícula.
3. Conecta sus terminales y ajusta sus propiedades con clic derecho.
4. Pulsa **Iniciar simulación** para experimentar con el circuito.
5. Guarda tu diseño o exporta una imagen del esquemático.

También puedes acceder a **Circuitos lógicos** o explorar los circuitos de ejemplo desde el menú principal.

## Estado del proyecto

Electronics Lab se encuentra en una etapa temprana de desarrollo (versión 0.1.0). Los modelos eléctricos son simplificados y no todos los componentes del catálogo disponen de simulación funcional. La respuesta transitoria de capacitores, inductores y transformadores todavía está pendiente.

El programa tiene fines educativos y no sustituye a herramientas de simulación profesional ni a la validación de circuitos físicos.

### Desarrollo futuro

- Ampliación de los modelos eléctricos y componentes compatibles.
- Simulación transitoria y mejora de los instrumentos virtuales.
- Incorporación futura de microcontroladores.

## Tecnologías

- **Rust:** lenguaje principal.
- **egui / eframe:** interfaz gráfica de escritorio.
- **Serde / JSON:** serialización y almacenamiento de circuitos.

## Documentación

- [Guía de usuario](docs/guia-usuario.md)
- [Arquitectura del proyecto](docs/arquitectura.md)

## Licencia

Electronics Lab se distribuye bajo la **GNU General Public License v3.0**. Consulta el archivo [LICENSE](LICENSE) para conocer sus condiciones.

Desarrollado por [RustyGalaxy734](https://github.com/RustyGalaxy734).
