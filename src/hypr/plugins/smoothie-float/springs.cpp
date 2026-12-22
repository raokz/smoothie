#include "springs.hpp"
#include "smoothie_hypr/spring.hpp"

#include <hyprland/src/config/shared/animation/AnimationTree.hpp>

namespace smoothie_float {

    namespace {

        constexpr double ALPHA_STEPS = 255;

    }

    SP<Hyprutils::Animation::SAnimationPropertyConfig> springOn(const char* node, const std::string& name, const smoothie_hypr::SSpring& spring) {
        const auto CONFIG = Config::animationTree()->getAnimationPropertyConfig(node);
        const auto VALUES = CONFIG ? CONFIG->pValues.lock() : nullptr;
        if (!CONFIG)
            return nullptr;
        smoothie_hypr::registerSpring(name, spring, ALPHA_STEPS);
        return smoothie_hypr::springConfig(VALUES ? VALUES : CONFIG, "spring:" + name);
    }

}
