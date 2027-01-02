//! The way to Android's Java side, where the system offers what Windows offers through its own calls. Everything there that is
//! called from here is a static function of the class `buoy.Side`, android/java/buoy/Side.java.

use jni_sys::*;
use std::collections::HashMap;
use std::ffi::{CString, c_void};
use std::sync::{Mutex, OnceLock};

struct Way { vm: *mut JavaVM, side: jclass }
// SAFETY: both hold for the whole process and every thread.
unsafe impl Send for Way {}
unsafe impl Sync for Way {}
static WAY: OnceLock<Way> = OnceLock::new();

/// A thing of Java's that is kept alive from here.
#[derive(Debug)]
pub struct Thing(jobject);
// SAFETY: a global reference belongs to no thread.
unsafe impl Send for Thing {}
unsafe impl Sync for Thing {}
impl Drop for Thing {
    // SAFETY: made by `NewGlobalRef`, and let go once.
    fn drop(&mut self) { if let Ok(e) = env() { unsafe { ((**e).v1_6.DeleteGlobalRef)(e, self.0) } } }
}

/// What is handed over.
pub enum Arg<'a> { I(i32), J(i64), F(f32), Z(bool), S(&'a str), B(&'a [u8]), Fs(&'a [f32]), Is(&'a [i32]), Ss(&'a [String]), O(Option<&'a Thing>) }

/// What comes back.
pub trait Back: Sized { const SIG: &'static str; /// # Safety
    /// `v` is what a function with this result has given.
    unsafe fn read(e: *mut JNIEnv, v: jvalue) -> Self; }

/// Before anything else, from the library's `JNI_OnLoad`. Classes of the app are found only there.
/// # Safety
/// `vm` is what Java has just given.
pub unsafe fn begin(vm: *mut JavaVM) {
    unsafe {
        let mut e = std::ptr::null_mut::<c_void>();
        if ((**vm).v1_4.GetEnv)(vm, &mut e, JNI_VERSION_1_6) != JNI_OK { return; }
        let e = e as *mut JNIEnv;
        let c = ((**e).v1_6.FindClass)(e, c"buoy/Side".as_ptr());
        if c.is_null() { return; }
        let _ = WAY.set(Way { vm, side: ((**e).v1_6.NewGlobalRef)(e, c) });
    }
}

fn env() -> Result<*mut JNIEnv, String> {
    let w = WAY.get().ok_or("no Java here")?;
    let mut e = std::ptr::null_mut::<c_void>();
    // SAFETY: a thread that Java does not know yet is told to it; as a daemon it holds nothing up.
    unsafe {
        let r = ((**w.vm).v1_4.GetEnv)(w.vm, &mut e, JNI_VERSION_1_6);
        if r == JNI_EDETACHED {
            thread_local!(static LEAVES: Leaves = const { Leaves });
            if ((**w.vm).v1_4.AttachCurrentThreadAsDaemon)(w.vm, &mut e, std::ptr::null_mut()) != JNI_OK { return Err("Java does not take this thread".into()); }
            LEAVES.with(|_| ());
        } else if r != JNI_OK { return Err("no Java of this version".into()); }
    }
    Ok(e as *mut JNIEnv)
}
/// Java ends the program when a thread ends that it still counts as one of its own.
struct Leaves;
impl Drop for Leaves { fn drop(&mut self) { if let Some(w) = WAY.get() { unsafe { ((**w.vm).v1_4.DetachCurrentThread)(w.vm); } } } }

/// # Safety
/// `e` belongs to this thread.
unsafe fn new_text(e: *mut JNIEnv, t: &str) -> jobject { let u: Vec<u16> = t.encode_utf16().collect(); unsafe { ((**e).v1_6.NewString)(e, u.as_ptr(), u.len() as i32) } }
/// # Safety
/// `e` belongs to this thread, and `s` is a string or null.
pub unsafe fn text(e: *mut JNIEnv, s: jobject) -> String {
    if s.is_null() { return String::new(); }
    unsafe {
        let mut u = vec![0u16; ((**e).v1_6.GetStringLength)(e, s) as usize];
        ((**e).v1_6.GetStringRegion)(e, s, 0, u.len() as i32, u.as_mut_ptr());
        String::from_utf16_lossy(&u)
    }
}
/// # Safety
/// `e` belongs to this thread.
pub unsafe fn new_bytes(e: *mut JNIEnv, b: &[u8]) -> jobject {
    unsafe {
        let a = ((**e).v1_6.NewByteArray)(e, b.len() as i32);
        if !a.is_null() { ((**e).v1_6.SetByteArrayRegion)(e, a, 0, b.len() as i32, b.as_ptr().cast()); }
        a
    }
}

/// Calls `buoy.Side.<name>`. What Java throws is the error.
pub fn side<R: Back>(name: &str, args: &[Arg]) -> Result<R, String> {
    static KNOWN: Mutex<Option<HashMap<String, usize>>> = Mutex::new(None);
    let e = env()?;
    let class = WAY.get().ok_or("no Java here")?.side;
    // SAFETY: `e` belongs to this thread; the frame lets go of all that is made here, and kinds are those of the signature.
    unsafe {
        let f = &(**e).v1_6;
        let sig: String = std::iter::once("(").chain(args.iter().map(|a| match a { Arg::I(_) => "I", Arg::J(_) => "J", Arg::F(_) => "F", Arg::Z(_) => "Z", Arg::S(_) => "Ljava/lang/String;", Arg::B(_) => "[B", Arg::Fs(_) => "[F", Arg::Is(_) => "[I", Arg::Ss(_) => "[Ljava/lang/String;", Arg::O(_) => "Ljava/lang/Object;" })).chain([")", R::SIG]).collect();
        let whole = format!("{name}{sig}");
        let known = KNOWN.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|k| k.get(&whole).copied());
        let method = match known {
            Some(m) => m as jmethodID,
            None => {
                let (n, s) = (CString::new(name).unwrap_or_default(), CString::new(sig).unwrap_or_default());
                let m = (f.GetStaticMethodID)(e, class, n.as_ptr(), s.as_ptr());
                if m.is_null() { (f.ExceptionClear)(e); return Err(format!("no {whole} in Java")); }
                KNOWN.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(whole, m as usize);
                m
            }
        };
        if (f.PushLocalFrame)(e, args.len() as i32 + 16) != JNI_OK { (f.ExceptionClear)(e); return Err("Java has no memory".into()); }
        let given: Vec<jvalue> = args.iter().map(|a| match a {
            Arg::I(i) => jvalue { i: *i }, Arg::J(j) => jvalue { j: *j }, Arg::F(f) => jvalue { f: *f }, Arg::Z(z) => jvalue { z: *z }, Arg::O(o) => jvalue { l: o.map_or(std::ptr::null_mut(), |o| o.0) },
            Arg::S(s) => jvalue { l: new_text(e, s) }, Arg::B(b) => jvalue { l: new_bytes(e, b) },
            Arg::Fs(b) => { let a = (f.NewFloatArray)(e, b.len() as i32); if !a.is_null() { (f.SetFloatArrayRegion)(e, a, 0, b.len() as i32, b.as_ptr()); } jvalue { l: a } }
            Arg::Is(b) => { let a = (f.NewIntArray)(e, b.len() as i32); if !a.is_null() { (f.SetIntArrayRegion)(e, a, 0, b.len() as i32, b.as_ptr()); } jvalue { l: a } }
            Arg::Ss(all) => {
                let a = (f.NewObjectArray)(e, all.len() as i32, (f.FindClass)(e, c"java/lang/String".as_ptr()), std::ptr::null_mut());
                if !a.is_null() { for (i, t) in all.iter().enumerate() { let t = new_text(e, t); (f.SetObjectArrayElement)(e, a, i as i32, t); (f.DeleteLocalRef)(e, t); } }
                jvalue { l: a }
            }
        }).collect();
        // Making them may have failed, and nothing may be called then.
        let v = if (f.ExceptionCheck)(e) { jvalue { j: 0 } } else {
            match R::SIG {
                "V" => { (f.CallStaticVoidMethodA)(e, class, method, given.as_ptr()); jvalue { j: 0 } }
                "I" => jvalue { i: (f.CallStaticIntMethodA)(e, class, method, given.as_ptr()) },
                "Z" => jvalue { z: (f.CallStaticBooleanMethodA)(e, class, method, given.as_ptr()) },
                _ => jvalue { l: (f.CallStaticObjectMethodA)(e, class, method, given.as_ptr()) },
            }
        };
        let thrown = (f.ExceptionOccurred)(e);
        let r = if thrown.is_null() { Ok(R::read(e, v)) } else {
            (f.ExceptionClear)(e);
            let m = (f.GetMethodID)(e, (f.GetObjectClass)(e, thrown), c"toString".as_ptr(), c"()Ljava/lang/String;".as_ptr());
            let t = text(e, (f.CallObjectMethodA)(e, thrown, m, std::ptr::null()));
            if (f.ExceptionCheck)(e) { (f.ExceptionClear)(e); }
            // It may say from which address in his network the phone asked.
            Err(crate::journal::unaddressed(&t))
        };
        (f.PopLocalFrame)(e, std::ptr::null_mut());
        r
    }
}

impl Back for () { const SIG: &'static str = "V"; unsafe fn read(_: *mut JNIEnv, _: jvalue) {} }
impl Back for i32 { const SIG: &'static str = "I"; unsafe fn read(_: *mut JNIEnv, v: jvalue) -> i32 { unsafe { v.i } } }
impl Back for bool { const SIG: &'static str = "Z"; unsafe fn read(_: *mut JNIEnv, v: jvalue) -> bool { unsafe { v.z } } }
impl Back for String { const SIG: &'static str = "Ljava/lang/String;"; unsafe fn read(e: *mut JNIEnv, v: jvalue) -> String { unsafe { text(e, v.l) } } }
impl Back for Option<Thing> { const SIG: &'static str = "Ljava/lang/Object;"; unsafe fn read(e: *mut JNIEnv, v: jvalue) -> Option<Thing> { unsafe { (!v.l.is_null()).then(|| Thing(((**e).v1_6.NewGlobalRef)(e, v.l))) } } }
macro_rules! list { ($t:ty, $sig:literal, $get:ident) => {
    impl Back for Vec<$t> {
        const SIG: &'static str = $sig;
        unsafe fn read(e: *mut JNIEnv, v: jvalue) -> Vec<$t> {
            unsafe {
                if v.l.is_null() { return vec![]; }
                let mut b = vec![<$t>::default(); ((**e).v1_6.GetArrayLength)(e, v.l) as usize];
                ((**e).v1_6.$get)(e, v.l, 0, b.len() as i32, b.as_mut_ptr().cast());
                b
            }
        }
    }
} }
list!(u8, "[B", GetByteArrayRegion);
list!(i32, "[I", GetIntArrayRegion);
list!(f32, "[F", GetFloatArrayRegion);

/// The memory of a direct buffer: where it begins and how long it is.
pub fn memory(b: &Thing) -> Option<(*const u8, usize)> {
    let e = env().ok()?;
    // SAFETY: `b` is alive; for another kind of thing there is no address.
    unsafe { let (p, n) = (((**e).v1_6.GetDirectBufferAddress)(e, b.0), ((**e).v1_6.GetDirectBufferCapacity)(e, b.0)); (!p.is_null() && n > 0).then_some((p as *const u8, n as usize)) }
}
