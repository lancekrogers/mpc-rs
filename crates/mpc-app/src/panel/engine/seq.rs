use super::EngineModel;
use super::screen::Screen;
use crate::panel::model::Line;

#[derive(Debug, Default)]
pub struct SeqUi {}
pub struct SeqScreen;
pub static SEQ: SeqScreen = SeqScreen;
impl Screen for SeqScreen {
    fn title(&self, _m: &EngineModel) -> String {
        "SEQUENCE".into()
    }
    fn body(&self, _m: &EngineModel, _out: &mut Vec<Line>) {}
}
pub struct TcScreen;
pub static TIME_CORRECT: TcScreen = TcScreen;
impl Screen for TcScreen {
    fn title(&self, _m: &EngineModel) -> String {
        "TIME CORRECT".into()
    }
    fn body(&self, _m: &EngineModel, _out: &mut Vec<Line>) {}
}
