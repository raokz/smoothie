mod editing;
mod file_access;
mod id_set;
mod keys;
mod reading;
mod table_values;
pub mod text_size;
mod types;

pub use editing::{
    Edit, Entry, Update, WhenMissing, edited, edited_from, update_table, update_table_if,
    your_pictures_entry,
};
pub use file_access::settings_path;
pub use file_access::{copied_tables, locked_folder};
pub use id_set::{read_id_set, write_id_set};
pub use keys::{
    APPS, BAR, BAR_BACKGROUND, BAR_END, BAR_LOGO, BAR_NUMBERING, BAR_SHAPE, BAR_SHORTCUTS,
    BAR_SOLID, BAR_START, BAR_WORKSPACES, BAR_ZERO_ICON, BATTERY, BATTERY_SAVER_BELOW,
    BATTERY_WARN_AT, BROWSER, BROWSER_SITES, CAMERA, CAMERA_CAMERAS, CAMERA_EACH, CAMERA_FPS,
    CAMERA_ORDER, CAMERA_PRESET, CAMERA_PRESETS, CAMERA_SELECTED, CAMERA_VALUES, CLOCK,
    CLOCK_HOURS24, CODE_FONT_TABLE, CORNER_LEVEL, CORNER_WEBSITES, CORNERS, FINGERPRINT,
    FINGERPRINT_NAMES, FINGERPRINT_UNLOCK, FLOATING_SNAP, FOCUS_FOLLOWS_POINTER, FOLLOW_THEME,
    FONT_FAMILY, FONT_ID, FONT_SIZE, FONTS, GAME_MODE, GLASS, GLASS_BEND, GLASS_BLUR, GLASS_DARKEN,
    GLASS_FOCUSED, GLASS_OTHERS, GLASS_RIM, HOLD_NOTIFICATIONS, ICON_COLOR, IDLE,
    IDLE_BATTERY_TIMES, IDLE_CHARGER_TIMES, IDLE_DIM, IDLE_LID, IDLE_LOCK, IDLE_ON_BATTERY,
    IDLE_ON_CHARGER, IDLE_SCREEN_OFF, IDLE_SLEEP, KEEP_AWAKE, LAYOUT, MUTE_CLICKS, NIGHTLIGHT,
    NIGHTLIGHT_FROM, NIGHTLIGHT_SCHEDULE, NIGHTLIGHT_TO, NIGHTLIGHT_WARMTH, NOTIFICATIONS_VOLUME,
    OVERLAY, PANEL_BEND, PANEL_DARKEN, PANEL_EDGE, PANEL_GLASS, PANEL_GROUND, PANEL_RIM,
    PERFORMANCE_ON_BATTERY, POINTER, POINTER_COLOUR, POINTER_FILL, POINTER_OUTLINE, POINTER_SIZE,
    POINTER_THEME, PRESS, PROMPT, RENDER_SCALE, SCROLLING_FOCUS, SITES, SOLID_APPS, SOUND_PICKS,
    SOUNDS, SPACING, SYSTEM_VOLUME, TERMINAL, TEXT_FONT_TABLE, THROW, THROW_CARRY,
    TILING_NEW_WINDOW, TRANSLUCENT, UPSCALE, WINDOWS, YOURS,
};
pub use reading::{read_settings, settings_or_default};
pub use types::{
    BarSetting, BatterySetting, BrowserSetting, CameraChoice, CameraSetting, CornersSetting,
    DEFAULT_STRENGTH, EFFECT_PERCENTS, FingerprintSetting, FontChoice, FontsSetting,
    GameModeSetting, IconColor, IdleSetting, IdleTimes, NightlightSetting, PointerSetting,
    Settings, SettingsError, SoundsSetting, ThemeChoice, WallpaperEffects, WallpaperSetting,
    WindowsSetting, YourPicture,
};

#[cfg(test)]
mod tests;
