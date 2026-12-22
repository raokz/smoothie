#pragma once

#include <QHash>
#include <QObject>
#include <QPointer>
#include <QStringList>
#include <QtQml/qqmlregistration.h>
#include <optional>

#if defined(Q_OS_WASM)
#include <QList>
#else
#include <QSet>
#include <QTimer>
#include <memory>

#include "dmabufplanes.h"
#endif

#if defined(Q_OS_WASM)
class QQuickItem;
class QQuickShaderEffectSource;
#else
class CaptureClient;
class DmabufTextures;
#endif
class QQuickWindow;
class QSGTexture;

class LiveCapture : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(int tickRate READ tickRate WRITE setTickRate NOTIFY tickRateChanged)
    Q_PROPERTY(int beat READ beat NOTIFY beaten)
    Q_PROPERTY(QStringList framed READ framed NOTIFY framedChanged)
    Q_PROPERTY(QStringList gone READ gone NOTIFY goneChanged)
    Q_PROPERTY(bool running READ running NOTIFY runningChanged)
public:
    explicit LiveCapture(QObject *parent = nullptr);
    ~LiveCapture() override;

    int tickRate() const { return m_tickRate; }
    void setTickRate(int fps);
    int beat() const { return m_beat; }
    QStringList framed() const { return m_framed; }
    QStringList gone() const { return m_gone; }
#if defined(Q_OS_WASM)
    bool running() const { return m_running; }
#else
    bool running() const { return m_client != nullptr; }
#endif

    Q_INVOKABLE void start(const QString &screen);
    Q_INVOKABLE void watch(const QStringList &identifiers, int fps);
    Q_INVOKABLE void unwatch(const QStringList &identifiers);
    Q_INVOKABLE void stop();

    QSGTexture *texture(const QString &key, QQuickWindow *window);
#if defined(Q_OS_WASM)
    void use(quint32) {}
    void unuse(const QString &, quint32) {}
    std::optional<quint32> shownBuffer(const QString &) const { return std::nullopt; }
#else
    void use(quint32 id);
    void unuse(const QString &key, quint32 id);
    std::optional<quint32> shownBuffer(const QString &key) const;
#endif

Q_SIGNALS:
    void tickRateChanged();
    void beaten();
    void framedChanged();
    void goneChanged();
    void runningChanged();
    void screenReady();
    void pictureChanged(const QString &key);

private:
#if defined(Q_OS_WASM)
    void capture(const QString &key, QQuickItem *item);
    void arrived(const QString &key);
    void showSpace(QQuickItem *space);
    void restoreSpaces();
    void windowsDropped(const QStringList &keys);

    QHash<QString, QPointer<QQuickShaderEffectSource>> m_sources;
    QList<QPointer<QQuickItem>> m_shownSpaces;
    QStringList m_framed, m_gone;
    int m_tickRate = 0;
    int m_beat = 0;
    int m_round = 0;
    bool m_running = false;
#else
    struct Stream {
        QHash<quint32, SharedPlanes> buffers;
        QSet<quint32> removed;
        std::optional<quint32> held;
        std::optional<quint32> shown;
    };

    void bufferAdded(const QString &key, quint32 id, const SharedPlanes &planes);
    void bufferRemoved(const QString &key, quint32 id);
    void frameReady(const QString &key, quint32 id);
    void sourceGone(const QString &key);
    void windowsDropped(const QStringList &keys);
    void tick();
    void show(const QString &key, Stream &stream, quint32 id);
    void giveBack(const QString &key, quint32 id);
    void watchWindow(QQuickWindow *window);

    QPointer<CaptureClient> m_client;
    std::shared_ptr<DmabufTextures> m_textures;
    QPointer<QQuickWindow> m_window;
    QMetaObject::Connection m_windowGone;
    QHash<QString, Stream> m_streams;
    QHash<quint32, int> m_users;
    QSet<quint32> m_doomed;
    QStringList m_framed, m_gone;
    QTimer m_ticker;
    int m_tickRate = 0;
    int m_beat = 0;
#endif
};
