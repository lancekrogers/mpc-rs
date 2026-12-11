use super::EngineModel;
use super::screen::Screen;
use crate::panel::model::Line;

#[derive(Debug, Default)]
pub struct RecordUi {}
macro_rules! stub {
    ($t:ident, $s:ident, $title:expr) => {
        pub struct $t;
        pub static $s: $t = $t;
        impl Screen for $t {
            fn title(&self, _m: &EngineModel) -> String {
                $title.into()
            }
            fn body(&self, _m: &EngineModel, _out: &mut Vec<Line>) {}
        }
    };
}
stub!(RecordScreen, RECORD, "SAMPLE RECORD");
stub!(ResampleScreen, RESAMPLE, "RESAMPLE");
stub!(InputScreen, INPUT_CONFIG, "INPUT CONFIG");
pub fn sample_record_button(m: &mut EngineModel) {
    m.set_screen(super::screen::ScreenId::Record);
}
pub fn stop_take(_m: &mut EngineModel) {}
pub fn input_level(_m: &EngineModel) -> Option<f32> {
    None
}
