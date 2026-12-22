// smoothie-clicks: the socket core listens on, and the strikes sent over it.
#pragma once
#include "common.hpp"

namespace smoothie_clicks {

    enum class eKind : uint8_t {
        KEY,
        SPACE,
        ENTER,
        BACKSPACE,
        BUTTON,
        RIGHT_BUTTON,
    };

    enum class eMotion : uint8_t {
        DOWN,
        UP,
    };

    // one message, as core reads it (core/daemon/src/modules/clicks/presses.rs)
    struct SStrike {
        eKind    kind   = eKind::KEY;
        eMotion  motion = eMotion::DOWN;
        uint16_t pair   = 0;
    };
    static_assert(sizeof(SStrike) == 4);

    void openSocket();
    void closeSocket();
    void tell(const SStrike& strike);

}
