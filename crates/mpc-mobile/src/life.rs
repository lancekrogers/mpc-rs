//! The moments iOS tells the app about: losing the screen, after which the app may be ended
//! without another word, and getting it back.

use std::cell::RefCell;
use std::ptr::NonNull;
use std::rc::Rc;

use block2::RcBlock;
use mpc_app::tablet::TabletApp;
use objc2_foundation::{NSNotification, NSNotificationCenter, NSNotificationName};
use objc2_ui_kit::{
    UIApplicationDidEnterBackgroundNotification, UIApplicationWillEnterForegroundNotification,
    UIApplicationWillResignActiveNotification,
};

type Act = fn(&mut TabletApp) -> Result<(), String>;

fn on(name: &NSNotificationName, what: &'static str, app: &Rc<RefCell<TabletApp>>, act: Act) {
    let app = app.clone();
    let block = RcBlock::new(move |_: NonNull<NSNotification>| {
        let done = match app.try_borrow_mut() {
            Ok(mut app) => act(&mut app),
            Err(_) => Err("the app was busy".into()),
        };
        match done {
            Ok(()) => log::info!("{what}"),
            Err(e) => log::warn!("{what}: {e}"),
        }
    });
    // SAFETY: UIKit posts these on the main thread, where the block (and the app it holds)
    // lives; with no queue given it runs there at once. The observer is kept for good.
    unsafe {
        let token = NSNotificationCenter::defaultCenter()
            .addObserverForName_object_queue_usingBlock(Some(name), None, None, &block);
        std::mem::forget(token);
    }
}

fn hide(app: &mut TabletApp) -> Result<(), String> {
    app.hide();
    Ok(())
}

pub fn watch(app: &Rc<RefCell<TabletApp>>) {
    // SAFETY: constants UIKit provides.
    let (inactive, hidden, shown) = unsafe {
        (
            UIApplicationWillResignActiveNotification,
            UIApplicationDidEnterBackgroundNotification,
            UIApplicationWillEnterForegroundNotification,
        )
    };
    on(inactive, "leaving the screen, saved", app, hide);
    on(
        hidden,
        "in the background, saved",
        app,
        TabletApp::background,
    );
    on(shown, "on the screen again", app, TabletApp::foreground);
}
