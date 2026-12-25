//! Access to the shared storage of the phone, which the built-in explorer browses.

use jni::objects::{JObject, JValue};
use jni::{Env, JavaVM, jni_sig, jni_str};

const NEW_TASK: i32 = 0x1000_0000;

pub fn has_access() -> bool {
    with_env(|env, _| {
        env.call_static_method(
            jni_str!("android/os/Environment"),
            jni_str!("isExternalStorageManager"),
            jni_sig!("()Z"),
            &[],
        )?
        .z()
    })
    .unwrap_or_else(|e| {
        crate::log_error(&format!("Storage access check: {}", e));
        false
    })
}

pub fn request_access() {
    let result = with_env(|env, context| {
        let package = env
            .call_method(
                context,
                jni_str!("getPackageName"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        let package = env.cast_local::<jni::objects::JString>(package)?;
        let address = env.new_string(format!("package:{}", package.try_to_string(env)?))?;
        let uri = env
            .call_static_method(
                jni_str!("android/net/Uri"),
                jni_str!("parse"),
                jni_sig!("(Ljava/lang/String;)Landroid/net/Uri;"),
                &[JValue::Object(&address)],
            )?
            .l()?;
        let action = env.new_string("android.settings.MANAGE_APP_ALL_FILES_ACCESS_PERMISSION")?;
        let intent = env.new_object(
            jni_str!("android/content/Intent"),
            jni_sig!("(Ljava/lang/String;Landroid/net/Uri;)V"),
            &[JValue::Object(&action), JValue::Object(&uri)],
        )?;
        env.call_method(
            &intent,
            jni_str!("addFlags"),
            jni_sig!("(I)Landroid/content/Intent;"),
            &[JValue::Int(NEW_TASK)],
        )?;
        env.call_method(
            context,
            jni_str!("startActivity"),
            jni_sig!("(Landroid/content/Intent;)V"),
            &[JValue::Object(&intent)],
        )?;
        Ok(())
    });
    if let Err(e) = result {
        crate::log_error(&format!("Storage access request: {}", e));
    }
}

fn with_env<T>(
    call: impl FnOnce(&mut Env, &JObject) -> jni::errors::Result<T>,
) -> jni::errors::Result<T> {
    let android = ndk_context::android_context();
    // SAFETY: ndk_context holds the Java VM of this process for as long as the app runs.
    let vm = unsafe { JavaVM::from_raw(android.vm().cast()) };
    vm.attach_current_thread(|env| {
        // SAFETY: ndk_context holds a global reference to the Android context.
        let context = unsafe { JObject::from_raw(env, android.context().cast()) };
        call(env, &context)
    })
}
