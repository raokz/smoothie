#pragma once

#include <QObject>
#include <QTimer>

class QQuickWindow;

class SpareBuffers : public QObject
{
    Q_OBJECT
public:
    static void attach(QQuickWindow *window);
    static void releaseBeforeHiding(QQuickWindow *window);

private:
    explicit SpareBuffers(QQuickWindow *window);
    void frameShown();
    void motionStopped();
    void redrawUnchanged();

    QQuickWindow *m_window;
    QTimer m_stillFor;
    QTimer m_redraws;
    int m_framesInMotion = 0;
    int m_redrawsLeft = 0;
    bool m_redrawAsked = false;
};
