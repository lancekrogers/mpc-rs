use super::EngineModel;
use super::screen::Screen;
use crate::panel::model::{DialLook, Line};

#[derive(Debug)]
pub struct MenuUi {
    pub knob_sel: usize,
    pub repeat_window: usize,
}
impl Default for MenuUi {
    fn default() -> Self {
        Self {
            knob_sel: 0,
            repeat_window: 1,
        }
    }
}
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
stub!(FaderScreen, FADER, "FADER");
stub!(MidiScreen, MIDI_CONFIG, "MIDI CONFIG");
stub!(BrowserScreen, BROWSER, "SAMPLE SELECT");
pub fn fader_step(_m: &mut EngineModel, _steps: i32) {}
pub fn fader_set(_m: &mut EngineModel, _v: f64) {}
pub fn fader_look(_m: &EngineModel) -> DialLook {
    DialLook::default()
}
