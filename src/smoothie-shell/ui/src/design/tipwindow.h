#pragma once

#include <QPointer>
#include <QQuickItem>
#include <QRect>
#include <QtQml/qqmlregistration.h>

#if defined(Q_OS_WASM)
#include "surfaceitems.h"
#else
#include <QQuickWindow>
#endif

#if defined(Q_OS_WASM)
class TipWindow : public SurfaceItems
#else
class TipWindow : public QQuickWindow
#endif
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(QRect anchorRect READ anchorRect WRITE setAnchorRect NOTIFY placementChanged)
    Q_PROPERTY(int shift READ shift WRITE setShift NOTIFY placementChanged)
    Q_PROPERTY(QQuickItem *owner READ owner WRITE setOwner NOTIFY ownerChanged)
    Q_PROPERTY(bool ownerShown READ ownerShown NOTIFY ownerShownChanged)
    Q_PROPERTY(bool shown READ shown WRITE setShown NOTIFY shownChanged)
#if defined(Q_OS_WASM)
    Q_PROPERTY(int width READ width WRITE setWidth NOTIFY sizeChanged)
    Q_PROPERTY(int height READ height WRITE setHeight NOTIFY sizeChanged)
#endif
public:
#if defined(Q_OS_WASM)
    explicit TipWindow(QObject *parent = nullptr);
    int width() const { return m_size.width(); }
    int height() const { return m_size.height(); }
    void setWidth(int w);
    void setHeight(int h);
#else
    explicit TipWindow(QWindow *parent = nullptr);
#endif

    QRect anchorRect() const { return m_anchorRect; }
    int shift() const { return m_shift; }
    void setAnchorRect(const QRect &rect);
    void setShift(int shift);
    QQuickItem *owner() const { return m_owner; }
    void setOwner(QQuickItem *owner);
    bool ownerShown() const { return m_ownerShown; }
    bool shown() const { return m_shown; }
    void setShown(bool shown);

Q_SIGNALS:
    void placementChanged();
    void ownerChanged();
    void ownerShownChanged();
    void shownChanged();
#if defined(Q_OS_WASM)
    void sizeChanged();
#endif

private:
    void place();
#if !defined(Q_OS_WASM)
    void followOwnerWindow();
#endif
    void updateOwnerShown();

    QRect m_anchorRect;
    int m_shift = 0;
    QPointer<QQuickItem> m_owner;
#if defined(Q_OS_WASM)
    QSize m_size;
#else
    QPointer<QQuickWindow> m_ownerWindow;
#endif
    bool m_ownerShown = false;
    bool m_shown = false;
};
