#include <QQmlComponent>
#include <QQmlEngine>
#include <QTest>

#include "design/savedlook.h"
#include "shell/enginesetup.h"

using namespace Qt::StringLiterals;

void setUpEngine(QQmlEngine &) {}

namespace {

std::unique_ptr<QObject> itemHolder(QQmlEngine &engine)
{
    QQmlComponent component(&engine, u"Smoothie"_s, u"ItemHolder"_s);
    std::unique_ptr<QObject> holder(component.create());
    if (!holder)
        qWarning().noquote() << component.errorString();
    return holder;
}

bool holds(QObject &holder, const char *question)
{
    bool answer = false;
    return QMetaObject::invokeMethod(&holder, question, qReturnArg(answer)) && answer;
}

}

class SavedLookCheck : public QObject
{
    Q_OBJECT
private Q_SLOTS:
    void bothEnginesKeepTheirOwnItems()
    {
        QQmlEngine live;
        const auto liveHolder = itemHolder(live);
        QVERIFY(liveHolder);

        SavedLookEngine saved;
        const auto savedHolder = itemHolder(saved);
        QVERIFY(savedHolder);

        for (QObject *holder : {liveHolder.get(), savedHolder.get()}) {
            QVERIFY(holds(*holder, "passesItsItem"));
            QVERIFY(holds(*holder, "castsItsItem"));
        }
    }
};

QTEST_GUILESS_MAIN(SavedLookCheck)

#include "savedlookcheck.moc"
