//! Calls into the app's activity (MainActivity.java): the file picker, the share sheet, the
//! microphone permission, the screen's edges, and keeping on while something plays.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use jni::objects::{JIntArray, JObject, JObjectArray, JString, JValue};
use jni::refs::Global;
use jni::{Env, JavaVM, jni_sig, jni_str};
use mpc_app::host::Host;
use winit::platform::android::activity::AndroidApp;

#[derive(Clone)]
pub struct Activity(Arc<Inner>);

struct Inner {
    vm: JavaVM,
    object: Global<JObject<'static>>,
}

impl Activity {
    pub fn new(android: &AndroidApp) -> Activity {
        // SAFETY: the process's one Java VM, which outlives the app.
        let vm = unsafe { JavaVM::from_raw(android.vm_as_ptr().cast()) };
        let object = vm
            .attach_current_thread(|env| {
                // SAFETY: the activity is alive while `android_main` starts, and the
                // reference borrowed here is not deleted.
                let this = unsafe { JObject::from_raw(env, android.activity_as_ptr().cast()) };
                let kept = env.new_global_ref(&this);
                let _ = this.into_raw();
                kept
            })
            .expect("a reference to the activity");
        Activity(Arc::new(Inner { vm, object }))
    }

    fn call<T>(
        &self,
        what: &str,
        f: impl FnOnce(&mut Env<'_>, &JObject<'static>) -> jni::errors::Result<T>,
    ) -> Result<T, String> {
        let this = self.0.object.as_obj();
        self.0
            .vm
            .attach_current_thread(|env| {
                let done = f(env, this);
                if env.exception_check() {
                    env.exception_describe();
                    env.exception_clear();
                }
                done
            })
            .map_err(|e| {
                log::warn!("{what}: {e}");
                format!("{what} did not work")
            })
    }

    /// Pixels to keep clear on the left, top, right and bottom.
    pub fn insets(&self) -> [i32; 4] {
        self.call("insets", |env, this| {
            let list = env
                .call_method(this, jni_str!("insets"), jni_sig!("()[I"), &[])?
                .l()?;
            let list = JIntArray::cast_local(env, list)?;
            let mut edges = [0; 4];
            list.get_region(env, 0, &mut edges)?;
            Ok(edges)
        })
        .unwrap_or_default()
    }

    /// The app goes behind whatever was in front before it.
    pub fn leave(&self) {
        let _ = self.call("leaving", |env, this| {
            env.call_method(this, jni_str!("leave"), jni_sig!("()V"), &[])?
                .v()
        });
    }

    /// Something plays or records: the screen stays on, and it goes on in the background.
    pub fn busy(&self, on: bool) {
        let _ = self.call("busy", |env, this| {
            env.call_method(
                this,
                jni_str!("busy"),
                jni_sig!("(Z)V"),
                &[JValue::Bool(on)],
            )?
            .v()
        });
    }

    /// Whether the app may record. The first time, the system asks the person and this says so.
    pub fn may_record(&self) -> Result<(), String> {
        let state = self.call("the microphone", |env, this| {
            env.call_method(this, jni_str!("mayRecord"), jni_sig!("()I"), &[])?
                .i()
        })?;
        match state {
            0 => Ok(()),
            1 => Err("allow the microphone, then try again".into()),
            _ => Err(
                "the microphone is off for this app: turn it on in Settings > Apps > mpc-rs > Permissions"
                    .into(),
            ),
        }
    }

    /// The inputs a person would know, as `id` and name lines: USB first, then a headset,
    /// then the tablet's own microphone.
    pub fn inputs(&self) -> Vec<(i32, String)> {
        self.texts("inputs")
            .iter()
            .filter_map(|line| {
                let (id, name) = line.split_once('\t')?;
                Some((id.parse().ok()?, name.to_string()))
            })
            .collect()
    }

    fn texts(&self, method: &'static str) -> Vec<String> {
        self.call(method, |env, this| {
            let name = env.new_string(method)?;
            let list = env
                .call_method(
                    this,
                    jni_str!("texts"),
                    jni_sig!("(Ljava/lang/String;)[Ljava/lang/String;"),
                    &[JValue::Object(&name)],
                )?
                .l()?;
            let list = JObjectArray::<JString<'_>>::cast_local(env, list)?;
            let mut out = Vec::new();
            for i in 0..list.len(env)? {
                out.push(list.get_element(env, i)?.to_string());
            }
            Ok(out)
        })
        .unwrap_or_default()
    }
}

impl Host for Activity {
    fn pick_audio(&self) -> Result<(), String> {
        self.call("the file picker", |env, this| {
            env.call_method(this, jni_str!("pickAudio"), jni_sig!("()V"), &[])?
                .v()
        })
    }

    fn picked(&self) -> Vec<PathBuf> {
        self.texts("picked")
            .into_iter()
            .map(PathBuf::from)
            .collect()
    }

    fn share(&self, file: &Path) -> Result<(), String> {
        let path = file.to_str().ok_or("the file name cannot be shared")?;
        self.call("the share sheet", |env, this| {
            let path = env.new_string(path)?;
            env.call_method(
                this,
                jni_str!("share"),
                jni_sig!("(Ljava/lang/String;)V"),
                &[JValue::Object(&path)],
            )?
            .v()
        })
    }
}
