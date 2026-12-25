//! Warnings about a screen that is drawn, but not as written (an element
//! where HTML does not allow it, a name on an element that has none).

use std::collections::BTreeSet;
use std::sync::Mutex;

static SEEN: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

/// Writes `message` once per process: to standard error, or to the
/// browser's console in a debug build (a release page says nothing and does
/// not carry the text).
pub fn warn_once(message: impl FnOnce() -> String) {
    if cfg!(all(target_arch = "wasm32", not(debug_assertions))) {
        return;
    }
    let message = message();
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if seen.contains(&message) {
        return;
    }
    let line = format!("serge: warning: {message}");
    #[cfg(target_arch = "wasm32")]
    web_sys::console::warn_1(&line.into());
    #[cfg(not(target_arch = "wasm32"))]
    eprintln!("{line}");
    seen.insert(message);
}

/// The warnings given so far, for tests.
#[doc(hidden)]
pub fn warnings() -> Vec<String> {
    let seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    seen.iter().cloned().collect()
}
