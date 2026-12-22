#include "throw.h"

#include "smoothie_hypr/spring_shape.hpp"
#include "smoothie_hypr/throw.hpp"
#include "spring.h"

namespace {

smoothie_hypr::SVec vecOf(QPointF point)
{
    return {point.x(), point.y()};
}

smoothie_hypr::SRect rectOf(const QRectF &rect)
{
    return {rect.x(), rect.y(), rect.width(), rect.height()};
}

}

void Throw::setCarry(double carry)
{
    if (m_carry == carry)
        return;
    m_carry = carry;
    Q_EMIT carryChanged();
}

void Throw::hold(QPointF pointer)
{
    m_handSpeed.clear();
    follow(pointer);
}

void Throw::follow(QPointF pointer)
{
    m_handSpeed.add(vecOf(pointer), monotonicNow());
}

QPointF Throw::letGo()
{
    const smoothie_hypr::SVec velocity = m_handSpeed.at(monotonicNow());
    m_handSpeed.clear();
    return {velocity.x, velocity.y};
}

QPointF Throw::rest(QRectF thrown, QPointF velocity, QRectF area) const
{
    smoothie_hypr::SAimParams params;
    params.carry = m_carry;
    const smoothie_hypr::SAim aim = smoothie_hypr::aim(rectOf(thrown), vecOf(velocity), rectOf(area), params);
    if (aim.kind == smoothie_hypr::eAim::DROP)
        return thrown.topLeft();
    return {aim.rest.x, aim.rest.y};
}

double Throw::glideSpeed(double distance, double towardRest, QPointF feel) const
{
    const smoothie_hypr::SSpring spring = smoothie_hypr::springOf(feel.x(), feel.y());
    return smoothie_hypr::capSpeed(distance, towardRest, smoothie_hypr::THROW_OVERSHOOT_PX, spring);
}
