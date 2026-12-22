"""Ruiditos de licuado para la intro de 4.6 s. Todo sintetizado y afinado en Do pentatónica (tiempos de anim.py)"""
import numpy as np,wave,subprocess,os
SR=48000;D=4.6;rng=np.random.default_rng(11);mix=np.zeros((int(SR*D),2));T=lambda s:np.arange(int(s*SR))/SR
nota=lambda s:261.63*2**(s/12)                      # semitonos desde el Do central
def band(n,lo,hi):
    f=np.fft.rfft(rng.standard_normal(n));w=np.fft.rfftfreq(n,1/SR);f*=1/(1+(lo/np.maximum(w,1))**6)/(1+(w/hi)**6);x=np.fft.irfft(f,n);return x/np.abs(x).max()
fase=lambda f:2*np.pi*np.cumsum(f)/SR
suave=lambda t,a,d:(1-np.exp(-t/a))*np.exp(-t/d)
def burbuja(f,dur=.09,sube=.5,brillo=.25):
    """gota/burbuja: un tono que sube mientras se apaga"""
    t=T(dur*4);fr=f*(1+sube*(1-np.exp(-t/dur)));p=fase(fr);return suave(t,.0012,dur*.75)*(np.sin(p)+brillo*np.sin(2*p)*np.exp(-t/(dur*.35)))
def plop(f):
    """ventana que cae en el vaso: golpe blando, burbuja y salpicadura"""
    t=T(.4);g=suave(t,.0015,.055)*np.sin(fase(f*.5*(1+.9*np.exp(-t/.018))));b=burbuja(f,.085,.6,.3);x=g*1.05
    o=int(.028*SR);b=b[:len(x)-o];x[o:o+len(b)]+=.75*b;m=int(.05*SR);x[:m]+=.16*band(m,900,5200)*suave(T(.05)[:m],.0006,.011);return x
def tapa():
    """tapa de plástico: dos chasquidos y un cuerpo hueco"""
    t=T(.22);x=np.zeros(len(t))
    for o,a in((0,1),(.021,.6)):
        i=int(o*SR);n=int(.03*SR);u=T(.03)[:n];x[i:i+n]+=a*(.5*band(n,1700,7500)*suave(u,.0003,.004)+.4*np.sin(2*np.pi*1240*u)*suave(u,.0004,.007))
    return x+.95*suave(t,.001,.042)*np.sin(fase(150*(1+.5*np.exp(-t/.012))))+.4*suave(t,.001,.03)*np.sin(2*np.pi*392*t)
def tubo():
    """sorbete que entra y hace tope"""
    t=T(.25);x=sum(a*suave(t,.0006,d)*np.sin(2*np.pi*f*t) for f,d,a in((nota(7),.06,.9),(nota(7)*3.01,.028,.35),(nota(7)*5.03,.014,.2)));n=int(.012*SR);x[:n]+=.3*band(n,2500,8000)*suave(T(.012)[:n],.0003,.003);return x
def roce(d=.2):
    t=T(d);n=len(t);return band(n,1400,4200)*(t/d)**2*(.6+.4*np.sin(fase(60+90*t/d)))*np.minimum(1,(d-t)/.008)
def punto(f):
    t=T(.06);return suave(t,.0005,.012)*(np.sin(2*np.pi*f*t)+.3*np.sin(2*np.pi*f*2.7*t))
def sorbo(d=.24):
    """sorbida: aire angosto que sube, cortado por burbujitas"""
    t=T(d);n=len(t);u=t/d;x=.5*band(n,500,2600)*(.45+.55*np.abs(np.sin(fase(26+24*u))))+.28*np.sin(fase(230+520*u**2)+1.6*np.sin(fase(34+20*u)))
    return x*np.sin(np.pi*np.minimum(1,u*.62+.02))*np.minimum(1,(d-t)/.02)*np.minimum(1,t/.02)
def vuelo(d=.6):
    """silbidito que acompaña la altura de la gota: sube 0.26 s y cae"""
    t=T(d);h=np.where(t<.26,np.sin(np.pi/2*np.minimum(t/.26,1)),1-(np.maximum(t-.26,0)/.34)**1.7);return np.sin(fase(nota(12)*2**(h*7/12)))*np.sin(np.pi*np.minimum(1,t/d))**.7*np.minimum(1,(d-t)/.03)
def campana(f,d):
    t=T(d*4);return suave(t,.002,d)*(np.sin(2*np.pi*f*t)+.22*np.sin(2*np.pi*f*3.93*t)*np.exp(-t/(d*.25))+.18*np.sin(4*np.pi*f*t)*np.exp(-t/(d*.5)))
def pon(t,x,vol=1,pan=0):
    o=int(round(t*SR));x=x[:len(mix)-o];mix[o:o+len(x),0]+=x*vol*np.cos((pan+1)*np.pi/4);mix[o:o+len(x),1]+=x*vol*np.sin((pan+1)*np.pi/4)
V=-.35                                                         # el vaso está a la izquierda
EV=[]
def ev(n,t,x,vol,pan): EV.append((n,t));pon(t,x,vol,pan)
for n_,t,s in(('ventana 1',.35,0),('ventana 2',.55,4),('ventana 3',.75,7)): ev(n_,t,plop(nota(s)),.9,V)
ev('tapa',1.05,tapa(),.85,V)
pon(1.28,roce(),.13,V);ev('sorbete',1.48,tubo(),.6,V)
for i in range(3): pon(1.42+.09*i,punto(nota(24+(0,4,7)[i])),.22,V)       # workspaces
for j,s in enumerate((0,2,4,7,9,12,14,16)): ev('smoothie'[j],1.62+.085*j+.05,burbuja(nota(s+12),.05,.22,.2),.42+.02*j,-.2+.1*j)   # letras
pon(2.36,sorbo(),1.05,V);ev('sale la gota',2.6,burbuja(nota(12),.04,1.1,.3),.6,V+.05)
v=vuelo();u=np.linspace(V,.55,len(v));o=int(2.6*SR);mix[o:o+len(v),0]+=.15*v*np.cos((u+1)*np.pi/4);mix[o:o+len(v),1]+=.15*v*np.sin((u+1)*np.pi/4)
ev('punto de la i',3.2,plop(nota(12)),.85,.4)
for k,(s,p) in enumerate(((12,-.4),(16,0),(19,.3),(24,.45))): pon(3.215+.045*k,campana(nota(s),.3),.25-.02*k,p)      # acorde final
# salita chica
n=int(.2*SR);t=np.arange(n)/SR;N=len(mix);F=lambda x:np.fft.rfft(x,2*N)
wet=np.stack([np.fft.irfft(F(mix.mean(1))*F(rng.standard_normal(n)*np.exp(-t/.045)*(t>.005)),2*N)[:N] for _ in(0,1)],1)
mix+=wet*(.12*np.abs(mix).max()/np.abs(wet).max())
# pico a -6 dB: queda al mismo volumen que la intro de raokz
mix=np.tanh(mix*1.4/np.abs(mix).max());mix*=10**(-6/20)/np.abs(mix).max();mix[-7200:]*=np.linspace(1,0,7200)[:,None]
if __name__=='__main__':
    A='../animaciones/';os.makedirs(A+'sonido',exist_ok=True);W=A+'sonido/smoothie-intro.wav'
    with wave.open(W,'wb') as w: w.setnchannels(2);w.setsampwidth(2);w.setframerate(SR);w.writeframes((mix*32767).astype('<i2').tobytes())
    ff=lambda *a:subprocess.run(['ffmpeg','-v','error','-y',*a],check=True);ff('-i',W,'-b:a','160k',A+'sonido/smoothie-intro.mp3');P=A+'video/smoothie-intro-'
    for a,b,c in(('1080p.mp4','1080p-sonido.mp4',['aac','-b:a','256k','-movflags','+faststart']),('transparente.webm','transparente-sonido.webm',['libopus','-b:a','160k'])):
        ff('-i',P+a,'-i',W,'-map','0:v','-map','1:a','-c:v','copy','-c:a',*c,P+b)
