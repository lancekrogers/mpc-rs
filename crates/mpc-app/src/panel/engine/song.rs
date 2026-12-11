use super::EngineModel;
use super::screen::Screen;
use crate::panel::model::Line;

#[derive(Debug, Default)]
pub struct SongUi {}
pub struct SongScreen;
pub static SONG: SongScreen = SongScreen;
impl Screen for SongScreen {
    fn title(&self, _m: &EngineModel) -> String {
        "SONG".into()
    }
    fn body(&self, _m: &EngineModel, _out: &mut Vec<Line>) {}
}
