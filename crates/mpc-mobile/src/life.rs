//! The moments iOS tells the app about: losing the screen, after which the app may be ended
//! without another word.

use std::cell::RefCell;
use std::ptr::NonNull;
use std::rc::Rc;

use block2::RcBlock;
use mpc_app::tablet::TabletApp;
use objc2_foundation::{NSNotification, NSNotificationCenter, NSNotificationName};
use objc2_ui_kit::{
    UIApplicationDidEnterBackgroundNotification, UIApplicationWillResignActiveNotification,
};

fn on(name: &NSNotificationName, what: &'static str, app: Rc<RefCell<TabletApp>>) {
    let block = RcBlock::new(
        move |_: NonNull<NSNotification>| match app.try_borrow_mut() {
            Ok(mut app) => {
                app.hide();
                log::info!("{what}: saved");
            }
            Err(_) => log::warn!("{what}: the app was busy, not saved"),
        },
    );
    // SAFETY: UIKit posts these on the main thread, where the block (and the app it holds)
    // lives; with no queue given it runs there at once. The observer is kept for good.
    unsafe {
        let token = NSNotificationCenter::defaultCenter()
            .addObserverForName_object_queue_usingBlock(Some(name), None, None, &block);
        std::mem::forget(token);
    }
}

pub fn watch(app: &Rc<RefCell<TabletApp>>) {
    // SAFETY: constants UIKit provides.
    let (inactive, hidden) = unsafe {
        (
            UIApplicationWillResignActiveNotification,
            UIApplicationDidEnterBackgroundNotification,
        )
    };
    on(inactive, "leaving the screen", app.clone());
    on(hidden, "in the background", app.clone());
}
