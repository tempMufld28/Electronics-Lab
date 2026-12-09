# Application Icon & Logo / Ícono y Logo de la Aplicación

## Español

Actualmente **Electronics Lab** no incluye ningún ícono ni logotipo predeterminado embebido (`assets/app_icon.png` se omite deliberadamente hasta que añadas tu propio diseño).

### Cómo usar un ícono personalizado desde Ajustes (sin recompilar)

1. Abre **Electronics Lab** y entra en **Ajustes / Settings**.
2. Selecciona una imagen cuadrada en formato **PNG** (recomendado: **256×256 px** o **512×512 px**, con fondo transparente o sólido, tamaño inferior a **4 MB** y dimensiones máximas de **2048×2048 px**).
3. La ruta se guarda de forma segura en `custom_icon_path` dentro de `settings.json` y se aplica a la ventana, la barra de título / barra de tareas, el menú principal y el asistente inicial.
4. Si no seleccionas ninguna imagen (o si el archivo elegido no existe o no supera la validación), la aplicación funciona normalmente sin ícono personalizado.

### Cómo añadir un ícono de paquete (`assets/app_icon.png`) más adelante

Si más adelante deseas proporcionar tu propio `assets/app_icon.png` para los instaladores y paquetes del sistema operativo:

1. Coloca tu imagen PNG en `assets/app_icon.png` (recomendado: **256×256 px** o **512×512 px**).
2. Los paquetes portables (`.tar.gz`) y el instalador de Windows (`.msi` vía `packaging/scripts/make-ico.py` y WiX) detectarán `assets/app_icon.png` automáticamente cuando exista.
3. Para incluirlo también en los paquetes Linux `.deb` y `.rpm`, descomenta la línea de `assets/app_icon.png` en `[package.metadata.deb]` y `[package.metadata.generate-rpm]` dentro de `Cargo.toml`.

---

## English

**Electronics Lab** currently does not bundle a default application icon or logo (`assets/app_icon.png` is intentionally omitted until you add your own artwork).

### How to choose a custom icon in Settings (no rebuild required)

1. Open **Electronics Lab** and go to **Settings**.
2. Choose a square **PNG** image (recommended: **256×256 px** or **512×512 px**, transparent or solid background, file size under **4 MB**, maximum dimensions **2048×2048 px**).
3. The path is persisted safely in `custom_icon_path` inside `settings.json` and used for the native window icon, menus, and setup wizard.
4. If no custom icon is configured (or if the selected file is missing or fails validation), the application runs cleanly without a custom icon.

### How to add a package icon (`assets/app_icon.png`) later

When you are ready to ship your own icon with OS packages and installers:

1. Place your PNG file at `assets/app_icon.png` (recommended: **256×256 px** or **512×512 px**).
2. Portable archives (`.tar.gz`) and the Windows MSI installer (via `packaging/scripts/make-ico.py` and WiX) will detect and include `assets/app_icon.png` automatically when present.
3. To include it in Linux `.deb` and `.rpm` packages as well, uncomment the `assets/app_icon.png` entry in `[package.metadata.deb]` and `[package.metadata.generate-rpm]` in `Cargo.toml`.
