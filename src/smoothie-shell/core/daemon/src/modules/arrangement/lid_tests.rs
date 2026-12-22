use super::layout_file::Lid as ShutWithOthers;
use super::lid::{Around, OpenedLid, ShutLid, opened_lid_does, shut_lid_does};
use crate::modules::idle::ShutAlone;

const ALONE: Around = Around {
    others_lit: false,
    with_others: ShutWithOthers::Keep,
    alone: ShutAlone::Sleep,
    kept_awake: false,
};

const AT_A_DESK: Around = Around {
    others_lit: true,
    ..ALONE
};

#[test]
fn with_another_screen_lit_a_shut_lid_carries_on_there() {
    assert_eq!(shut_lid_does(AT_A_DESK), ShutLid::OthersCarryOn);
    let kept_awake = Around {
        kept_awake: true,
        ..AT_A_DESK
    };
    assert_eq!(shut_lid_does(kept_awake), ShutLid::OthersCarryOn);
}

#[test]
fn with_another_screen_a_lid_that_sleeps_sleeps_unless_kept_awake() {
    let sleeps = Around {
        with_others: ShutWithOthers::Sleep,
        alone: ShutAlone::Nothing,
        ..AT_A_DESK
    };
    assert_eq!(shut_lid_does(sleeps), ShutLid::Sleep);
    let kept_awake = Around {
        kept_awake: true,
        ..sleeps
    };
    assert_eq!(shut_lid_does(kept_awake), ShutLid::KeptAwake);
}

#[test]
fn alone_a_shut_lid_does_what_lock_and_sleep_says() {
    assert_eq!(shut_lid_does(ALONE), ShutLid::Sleep);
    let locks = Around {
        alone: ShutAlone::Lock,
        ..ALONE
    };
    assert_eq!(shut_lid_does(locks), ShutLid::LockAndDark);
    let nothing = Around {
        alone: ShutAlone::Nothing,
        ..ALONE
    };
    assert_eq!(shut_lid_does(nothing), ShutLid::Dark);
}

#[test]
fn alone_and_held_the_lid_locks_and_leaves_sleep_to_power() {
    for alone in [ShutAlone::Sleep, ShutAlone::Lock, ShutAlone::Nothing] {
        let kept_awake = Around {
            alone,
            kept_awake: true,
            ..ALONE
        };
        assert_eq!(shut_lid_does(kept_awake), ShutLid::KeptAwake, "{alone:?}");
    }
}

#[test]
fn an_opened_lid_lights_a_screen_it_held_awake_or_only_darkened() {
    assert_eq!(opened_lid_does(true, ShutAlone::Sleep), OpenedLid::ScreenOn);
    assert_eq!(opened_lid_does(false, ShutAlone::Sleep), OpenedLid::Nothing);
    assert_eq!(opened_lid_does(false, ShutAlone::Lock), OpenedLid::ScreenOn);
    assert_eq!(
        opened_lid_does(false, ShutAlone::Nothing),
        OpenedLid::ScreenOn
    );
}
