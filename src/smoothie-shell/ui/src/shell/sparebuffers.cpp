#include "sparebuffers.h"

#include <QOpenGLContext>
#include <QQuickWindow>
#include <QRunnable>
#include <QSGRendererInterface>
#include <chrono>
#include <qpa/qplatformwindow.h>

using std::chrono::milliseconds;

namespace {

constexpr milliseconds kStillAfter{200};
constexpr milliseconds kRedrawEvery{40};
constexpr int kFramesThatMayNeedAThirdBuffer = 3;
constexpr int kRedrawsUntilTheSpareIsFreed = 24;

class SurfaceRelease : public QRunnable
{
public:
    explicit SurfaceRelease(QQuickWindow *window) : m_window(window) {}

    void run() override
    {
        if (QOpenGLContext *context = QOpenGLContext::currentContext())
            context->doneCurrent();
        m_window->handle()->invalidateSurface();
    }

private:
    QQuickWindow *m_window;
};

}

void SpareBuffers::attach(QQuickWindow *window)
{
    if (window)
        new SpareBuffers(window);
}

void SpareBuffers::releaseBeforeHiding(QQuickWindow *window)
{
    if (window->rendererInterface()->graphicsApi() != QSGRendererInterface::OpenGL)
        return;
    window->scheduleRenderJob(new SurfaceRelease(window), QQuickWindow::NoStage);
}

SpareBuffers::SpareBuffers(QQuickWindow *window)
    : QObject(window)
    , m_window(window)
{
    m_stillFor.setSingleShot(true);
    m_stillFor.setInterval(kStillAfter);
    connect(&m_stillFor, &QTimer::timeout, this, &SpareBuffers::motionStopped);
    m_redraws.setInterval(kRedrawEvery);
    connect(&m_redraws, &QTimer::timeout, this, &SpareBuffers::redrawUnchanged);
    connect(m_window, &QQuickWindow::frameSwapped, this, &SpareBuffers::frameShown,
            Qt::QueuedConnection);
}

void SpareBuffers::frameShown()
{
    if (m_redrawAsked) {
        m_redrawAsked = false;
        return;
    }
    if (m_redraws.isActive())
        m_redraws.stop();
    ++m_framesInMotion;
    m_stillFor.start();
}

void SpareBuffers::motionStopped()
{
    const bool mayHoldASpare = m_framesInMotion >= kFramesThatMayNeedAThirdBuffer;
    m_framesInMotion = 0;
    if (!mayHoldASpare || !m_window->isVisible())
        return;
    m_redrawsLeft = kRedrawsUntilTheSpareIsFreed;
    m_redraws.start();
}

void SpareBuffers::redrawUnchanged()
{
    if (m_redrawsLeft-- <= 0 || !m_window->isVisible()) {
        m_redraws.stop();
        return;
    }
    m_redrawAsked = true;
    m_window->update();
}
