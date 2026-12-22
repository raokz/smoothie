#pragma once

#include <QtGlobal>

#if defined(Q_OS_WASM)
#include "browser/jslinesocket.h"
using LineSocket = JsLineSocket;
#else
#include <QLocalSocket>
using LineSocket = QLocalSocket;
#endif
