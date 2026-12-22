// Reads finger positions from the touchpad Hyprland already has open, for finger-exact swipes: finding it, its slots, its frames.
#pragma once
#include "common.hpp"

namespace smoothie_swipe {

bool padDriving();
void padWatch();
void closePad();
bool samplePad();
bool padBegin();
void padFind();

}
