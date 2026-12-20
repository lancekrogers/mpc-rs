//! The tablet's inputs under the names the system has for them, opened only when the person
//! lets the app record. The sound library lists a dozen more that are no microphones.

use mpc_audio::{CaptureError, CpalInputs, InputDevice, InputFeed, InputHost, OpenedInput};

use super::activity::Activity;

pub struct TabletInputs(pub Activity);

fn id_of(id: i32) -> String {
    format!("aaudio:{id}")
}

impl InputHost for TabletInputs {
    fn devices(&self) -> Result<Vec<InputDevice>, CaptureError> {
        let all = self.0.inputs().into_iter();
        Ok(all
            .map(|(id, label)| InputDevice {
                id: id_of(id),
                label,
            })
            .collect())
    }

    fn default_device(&self) -> Option<String> {
        self.0.inputs().first().map(|(id, _)| id_of(*id))
    }

    fn open(
        &self,
        id: &str,
        make_feed: &mut dyn FnMut(usize) -> InputFeed,
    ) -> Result<OpenedInput, CaptureError> {
        self.0.may_record().map_err(CaptureError::NotAllowed)?;
        let mut opened = CpalInputs.open(id, make_feed)?;
        if let Some(d) = self.devices()?.into_iter().find(|d| d.id == id) {
            opened.name = d.label;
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
