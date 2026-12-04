//! Device motion on phones and tablets: orientation, rotation rate, gravity and acceleration,
//! from the gyroscope and accelerometer.
//!
//! winit doesn't report motion, so samples come from the app hosting the game (an iOS app
//! reading Core Motion, for example; see [`MotionContext::set_sample`]). Platform backends that
//! read the sensors themselves are planned. Until samples arrive,
//! [`MotionContext::available`] is `false`, which is always the case on desktop.
//!
//! Vectors use the device's own axes, the same on iOS and Android: with the device held in its
//! natural orientation (portrait on phones), x points right, y points up and z points out of
//! the screen toward the viewer.

/// One reading of the device's motion sensors.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotionSample {
    /// The device's orientation: the rotation from a fixed reference frame to the device's
    /// axes. In the reference frame z points up (away from gravity) and x and y are
    /// horizontal, with a heading that stays fixed while the game runs.
    pub attitude: mint::Quaternion<f32>,
    /// How fast the device rotates around each of its axes, in radians per second.
    pub rotation_rate: mint::Vector3<f32>,
    /// Gravity in the device's axes, in m/s^2 (about 9.81 long). Points down: with the device
    /// lying flat, screen up, it's about (0, 0, -9.81).
    pub gravity: mint::Vector3<f32>,
    /// The acceleration the user gives the device, without gravity, in m/s^2.
    pub user_acceleration: mint::Vector3<f32>,
}

/// The latest motion sample, if the device and platform provide them.
#[derive(Debug, Clone, Copy, Default)]
pub struct MotionContext {
    sample: Option<MotionSample>,
}

impl MotionContext {
    /// No samples yet.
    pub fn new() -> Self {
        MotionContext { sample: None }
    }

    /// Whether motion samples are arriving (see [`sample`](Self::sample)).
    pub fn available(&self) -> bool {
        self.sample.is_some()
    }

    /// The latest sample, or `None` if there is none (desktop, or no motion sensors).
    pub fn sample(&self) -> Option<MotionSample> {
        self.sample
    }

    /// Records a new sample. A host app calls this with its sensor readings, once per frame
    /// before [`step_frame`](crate::event::step_frame), converted to the units and axes
    /// described on [`MotionSample`].
    pub fn set_sample(&mut self, sample: MotionSample) {
        self.sample = Some(sample);
    }

    /// Forgets the latest sample, for when the sensors stop (`available` becomes `false`).
    pub fn clear(&mut self) {
        self.sample = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_are_kept_until_cleared() {
        let mut motion = MotionContext::new();
        assert!(!motion.available());
        let sample = MotionSample {
            attitude: mint::Quaternion {
                v: mint::Vector3 {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                },
                s: 1.0,
            },
            rotation_rate: mint::Vector3 {
                x: 0.1,
                y: 0.0,
                z: 0.0,
            },
            gravity: mint::Vector3 {
                x: 0.0,
                y: 0.0,
                z: -9.81,
            },
            user_acceleration: mint::Vector3 {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
        };
        motion.set_sample(sample);
        assert!(motion.available());
        assert_eq!(motion.sample(), Some(sample));
        motion.clear();
        assert_eq!(motion.sample(), None);
    }
}
