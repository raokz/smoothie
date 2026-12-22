"""SVG animados de Smoothie (CSS)"""
import os
from dibujo import *
A_='../animaciones/';O=A_+'svg/';os.makedirs(O,exist_ok=True)
t=lambda x:f'transform:{x}'
N='none';SNAP='step-end';IN='cubic-bezier(.5,0,.9,.5)';OUT='cubic-bezier(.2,.7,.3,1)';LIN='linear'
class An:
    def __init__(s,name,D): s.n=name;s.D=D;s.css='';s.i=0
    def kf(s,frames):
        s.i+=1;kn=f'{s.n}{s.i}';fr=sorted(frames,key=lambda f:f[0])
        if fr[0][0]>0: fr=[(0,fr[0][1])]+fr
        if fr[-1][0]<s.D: fr.append((s.D,fr[-1][1]))
        s.css+=f'@keyframes {kn}{{'+''.join(f'{f[0]/s.D*100:.2f}%{{{f[1]}'+(f';animation-timing-function:{f[2]}' if len(f)>2 else '')+'}' for f in fr)+'}';return kn
    def __call__(s,sel,*grupos):
        ks=','.join(f'{s.kf(g)} {s.D}s infinite ease-in-out' for g in grupos);s.css+=f'.{s.n} {sel}{{animation:{ks}}}\n'
    def vis(s,ivs):
        f=[(0,f'opacity:{int(any(a<=0<b for a,b in ivs))}',SNAP)]
        for a,b in ivs:
            if a>0:f.append((a,'opacity:1',SNAP))
            if b<s.D:f.append((b,'opacity:0',SNAP))
        return f
    def style(s,extra=''):
        n=s.n;return (f'<style>.{n} .t,.{n} .ind,.{n} .L,.{n} .bx{{transform-box:fill-box;transform-origin:50% 50%}}.{n} .vaso{{transform-origin:126px 244px}}.{n} .tap{{transform-origin:128px 100px}}.{n} .sor{{transform-origin:158px 96px}}.{n} .x{{opacity:0}}{extra}\n'
                      f'{s.css}@media (prefers-reduced-motion:reduce){{.{n} *{{animation:none!important}}}}</style>')
C3=(FR,MA,AR);T3=tiles()
yl=Y0-12-36+11
IND=[(40,36),(85,14),(108,14)]
ind=lambda:''.join(f'<rect class="ind i{i}" x="{x}" y="{yl}" width="{w}" height="14" rx="7" fill="{TI}"/>' for i,(x,w) in enumerate(IND))
sor=lambda:f'<g class="sor"><path d="{"".join(sorbete())}"/></g>'
def vaso(contenido,extra=''):
    return f'<g transform="translate({DX} {DY}) rotate({TILT} 128 128)"><g class="vaso">{contenido}<g class="tap" fill="{CR}">{sor()}<path d="{tapa()}"/>{ind()}</g>{extra}</g></g>'
CAJA=[(Lx(Y0),Y0,120-Lx(Y0),128),(132,Y0,Rx(Y0)-132,50),(132,174,Rx(174)-132,66)]
def ola(i,n_):
    """ventana i llena de licuado con superficie ondulada"""
    x,y,w,h=CAJA[i];p=44;x0=x-p;d=f'M{n(x0)} {n(y)}'
    k=0
    while x0+k*p/2<x+w+p*1.5: d+=('q' if 1 else '')+f'{p/4} {-9 if k%2 else 9} {p/2} 0';k+=1
    d+=f'V{n(y+h+30)}H{n(x0)}Z'
    return f'<path d="{T3[i]}" fill="{DIM}"/><g clip-path="url(#{n_}c{i})"><g class="niv n{i}"><path class="olita" d="{d}" fill="{C3[i]}"/></g></g>'
clips=lambda n_:'<defs>'+''.join(f'<clipPath id="{n_}c{i}"><path d="{T3[i]}"/></clipPath>' for i in range(3))+'</defs>'
A={};BODY={}
# 1 servir -------------------------------------------------------------
a=A['servir']=An('servir',3.4)
def nivel(i,s0,s1,f0,f1,D):
    h=CAJA[i][3]+14;return [(0,t('translateY(-14px)')),(s0,t('translateY(-14px)'),IN),(s1,t(f'translateY({h}px)'),SNAP),(f0,t(f'translateY({h}px)'),OUT),(f1,t('translateY(-14px)'))]
a('.n0',nivel(0,.45,1.05,1.2,1.95,3.4));a('.n2',nivel(2,.55,1.05,1.65,2.15,3.4));a('.n1',nivel(1,.4,.85,1.95,2.4,3.4))
a.css+='@keyframes olita{to{transform:translateX(-44px)}}.servir .olita{animation:olita .68s linear infinite}\n'
a('.vaso',[(.35,t(N)),(.6,t('scale(.95,1.04)')),(.75,t('scale(.93,1.05)')),(1.05,t('scale(.95,1.03)')),(1.15,t('scale(1.05,.95)')),(1.3,t(N)),(2.4,t(N)),(2.5,t('scale(1.02,.98)')),(2.78,t('scale(1.05,.93)')),(2.92,t('scale(.98,1.03)')),(3.08,t(N))])
a('.tap',[(2.4,t(N),OUT),(2.6,t('translateY(-26px) rotate(-5deg)'),IN),(2.78,t('translateY(3px)')),(2.9,t('translateY(-4px) rotate(1deg)')),(3.02,t(N))])
a('.sor',[(.4,t(N)),(.5,t('scale(1.05,.95)')),(.62,t('scale(.96,1.05)')),(.74,t('scale(1.05,.95)')),(.86,t('scale(.96,1.05)')),(1.0,t(N)),(2.6,t('rotate(0)')),(2.8,t('rotate(8deg)')),(2.95,t('rotate(-5deg)')),(3.1,t(N))])
for i in range(3): a(f'.i{i}',[(2.78+.06*i,t(N)),(2.86+.06*i,t('scale(1.35)')),(3.0+.06*i,t(N))])
BODY['servir']=clips('servir')+vaso(''.join(ola(i,'servir') for i in range(3)))
# 2 workspaces ---------------------------------------------------------
a=A['workspaces']=An('workspaces',4.2)
m2=tiles(espejo=True)
m,ym,g_=126,182,12;r=10
m3=[poly([(Lx(Y0),Y0),(m-6,Y0),(m-6,ym-6),(Lx(ym-6),ym-6)],r),poly([(m+6,Y0),(Rx(Y0),Y0),(Rx(ym-6),ym-6),(m+6,ym-6)],r),poly([(Lx(ym+6),ym+6),(Rx(ym+6),ym+6),(Rx(Y1),Y1),(Lx(Y1),Y1)],[r,r,32,32])]
PASO=206
lay=''.join(f'<g transform="translate({j*PASO} 0)">'+''.join(f'<path d="{d}" fill="{c}"/>' for d,c in zip(ps,cs))+'</g>' for j,(ps,cs) in enumerate([(T3,C3),(m2,(AR,FR,MA)),(m3,(MA,AR,FR))]))
X=lambda j:t(f'translateX({-j*PASO}px)');S_='cubic-bezier(.35,1.25,.5,1)'
a('.pl',[(.8,X(0),S_),(1.3,X(1)),(2.0,X(1),S_),(2.5,X(2)),(3.2,X(2),'cubic-bezier(.4,1.12,.5,1)'),(3.8,X(0))])
def est(s):
    x=40;o=[]
    for i in range(3): w=36 if i==s else 14;o.append((x,w));x+=w+9
    return o
for i in range(3):
    F=lambda s:f'x:{est(s)[i][0]}px;width:{est(s)[i][1]}px'
    a(f'.i{i}',[(.8,F(0),S_),(1.2,F(1)),(2.0,F(1),S_),(2.4,F(2)),(3.2,F(2),S_),(3.7,F(0))])
a('.vaso',[(.75,t(N)),(.95,t('rotate(4deg)')),(1.2,t('rotate(-2deg)')),(1.4,t(N)),(1.95,t(N)),(2.15,t('rotate(4deg)')),(2.4,t('rotate(-2deg)')),(2.6,t(N)),(3.15,t(N)),(3.4,t('rotate(-7deg)')),(3.7,t('rotate(3deg)')),(3.95,t(N))])
a('.sor',[(.8,t(N)),(1.0,t('rotate(-9deg)')),(1.25,t('rotate(6deg)')),(1.45,t(N)),(2.0,t(N)),(2.2,t('rotate(-9deg)')),(2.45,t('rotate(6deg)')),(2.65,t(N)),(3.2,t(N)),(3.45,t('rotate(13deg)')),(3.75,t('rotate(-7deg)')),(4.0,t(N))])
BODY['workspaces']=(f'<defs><clipPath id="wsc"><path d="{poly([(Lx(Y0),Y0),(Rx(Y0),Y0),(Rx(Y1),Y1),(Lx(Y1),Y1)],[10,10,32,32])}"/></clipPath></defs>'+vaso(f'<g clip-path="url(#wsc)"><g class="pl">{lay}</g></g>'))
# 3 licuadora ----------------------------------------------------------
a=A['licuadora']=An('licuadora',2.4)
giro=[0,1,2];ts=[.35+.16*i for i in range(10)]
for i in range(3):
    f=[(.25,f'fill:{C3[i]}')]
    for j,h in enumerate(ts[:9]): f.append((h+.08,f'fill:{C3[(i+j+1)%3]}'))
    sh=[(.25,t(N))]
    for j in range(17): h=.32+j*.09;s=1 if (i+j)%2 else -1;am=min(1,(j+2)/5)*(1 if j<14 else .5);sh.append((h,t(f'translate({s*4*am:.1f}px,{(-s if j%3 else s)*4*am:.1f}px) rotate({s*3*am:.1f}deg)')))
    a(f'.t{i}',f,sh+[(1.9,t(N))])
v=[(.12,t(N)),(.27,t('scale(1.05,.93)'))]
for j in range(18): h=.34+j*.085;s=1 if j%2 else -1;am=1 if j<14 else .5;v.append((h,t(f'translateX({s*4*am}px) rotate({s*2.2*am:.1f}deg)')))
a('.vaso',v+[(1.92,t('scale(.96,1.06)')),(2.08,t('scale(1.03,.97)')),(2.22,t(N))])
a('.tap',[(.3,t(N))]+[(.38+j*.12,t(f'translateY({-9 if j%2 else 1}px) rotate({(-2.5 if j%4==1 else 2) if j%2 else 0}deg)')) for j in range(13)]+[(1.95,t(N))])
gotas=''
for j,(h,dx,c,r_) in enumerate([(.55,26,FR,9),(.8,-34,MA,7),(1.05,34,AR,8),(1.3,-20,FR,7),(1.5,14,MA,9)]):
    gotas+=f'<circle class="x bx g{j}" cx="205" cy="22" r="{r_}" fill="{c}"/>'
    a(f'.g{j}',a.vis([(h,h+.62)]),[(h,t('scale(.3)'),OUT),(h+.22,t(f'translate({dx*.55:.0f}px,-24px)'),IN),(h+.62,t(f'translate({dx}px,58px) scale(.5)'))])
BODY['licuadora']=vaso(''.join(f'<path class="t t{i}" d="{T3[i]}" fill="{C3[i]}"/>' for i in range(3)),gotas)
# 4 cargando -----------------------------------------------------------
a=A['cargando']=An('cargando',2.4)
for i,h in ((0,.15),(1,.55),(2,.95)):
    e=1.75+.07*i
    a(f'.t{i}',[(h-.06,t('scale(.86)')+f';fill:{DIM}'),(h,t('scale(.8)')+f';fill:{C3[i]}'),(h+.14,t('scale(1.09)')+f';fill:{C3[i]}'),(h+.27,t(N)+f';fill:{C3[i]}'),(e,t(N)+f';fill:{C3[i]}'),(e+.16,t('scale(.86)')+f';fill:{DIM}'),(2.4,t('scale(.86)')+f';fill:{DIM}')])
    F=lambda s:f'x:{est(s)[i][0]}px;width:{est(s)[i][1]}px'
    a(f'.i{i}',[(0,F(0)),(.45,F(0),S_),(.7,F(1)),(.9,F(1),S_),(1.15,F(2)),(1.75,F(2),S_),(2.1,F(0))])
a('.vaso',[(.15,t(N)),(.24,t('scale(1.02,.97)')),(.38,t(N)),(.55,t(N)),(.64,t('scale(1.02,.97)')),(.78,t(N)),(.95,t(N)),(1.04,t('scale(1.02,.97)')),(1.2,t('translateY(-9px) scale(.98,1.03)')),(1.38,t('scale(1.04,.96)')),(1.55,t(N)),(1.75,t(N)),(1.95,t('scale(.95,1.03)')),(2.2,t(N))])
a('.sor',[(1.1,t(N)),(1.25,t('rotate(9deg)')),(1.45,t('rotate(-5deg)')),(1.6,t(N))])
BODY['cargando']=vaso(''.join(f'<path class="t t{i}" d="{T3[i]}" fill="{C3[i]}"/>' for i in range(3)))
def cuadrado(nm,bg,k=.76):
    a=A[nm];o=128-128*k;B={'full':f'<path fill="{TI}" d="M0 0H256V256H0Z"/>','disco':f'<circle cx="128" cy="128" r="128" fill="{TI}"/>','':''}[bg]
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" width="256" height="256" class="{nm}" role="img" aria-label="Smoothie: {nm}">{a.style()}{B}<g transform="translate({n(o)} {n(o)}) scale({k})">{BODY[nm]}</g></svg>'
for nm in A:
    open(f'{O}smoothie-{nm}.svg','w').write(cuadrado(nm,'disco',.72));open(f'{A_}.{nm}-full.svg','w').write(cuadrado(nm,'full'))
# 5 intro --------------------------------------------------------------
def intro(D,nm):
    a=An(nm,D);b=206;L,he,pos=palabra(292,b);R,w=42,32;H=2*R+w;xi=pos[6][0]
    ix,iy,ir=xi+w/2,b-H*1.45+w*.6,w*.6;L[6]=cap(xi+w/2,b-H+w/2,xi+w/2,b-w/2,w)
    for i,h in ((0,.05),(2,.25),(1,.45)):
        a(f'.t{i}',a.vis([(h,D)]),[(h,t('translateY(-330px) rotate(-14deg)'),IN),(h+.3,t('translateY(0) scale(1.1,.86)')),(h+.42,t('translateY(-7px) scale(.97,1.04)')),(h+.54,t(N))])
    a('.tap',a.vis([(.75,D)]),[(.75,t('translateY(-300px) rotate(10deg)'),IN),(1.05,t('translateY(4px)')),(1.17,t('translateY(-9px) rotate(-2deg)')),(1.3,t(N))])
    a('.sor',a.vis([(1.25,D)]),[(1.25,t('translateY(-220px)'),IN),(1.48,t('translateY(12px)')),(1.6,t('translateY(-4px) rotate(4deg)')),(1.75,t(N)),(2.45,t(N)),(2.55,t('scale(1.1,.85)')),(2.66,t('scale(.92,1.14)')),(2.85,t(N))])
    for i in range(3): a(f'.i{i}',[(1.3+.09*i,t('scale(0)')),(1.42+.09*i,t('scale(1.3)')),(1.54+.09*i,t(N))])
    a('.vaso',[(1.03,t(N)),(1.1,t('scale(1.05,.93)')),(1.25,t(N)),(1.46,t(N)),(1.53,t('scale(1.06,.92)')),(1.66,t('scale(.98,1.03)')),(1.8,t(N)),(2.4,t(N)),(2.55,t('scale(1.05,.93)')),(2.7,t('scale(.97,1.04)')),(2.9,t(N))])
    for j in range(8):
        h=1.62+.085*j;c=C3[j%3]
        q=[(h,t('translateY(60px) scale(.7,.3)'),OUT),(h+.17,t('translateY(-16px) scale(.95,1.12)')),(h+.32,t('translateY(0) scale(1.06,.92)')),(h+.45,t(N))]
        if j==6: q+=[(3.18,t(N)),(3.27,t('scale(1.12,.86)')),(3.4,t('scale(.95,1.05)')),(3.52,t(N))]
        a(f'.l{j}',a.vis([(h,D)]),q,[(h,f'fill:{c}'),(h+.4,f'fill:{c}'),(h+.75,f'fill:{CR}')])
    # la gota sale del sorbete y termina siendo el punto de la i
    px,py=[float(v) for v in Tr(TILT,1,DX,DY)(205,22).split()];dx,dy=px-ix,py-iy;t0,t1=2.6,3.2;ap=-26-iy
    fx=[(t0,t(f'translateX({dx:.0f}px)'),LIN),(t1,t(N))]
    fy=[(t0,t(f'translateY({dy:.0f}px) scale(.4)'),'cubic-bezier(.3,.6,.6,1)'),(t0+.26,t(f'translateY({ap:.0f}px)'),'cubic-bezier(.4,0,.75,.5)'),(t1,t('translateY(0)')),(t1+.08,t('translateY(8px) scale(1.25,.75)')),(t1+.2,t('translateY(-9px) scale(.94,1.08)')),(t1+.33,t(N))]
    a('.gx',a.vis([(t0,D)]),fx);a('.gota',fy,[(t0,f'fill:{MA}'),(t1+.15,f'fill:{MA}'),(t1+.6,f'fill:{CR}')])
    body=vaso(''.join(f'<path class="t t{i}" d="{T3[i]}" fill="{C3[i]}"/>' for i in range(3)))
    body=body.replace('class="vaso"','class="vaso"')+f'<g fill="{CR}">'+''.join(f'<path class="L l{j}" d="{d}"/>' for j,d in enumerate(L))+f'<g class="gx"><circle class="bx gota" cx="{n(ix)}" cy="{n(iy)}" r="{n(ir)}"/></g></g>'
    return a,body,(-40,-56,round(he+76),352)
for D,nm in((6.5,'intro'),(4.6,'introv')):
    a,b_,(x,y,w,h)=intro(D,nm);T_=lambda bg:f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{x} {y} {w} {h}" width="{w}" height="{h}" class="{nm}" role="img" aria-label="Smoothie">{a.style()}{bg}{b_}</svg>'
    if nm=='intro': open(O+'smoothie-intro.svg','w').write(T_(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="30" fill="{TI}"/>'));open(A_+'.intro-full.svg','w').write(T_(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="{TI}"/>'))
    else: open(A_+'.introv.svg','w').write(T_(''))
