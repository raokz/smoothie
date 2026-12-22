import math
def n(v): 
    s=f"{v:.2f}".rstrip('0').rstrip('.'); return '0' if s in('-0','') else s
class T:
    """rotation about a pivot, baked into coordinates"""
    def __init__(s,a=0,cx=128,cy=128): s.a=math.radians(a); s.cx=cx; s.cy=cy
    def __call__(s,x,y):
        c,k=math.cos(s.a),math.sin(s.a); dx,dy=x-s.cx,y-s.cy
        return f"{n(s.cx+dx*c-dy*k)} {n(s.cy+dx*k+dy*c)}"
I=T()
def rr(x,y,w,h,r,t=I,ccw=False):
    tl,tr,br,bl=(r,)*4 if not isinstance(r,(tuple,list)) else r
    X,Y=x+w,y+h
    if not ccw:
        return (f"M{t(x+tl,y)}L{t(X-tr,y)}A{n(tr)} {n(tr)} 0 0 1 {t(X,y+tr)}L{t(X,Y-br)}A{n(br)} {n(br)} 0 0 1 {t(X-br,Y)}"
                f"L{t(x+bl,Y)}A{n(bl)} {n(bl)} 0 0 1 {t(x,Y-bl)}L{t(x,y+tl)}A{n(tl)} {n(tl)} 0 0 1 {t(x+tl,y)}Z")
    return (f"M{t(x+tl,y)}A{n(tl)} {n(tl)} 0 0 0 {t(x,y+tl)}L{t(x,Y-bl)}A{n(bl)} {n(bl)} 0 0 0 {t(x+bl,Y)}L{t(X-br,Y)}"
            f"A{n(br)} {n(br)} 0 0 0 {t(X,Y-br)}L{t(X,y+tr)}A{n(tr)} {n(tr)} 0 0 0 {t(X-tr,y)}Z")
def disc(cx,cy,r,t=I,ccw=False):
    f=0 if ccw else 1
    return f"M{t(cx-r,cy)}A{n(r)} {n(r)} 0 1 {f} {t(cx+r,cy)}A{n(r)} {n(r)} 0 1 {f} {t(cx-r,cy)}Z"
def ring(cx,cy,R,w,t=I): return disc(cx,cy,R+w/2,t)+disc(cx,cy,R-w/2,t,True)
def cap(x1,y1,x2,y2,w,t=I):
    d=math.hypot(x2-x1,y2-y1); px,py=-(y2-y1)/d*w/2,(x2-x1)/d*w/2; r=n(w/2)
    return f"M{t(x1-px,y1-py)}L{t(x2-px,y2-py)}A{r} {r} 0 0 1 {t(x2+px,y2+py)}L{t(x1+px,y1+py)}A{r} {r} 0 0 1 {t(x1-px,y1-py)}Z"
def arc(cx,cy,R,a0,a1,w,t=I):
    """thick round-capped arc, clockwise on screen from a0 to a1 (deg, y down)"""
    p=lambda r,a:(cx+r*math.cos(math.radians(a)),cy+r*math.sin(math.radians(a)))
    o,i,c=R+w/2,R-w/2,n(w/2); L=1 if a1-a0>180 else 0
    return (f"M{t(*p(o,a0))}A{n(o)} {n(o)} 0 {L} 1 {t(*p(o,a1))}A{c} {c} 0 0 1 {t(*p(i,a1))}"
            f"A{n(i)} {n(i)} 0 {L} 0 {t(*p(i,a0))}A{c} {c} 0 0 1 {t(*p(o,a0))}Z")
def svg(paths,title,W=256,H=256):
    if isinstance(paths,str): paths=[("#111",paths)]
    b="\n".join(f'  <path fill="{c}" d="{d}"/>' for c,d in paths)
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {n(W)} {n(H)}" width="{n(W)}" height="{n(H)}" role="img">\n  <title>{title}</title>\n{b}\n</svg>\n'
def poly(pts,rs,t=I):
    """polígono con esquinas redondeadas (arco tangente exacto, sentido horario)"""
    if not isinstance(rs,(list,tuple)): rs=[rs]*len(pts)
    d='';N=len(pts)
    for i,(x,y) in enumerate(pts):
        ax,ay=pts[i-1];bx,by=pts[(i+1)%N];la,lb=math.hypot(ax-x,ay-y),math.hypot(bx-x,by-y)
        u,v=((ax-x)/la,(ay-y)/la),((bx-x)/lb,(by-y)/lb);th=math.acos(max(-1,min(1,u[0]*v[0]+u[1]*v[1])))
        q=min(rs[i]/math.tan(th/2),la*.5,lb*.5);r=q*math.tan(th/2);cr=u[0]*v[1]-u[1]*v[0]
        d+=('M' if not d else 'L')+t(x+u[0]*q,y+u[1]*q)+f"A{n(r)} {n(r)} 0 0 {1 if cr<0 else 0} {t(x+v[0]*q,y+v[1]*q)}"
    return d+'Z'
