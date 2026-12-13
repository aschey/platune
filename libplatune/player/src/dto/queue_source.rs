use decal::decoder::Source;

use super::track::Metadata;
use crate::settings::Settings;
#[derive(Debug, Clone)]
pub(crate) struct SourceInfo {
    pub(crate) metadata: Metadata,
    pub(crate) volume: f32,
    pub(crate) settings: Settings,
    pub(crate) has_content_length: bool,
}
#[derive(Debug)]
pub(crate) struct QueueSource {
    pub(crate) source: Box<dyn Source>,
    pub(crate) info: SourceInfo,
}
