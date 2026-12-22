"""Compara el arranque de cada ruido (en el MP4 final) con el impacto que se ve"""
import numpy as np,subprocess
import sonido as s
SR=48000;f='../animaciones/video/smoothie-intro-1080p-sonido.mp4'
x=np.frombuffer(subprocess.run(['ffmpeg','-v','error','-i',f,'-ac','1','-ar',str(SR),'-f','f32le','-'],capture_output=True,check=True).stdout,'<f4')
h=48;w=480;E=np.array([np.sqrt(np.mean(np.diff(x[i:i+w])**2)) for i in range(0,len(x)-w,h)])+1e-6;d=np.log(E[5:]/E[:-5])
for n,t in s.EV:
    a=int((t-.03)*SR/h);b=int((t+.03)*SR/h);k=a+int(np.argmax(d[a:b]));print(f'{n:14s} visto {t:.3f}  sonido {(k*h+w)/SR:.3f}  dif {((k*h+w)/SR-t)*1000:+.0f} ms')
