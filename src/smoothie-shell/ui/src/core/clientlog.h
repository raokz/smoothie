#pragma once

#include <QString>
#include <cstdio>

inline void coreLog(const QString &line)
{
    std::fprintf(stderr, "smoothie-ui: core: %s\n", qPrintable(line));
}
