const WRAPPER: &str = "smoothie-game";
const COMMAND: &str = "%command%";
const QUOTING: [char; 3] = ['"', '\'', '\\'];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Wrapper {
    Added,
    Removed,
}

impl Wrapper {
    #[must_use]
    pub(super) fn wanted(on: bool) -> Wrapper {
        if on { Wrapper::Added } else { Wrapper::Removed }
    }

    #[must_use]
    pub(super) fn applied_to(self, options: &str) -> String {
        match self {
            Wrapper::Added => added_to(options),
            Wrapper::Removed => removed_from(options),
        }
    }
}

#[must_use]
pub(super) fn runs_smoothie_game(options: &str) -> bool {
    options
        .split(|c: char| c.is_whitespace() || QUOTING.contains(&c))
        .any(|word| word == WRAPPER)
}

fn added_to(options: &str) -> String {
    if runs_smoothie_game(options) {
        return options.to_string();
    }
    if let Some(at) = options.find(COMMAND) {
        return format!("{}{WRAPPER} {}", &options[..at], &options[at..]);
    }
    if options.trim().is_empty() {
        return format!("{WRAPPER} {COMMAND}");
    }
    format!("{WRAPPER} {COMMAND} {options}")
}

fn removed_from(options: &str) -> String {
    let unwrapped = options.replace(&format!("{WRAPPER} {COMMAND}"), COMMAND);
    if unwrapped.trim() == COMMAND {
        return String::new();
    }
    unwrapped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoothie_game_goes_in_front_of_the_command() {
        for (before, after) in [
            ("", "smoothie-game %command%"),
            ("%command%", "smoothie-game %command%"),
            (
                "PROTON_LOG=1 %command% -novid",
                "PROTON_LOG=1 smoothie-game %command% -novid",
            ),
            ("-novid -console", "smoothie-game %command% -novid -console"),
            ("smoothie-game %command%", "smoothie-game %command%"),
            (
                "gamemoderun smoothie-game %command%",
                "gamemoderun smoothie-game %command%",
            ),
        ] {
            assert_eq!(Wrapper::Added.applied_to(before), after, "{before}");
        }
    }

    #[test]
    fn taking_smoothie_game_out_leaves_what_was_around_it() {
        for (before, after) in [
            ("smoothie-game %command%", ""),
            (
                "PROTON_LOG=1 smoothie-game %command% -novid",
                "PROTON_LOG=1 %command% -novid",
            ),
            ("smoothie-game %command% -novid", "%command% -novid"),
            ("%command% -novid", "%command% -novid"),
            ("", ""),
        ] {
            assert_eq!(Wrapper::Removed.applied_to(before), after, "{before}");
        }
    }

    #[test]
    fn only_the_whole_word_counts_as_running_smoothie_game() {
        assert!(runs_smoothie_game("FOO=1 smoothie-game %command%"));
        assert!(!runs_smoothie_game("smoothie-games %command%"));
        assert!(!runs_smoothie_game(""));
        assert!(runs_smoothie_game(
            "-console \\\"smoothie-game %command%\\\""
        ));
    }
}
