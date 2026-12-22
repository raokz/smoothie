#include "cardgrid.h"

#include "smoothie_hypr/pinch.hpp"

template <typename T> void CardGrid::set(T &member, const T &value)
{
    if (member == value)
        return;
    member = value;
    layOut();
    Q_EMIT changed();
}

void CardGrid::setCount(int count) { set(m_count, count); }
void CardGrid::setWidth(qreal width) { set(m_width, width); }
void CardGrid::setHeight(qreal height) { set(m_height, height); }
void CardGrid::setAspect(qreal aspect) { set(m_aspect, aspect); }

void CardGrid::layOut()
{
    const smoothie_hypr::pinch::SGrid grid =
        smoothie_hypr::pinch::grid(m_count, m_width, m_height, m_aspect);
    m_rects.clear();
    for (const smoothie_hypr::SRect &rect : grid.rects)
        m_rects.append(QRectF(rect.x, rect.y, rect.w, rect.h));
    m_columns = grid.columns;
    Q_EMIT laidOut();
}
