//! Blind Test backend: game rules, HTTP API and live updates.

pub mod api;
pub mod error;
pub mod host_auth;
pub mod room;
pub mod service;
mod site;

use std::sync::{Mutex, MutexGuard, PoisonError};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

/// Unguessable id made of `N` random bytes, safe to use in URLs and headers.
fn random_id<const N: usize>() -> String {
    let mut bytes = [0; N];
    rand::fill(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

/// Locks even if another request panicked while holding the lock, so one bug can't block a whole room.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
