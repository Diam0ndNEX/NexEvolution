//! Brings the sound to the speakers of Windows. On other systems the game is silent for now.
use super::Mail;
use std::sync::Weak;

#[cfg(not(windows))]
pub fn open(_: Mail, _: Weak<()>) {}

/// Plays until the game lets go of `game`. When the speakers change, for example because
/// headphones are plugged in, it starts again on the new ones.
#[cfg(windows)]
pub fn open(mail: Mail, game: Weak<()>) {
    use std::{
        sync::{
            atomic::{AtomicBool, Ordering},
            Arc,
        },
        time::Duration,
    };
    std::thread::spawn(move || {
        let mut told = false;
        while game.strong_count() > 0 {
            let lost = Arc::new(AtomicBool::new(false));
            let stream = start(&mail, &lost);
            if let (Err(e), false) = (&stream, told) {
                told = true;
                crate::report_error(&format!("No sound: {e}"));
            }
            // Without speakers, look again now and then.
            let mut left = if stream.is_ok() { u32::MAX } else { 12 };
            while left > 0 && game.strong_count() > 0 && !lost.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(250));
                left -= 1;
            }
        }
    });
}

#[cfg(windows)]
fn start(mail: &Mail, lost: &std::sync::Arc<std::sync::atomic::AtomicBool>) -> Result<cpal::Stream, cpal::Error> {
    use cpal::{
        traits::{DeviceTrait, HostTrait, StreamTrait},
        ErrorKind, SampleFormat,
    };
    let device = cpal::default_host().default_output_device().ok_or(ErrorKind::DeviceNotAvailable)?;
    let found = device.default_output_config()?;
    let config = found.config();
    let (mail, lost) = (mail.clone(), lost.clone());
    let mut engine = super::Engine::new(config.sample_rate as f32);
    let channels = config.channels as usize;
    let trouble = move |e: cpal::Error| {
        // A short gap heals by itself.
        if !matches!(e.kind(), ErrorKind::Xrun | ErrorKind::RealtimeDenied | ErrorKind::DeviceChanged) {
            lost.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    };
    // Windows mixes in floating point and converts for the speakers.
    if found.sample_format() != SampleFormat::F32 {
        return Err(ErrorKind::UnsupportedConfig.into());
    }
    let stream = device.build_output_stream(
        config,
        move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
            super::read(&mail, &mut engine);
            for frame in data.chunks_mut(channels) {
                let [l, r] = engine.next();
                match frame {
                    [one] => *one = (l + r) * 0.5,
                    [a, b, rest @ ..] => {
                        (*a, *b) = (l, r);
                        rest.fill(0.0);
                    }
                    [] => {}
                }
            }
        },
        trouble,
        None,
    )?;
    stream.play()?;
    Ok(stream)
}
