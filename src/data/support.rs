use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SupportPair {
    YachieAndSaki,
    SakiAndYuuma,
    YuumaAndYachie,
}

impl SupportPair {
    pub const ALL: [SupportPair; 3] = [
        SupportPair::YachieAndSaki,
        SupportPair::SakiAndYuuma,
        SupportPair::YuumaAndYachie,
    ];

    pub fn key(self) -> &'static str {
        match self {
            SupportPair::YachieAndSaki => "YACHIE_AND_SAKI",
            SupportPair::SakiAndYuuma => "SAKI_AND_YUUMA",
            SupportPair::YuumaAndYachie => "YUUMA_AND_YACHIE",
        }
    }
}
