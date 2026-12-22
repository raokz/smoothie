#include "jslinesocket.h"

#include <QHash>
#include <QPointer>
#include <emscripten.h>
#include <emscripten/bind.h>
#include <string>

namespace {

QHash<int, QPointer<JsLineSocket>> &links()
{
    static QHash<int, QPointer<JsLineSocket>> all;
    return all;
}

int g_nextId = 1;

JsLineSocket *linkOf(int id)
{
    return links().value(id).data();
}

void linkOpened(int id)
{
    if (JsLineSocket *link = linkOf(id))
        QMetaObject::invokeMethod(link, [link] { link->opened(); }, Qt::QueuedConnection);
}

void linkData(int id, const std::string &text)
{
    if (JsLineSocket *link = linkOf(id)) {
        const QByteArray bytes(text.data(), qsizetype(text.size()));
        QMetaObject::invokeMethod(
            link, [link, bytes] { link->received(bytes); }, Qt::QueuedConnection);
    }
}

void linkClosed(int id)
{
    if (JsLineSocket *link = linkOf(id))
        QMetaObject::invokeMethod(link, [link] { link->ended(); }, Qt::QueuedConnection);
}

}

EMSCRIPTEN_BINDINGS(smoothie_link)
{
    emscripten::function("smoothieLinkOpened", &linkOpened);
    emscripten::function("smoothieLinkData", &linkData);
    emscripten::function("smoothieLinkClosed", &linkClosed);
}

JsLineSocket::JsLineSocket(QObject *parent)
    : QIODevice(parent)
    , m_id(g_nextId++)
{
    links().insert(m_id, this);
}

JsLineSocket::~JsLineSocket()
{
    links().remove(m_id);
    abort();
}

void JsLineSocket::connectToServer(const QString &name)
{
    if (m_state != UnconnectedState)
        return;
    m_in.clear();
    setState(ConnectingState);
    const QByteArray path = name.toUtf8();
    const int ok = EM_ASM_INT(
        {
            const link = globalThis.smoothieLink;
            if (!link || !link.open)
                return 0;
            link.open($0, UTF8ToString($1));
            return 1;
        },
        m_id, path.constData());
    if (!ok)
        QMetaObject::invokeMethod(this, [this] { failed(); }, Qt::QueuedConnection);
}

void JsLineSocket::disconnectFromServer()
{
    abort();
}

void JsLineSocket::failed()
{
    Q_EMIT errorOccurred();
    ended();
}

void JsLineSocket::opened()
{
    if (m_state != ConnectingState)
        return;
    open(QIODevice::ReadWrite | QIODevice::Unbuffered);
    setState(ConnectedState);
    Q_EMIT connected();
}

void JsLineSocket::received(const QByteArray &bytes)
{
    if (m_state != ConnectedState)
        return;
    m_in.append(bytes);
    Q_EMIT readyRead();
}

void JsLineSocket::ended()
{
    if (m_state == UnconnectedState)
        return;
    if (isOpen())
        close();
    m_in.clear();
    setState(UnconnectedState);
    Q_EMIT disconnected();
}

void JsLineSocket::abort()
{
    if (m_state == UnconnectedState)
        return;
    EM_ASM(
        {
            const link = globalThis.smoothieLink;
            if (link && link.close)
                link.close($0);
        },
        m_id);
    ended();
}

void JsLineSocket::setState(LocalSocketState state)
{
    if (state == m_state)
        return;
    m_state = state;
    Q_EMIT stateChanged(state);
}

qint64 JsLineSocket::bytesAvailable() const
{
    return m_in.size() + QIODevice::bytesAvailable();
}

bool JsLineSocket::canReadLine() const
{
    return m_in.contains('\n') || QIODevice::canReadLine();
}

qint64 JsLineSocket::readData(char *data, qint64 maxSize)
{
    const qint64 n = std::min<qint64>(maxSize, m_in.size());
    memcpy(data, m_in.constData(), size_t(n));
    m_in.remove(0, n);
    return n;
}

qint64 JsLineSocket::readLineData(char *data, qint64 maxSize)
{
    const qsizetype end = m_in.indexOf('\n');
    const qint64 want = end < 0 ? m_in.size() : end + 1;
    return readData(data, std::min(want, maxSize));
}

qint64 JsLineSocket::writeData(const char *data, qint64 size)
{
    if (m_state != ConnectedState)
        return -1;
    EM_ASM(
        {
            const link = globalThis.smoothieLink;
            if (link && link.send)
                link.send($0, UTF8ToString($1, $2));
        },
        m_id, data, int(size));
    return size;
}
