#pragma once

#include <QJSValue>
#include <QObject>
#include <QPointer>
#include <QSet>
#include <QQmlParserStatus>
#include <QVariantMap>
#include <QtQml/qqmlregistration.h>

class Shell;

class Extension : public QObject, public QQmlParserStatus
{
    Q_OBJECT
    QML_ELEMENT
    Q_INTERFACES(QQmlParserStatus)
    Q_PROPERTY(QString surface READ surface CONSTANT)
public:
    explicit Extension(QObject *parent = nullptr) : QObject(parent) {}
    ~Extension() override;

    QString surface() const { return m_surface; }

    Q_INVOKABLE QString topic(const QString &name) const;
    Q_INVOKABLE void call(const QString &verb, const QVariantMap &args = {},
                          const QJSValue &onReply = QJSValue()) const;
    Q_INVOKABLE void toggle(const QString &part) const;
    Q_INVOKABLE void setShown(const QString &part, bool on);
    Q_INVOKABLE QVariantMap iconSpan(const QString &output) const;

    void classBegin() override;
    void componentComplete() override {}

private:
    Shell *shell() const;
    QString own(const QString &name) const;

    QString m_surface;
    QPointer<Shell> m_shownBy;
    QSet<QString> m_shown;
};
