use std::fs;
use std::path::Path;

use smoothie_ext::util::sysfs;

const MAINS: &str = "Mains";
const ONLINE: &str = "1";

#[must_use]
pub fn is_online(power_supplies: &Path) -> bool {
    let Ok(supplies) = fs::read_dir(power_supplies) else {
        return false;
    };
    supplies.flatten().any(|supply| {
        let folder = supply.path();
        sysfs::text(&folder.join("type")).as_deref() == Some(MAINS)
            && sysfs::text(&folder.join("online")).as_deref() == Some(ONLINE)
    })
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::process;

    use super::*;

    fn supply(root: &Path, name: &str, kind: &str, online: &str) {
        let folder = root.join(name);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("type"), format!("{kind}\n")).unwrap();
        fs::write(folder.join("online"), format!("{online}\n")).unwrap();
    }

    #[test]
    fn only_a_mains_supply_that_is_online_counts() {
        let root = env::temp_dir().join(format!("smoothie-power-state-mains-{}", process::id()));
        fs::remove_dir_all(&root).ok();
        assert!(!is_online(&root));
        supply(&root, "AC", "Mains", "0");
        supply(&root, "ucsi", "USB", "1");
        let offline = is_online(&root);
        supply(&root, "AC", "Mains", "1");
        let online = is_online(&root);
        fs::remove_dir_all(&root).unwrap();
        assert!(!offline);
        assert!(online);
    }
}
