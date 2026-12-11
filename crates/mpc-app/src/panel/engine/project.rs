use super::EngineModel;
use super::screen::Screen;
use crate::panel::model::Line;

#[derive(Debug, Default)]
pub struct ProjectUi {}
pub struct ProjectScreen;
pub static PROJECT: ProjectScreen = ProjectScreen;
impl Screen for ProjectScreen {
    fn title(&self, _m: &EngineModel) -> String {
        "PROJECT".into()
    }
    fn body(&self, _m: &EngineModel, _out: &mut Vec<Line>) {}
}
