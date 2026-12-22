#!/usr/bin/env python3
"""Dibuja el vaso con frutas que la bienvenida muestra para probar "Circle to search".

    python3 recursos/fuente/bienvenida.py

Escribe smoothie/.local/share/smoothie/welcome/smoothie.webp (960x634). Necesita rsvg-convert y Pillow.
"""
import io
import math
import random
import re
import subprocess
from pathlib import Path

from PIL import Image

RAIZ = Path(__file__).resolve().parents[2]
LOGO = RAIZ / "recursos/kit/logo/smoothie-simbolo-fondo-oscuro.svg"
SALIDA = RAIZ / "smoothie/.local/share/smoothie/welcome/smoothie.webp"
ANCHO, ALTO = 960, 634
azar = random.Random(7)


def circulo(x, y, r, relleno, extra=""):
    return f'<circle cx="{x:.1f}" cy="{y:.1f}" r="{r:.1f}" fill="{relleno}" {extra}/>'


def arandano(x, y, r):
    puntas = "".join(
        f'<path d="M0 0L{-r * .1:.1f} {-r * .2:.1f}L0 {-r * .38:.1f}L{r * .1:.1f} {-r * .2:.1f}Z" fill="#2c1a63" '
        f'transform="translate({x + r * .15:.1f} {y - r * .25:.1f}) rotate({a})"/>' for a in range(0, 360, 72))
    return circulo(x, y, r, "url(#arandano)") + puntas


def frambuesa(x, y, r, giro):
    partes = []
    for fila in range(5):
        cuantos = [3, 4, 4, 3, 2][fila]
        medio = (cuantos - 1) / 2
        for i in range(cuantos):
            partes.append(circulo((i - medio) * r * .48, (fila - 1.8) * r * .4, r * .3, "url(#frambuesa)"))
    hojas = "".join(f'<path d="M0 0Q{r * .2:.1f} {-r * .3:.1f} 0 {-r * .75:.1f}Q{-r * .2:.1f} {-r * .3:.1f} 0 0Z" '
                    f'fill="#5fb36a" transform="translate(0 {-r * .9:.1f}) rotate({a})"/>' for a in (-70, -35, 0, 35, 70))
    return f'<g transform="translate({x} {y}) rotate({giro})">{"".join(partes)}{hojas}</g>'


def mango(x, y, r, giro):
    return (f'<g transform="translate({x} {y}) rotate({giro})">'
            f'<path d="M{-r} {r * .1}C{-r} {-r * .8} {r * .2} {-r * .95} {r * .8} {-r * .35}'
            f'C{r * 1.2} {r * .1} {r * .7} {r * .75} {-r * .1} {r * .72}C{-r * .7} {r * .7} {-r} {r * .5} {-r} {r * .1}Z" fill="url(#mango)"/>'
            f'<path d="M{r * .72} {-r * .4}Q{r * .8} {-r * .75} {r * 1.0} {-r * .85}" stroke="#6b4a2a" stroke-width="{r * .08}" '
            'stroke-linecap="round" fill="none"/>'
            f'<path d="M{r * .78} {-r * .55}Q{r * .3} {-r * 1.2} {-r * .3} {-r * 1.05}Q{r * .1} {-r * .6} {r * .78} {-r * .55}Z" fill="#5fb36a"/></g>')


def dibujo():
    logo = "".join(re.findall(r"<path[^>]*/>", LOGO.read_text()))
    burbujas = "".join(circulo(azar.uniform(0, ANCHO), azar.uniform(0, 430), azar.uniform(2, 9), "#FFF6EC",
                               f'opacity="{azar.uniform(.05, .22):.2f}"') for _ in range(46))
    return f"""<svg xmlns="http://www.w3.org/2000/svg" width="{ANCHO}" height="{ALTO}" viewBox="0 0 {ANCHO} {ALTO}">
<defs>
<linearGradient id="pared" x2="0" y2="1"><stop stop-color="#4a2a6b"/><stop offset=".62" stop-color="#b03a78"/><stop offset="1" stop-color="#f0668f"/></linearGradient>
<linearGradient id="mesa" x2="0" y2="1"><stop stop-color="#3a2238"/><stop offset="1" stop-color="#1C1420"/></linearGradient>
<radialGradient id="luz"><stop stop-color="#FFD9A0" stop-opacity=".75"/><stop offset="1" stop-color="#FFB533" stop-opacity="0"/></radialGradient>
<radialGradient id="sombra"><stop stop-color="#000" stop-opacity=".55"/><stop offset="1" stop-color="#000" stop-opacity="0"/></radialGradient>
<radialGradient id="arandano" cx=".35" cy=".3" r=".8"><stop stop-color="#9d8bf0"/><stop offset=".5" stop-color="#5a45b8"/><stop offset="1" stop-color="#2f1f70"/></radialGradient>
<radialGradient id="frambuesa" cx=".35" cy=".3" r=".8"><stop stop-color="#ff9dbf"/><stop offset=".45" stop-color="#FF4D8D"/><stop offset="1" stop-color="#b81f58"/></radialGradient>
<radialGradient id="mango" cx=".3" cy=".3" r=".95"><stop stop-color="#ffe08a"/><stop offset=".5" stop-color="#FFB533"/><stop offset="1" stop-color="#ec5f3c"/></radialGradient>
</defs>
<rect width="{ANCHO}" height="{ALTO}" fill="url(#pared)"/>
<ellipse cx="480" cy="300" rx="430" ry="320" fill="url(#luz)"/>{burbujas}
<rect y="470" width="{ANCHO}" height="{ALTO - 470}" fill="url(#mesa)"/>
<ellipse cx="490" cy="558" rx="230" ry="36" fill="url(#sombra)"/>
<ellipse cx="205" cy="556" rx="170" ry="28" fill="url(#sombra)"/>
<ellipse cx="775" cy="560" rx="165" ry="28" fill="url(#sombra)"/>
<g transform="translate(250 58) scale(1.92)">{logo}</g>
{mango(205, 478, 100, -8)}{arandano(312, 540, 26)}{arandano(98, 548, 22)}
{frambuesa(742, 494, 56, 18)}{frambuesa(850, 516, 46, -38)}{arandano(676, 546, 25)}{arandano(786, 566, 21)}{arandano(728, 570, 17)}
</svg>"""


png = subprocess.run(["rsvg-convert"], input=dibujo().encode(), capture_output=True, check=True).stdout
Image.open(io.BytesIO(png)).convert("RGB").save(SALIDA, quality=86, method=6)
print(SALIDA.relative_to(RAIZ), SALIDA.stat().st_size, "bytes")
