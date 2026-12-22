#pragma once

#include <QObject>
#include <QSocketNotifier>
#include <QStringList>
#include <QtQml/qqmlregistration.h>

class QJSEngine;
class QQmlEngine;

class HandsFeed : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    Q_PROPERTY(bool active READ active CONSTANT)
public:
    static HandsFeed *instance();
    static HandsFeed *create(QQmlEngine *, QJSEngine *);

    void listenToStandardInput();
    bool active() const { return m_notifier != nullptr; }

Q_SIGNALS:
    void words(const QStringList &words);

private:
    explicit HandsFeed(QObject *parent = nullptr);
    void readLines();

    QSocketNotifier *m_notifier = nullptr;
    QByteArray m_pending;
};
