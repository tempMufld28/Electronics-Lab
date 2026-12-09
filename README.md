**Español** | [English](README.en.md)

<!-- Coloca la imagen del logotipo de la aplicación en assets/app_icon.png y descomenta la línea siguiente -->
<!-- <p align="center"><img src="assets/app_icon.png" alt="Electronics Lab" width="128" /></p> -->

<h1 align="center">Electronics Lab</h1>

<p align="center">
  <strong>Laboratorio virtual de electrónica analógica y digital para escritorio</strong>
</p>

---

## Descripción general

Electronics Lab es una aplicación de escritorio multiplataforma de código abierto desarrollada en Rust para diseñar, simular y analizar circuitos electrónicos analógicos y digitales de manera interactiva. Está orientada a estudiantes, docentes y entusiastas que requieren un entorno claro, responsivo y accesible para experimentar con electrónica sin depender de un laboratorio físico.

### Resumen de arquitectura

| Capa | Tecnología | Responsabilidad |
| --- | --- | --- |
| Lenguaje | Rust (edición 2024) | Rendimiento nativo, seguridad de memoria y compilación multiplataforma |
| Interfaz gráfica | `eframe` / `egui` 0.33.3 | Renderizado inmediato, barra de título personalizada, ventanas y temas |
| Serialización | `serde` / `serde_json` | Guardado y carga local de circuitos, chips personalizados y preferencias |
| Diálogos nativos | `rfd` | Selector de archivos nativo del sistema operativo |
| Exportación gráfica | `image` + generador SVG | Exportación de esquemáticos en PNG y tablas de verdad en SVG |
| Plataforma objetivo | Linux, Windows y macOS | Binario nativo de escritorio sin dependencias de tiempo de ejecución externas |

---

## Características principales

### Experiencia unificada entre vistas

- **Ventana principal maximizada e instalador inicial dedicado**: la aplicación principal se abre en una ventana maximizada para aprovechar todo el espacio de trabajo, mientras que el asistente visual de primera ejecución se presenta en una ventana compacta dedicada con un flujo vertical paso a paso (`1-2-3` unido por línea punteada) para configurar **Idioma**, **Temas de VS Code** y **Espacio de trabajo**.
- **Menú principal estructurado**:
  - **Inicio**: lista de circuitos guardados con **Nombre**, **Ubicación** y **Última apertura** para retomar proyectos rápidamente.
  - **Esquemático**: acceso directo con acciones **Nuevo** y **Abrir**.
  - **Circuitos Lógicos**: acceso directo con acciones **Nuevo** y **Abrir**.
  - **Ajustes** y **Acerca de** en la esquina inferior izquierda: acceso rápido a versión, tema e idioma en **Ajustes**, y al nombre de la aplicación, versión y licencia **GNU GPLv3** en **Acerca de**.
- **Barra de título personalizada alineada a la izquierda**:
  - En el **Menú principal**, muestra únicamente el nombre de la aplicación junto a los controles de ventana (minimizar, maximizar/restaurar y cerrar).
  - Dentro de los editores **Esquemático** y **Circuitos Lógicos**, integra directamente en la barra de título los menús **Archivo**, **Edición**, **Vista**, **Cuadrícula** y **Pre-hechos**, además del indicador de cambios sin guardar (`*`).
- Barra de herramientas, paneles laterales colapsables, barra de estado, diálogos modales y atajos de teclado unificados en toda la aplicación.

### Electrónica analógica y simulación

- **Editor de esquemáticos**: cuadrícula configurable (líneas, puntos u oculta), zoom centrado en el cursor, desplazamiento panorámico, selección múltiple, rotación en pasos de 90 grados y cableado ortogonal con anclaje automático a pines.
- **Análisis nodal CC/CA**: resolución del punto de operación en corriente continua mediante análisis nodal modificado, con soporte iterativo para diodos, LED, resistencias, fuentes de alimentación, interruptores y modelos simplificados de transistores y relevadores.
- **Visualización eléctrica**: lectura de tensión, corriente y sentido convencional de circulación sobre los componentes compatibles.
- **Generadores e instrumentos virtuales**: generación de señales senoidales, cuadradas y triangulares, además de osciloscopio virtual, voltímetro y amperímetro integrados.
- **Simulación aislada**: la pestaña de simulación trabaja sobre una copia independiente del circuito editado para probar interruptores y señales sin alterar el esquemático original.

### Electrónica digital

- **Compuertas lógicas**: AND, OR, NOT, NAND, NOR, XOR y XNOR con número de entradas configurable por compuerta.
- **Tablas de verdad y síntesis**: generación automática y edición interactiva de tablas de verdad de hasta 12 entradas, con síntesis de circuitos combinacionales mediante suma de productos y exportación a SVG.
- **Chips personalizados reutilizables**: encapsula cualquier circuito lógico como un chip reutilizable en la biblioteca **Mis chips**.
- **Simulación binaria interactiva y ejemplos**: control por canal en tiempo real y circuitos integrados de demostración, incluida una **ALU de 1 bit** funcional.

### Interfaz, temas y configuración

- **Asistente visual de configuración inicial**: en el primer inicio se abre en una ventana compacta dedicada con un flujo vertical `1-2-3` conectado por línea punteada para elegir **Idioma**, **Temas de VS Code** y **Espacio de trabajo** antes de abrir la aplicación principal.
- **Temas integrados inspirados en VS Code**:
  - Oscuros: *Dark Modern*, *Dark+*, *Monokai*, *Solarized Dark*, *Tomorrow Night Blue*, *Abyss* y *High Contrast Dark*.
  - Claros: *Light Modern*, *Light+*, *Solarized Light* y *High Contrast Light*.
- **Interfaz bilingüe (Español / Inglés)**: cambio inmediato de idioma en toda la aplicación sin reiniciar.
- **Protección contra cierre accidental**: diálogo de confirmación con opciones **Guardar y salir / Descartar y salir / Cancelar** al intentar cerrar la ventana con cambios pendientes de guardar.
- **Notificaciones de actualización no bloqueantes**: comprobación asíncrona de nuevos commits en la rama `main` (`stable`) sin interrumpir el trabajo ni bloquear la interfaz.

---

## Atajos de teclado

| Atajo | Acción |
| --- | --- |
| `Ctrl+N` | Nuevo circuito |
| `Ctrl+O` | Abrir circuito (JSON) |
| `Ctrl+S` | Guardar circuito |
| `Ctrl+Shift+S` | Guardar como |
| `Ctrl+Z` | Deshacer |
| `Ctrl+Y` / `Ctrl+Shift+Z` | Rehacer |
| `Ctrl+C` | Copiar selección |
| `Ctrl+X` | Cortar selección |
| `Ctrl+V` | Pegar selección |
| `Ctrl+D` | Duplicar selección |
| `Ctrl+A` | Seleccionar todo |
| `Delete` / `Backspace` | Eliminar selección |
| `R` | Rotar componente o selección 90 grados |
| `W` | Activar herramienta de cableado / conectar terminales |
| `H` | Activar herramienta de desplazamiento (mano / mover vista) |
| `F5` | Iniciar o alternar simulación |
| `Ctrl++` | Acercar vista (zoom in) |
| `Ctrl+-` | Alejar vista (zoom out) |
| `Ctrl+0` | Restablecer zoom al 100% |
| `Ctrl+1` | Cambiar a vista de Inicio |
| `Ctrl+2` | Cambiar al Editor de Esquemáticos Analógicos |
| `Ctrl+3` | Cambiar al Editor de Circuitos Lógicos |
| `Ctrl+,` | Abrir Ajustes (versión, tema, idioma e imagen personalizada) |
| `F1` | Mostrar ayuda y referencia de atajos de teclado |

---

## Instalación

### 1. Binarios precompilados desde GitHub Releases

Descarga el instalador o archivo comprimido correspondiente a tu sistema operativo desde la página de [GitHub Releases](https://github.com/RustyGalaxy734/Electronics-Lab/releases):

- **Windows (`.msi`)**: ejecuta el instalador `.msi` y sigue el asistente de instalación.
- **Debian / Ubuntu (`.deb`)**:
  ```bash
  sudo apt install ./electronics-lab_*.deb
  ```
- **Fedora / RHEL (`.rpm`)**:
  ```bash
  sudo dnf install ./electronics-lab-*.rpm
  ```
- **Archivo portable (`.tar.gz`)**:
  ```bash
  tar -xzf electronics-lab-*.tar.gz
  cd electronics-lab-*
  ./simulador-electronico
  ```

#### Verificación de integridad (`SHA256SUMS.txt`)

Cada publicación incluye un archivo `SHA256SUMS.txt` para comprobar la integridad de las descargas antes de instalar:

- En Linux / macOS:
  ```bash
  sha256sum -c SHA256SUMS.txt --ignore-missing
  ```
- En Windows (PowerShell):
  ```powershell
  Get-FileHash .\electronics-lab-*.msi -Algorithm SHA256
  ```
  Compara el valor devuelto con la entrada correspondiente dentro de `SHA256SUMS.txt`.

### 2. Descarga de paquetes desde GitHub Packages

Los paquetes de distribución también se publican como artefactos OCI en GitHub Container Registry (`ghcr.io/rustygalaxy734/electronics-lab-packages`). Puedes descargar un lote completo de publicación usando [ORAS CLI](https://oras.land/):

```bash
oras pull ghcr.io/rustygalaxy734/electronics-lab-packages:latest
```

También puedes consultar las versiones disponibles y sus manifiestos directamente desde la pestaña **Packages** del repositorio en GitHub.

### 3. Compilación desde el código fuente

#### Requisitos previos

- **Rust estable y Cargo** (edición 2024). Consulta [rustup.rs](https://rustup.rs/) para la instalación.
- **Git** para clonar el repositorio.
- En Linux, bibliotecas de desarrollo de sistema para escritorio (`gtk3`, `libxkbcommon`, `wayland` o `x11`, según la distribución).

#### Comandos de compilación

```bash
git clone https://github.com/RustyGalaxy734/Electronics-Lab.git
cd Electronics-Lab
cargo run
```

Para generar un ejecutable optimizado de producción:

```bash
cargo build --release
```

El binario compilado se ubica en `target/release/simulador-electronico` (o `target/release/simulador-electronico.exe` en Windows).

---

### Temas e idioma

- Abre **Ajustes** desde el botón inferior izquierdo del menú principal o con `Ctrl+,` para consultar la versión, alternar entre todos los temas de VS Code incluidos y cambiar el idioma entre **Español** e **English**.
- Desde **Ajustes** también es posible volver a ejecutar el asistente visual de configuración inicial.

---

## Estado del proyecto y aviso educativo

Electronics Lab se encuentra en desarrollo activo (versión `0.1.0`). Aunque incorpora simulación nodal de corriente continua y edición digital avanzada, varios modelos eléctricos son simplificados y no todos los componentes del catálogo disponen aún de simulación eléctrica completa. La respuesta transitoria detallada de capacitores, inductores y transformadores continúa en desarrollo.

**Aviso educativo**: esta aplicación está diseñada exclusivamente con fines didácticos, de demostración y de aprendizaje. No sustituye a herramientas profesionales de simulación SPICE ni a pruebas y validaciones sobre circuitos físicos reales.

---

## Seguridad y privacidad

- **Comprobación de actualizaciones por HTTPS**: el aviso de nuevas versiones realiza únicamente una consulta de solo lectura mediante HTTPS a la API pública de GitHub para verificar el último commit de la rama `main` (`stable`), en segundo plano y sin bloquear la interfaz.
- **Almacenamiento estrictamente local**: los circuitos, chips personalizados y preferencias del usuario se guardan en formato JSON exclusivamente en el equipo local.
- **Artefactos verificables**: todos los instaladores oficiales se distribuyen junto con sumas de verificación en `SHA256SUMS.txt`.

---

## Documentación

- [Guía de usuario](docs/guia-usuario.md) — Uso paso a paso del editor analógico, instrumentos y circuitos lógicos.
- [Arquitectura del proyecto](docs/arquitectura.md) — Estructura interna, modelo de datos y módulos de simulación.
- [Guía de empaquetado y distribución](packaging/README.md) — Generación de instaladores `.msi`, `.deb`, `.rpm` y paquetes de publicación.

---

## Licencia

Electronics Lab se distribuye bajo la licencia **GNU General Public License v3.0 (GPL-3.0)**. Consulta el archivo [LICENSE](LICENSE) para conocer todos los términos y condiciones.
