use std::path::Path;

use smoothie_install_proto::DiskEffect;
use smoothie_install_proto::ErrorCode;
use smoothie_install_proto::FailureReason;
use tokio::fs;

use super::LiveSteps;
use crate::log_report::LogFacts;
use crate::steps::StepError;

const DMI: &str = "/sys/class/dmi/id";
const DMI_VENDOR: &str = "sys_vendor";
const DMI_PRODUCT: &str = "product_name";

impl LiveSteps {
    pub(super) async fn log_facts_now(&self) -> Result<LogFacts, StepError> {
        let path = self.log.path();
        let log = fs::read(path).await.map_err(|error| {
            StepError::new(ErrorCode::ToolFailed, DiskEffect::Untouched)
                .because(FailureReason::LiveFile)
                .with_line(format!("reading {}: {error}", path.display()))
        })?;
        Ok(LogFacts {
            iso_build: self.iso_build.clone(),
            machine: machine_name(Path::new(DMI)).await,
            log: String::from_utf8_lossy(&log).into_owned(),
        })
    }
}

async fn machine_name(dmi: &Path) -> Option<String> {
    let mut words = Vec::new();
    for field in [DMI_VENDOR, DMI_PRODUCT] {
        if let Ok(value) = fs::read_to_string(dmi.join(field)).await {
            let value = value.trim();
            if !value.is_empty() {
                words.push(value.to_owned());
            }
        }
    }
    (!words.is_empty()).then(|| words.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_machine_is_its_maker_and_model_as_far_as_they_read() {
        let dmi = tempfile::tempdir().unwrap();
        assert_eq!(machine_name(dmi.path()).await, None);
        std::fs::write(dmi.path().join(DMI_PRODUCT), "Laptop 14\n").unwrap();
        assert_eq!(machine_name(dmi.path()).await.as_deref(), Some("Laptop 14"));
        std::fs::write(dmi.path().join(DMI_VENDOR), "Example Corp\n").unwrap();
        assert_eq!(
            machine_name(dmi.path()).await.as_deref(),
            Some("Example Corp Laptop 14")
        );
    }
}
