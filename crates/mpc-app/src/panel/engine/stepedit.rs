use super::EngineModel;
use super::screen::Screen;
use crate::panel::model::Line;

#[derive(Debug, Default)]
pub struct StepUi {}
pub struct StepScreen;
pub static STEP_EDIT: StepScreen = StepScreen;
impl Screen for StepScreen {
    fn title(&self, _m: &EngineModel) -> String {
        "STEP EDIT".into()
    }
    fn body(&self, _m: &EngineModel, _out: &mut Vec<Line>) {}
}
pub fn erase_pad_events(_m: &mut EngineModel, _pad: usize) {}
