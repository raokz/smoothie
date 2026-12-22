// smoothie-press: clicks and touches that start a press.
#pragma once

#include "common.hpp"

namespace smoothie_press {

    PHLWINDOW windowUnderCursor(Vector2D& mouse);
    void      onButton(const IPointer::SButtonEvent& e);
#ifdef SMOOTHIE_HL057
    void onTouchDown(const ITouch::SDownEvent& e);
#endif

} // namespace smoothie_press
