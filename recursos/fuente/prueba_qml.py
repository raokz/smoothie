"""Carga los QML con Qt real, saca capturas y prueba el cierre de la pantalla de carga"""
import sys
from PySide6.QtCore import QTimer,QUrl
from PySide6.QtGui import QGuiApplication
from PySide6.QtQuick import QQuickView
app=QGuiApplication(sys.argv);v=QQuickView();v.engine().warnings.connect(lambda w:print('AVISO',[x.toString() for x in w]))
open('../exploracion/prueba.qml','w').write('''import QtQuick
import "../kit/qml"
Rectangle{width:900;height:420;color:"#1C1420"
 Row{x:10;y:10;spacing:14
  SmoothieLogo{size:200} SmoothieLogo{size:200;mono:true;color:"#cba6f7"} SmoothieLogo{size:40} SmoothieLogo{size:24} SmoothieLogo{size:22} SmoothieLogo{size:16} SmoothieLogo{size:16;mono:true;color:"#a6e3a1"} Rectangle{width:60;height:60;color:Colores.mango}}
 SmoothieSplash{id:s;objectName:"s";x:10;y:220;width:320;height:190;logoSize:120;border.color:"#555";onFinished:console.log("finished() ok")}
 SmoothieLogo{id:l;x:360;y:220;size:180;loading:true} SmoothieLogo{x:560;y:220;size:180;loading:true;mono:true;color:"#cba6f7"}
 Timer{interval:2000;running:true;onTriggered:{s.loading=false;l.loading=false}}}''')
v.setSource(QUrl.fromLocalFile('../exploracion/prueba.qml'));print('estado',v.status(),v.errors());v.show()
def g(i): v.grabWindow().save(f'../exploracion/qml{i}.png')
for i,t in enumerate((750,1300,3000)): QTimer.singleShot(t,lambda i=i:g(i))
QTimer.singleShot(3300,app.quit);app.exec()
