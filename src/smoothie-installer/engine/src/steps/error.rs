use smoothie_install_proto::DiskEffect;
use smoothie_install_proto::ErrorCode;
use smoothie_install_proto::ErrorDetail;

#[derive(Debug, thiserror::Error)]
#[error("{code:?}: {disk_effect:?}")]
pub struct StepError {
    pub code: ErrorCode,
    pub disk_effect: DiskEffect,
    pub detail: Option<ErrorDetail>,
}
