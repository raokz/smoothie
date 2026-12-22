use crate::firmware::fields::Fields;

const SHA256_HEX_LENGTH: usize = 64;
const CHECKSUM_SEPARATOR: char = ',';

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Urgency {
    Unknown,
    Low,
    Medium,
    High,
    Critical,
}

impl From<u64> for Urgency {
    fn from(told: u64) -> Urgency {
        match told {
            1 => Urgency::Low,
            2 => Urgency::Medium,
            3 => Urgency::High,
            4 => Urgency::Critical,
            _ => Urgency::Unknown,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Release {
    pub(super) version: String,
    pub(super) summary: String,
    pub(super) description: String,
    pub(super) size: u64,
    pub(super) urgency: Urgency,
    pub(super) issues: Vec<String>,
    pub(super) locations: Vec<String>,
    pub(super) sha256: Option<String>,
    pub(super) remote_id: String,
    pub(super) filename: String,
    pub(super) asks_the_user: bool,
}

impl Release {
    #[must_use]
    pub(super) fn from_fields(fields: &Fields) -> Option<Release> {
        let version = fields
            .text("Version")
            .filter(|version| !version.is_empty())?;
        Some(Release {
            version: version.to_string(),
            summary: fields.owned_text("Summary"),
            description: fields.owned_text("Description"),
            size: fields.number("Size").unwrap_or_default(),
            urgency: Urgency::from(fields.number("Urgency").unwrap_or_default()),
            issues: fields.texts("Issues"),
            locations: fields.texts("Locations"),
            sha256: fields.text("Checksum").and_then(sha256_of),
            remote_id: fields.owned_text("RemoteId"),
            filename: fields.owned_text("Filename"),
            asks_the_user: fields.text("UpdateMessage").is_some()
                || fields.text("UpdateImage").is_some(),
        })
    }

    #[must_use]
    pub(super) fn is_urgent(&self) -> bool {
        self.urgency >= Urgency::High || !self.issues.is_empty()
    }
}

fn sha256_of(checksums: &str) -> Option<String> {
    checksums
        .split(CHECKSUM_SEPARATOR)
        .map(str::trim)
        .find(|checksum| {
            checksum.len() == SHA256_HEX_LENGTH
                && checksum.chars().all(|digit| digit.is_ascii_hexdigit())
        })
        .map(str::to_ascii_lowercase)
}
