// Tells the shell when the touchpad is touched after a pause, as smoothietouch>> lines on Hyprland's event socket.
#pragma once

namespace smoothie_swipe {

void touchStart();
void touchStop();
bool touchAwaited();
void touched();

}
