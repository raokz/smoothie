// smoothie-copilot: hl.plugin.smoothie_copilot.set{...} and status().
#pragma once

#include "common.hpp"

namespace smoothie_copilot {

    int luaSet(lua_State* L);
    int luaStatus(lua_State* L);

}
