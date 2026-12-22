#include "replylog.h"

#include <cstdio>

using namespace Qt::StringLiterals;

void logFailedReply(const QString &what, bool ok, const QVariantMap &error)
{
    if (ok)
        return;
    std::fprintf(stderr, "smoothie-ui: %s: %s %s\n", qPrintable(what),
                 qPrintable(error.value(u"code"_s).toString()),
                 qPrintable(error.value(u"msg"_s).toString()));
}

void ReplyLog::report(bool ok, const QVariantMap &error) const
{
    logFailedReply(m_what, ok, error);
}
