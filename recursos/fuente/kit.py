import os
from dibujo import *
K='../kit/'
for d in('logo','icono','web','readme','impresion','qml'): os.makedirs(K+d,exist_ok=True)
def doc(ps,W=256,H=256,pre=''): return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {n(W)} {n(H)}" width="{n(W)}" height="{n(H)}" role="img">\n  <title>Smoothie</title>\n{pre}'+'\n'.join(f'  <path fill="{c}" d="{d}"/>' for c,d in ps)+'\n</svg>\n'
def w(f,s): open(K+f,'w').write(s)
PAL={'fondo-oscuro':(CR,FR,MA,AR),'fondo-claro':(TI,FR,MA,AR),'negro':('#000000',)*4,'blanco':('#FFFFFF',)*4}
sym=simbolo();ch=simbolo(chico=True)
hw,he,_=palabra(292,206);vw,ve,_=palabra(20,392);nw,ne,_=palabra(20,186);VW=round(ve+20)
vs=simbolo(.92,VW/2-.92*128,0)
for c,p in PAL.items():
    s=lambda q:list(zip(p,q))
    w(f'logo/smoothie-simbolo-{c}.svg',doc(s(sym)));w(f'logo/smoothie-simbolo-chico-{c}.svg',doc(s(ch)))
    w(f'logo/smoothie-horizontal-{c}.svg',doc(s(sym)+[(p[0],''.join(hw))],round(he+20)))
    w(f'logo/smoothie-vertical-{c}.svg',doc(s(vs)+[(p[0],''.join(vw))],VW,412))
    w(f'logo/smoothie-nombre-{c}.svg',doc([(p[0],''.join(nw))],round(ne+20),206))
# --- icono de 16 px ajustado a la grilla
U=16;g=lambda P,r:poly([(x*U,y*U) for x,y in P],[v*U for v in r] if isinstance(r,list) else r*U)
g16=[unir([[rr(1*U,4*U,14*U,2*U,U),rr(9*U,1*U,2*U,4*U,(U,0,0,0)),rr(9*U,1*U,5*U,2*U,(U,U,U,0))]])[0],
     g([(2,7),(7,7),(7,15),(3.3,15)],[.6,.5,.5,2]),g([(8,7),(14,7),(13.6,10),(8,10)],.5),g([(8,11),(13.4,11),(12.7,15),(8,15)],[.5,.5,2,.5])]
w('icono/smoothie-symbolic.svg','<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" width="16" height="16">\n  <title>Smoothie</title>\n  <path fill="currentColor" d="'+''.join(g16)+'"/>\n</svg>\n')
w('icono/smoothie-16.svg',doc(zip(PAL['fondo-oscuro'],g16)))
tile=lambda k,q=False,r=58:doc(zip(PAL['fondo-oscuro'],simbolo(k,128-128*k,128-128*k,q)),pre=f'  <path fill="{TI}" d="{rr(0,0,256,256,r) if r else "M0 0H256V256H0Z"}"/>\n')
w('icono/smoothie.svg',tile(.76));w('icono/smoothie-48.svg',tile(.84,True,52))
fv=[esc(re.sub(r'','',d),1) for d in g16]
w('web/favicon.svg',f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" width="256" height="256">\n  <title>Smoothie</title>\n  <path fill="{TI}" d="{rr(0,0,256,256,52)}"/>\n'+''.join(f'  <path fill="{c}" d="{d}"/>\n' for c,d in zip(PAL['fondo-oscuro'],g16))+'</svg>\n')
os.makedirs('../exploracion/tmp',exist_ok=True)
open('../exploracion/tmp/lleno.svg','w').write(tile(.72,r=0));open('../exploracion/tmp/maskable.svg','w').write(tile(.62,r=0))
open('piezas.json','w').write(json.dumps({'sym':sym,'ch':ch,'g16':g16}))
# --- banners para GitHub
def banner(W,H,ancho,c,bg,rx=0):
    p=PAL[c];lw=he-22.5;k=ancho/lw;hh=[esc(d,1) for d in sym]
    y=(H-(243.4-7.2)*k)/2-7.2*k;x=(W-ancho)/2-22.5*k
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}" role="img">\n  <title>Smoothie</title>\n  <rect width="{W}" height="{H}" rx="{rx}" fill="{bg}"/>\n  <g transform="translate({n(x)} {n(y)}) scale({k:.4f})">\n'
            +''.join(f'    <path fill="{a}" d="{d}"/>\n' for a,d in list(zip(p,hh))+[(p[0],''.join(hw))])+'  </g>\n</svg>\n')
w('readme/banner-oscuro.svg',banner(1280,320,760,'fondo-oscuro',TI,28));w('readme/banner-claro.svg',banner(1280,320,760,'fondo-claro',CR,28))
w('readme/vista-previa-github.svg',banner(1280,640,900,'fondo-oscuro',TI))
# --- stickers: 60 mm de corte + 3 mm de sangrado (4 unidades = 1 mm)
for nm,c,bg in(('oscuro','fondo-oscuro',TI),('crema','fondo-claro',CR)):
    w(f'impresion/smoothie-sticker-{nm}.svg',doc(zip(PAL[c],simbolo(.7,132-128*.7,132-128*.7)),264,264,f'  <path fill="{bg}" d="M0 0H264V264H0Z"/>\n'))
w('impresion/smoothie-sticker-linea-de-corte.svg','<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 264 264" width="264" height="264">\n  <title>Línea de corte, 60 mm</title>\n  <circle cx="132" cy="132" r="120" fill="none" stroke="#FF00FF" stroke-width="1"/>\n</svg>\n')
# --- componentes QML
q=lambda s:'"'+s+'"'
w('qml/SmoothieLogo.qml',f'''import QtQuick
import QtQuick.Shapes

// Logo de Smoothie en vectores. Sirve en la barra, el lanzador o la pantalla de carga.
//   SmoothieLogo {{ size: 22 }}                               a color
//   SmoothieLogo {{ size: 22; mono: true; color: "#cba6f7" }}  teñido con el tema
//   SmoothieLogo {{ size: 128; loading: true }}               cargando
Item {{
    id: root

    property real size: 24
    property bool mono: false
    property bool loading: false
    property color color: "{CR}"          // tapa y sorbete; con mono, todo el logo
    property color raspberry: "{FR}"
    property color mango: "{MA}"
    property color blueberry: "{AR}"

    implicitWidth: size
    implicitHeight: size

    // El dibujo cambia con el tamaño: menos detalle cuando es chico.
    readonly property var art: size < 24 ? tiny : size < 48 ? small : full
    readonly property var tiny: [
        {(","+chr(10)+"        ").join(map(q,g16))}
    ]
    readonly property var small: [
        {(","+chr(10)+"        ").join(map(q,ch))}
    ]
    readonly property var full: [
        {(","+chr(10)+"        ").join(map(q,sym))}
    ]

    component Piece: Shape {{
        id: piece
        property string d
        property color tint
        width: 256
        height: 256
        preferredRendererType: Shape.CurveRenderer
        ShapePath {{
            fillColor: piece.tint
            strokeColor: "transparent"
            strokeWidth: -1
            fillRule: ShapePath.WindingFill
            PathSvg {{ path: piece.d }}
        }}
    }}

    Item {{
        width: 256
        height: 256
        scale: root.size / 256
        transformOrigin: Item.TopLeft

        Piece {{ d: root.art[0]; tint: root.color }}

        Repeater {{
            model: [
                {{ cx: 85, cy: 182 }},
                {{ cx: 172, cy: 136 }},
                {{ cx: 173, cy: 203 }}
            ]
            Piece {{
                id: tile
                required property int index
                required property var modelData
                d: root.art[index + 1]
                tint: root.mono ? root.color : [root.raspberry, root.mango, root.blueberry][index]

                property real pop: 1
                transform: Scale {{
                    origin.x: tile.modelData.cx
                    origin.y: tile.modelData.cy
                    xScale: tile.pop
                    yScale: tile.pop
                }}

                SequentialAnimation {{
                    running: root.loading
                    loops: Animation.Infinite
                    onStopped: {{ tile.opacity = 1; tile.pop = 1 }}
                    PropertyAction {{ target: tile; property: "opacity"; value: 0.18 }}
                    PropertyAction {{ target: tile; property: "pop"; value: 0.86 }}
                    PauseAnimation {{ duration: 150 + tile.index * 350 }}
                    ParallelAnimation {{
                        NumberAnimation {{ target: tile; property: "opacity"; to: 1; duration: 90 }}
                        NumberAnimation {{ target: tile; property: "pop"; to: 1; duration: 320; easing.type: Easing.OutBack; easing.overshoot: 3 }}
                    }}
                    PauseAnimation {{ duration: 1250 - tile.index * 350 }}
                    ParallelAnimation {{
                        NumberAnimation {{ target: tile; property: "opacity"; to: 0.18; duration: 200 }}
                        NumberAnimation {{ target: tile; property: "pop"; to: 0.86; duration: 200; easing.type: Easing.InQuad }}
                    }}
                }}
            }}
        }}
    }}
}}
''')
w('qml/SmoothieSplash.qml',f'''import QtQuick

// Pantalla de carga. Ponela a pantalla completa y pasá loading a false cuando la shell esté lista.
Rectangle {{
    id: root

    property bool loading: true
    property real logoSize: Math.min(width, height) * 0.24
    signal finished()

    color: "{TI}"
    opacity: loading ? 1 : 0
    visible: opacity > 0
    onVisibleChanged: if (!visible && !loading) finished()

    Behavior on opacity {{ NumberAnimation {{ duration: 350; easing.type: Easing.InOutQuad }} }}

    SmoothieLogo {{
        anchors.centerIn: parent
        size: root.logoSize
        loading: root.loading
        scale: root.loading ? 1 : 1.15
        Behavior on scale {{ NumberAnimation {{ duration: 350; easing.type: Easing.OutBack }} }}
    }}
}}
''')
w('qml/Colores.qml',f'''pragma Singleton
import QtQuick

QtObject {{
    readonly property color frambuesa: "{FR}"
    readonly property color mango: "{MA}"
    readonly property color arandano: "{AR}"
    readonly property color crema: "{CR}"
    readonly property color tinta: "{TI}"
}}
''')
w('qml/qmldir','SmoothieLogo SmoothieLogo.qml\nSmoothieSplash SmoothieSplash.qml\nsingleton Colores Colores.qml\n')
