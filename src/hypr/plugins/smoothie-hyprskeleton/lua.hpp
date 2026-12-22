#pragma once
// The smoothie_hyprskeleton Lua functions.
#include "common.hpp"

namespace smoothie_hyprskeleton {

int luaReserve(lua_State* L);
int luaClaimNext(lua_State* L);
int luaSetCaption(lua_State* L);
int luaRelease(lua_State* L);
int luaList(lua_State* L);

}
