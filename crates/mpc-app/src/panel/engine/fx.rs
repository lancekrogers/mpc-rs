use super::EngineModel;
use super::screen::Screen;
use crate::panel::model::Line;

#[derive(Debug, Default)]
pub struct FxUi {}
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
stub!(PadFxScreen, PAD_FX, "PAD FX");
stub!(FlexScreen, FLEX_BEAT, "FLEX BEAT");
stub!(KnobFxScreen, KNOB_FX, "KNOB FX");
stub!(FxSelectScreen, FX_SELECT, "FX SELECT");
stub!(CompScreen, COMPRESSOR, "COMPRESSOR");
pub fn knob_fx_button(m: &mut EngineModel) {
    m.set_screen(super::screen::ScreenId::KnobFx);
}
pub fn knob_fx_on(_m: &EngineModel) -> bool {
    false
}
