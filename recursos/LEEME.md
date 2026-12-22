# Smoothie: logo y animaciones

Vaso con sorbete. El licuado son tres ventanas en mosaico y la tapa es la barra de la shell.

| Necesitás | Usá |
|---|---|
| Logo en general | `kit/logo/smoothie-horizontal-fondo-oscuro.svg` (o `fondo-claro`) |
| Avatar o ícono de app | `kit/icono/smoothie-512.png`, `smoothie.svg` |
| Ícono en la barra | `kit/qml/SmoothieLogo.qml` |
| Favicon | `kit/web/` |
| README de GitHub | `kit/readme/banner-*.svg` |
| Vista previa social de GitHub | `kit/readme/vista-previa-github.png` |
| Stickers y remeras | `kit/impresion/` (sticker: corte de 60 mm + 3 mm de sangrado) |
| Animaciones | `animaciones/` (SVG, GIF, MP4, WebM). Abrí `index.html` para verlas |
| Intro con sonido | `animaciones/video/smoothie-intro-1080p-sonido.mp4`, o el audio solo en `animaciones/sonido/` |
| Videos de explicación | `videos/` (los guiones y cómo se arman) |
| Emojis de Discord o Slack | `animaciones/emoji/` (128 px, menos de 256 KB) |

Los tamaños mínimos, colores y usos a evitar están en `kit/smoothie-guia.pdf`.

## En la shell

Copiá `kit/qml/` a tu configuración, por ejemplo como `smoothie/`. Requiere Qt 6.6 o más nuevo.

```qml
import "smoothie"

SmoothieLogo { size: 22 }                                  // a color
SmoothieLogo { size: 22; mono: true; color: "#cba6f7" }    // teñido con tu tema
SmoothieLogo { size: 128; loading: true }                  // cargando

SmoothieSplash {
    anchors.fill: parent
    loading: !miShellLista
    onFinished: console.log("listo")
}
```

El dibujo se simplifica solo cuando es chico.

## En el README de GitHub

```html
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="recursos/kit/readme/banner-oscuro.svg">
  <img alt="Smoothie" src="recursos/kit/readme/banner-claro.svg">
</picture>
```

Con la animación, como en el README de este repositorio:

```html
<img alt="Smoothie" src="recursos/animaciones/svg/smoothie-intro.svg" width="720">
```

## Regenerar

`fuente/construir.sh` rehace todo. Los colores están arriba de `fuente/dibujo.py` y de `fuente/guia.py`.
