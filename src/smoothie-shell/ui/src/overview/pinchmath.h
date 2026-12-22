#pragma once

#include <QObject>
#include <QPointF>
#include <QRectF>
#include <QSizeF>
#include <QtQml/qqmlregistration.h>

#include "smoothie_hypr/pinch.hpp"

class Q_DECL_HIDDEN PinchMath : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    Q_PROPERTY(double label READ label CONSTANT)
    Q_PROPERTY(double openAt READ openAt CONSTANT)
    Q_PROPERTY(double closeAt READ closeAt CONSTANT)
    Q_PROPERTY(int fullOpenMs READ fullOpenMs CONSTANT)
    Q_PROPERTY(int fullCloseMs READ fullCloseMs CONSTANT)
public:
    explicit PinchMath(QObject *parent = nullptr) : QObject(parent) {}

    static double label() { return smoothie_hypr::pinch::LABEL; }
    static double openAt() { return smoothie_hypr::pinch::OPEN_AT; }
    static double closeAt() { return smoothie_hypr::pinch::CLOSE_AT; }
    static int fullOpenMs() { return int(smoothie_hypr::pinch::OPEN_MS); }
    static int fullCloseMs() { return int(smoothie_hypr::pinch::CLOSE_MS); }

    Q_INVOKABLE static int openMs(double zoom) { return int(smoothie_hypr::pinch::openMs(zoom)); }
    Q_INVOKABLE static int closeMs(double zoom) { return int(smoothie_hypr::pinch::closeMs(zoom)); }
    Q_INVOKABLE static double stretched(double progress) { return smoothie_hypr::pinch::stretched(progress); }

    Q_INVOKABLE static double lens(QRectF slot, QSizeF screen, double zoom)
    {
        return cameraOf(slot, screen, zoom, 0).lens;
    }

    Q_INVOKABLE static QPointF shift(QRectF slot, QSizeF screen, double zoom, double grip)
    {
        const smoothie_hypr::SVec moved = cameraOf(slot, screen, zoom, grip).shift;
        return {moved.x, moved.y};
    }

private:
    static smoothie_hypr::pinch::SCamera cameraOf(QRectF slot, QSizeF screen, double zoom, double grip)
    {
        return smoothie_hypr::pinch::camera({slot.x(), slot.y(), slot.width(), slot.height()}, screen.width(), screen.height(), zoom, grip);
    }
};
