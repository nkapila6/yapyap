//! What the yapyap apps share: which model files exist, which languages they hold, and the transcript of a
//! dictation. The desktop app (`desktop/`) and the Android keyboard (`android/jni`) both build on it.

pub mod commands;
pub mod langs;
pub mod models;
pub mod transcript;
