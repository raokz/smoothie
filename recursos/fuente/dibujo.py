"""Geometría del logo Smoothie (canvas 256)"""
import json,subprocess,re
from geo import *
FR,MA,AR,CR,TI,DIM='#FF4D8D','#FFB533','#8B5CFF','#FFF6EC','#1C1420','#3B2D45'
TILT=-6;DX=4.8;DY=3.4
def unir(ls): return json.loads(subprocess.run(['node','unir.js'],input=json.dumps(ls),capture_output=True,text=True,check=True).stdout)
class Tr(T):
    def __init__(s,a=0,k=1,dx=0,dy=0): super().__init__(a);s.k=k;s.dx=dx;s.dy=dy
    def __call__(s,x,y):
        c,q=math.cos(s.a),math.sin(s.a);X,Y=x-128,y-128
        return f"{n((128+X*c-Y*q)*s.k+s.dx)} {n((128+X*q+Y*c)*s.k+s.dy)}"
esc=lambda d,k:re.sub(r'A([\d.]+) ([\d.]+) 0',lambda m:f"A{n(float(m[1])*k)} {n(float(m[2])*k)} 0",d)
Y0,Y1,X0,X1=112,240,36,220;INS=(Y1-Y0)/math.tan(math.radians(81))   # pared a 81°, 75° ya inclinada
Lx=lambda y:X0+INS*(y-Y0)/(Y1-Y0);Rx=lambda y:X1-INS*(y-Y0)/(Y1-Y0)
def tiles(t=I,gp=12,espejo=False,m=126,ym=168):
    r,R=10,32
    if espejo:
        m=256-m
        return [poly([(m+gp/2,Y0),(Rx(Y0),Y0),(Rx(Y1),Y1),(m+gp/2,Y1)],[r,r,R,r],t),
                poly([(Lx(Y0),Y0),(m-gp/2,Y0),(m-gp/2,ym-gp/2),(Lx(ym-gp/2),ym-gp/2)],r,t),
                poly([(Lx(ym+gp/2),ym+gp/2),(m-gp/2,ym+gp/2),(m-gp/2,Y1),(Lx(Y1),Y1)],[r,r,r,R],t)]
    return [poly([(Lx(Y0),Y0),(m-gp/2,Y0),(m-gp/2,Y1),(Lx(Y1),Y1)],[r,r,r,R],t),
            poly([(m+gp/2,Y0),(Rx(Y0),Y0),(Rx(ym-gp/2),ym-gp/2),(m+gp/2,ym-gp/2)],r,t),
            poly([(m+gp/2,ym+gp/2),(Rx(ym+gp/2),ym+gp/2),(Rx(Y1),Y1),(m+gp/2,Y1)],[r,r,R,r],t)]
def tapa(t=I,gp=12): return rr(22,Y0-gp-36,212,36,18,t)
def puntos(t=I,ccw=True):
    y=Y0-12-36;return rr(40,y+11,36,14,7,t,ccw)+disc(92,y+18,7,t,ccw)+disc(115,y+18,7,t,ccw)
def sorbete(t=I,w=20,y1=78): 
    x=158;dx=(y1-22)/math.tan(math.radians(81));return [cap(x,y1,x+dx,22,w,t),cap(x+dx,22,x+dx+38,22,w,t)]
def simbolo(k=1,dx=0,dy=0,chico=False):
    """[tapa+sorbete, frambuesa, mango, arándano] listos para pintar"""
    t=Tr(TILT,k,dx+DX*k,dy+DY*k);gp=16 if chico else 12
    top=unir([[esc(d,k) for d in [tapa(t,gp)]+sorbete(t,24 if chico else 20)]])[0]
    if not chico: top+=esc(puntos(t),k)
    return [top]+[esc(d,k) for d in tiles(t,gp)]
# ---- letras, misma receta que raokz ----
def lt_s(x,b,R,w):
    r=R/2;t=b-2*R-w/2;l=x+w/2;W=R*1.42;m=b-w/2-R
    return cap(l+r,t,l+W,t,w)+arc(l+r,t+r,r,90,270,w)+cap(l+r,m,l+W-r,m,w)+arc(l+W-r,m+r,r,-90,90,w)+cap(l,b-w/2,l+W-r,b-w/2,w),W+w
def arco(x,b,R,w,r):
    t=b-2*R-w/2;return arc(x+r,t+r,r,180,360,w)+cap(x+2*r,t+r,x+2*r,b-w/2,w)
def lt_m(x,b,R,w):
    # el segundo arco arranca apenas adentro del palo, así la unión no deja muescas
    r=R*.68;l=x+w/2;t=b-2*R-w/2;P2=arc(l+3*r,t+r,r,176,360,w)+cap(l+4*r,t+r,l+4*r,b-w/2,w)
    return cap(l,t+r,l,b-w/2,w)+arco(l,b,R,w,r)+P2,4*r+w
def lt_o(x,b,R,w): return ring(x+R+w/2,b-R-w/2,R,w),2*R+w
def lt_t(x,b,R,w): H=2*R+w;W=R*1.35;return cap(x+w/2,b-H+w/2,x+w/2+W,b-H+w/2,w)+cap(x+w/2+W/2,b-H*1.32+w/2,x+w/2+W/2,b-w/2,w),W+w
def lt_h(x,b,R,w): H=2*R+w;r=R*.8;l=x+w/2;return cap(l,b-H*1.45+w/2,l,b-w/2,w)+arco(l,b,R,w,r),2*r+w
def lt_i(x,b,R,w): H=2*R+w;return cap(x+w/2,b-H+w/2,x+w/2,b-w/2,w)+disc(x+w/2,b-H*1.45+w*.6,w*.6),w
def lt_e(x,b,R,w):
    c=x+R+w/2;m=b-R-w/2;o=R+w/2;q=R-w/2;h=w*.36;k=math.radians(325);P=lambda r:f"{n(c+r*math.cos(k))} {n(m+r*math.sin(k))}"
    e=w*.3;kx=lambda y,r:math.sqrt(r*r-y*y)
    # arco y remate en un solo trazo: baja vertical, redondea y vuelve como barra. Sin escalón.
    remate=(f"M{P(o)}A{n(o)} {n(o)} 0 0 1 {n(c+o)} {n(m)}L{n(c+o)} {n(m+h-e)}A{n(e)} {n(e)} 0 0 1 {n(c+o-e)} {n(m+h)}"
            f"L{n(c-R)} {n(m+h)}L{n(c-R)} {n(m-h)}L{n(c+kx(h,q))} {n(m-h)}A{n(q)} {n(q)} 0 0 0 {P(q)}Z")
    return arc(c,m,R,66,335,w)+remate,2*R+w
def palabra(x,b,R=42,w=32,gap=17):
    out=[];pos=[]
    for i,ch in enumerate('smoothie'):
        d,a=globals()['lt_'+ch](x,b,R,w);out.append([d]);pos.append((x,x+a));x+=a+gap*(.55 if ch=='t' else .6 if i==3 else 1)
    return unir(out),x-gap,pos
