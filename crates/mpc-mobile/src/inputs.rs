//! The iPad's one input, under the name of what is plugged in, opened only when the person
//! lets the app record.

use mpc_audio::{CaptureError, CpalInputs, InputDevice, InputFeed, InputHost, OpenedInput};

pub struct IpadInputs;

impl InputHost for IpadInputs {
    fn devices(&self) -> Result<Vec<InputDevice>, CaptureError> {
        let mut all = CpalInputs.devices()?;
        if let (Some(d), Some(name)) = (all.first_mut(), crate::sound::input_name()) {
            d.label = name;
        }
        Ok(all)
    }

    fn default_device(&self) -> Option<String> {
        CpalInputs.default_device()
    }

    fn open(
        &self,
        id: &str,
        make_feed: &mut dyn FnMut(usize) -> InputFeed,
    ) -> Result<OpenedInput, CaptureError> {
        crate::sound::may_record().map_err(|why| CaptureError::NotAllowed(why.into()))?;
        let mut opened = CpalInputs.open(id, make_feed)?;
        if let Some(name) = crate::sound::input_name() {
            opened.name = name;
        }
        log::info!(
            "input open: {} at {} Hz, {} channel(s)",
            opened.name,
            opened.rate,
            opened.channels
        );
        Ok(opened)
    }
}
