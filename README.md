<p align="center">
  <img alt="Smoothie" src="recursos/animaciones/svg/smoothie-intro.svg" width="720">
</p>

Smoothie es un escritorio Linux completo sobre Arch: Hyprland, una shell propia en Qt/QML con un
núcleo en Rust, su tienda, su instalador y su ISO.

| Carpeta | Qué hay |
|---|---|
| `src/smoothie-shell` | La shell: el núcleo (`core/`) y la interfaz (`ui/`) |
| `src/smoothie-installer`, `src/smoothie-iso` | El instalador y la ISO |
| `src/hypr/plugins` | Los plugins de Hyprland |
| `root/`, `smoothie/`, `hypr/`, `theme/` | La configuración del sistema, de la cuenta y los temas |
| `www/` | El sitio web |
| `docs/` | Cómo está hecho: instalación, permisos, versiones y decisiones |

Para trabajar en el código, empezá por [`AGENTS.md`](AGENTS.md).

## Recursos

El logo, los íconos y las animaciones están en [`recursos/`](recursos/LEEME.md).

<p align="center">
  <img alt="Servir" src="recursos/animaciones/svg/smoothie-servir.svg" width="160">
  <img alt="Workspaces" src="recursos/animaciones/svg/smoothie-workspaces.svg" width="160">
  <img alt="Licuadora" src="recursos/animaciones/svg/smoothie-licuadora.svg" width="160">
  <img alt="Cargando" src="recursos/animaciones/svg/smoothie-cargando.svg" width="160">
</p>

## Licencia y créditos

GPL-3.0 ([`LICENSE`](LICENSE)). Lo mantiene [raokz](https://github.com/raokz). Smoothie parte de
[Mars](https://github.com/marsian83/mars), de marsian83; el detalle está en [`NOTICE`](NOTICE).
