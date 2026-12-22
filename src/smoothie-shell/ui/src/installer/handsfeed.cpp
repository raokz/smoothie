#include "handsfeed.h"

#include <QQmlEngine>

#include <unistd.h>

namespace {

constexpr int kStandardInput = 0;
constexpr qsizetype kReadChunkBytes = 4096;

}

HandsFeed::HandsFeed(QObject *parent)
    : QObject(parent)
{
}

HandsFeed *HandsFeed::instance()
{
    static HandsFeed *feed = new HandsFeed();
    return feed;
}

HandsFeed *HandsFeed::create(QQmlEngine *, QJSEngine *)
{
    QQmlEngine::setObjectOwnership(instance(), QQmlEngine::CppOwnership);
    return instance();
}

void HandsFeed::listenToStandardInput()
{
    if (m_notifier)
        return;
    m_notifier = new QSocketNotifier(kStandardInput, QSocketNotifier::Read, this);
    connect(m_notifier, &QSocketNotifier::activated, this, &HandsFeed::readLines);
}

void HandsFeed::readLines()
{
    char chunk[kReadChunkBytes];
    const ssize_t got = ::read(kStandardInput, chunk, sizeof chunk);
    if (got <= 0) {
        m_notifier->setEnabled(false);
        return;
    }
    m_pending.append(chunk, got);
    for (qsizetype end = m_pending.indexOf('\n'); end >= 0; end = m_pending.indexOf('\n')) {
        const QString line = QString::fromUtf8(m_pending.left(end)).trimmed();
        m_pending.remove(0, end + 1);
        if (!line.isEmpty())
            Q_EMIT words(line.split(u' ', Qt::SkipEmptyParts));
    }
}
