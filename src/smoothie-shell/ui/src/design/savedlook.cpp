#include "savedlook.h"

#include <QQmlAbstractUrlInterceptor>
#include <QQmlComponent>

#include "shell/enginesetup.h"

using namespace Qt::StringLiterals;

namespace {

constexpr auto kSmoothieModule = u"/qt/qml/Smoothie/";
constexpr auto kSeparateTypesQuery = u"saved-look";

class SeparateTypeUrls : public QQmlAbstractUrlInterceptor
{
public:
    QUrl intercept(const QUrl &url, DataType type) override
    {
        if (type != QmlFile || url.scheme() != u"qrc" || !url.path().startsWith(kSmoothieModule))
            return url;
        QUrl own = url;
        own.setQuery(QString(kSeparateTypesQuery));
        return own;
    }
};

}

SavedLookEngine::SavedLookEngine(QObject *parent) : QQmlEngine(parent)
{
    static SeparateTypeUrls separateTypeUrls;
    addUrlInterceptor(&separateTypeUrls);
    setUpEngine(*this);
}

SavedLook::SavedLook(QQuickItem *parent) : QQuickItem(parent) {}

SavedLook::~SavedLook()
{
    dropScene();
}

void SavedLook::setActive(bool active)
{
    if (m_active == active)
        return;
    m_active = active;
    rebuild();
    Q_EMIT activeChanged();
}

void SavedLook::setScene(const QString &scene)
{
    if (m_scene == scene)
        return;
    m_scene = scene;
    rebuild();
    Q_EMIT sceneChanged();
}

void SavedLook::setProperties(const QVariantMap &properties)
{
    if (m_properties == properties)
        return;
    if (m_root) {
        for (auto it = properties.begin(); it != properties.end(); ++it) {
            if (m_properties.value(it.key()) != it.value())
                m_root->setProperty(it.key().toUtf8().constData(), it.value());
        }
    }
    m_properties = properties;
    Q_EMIT propertiesChanged();
}

void SavedLook::componentComplete()
{
    QQuickItem::componentComplete();
    rebuild();
}

void SavedLook::rebuild()
{
    dropScene();
    if (isComponentComplete() && m_active && !m_scene.isEmpty())
        build();
}

void SavedLook::build()
{
    m_engine = std::make_unique<SavedLookEngine>();
    QQmlComponent component(m_engine.get(), u"Smoothie"_s, m_scene);
    m_root.reset(qobject_cast<QQuickItem *>(component.createWithInitialProperties(m_properties)));
    if (!m_root) {
        qWarning().noquote() << "the saved look's" << m_scene << "scene:" << component.errorString();
        m_engine.reset();
        return;
    }
    m_root->setParentItem(this);
}

void SavedLook::dropScene()
{
    m_root.reset();
    m_engine.reset();
}
