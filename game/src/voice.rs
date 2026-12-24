//! Speaks the narrator's lines aloud, with the voices that Windows brings along.
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{channel, Sender},
    Arc,
};

static SPEAKING: AtomicBool = AtomicBool::new(false);
/// Whether the narrator is talking right now, so that the music can step back.
#[allow(dead_code)]
pub fn speaking() -> bool {
    SPEAKING.load(Ordering::Relaxed)
}

pub struct Voice {
    lines: Sender<(String, bool)>,
    /// Goes up when the line that is being spoken should end.
    stop: Arc<AtomicBool>,
    /// There is no voice for the language that was asked for.
    missing: Arc<AtomicBool>,
}
impl Voice {
    pub fn new() -> Self {
        let (lines, heard) = channel::<(String, bool)>();
        let (stop, missing) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
        let (s, m) = (stop.clone(), missing.clone());
        // Speech has its own thread, so a slow voice never holds up the game.
        std::thread::spawn(move || {
            let speaker = system::Speaker::new();
            while let Ok((text, german)) = heard.recv() {
                s.store(false, Ordering::Relaxed);
                SPEAKING.store(true, Ordering::Relaxed);
                let done = speaker.as_ref().is_some_and(|v| v.say(&text, german, &s));
                SPEAKING.store(false, Ordering::Relaxed);
                m.store(!done, Ordering::Relaxed);
            }
        });
        Self { lines, stop, missing }
    }
    pub fn say(&self, text: &str, german: bool) {
        self.hush();
        let _ = self.lines.send((text.to_string(), german));
    }
    pub fn hush(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
    /// Tells once that the last line could not be spoken.
    pub fn failed(&self) -> bool {
        self.missing.swap(false, Ordering::Relaxed)
    }
}

/// The text with the marks that choose a voice of this language.
#[cfg(any(windows, test))]
fn marked(text: &str, language: &str) -> String {
    let text = text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    format!("<voice required=\"Language={language}\">{text}</voice>")
}

#[cfg(windows)]
mod system {
    use super::*;
    use windows::{
        core::{HSTRING, PCWSTR},
        Win32::{
            Media::Speech::{ISpVoice, SpVoice, SPF_ASYNC, SPF_IS_XML, SPF_PURGEBEFORESPEAK, SPRS_DONE, SPVOICESTATUS},
            System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED},
        },
    };

    pub struct Speaker(ISpVoice);
    impl Speaker {
        pub fn new() -> Option<Self> {
            // Safety: this thread is the only one that uses the voice, and it lives as long as the thread.
            unsafe {
                CoInitializeEx(None, COINIT_MULTITHREADED).ok().ok()?;
                CoCreateInstance(&SpVoice, None, CLSCTX_ALL).ok().map(Self)
            }
        }
        /// Speaks to the end, or until it is stopped. False if there is no voice for the language.
        pub fn say(&self, text: &str, german: bool, stop: &AtomicBool) -> bool {
            // American and British English, or German, as Windows numbers them.
            let languages: &[&str] = if german { &["407"] } else { &["409", "809"] };
            let flags = (SPF_ASYNC.0 | SPF_IS_XML.0) as u32;
            // Safety: the text outlives the call, which copies it.
            let begun = languages.iter().any(|l| unsafe { self.0.Speak(&HSTRING::from(marked(text, l)), flags, None).is_ok() });
            while begun {
                std::thread::sleep(std::time::Duration::from_millis(50));
                let mut now = SPVOICESTATUS::default();
                // Safety: the place for the answer is valid during the call.
                let known = unsafe { self.0.GetStatus(&mut now, std::ptr::null_mut()).is_ok() };
                if !known || now.dwRunningState & SPRS_DONE.0 as u32 != 0 {
                    break;
                }
                if stop.load(Ordering::Relaxed) {
                    // Safety: no text only clears what is waiting.
                    let _ = unsafe { self.0.Speak(PCWSTR::null(), SPF_PURGEBEFORESPEAK.0 as u32, None) };
                    break;
                }
            }
            begun
        }
    }
}
#[cfg(not(windows))]
mod system {
    use super::*;
    pub struct Speaker;
    impl Speaker {
        pub fn new() -> Option<Self> {
            None
        }
        pub fn say(&self, _: &str, _: bool, _: &AtomicBool) -> bool {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn marks_in_a_line_are_spoken_and_not_followed() {
        assert_eq!(super::marked("a < b & c", "407"), "<voice required=\"Language=407\">a &lt; b &amp; c</voice>");
    }
}
