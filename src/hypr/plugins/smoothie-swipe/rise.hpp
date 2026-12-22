// Follows three and four fingers moving up or down and tells the shell how far, as smoothierise>> lines on Hyprland's event socket.
#pragma once
#include "common.hpp"

namespace smoothie_swipe {

void     riseStart();
void     riseStop();
bool     riseOnPad();
uint32_t riseFingers();
void     riseMoved(const Vector2D& mm, uint64_t timeUs);

}
