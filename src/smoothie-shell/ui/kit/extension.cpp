#include "extension.h"

#include <QQmlContext>
#include <QQmlEngine>
#include <QUrl>

#include "core/corehandle.h"
#include "core/replylog.h"
#include "shell/shell.h"

using namespace Qt::StringLiterals;

namespace {

constexpr QStringView kInstalledExtensions = u"/share/smoothie/extensions/";
constexpr QStringView kSurfacePrefix = u"ext.";

QString extensionIdOf(const QUrl &file)
{
    const QString path = file.toLocalFile();
    const qsizetype at = path.indexOf(kInstalledExtensions);
    if (at < 0)
        return {};
    const qsizetype from = at + kInstalledExtensions.size();
    const qsizetype end = path.indexOf(u'/', from);
    return end < 0 ? QString() : path.mid(from, end - from);
}

}

void Extension::classBegin()
{
    const QQmlContext *context = qmlContext(this);
    const QString id = context ? extensionIdOf(context->baseUrl()) : QString();
    if (id.isEmpty()) {
        qWarning("Extension: %s is not inside an installed extension",
                 qPrintable(context ? context->baseUrl().toString() : u"an object"_s));
        return;
    }
    m_surface = kSurfacePrefix + id;
}

Extension::~Extension()
{
    if (m_shownBy)
        for (const QString &part : std::as_const(m_shown))
            m_shownBy->setShown(part, false);
}

QString Extension::own(const QString &name) const
{
    return m_surface + u'.' + name;
}

QString Extension::topic(const QString &name) const
{
    return m_surface.isEmpty() ? QString() : own(name);
}

void Extension::call(const QString &verb, const QVariantMap &args, const QJSValue &onReply) const
{
    QQmlEngine *engine = qmlEngine(this);
    if (m_surface.isEmpty() || !engine)
        return;
    const QString command = own(verb);
    CoreClient::instance()->call(
        command, args,
        [command, reply = scriptReply(engine, onReply)](bool ok, const QVariant &data) {
            logFailedReply(command, ok, data.toMap());
            if (reply)
                reply(ok, data);
        });
}

Shell *Extension::shell() const
{
    QQmlEngine *engine = qmlEngine(this);
    return engine ? engine->singletonInstance<Shell *>(u"Smoothie"_s, u"Shell"_s) : nullptr;
}

void Extension::toggle(const QString &part) const
{
    if (Shell *s = shell(); s && !m_surface.isEmpty())
        s->dispatch(u"toggle"_s, own(part));
}

void Extension::setShown(const QString &part, bool on)
{
    Shell *s = shell();
    if (!s || m_surface.isEmpty())
        return;
    const QString name = own(part);
    s->setShown(name, on);
    m_shownBy = s;
    if (on)
        m_shown.insert(name);
    else
        m_shown.remove(name);
}

QVariantMap Extension::iconSpan(const QString &output) const
{
    Shell *s = shell();
    return s && !m_surface.isEmpty() ? s->iconSpan(output, m_surface) : QVariantMap();
}
