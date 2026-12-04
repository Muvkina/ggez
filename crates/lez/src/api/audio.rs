//! `ctx.audio`: sound sources, spatial sources, shared sound data and `ctx.audio:play(...)`.

use std::time::Duration;

use ggez::Context;
use ggez::audio::{SoundData, SoundSource, Source, SpatialSource};
use mlua::{
    Error as LuaError, Result as LuaResult, UserData, UserDataFields, UserDataMethods, UserDataRef,
};

use super::context::{ContextHandle, add_namespace};
use crate::error::GameResultExt;
use crate::values::{LBool, LVec3};

/// The file contents of a sound, loaded once. Cloning is cheap (shared bytes), so one
/// `SoundData` can feed many sources, e.g. overlapping sound effects.
#[derive(Clone)]
pub struct LSoundData(pub SoundData);

impl UserData for LSoundData {}

/// A ggez `Source`. It's an `Option` because `play_detached` consumes the source; after that
/// the Lua object raises an error when used.
pub struct LSource(pub Option<Source>);

/// A ggez `SpatialSource`: a source with a 3D position heard through two "ears".
/// `Option` for the same reason as [`LSource`].
pub struct LSpatialSource(pub Option<SpatialSource>);

/// Lets [`add_source_methods`] work on both source wrappers.
trait SourceSlot: UserData + 'static {
    /// The wrapped ggez source type.
    type Sound: SoundSource;
    /// The source, or `None` after `play_detached`.
    fn slot(&self) -> &Option<Self::Sound>;
    /// Mutable access to the same slot.
    fn slot_mut(&mut self) -> &mut Option<Self::Sound>;
}

impl SourceSlot for LSource {
    type Sound = Source;
    fn slot(&self) -> &Option<Source> {
        &self.0
    }
    fn slot_mut(&mut self) -> &mut Option<Source> {
        &mut self.0
    }
}

impl SourceSlot for LSpatialSource {
    type Sound = SpatialSource;
    fn slot(&self) -> &Option<SpatialSource> {
        &self.0
    }
    fn slot_mut(&mut self) -> &mut Option<SpatialSource> {
        &mut self.0
    }
}

fn detached_error() -> LuaError {
    LuaError::runtime("this source was played with play_detached and can't be used anymore")
}

fn active_source<Sound>(slot: &Option<Sound>) -> LuaResult<&Sound> {
    slot.as_ref().ok_or_else(detached_error)
}

fn active_source_mut<Sound>(slot: &mut Option<Sound>) -> LuaResult<&mut Sound> {
    slot.as_mut().ok_or_else(detached_error)
}

/// Converts seconds from a script into a `Duration`.
///
/// `Duration::try_from_secs_f64` rejects negative, NaN and too-large values, where
/// `from_secs_f64` would panic and take the whole app down.
///
/// # Errors
///
/// Returns a Lua runtime error for values that aren't a valid duration.
fn duration_from_seconds(seconds: f64) -> LuaResult<Duration> {
    Duration::try_from_secs_f64(seconds)
        .map_err(|_| LuaError::runtime(format!("invalid duration: {seconds} seconds")))
}

/// Checks a volume: a finite number of 0 or more (1 is the original volume).
fn check_volume(volume: f32) -> LuaResult<f32> {
    if volume.is_finite() && volume >= 0.0 {
        Ok(volume)
    } else {
        Err(LuaError::runtime(format!(
            "volume must be 0 or more (got {volume})"
        )))
    }
}

/// Checks a pitch ratio: a finite number above 0 (1 is the original pitch).
fn check_pitch(pitch_ratio: f32) -> LuaResult<f32> {
    if pitch_ratio.is_finite() && pitch_ratio > 0.0 {
        Ok(pitch_ratio)
    } else {
        Err(LuaError::runtime(format!(
            "pitch must be above 0 (got {pitch_ratio})"
        )))
    }
}

/// The methods `Source` and `SpatialSource` share, through ggez's `SoundSource` trait.
fn add_source_methods<Wrapper: SourceSlot, Methods: UserDataMethods<Wrapper>>(
    methods: &mut Methods,
) {
    // Restarts the sound if it's already playing.
    methods.add_method("play", |_lua, this, ()| {
        active_source(this.slot())?.play();
        Ok(())
    });
    // Queues playback after whatever is currently playing.
    methods.add_method("play_later", |_lua, this, ()| {
        active_source(this.slot())?.play_later();
        Ok(())
    });
    // Plays to the end in the background. ggez consumes the source for this, so the Lua
    // object can't be used afterwards.
    methods.add_method_mut("play_detached", |_lua, this, ()| {
        this.slot_mut()
            .take()
            .ok_or_else(detached_error)?
            .play_detached();
        Ok(())
    });
    methods.add_method("pause", |_lua, this, ()| {
        active_source(this.slot())?.pause();
        Ok(())
    });
    methods.add_method("resume", |_lua, this, ()| {
        active_source(this.slot())?.resume();
        Ok(())
    });
    methods.add_method("stop", |_lua, this, ()| {
        active_source(this.slot())?.stop();
        Ok(())
    });
    methods.add_method("is_playing", |_lua, this, ()| {
        Ok(active_source(this.slot())?.playing())
    });
    methods.add_method("is_paused", |_lua, this, ()| {
        Ok(active_source(this.slot())?.paused())
    });
    methods.add_method("is_stopped", |_lua, this, ()| {
        Ok(active_source(this.slot())?.stopped())
    });
    methods.add_method("is_repeating", |_lua, this, ()| {
        Ok(active_source(this.slot())?.repeat())
    });
    methods.add_method("volume", |_lua, this, ()| {
        Ok(active_source(this.slot())?.volume())
    });
    methods.add_method_mut("set_volume", |_lua, this, volume: f32| {
        let volume = check_volume(volume)?;
        active_source_mut(this.slot_mut())?.set_volume(volume);
        Ok(())
    });
    // Takes effect on the next `play()`.
    methods.add_method_mut("set_repeat", |_lua, this, repeat: LBool| {
        active_source_mut(this.slot_mut())?.set_repeat(repeat.0);
        Ok(())
    });
    // Playback speed ratio; takes effect on the next `play()`.
    methods.add_method_mut("set_pitch", |_lua, this, pitch_ratio: f32| {
        let pitch_ratio = check_pitch(pitch_ratio)?;
        active_source_mut(this.slot_mut())?.set_pitch(pitch_ratio);
        Ok(())
    });
    methods.add_method_mut("set_fade_in", |_lua, this, seconds: f64| {
        let fade_in = duration_from_seconds(seconds)?;
        active_source_mut(this.slot_mut())?.set_fade_in(fade_in);
        Ok(())
    });
    // Starts playback this far into the sound.
    methods.add_method_mut("set_start", |_lua, this, seconds: f64| {
        let start = duration_from_seconds(seconds)?;
        active_source_mut(this.slot_mut())?.set_start(start);
        Ok(())
    });
    // Seconds played since the last `play()`.
    methods.add_method("elapsed", |_lua, this, ()| {
        Ok(active_source(this.slot())?.elapsed().as_secs_f64())
    });
}

impl UserData for LSource {
    fn add_methods<Methods: UserDataMethods<Self>>(methods: &mut Methods) {
        add_source_methods(methods);
    }
}

impl UserData for LSpatialSource {
    fn add_methods<Methods: UserDataMethods<Self>>(methods: &mut Methods) {
        add_source_methods(methods);
        methods.add_method("set_position", |_lua, this, position: LVec3| {
            active_source(this.slot())?.set_position(position.0);
            Ok(())
        });
        methods.add_method(
            "set_ears",
            |_lua, this, (left_ear, right_ear): (LVec3, LVec3)| {
                active_source(this.slot())?.set_ears(left_ear.0, right_ear.0);
                Ok(())
            },
        );
    }
}

/// The `ctx.audio` namespace: audio constructors and `play`.
pub(crate) struct AudioApi(ContextHandle);

impl UserData for AudioApi {
    fn add_methods<Methods: UserDataMethods<Self>>(methods: &mut Methods) {
        // Paths are inside the resource filesystem, e.g. "/pew.ogg".
        methods.add_method("new_source", |_lua, audio, path: String| {
            let source = audio.0.with(|ctx| Source::new(ctx, path))?.lua()?;
            Ok(LSource(Some(source)))
        });
        methods.add_method("new_sound_data", |_lua, audio, path: String| {
            audio
                .0
                .with(|ctx| SoundData::new(ctx, path))?
                .lua()
                .map(LSoundData)
        });
        methods.add_method(
            "new_source_from_data",
            |_lua, audio, sound_data: UserDataRef<LSoundData>| {
                let sound_data = sound_data.0.clone();
                let source = audio
                    .0
                    .with(|ctx| Source::from_data(ctx, sound_data))?
                    .lua()?;
                Ok(LSource(Some(source)))
            },
        );
        methods.add_method("new_spatial_source", |_lua, audio, path: String| {
            let source = audio.0.with(|ctx| SpatialSource::new(ctx, path))?.lua()?;
            Ok(LSpatialSource(Some(source)))
        });
        methods.add_method(
            "new_spatial_source_from_data",
            |_lua, audio, sound_data: UserDataRef<LSoundData>| {
                let sound_data = sound_data.0.clone();
                let source = audio
                    .0
                    .with(|ctx| SpatialSource::from_data(ctx, sound_data))?
                    .lua()?;
                Ok(LSpatialSource(Some(source)))
            },
        );
        // Fire-and-forget: plays `sound_data` once in the background at `volume` (default 1),
        // e.g. for sound effects that may overlap.
        methods.add_method(
            "play",
            |_lua, audio, (sound_data, volume): (UserDataRef<LSoundData>, Option<f32>)| {
                let volume = check_volume(volume.unwrap_or(1.0))?;
                let sound_data = sound_data.0.clone();
                let mut source = audio
                    .0
                    .with(|ctx| Source::from_data(ctx, sound_data))?
                    .lua()?;
                source.set_volume(volume);
                source.play_detached();
                Ok(())
            },
        );
    }
}

/// Adds the `ctx.audio` field.
pub(crate) fn add_context_fields(fields: &mut impl UserDataFields<Context>) {
    add_namespace(fields, "audio", AudioApi);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_reject_negative_and_non_finite_seconds() {
        assert_eq!(
            duration_from_seconds(1.5).unwrap(),
            Duration::from_millis(1500)
        );
        assert_eq!(duration_from_seconds(0.0).unwrap(), Duration::ZERO);
        for invalid_seconds in [-1.0, f64::NAN, f64::INFINITY] {
            assert!(duration_from_seconds(invalid_seconds).is_err());
        }
    }

    #[test]
    fn volume_and_pitch_limits() {
        assert!(check_volume(0.0).is_ok());
        assert!(check_volume(2.0).is_ok());
        assert!(check_volume(-0.1).is_err());
        assert!(check_volume(f32::NAN).is_err());
        assert!(check_pitch(0.5).is_ok());
        assert!(check_pitch(0.0).is_err());
        assert!(check_pitch(f32::INFINITY).is_err());
    }
}
