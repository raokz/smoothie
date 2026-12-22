#pragma once

#include <QtGui/QFont>
#include <QtGui/QPalette>

#include <optional>

namespace smoothie {

struct Look
{
    std::optional<QPalette> palette;
    QFont text;
    QFont code;
};

std::optional<Look> parseLook(const QByteArray &json);

}
