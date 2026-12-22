#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum PageKind {
    Opening,
    Older,
    Newer,
    Jump(u64),
}

#[derive(Clone, Debug, PartialEq)]
pub(in super::super) enum Call {
    Messages {
        serial: u64,
        before: i64,
        kind: PageKind,
    },
    Around {
        serial: u64,
        message: String,
        before: u32,
        after: u32,
        kind: PageKind,
    },
    Pins {
        serial: u64,
    },
    Viewing(bool),
    MoreHistory,
    MarkRead,
    Media {
        serial: u64,
        id: String,
        made: u64,
    },
    MapTiles {
        latitude: f64,
        longitude: f64,
    },
}
