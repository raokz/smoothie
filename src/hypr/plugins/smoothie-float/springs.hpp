#pragma once
#include "common.hpp"
#include "smoothie_hypr/spring_curve.hpp"

#include <hyprutils/animation/AnimationConfig.hpp>

namespace smoothie_float {

    SP<Hyprutils::Animation::SAnimationPropertyConfig> springOn(const char* node, const std::string& name, const smoothie_hypr::SSpring& spring);

}
