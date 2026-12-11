use super::EngineModel;
use super::screen::Screen;
use crate::panel::model::Line;

#[derive(Debug, Default)]
pub struct ChopUi {}
pub struct ChopScreen;
pub static CHOP: ChopScreen = ChopScreen;
impl Screen for ChopScreen {
    fn title(&self, _m: &EngineModel) -> String {
        "CHOP".into()
    }
    fn body(&self, _m: &EngineModel, _out: &mut Vec<Line>) {}
}
pub fn remove_slice(_m: &mut EngineModel, _local: usize) {}
