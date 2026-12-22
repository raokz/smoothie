// Dibuja el fondo de pantalla de cada esquema de color (theme/schemes/*.toml) con sus propios
// colores, y el mapa de profundidad de cada uno.
//   node recursos/fuente/fondos.js SALIDA [ESQUEMA...]
// Escribe SALIDA/licuado.jpg (Smoothie), SALIDA/defaults/ESQUEMA.jpg y NOMBRE-depth.png al lado.
// Necesita Playwright con Chromium.
const fs = require('fs')
const path = require('path')
const { chromium } = require('playwright')

const RAIZ = path.resolve(__dirname, '../..')
const ESQUEMAS = path.join(RAIZ, 'theme/schemes')
const TAMANO = [3840, 2160]
const TAMANO_PROFUNDIDAD = [1920, 1080]
const salida = process.argv[2]
const pedidos = process.argv.slice(3)
if (!salida) {
  console.error('uso: node recursos/fuente/fondos.js SALIDA [ESQUEMA...]')
  process.exit(2)
}

const color = hex => [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16) / 255)
const mezcla = (a, b, t) => a.map((v, i) => v + (b[i] - v) * t)
const distancia = (a, b) => Math.hypot(...a.map((v, i) => v - b[i]))

function colores(texto) {
  const valor = clave => color(texto.match(new RegExp(`^${clave}\\s*=\\s*"(#[0-9A-Fa-f]{6})"`, 'm'))[1])
  // tres colores que se distingan entre sí: el acento, y los dos primeros que no se le parezcan
  const elegidos = [valor('accent')]
  for (const minima of [0.32, 0.18, 0])
    for (const clave of ['yellow', 'purple', 'red', 'teal', 'green'])
      if (elegidos.length < 3 && elegidos.every(otro => distancia(otro, valor(clave)) > minima)) elegidos.push(valor(clave))
  const [one, two, three] = elegidos
  return { bg: valor('bg'), deep: mezcla(valor('bg'), [0, 0, 0], 0.35), one, two, three, cream: valor('fg_bright') }
}

function dibujar({ shader, uniformes, ancho, alto, profundidad }) {
  const lienzo = document.createElement('canvas')
  lienzo.width = ancho
  lienzo.height = alto
  const gl = lienzo.getContext('webgl2', { preserveDrawingBuffer: true })
  const compilar = (tipo, codigo) => {
    const s = gl.createShader(tipo)
    gl.shaderSource(s, codigo)
    gl.compileShader(s)
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s))
    return s
  }
  const programa = gl.createProgram()
  gl.attachShader(programa, compilar(gl.VERTEX_SHADER,
    '#version 300 es\nin vec2 p; out vec2 at; void main() { at = p * 0.5 + 0.5; gl_Position = vec4(p, 0, 1); }'))
  gl.attachShader(programa, compilar(gl.FRAGMENT_SHADER, shader))
  gl.linkProgram(programa)
  gl.useProgram(programa)
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer())
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW)
  gl.enableVertexAttribArray(0)
  gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0)
  const lugar = nombre => gl.getUniformLocation(programa, nombre)
  gl.uniform2f(lugar('size'), ancho, alto)
  gl.uniform1i(lugar('depth'), profundidad ? 1 : 0)
  for (const [nombre, valor] of Object.entries(uniformes))
    typeof valor === 'number' ? gl.uniform1f(lugar(nombre), valor) : gl.uniform3fv(lugar(nombre), valor)
  gl.viewport(0, 0, ancho, alto)
  gl.drawArrays(gl.TRIANGLES, 0, 3)
  return lienzo.toDataURL(profundidad ? 'image/png' : 'image/jpeg', 0.9)
}

async function main() {
  const navegador = await chromium.launch({ args: ['--use-gl=swiftshader', '--enable-unsafe-swiftshader'] })
  const pagina = await navegador.newPage()
  const shader = fs.readFileSync(path.join(__dirname, 'fondo.frag'), 'utf8')
  const nombres = fs.readdirSync(ESQUEMAS).filter(f => f.endsWith('.toml')).map(f => f.slice(0, -5)).sort()
  fs.mkdirSync(path.join(salida, 'defaults'), { recursive: true })
  for (const [indice, nombre] of nombres.entries()) {
    if (pedidos.length && !pedidos.includes(nombre)) continue
    const uniformes = { ...colores(fs.readFileSync(path.join(ESQUEMAS, `${nombre}.toml`), 'utf8')), seed: nombre === 'smoothie' ? 0.35 : 1.37 * (indice + 1) }
    const base = nombre === 'smoothie' ? path.join(salida, 'licuado') : path.join(salida, 'defaults', nombre)
    for (const profundidad of [false, true]) {
      const [ancho, alto] = profundidad ? TAMANO_PROFUNDIDAD : TAMANO
      const datos = await pagina.evaluate(dibujar, { shader, uniformes, ancho, alto, profundidad })
      fs.writeFileSync(base + (profundidad ? '-depth.png' : '.jpg'), Buffer.from(datos.split(',')[1], 'base64'))
    }
    console.log(nombre)
  }
  await navegador.close()
}

main()
