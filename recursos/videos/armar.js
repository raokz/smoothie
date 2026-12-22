// Arma un video de explicación a partir de su guion: voz, subtítulos, placas y capturas.
//   node armar.js guiones/02-discos.json SALIDA.mp4
// PIPER: el programa de voz; VOZ: su modelo .onnx; CAPTURAS: la carpeta de las grabaciones.
// Cada frase es un tramo con su voz. Una escena es una placa (cuerpo, con partes data-en="N" que
// entran con la frase N) o una captura (clip: [archivo, desde, hasta] en la frase, en segundos).
const { execFileSync } = require('child_process')
const fs = require('fs')
const path = require('path')
const { chromium } = require('playwright')

const [guionEn, salida] = process.argv.slice(2)
const guion = JSON.parse(fs.readFileSync(guionEn))
const { PIPER = 'piper', VOZ, CAPTURAS = '.' } = process.env
const obra = fs.mkdtempSync(path.join(require('os').tmpdir(), 'video-'))
const FPS = 30
const ENTRADA = 17
const HUECO = { x: 304, y: 132, w: 1312, h: 738 }
const PAUSA = 0.45
// wf-recorder guarda el rango completo marcado como limitado
const NIVELES = 'colorlevels=rimin=0.0627:gimin=0.0627:bimin=0.0627:rimax=0.9216:gimax=0.9216:bimax=0.9216'
const SALIDA = 'scale=out_color_matrix=bt709:out_range=tv,format=yuv420p,setparams=range=tv:colorspace=bt709:color_primaries=bt709:color_trc=bt709'
const DECIR = [[/smoothie/gi, 'Smudi'], [/BitLocker/g, 'Bitlóquer'], [/\bUSB\b/g, 'u ese be'], [/\bISO\b/g, 'iso'],
  [/\bWindows\b/g, 'Uíndous'], [/\bLinux\b/g, 'Línux'], [/\bGB\b/g, 'gigas'], [/\bF(\d+)\b/g, 'efe $1'], [/\bswap\b/gi, 'suap'],
  [/\bSecure Boot\b/gi, 'Sekiúr But'], [/\bERASE\b/g, 'iréis'], [/\bWi-?Fi\b/gi, 'güaifai'], [/\/home\b/g, 'jom'],
  [/\bEnter\b/g, 'Énter'], [/\bSUPER\b/g, 'súper'], [/\bRufus\b/g, 'Rufus'], [/\bHyprland\b/g, 'Jáiperland']]

const ff = (...args) => execFileSync('ffmpeg', ['-y', '-v', 'error', ...args])
const dura = archivo => Number(execFileSync('ffprobe', ['-v', 'error', '-show_entries', 'format=duration', '-of', 'csv=p=0', archivo]))
const hora = s => new Date(s * 1000).toISOString().slice(11, 23).replace('.', ',')

function hablar(frase, n) {
  const wav = path.join(obra, `${n}.wav`)
  const texto = DECIR.reduce((t, [de, a]) => t.replace(de, a), frase.decir ?? frase.texto)
  execFileSync(PIPER, ['-m', VOZ, '-f', wav, '--length-scale', '1.04', '--sentence-silence', '0.25'], { input: texto, stdio: ['pipe', 'ignore', 'ignore'] })
  return wav
}

async function placa(pagina, escena, frase, orden, n) {
  await pagina.evaluate(datos => window.poner(datos), {
    tema: guion.titulo, cuerpo: escena.cuerpo ?? '', texto: frase.texto, clip: !!frase.clip, hasta: orden,
  })
  for (let cuadro = 0; cuadro < ENTRADA; cuadro++) {
    await pagina.evaluate(ms => window.ir(ms), (cuadro / (ENTRADA - 1)) * 550)
    await pagina.screenshot({ path: path.join(obra, `${n}-${String(cuadro).padStart(2, '0')}.jpg`), type: 'jpeg', quality: 95 })
    if (frase.clip || !(await pagina.evaluate(() => document.getAnimations().length))) return 1
  }
  return ENTRADA
}

function tramo(frase, n, wav, cuadros, largo) {
  const fin = path.join(obra, `${n}.mkv`)
  const fijas = ['-r', String(FPS), '-c:v', 'libx264', '-preset', 'medium', '-crf', '18', '-pix_fmt', 'yuv420p', '-c:a', 'pcm_s16le', '-ar', '48000', '-ac', '2']
  const placas = ['-framerate', String(FPS), '-i', path.join(obra, `${n}-%02d.jpg`)]
  const quieta = `[0:v]format=gbrp,tpad=stop_mode=clone:stop_duration=${largo}[base]`
  if (!frase.clip) {
    ff(...placas, '-i', wav, '-filter_complex', `${quieta};[base]trim=duration=${largo},${SALIDA}[v];[1:a]apad,atrim=duration=${largo}[a]`, '-map', '[v]', '-map', '[a]', ...fijas, fin)
    return fin
  }
  const [archivo, desde, hasta] = frase.clip
  const ritmo = Math.min(1, largo / (hasta - desde))
  const zona = frase.zona ? `crop=${frase.zona.join(':')},` : ''
  ff(...placas, '-i', wav, '-ss', String(desde), '-to', String(hasta), '-i', path.join(CAPTURAS, archivo), '-filter_complex',
    `${quieta};[2:v]setpts=(PTS-STARTPTS)*${ritmo},fps=${FPS},${NIVELES},${zona}scale=${HUECO.w}:${HUECO.h}:flags=lanczos:force_original_aspect_ratio=decrease,format=gbrp,` +
    `pad=${HUECO.w}:${HUECO.h}:-1:-1:black,tpad=stop_mode=clone:stop_duration=${largo}[clip];` +
    `[base][clip]overlay=${HUECO.x}:${HUECO.y}:format=gbrp:eof_action=repeat,trim=duration=${largo},${SALIDA}[v];[1:a]apad,atrim=duration=${largo}[a]`,
    '-map', '[v]', '-map', '[a]', ...fijas, fin)
  return fin
}

async function main() {
  const navegador = await chromium.launch()
  const pagina = await navegador.newPage({ viewport: { width: 1920, height: 1080 } })
  await pagina.goto('file://' + path.join(__dirname, 'escena.html'))
  await pagina.evaluate(() => document.fonts.ready)
  const intro = path.join(obra, 'intro.mkv')
  ff('-i', path.join(__dirname, '../animaciones/video/smoothie-intro-1080p-sonido.mp4'), '-r', String(FPS), '-c:v', 'libx264', '-crf', '18',
    '-pix_fmt', 'yuv420p', '-c:a', 'pcm_s16le', '-ar', '48000', '-ac', '2', intro)
  const tramos = [intro]
  let reloj = dura(intro)
  const subtitulos = []
  let n = 0
  for (const escena of guion.escenas) {
    for (const [orden, frase] of escena.frases.entries()) {
      n++
      const wav = hablar(frase, n)
      const largo = Number((Math.ceil((dura(wav) + (frase.pausa ?? PAUSA)) * FPS) / FPS).toFixed(4))
      const cuadros = await placa(pagina, escena, frase, orden, n)
      tramos.push(tramo(frase, n, wav, cuadros, largo))
      subtitulos.push(`${n}\n${hora(reloj)} --> ${hora(reloj + largo - 0.1)}\n${frase.texto}\n`)
      reloj += largo
    }
    console.log(`${escena.nombre ?? n}: ${reloj.toFixed(1)} s`)
  }
  await navegador.close()
  const lista = path.join(obra, 'lista.txt')
  fs.writeFileSync(lista, tramos.map(t => `file '${t}'`).join('\n'))
  ff('-f', 'concat', '-safe', '0', '-i', lista, '-af', 'loudnorm=I=-16:TP=-1.5:LRA=11', '-c:v', 'libx264', '-preset', 'slow', '-crf', '21',
    '-pix_fmt', 'yuv420p', '-colorspace', 'bt709', '-color_primaries', 'bt709', '-color_trc', 'bt709', '-color_range', 'tv', '-c:a', 'aac', '-b:a', '160k', '-ar', '48000', '-movflags', '+faststart', salida)
  fs.writeFileSync(salida.replace(/\.mp4$/, '.srt'), subtitulos.join('\n'))
  fs.rmSync(obra, { recursive: true })
}
main()
