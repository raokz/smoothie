# Videos de explicación

| Video | Qué cuenta | Guion |
|---|---|---|
| 1 · Crear el USB | Grabar la imagen y arrancar desde ella | `guiones/01-crear-el-usb.json` |
| 2 · Instalar y elegir discos | Al lado de Windows, a mano, `/home` aparte, confirmar | `guiones/02-instalar-y-discos.json` |
| 3 · El escritorio | Lo primero que conviene conocer | `guiones/03-el-escritorio.json` |

Cada uno sale de su guion: `armar.js` lee las frases en voz alta, dibuja las placas (`escena.html`),
pega las grabaciones del instalador y del escritorio, y escribe el video y sus subtítulos `.srt`.

```sh
PIPER=piper VOZ=es_AR-daniela-high.onnx CAPTURAS=capturas node armar.js guiones/02-instalar-y-discos.json 02.mp4
```

Hacen falta `ffmpeg`, `playwright` y [Piper](https://github.com/OHF-Voice/piper1-gpl) con la voz
`es_AR-daniela-high`. En el guion, `clip` es `[grabación, desde, hasta]` en segundos, `zona` el recorte
`[ancho, alto, x, y]` y `decir` cómo se pronuncia lo que se escribe de otra forma.

Las grabaciones del instalador son del programa real contra una máquina de mentira:
`smoothie-installd --fixture src/smoothie-installer/fixtures/two-disks-windows-and-linux.json`.
Las del arranque, la llave de Secure Boot y el escritorio salen de la ISO en QEMU, instalada de verdad.

Voz: «Daniela» de Piper, entrenada con [OpenSLR 61](https://www.openslr.org/61/) (CC BY-SA 4.0).
