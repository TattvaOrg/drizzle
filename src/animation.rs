/// Frame-rate-independent exponential smoothing.
#[inline]
pub fn damp(current: f32, target: f32, lambda: f32, dt: f32) -> f32 {
    if (current - target).abs() < 0.0005 {
        return target;
    }
    let factor = 1.0 - (-lambda * dt.clamp(0.0, 0.05)).exp();
    current + (target - current) * factor
}

/// Critically damped spring step for silky macOS-style slide/scale motion.
#[derive(Debug, Clone, Copy, Default)]
pub struct Spring {
    pub value: f32,
    pub velocity: f32,
}

impl Spring {
    pub fn new(initial: f32) -> Self {
        Self {
            value: initial,
            velocity: 0.0,
        }
    }

    pub fn step(&mut self, target: f32, omega: f32, dt: f32) -> bool {
        let dt = dt.clamp(0.0, 0.05);
        let x = self.value - target;
        if x.abs() < 0.0005 && self.velocity.abs() < 0.001 {
            self.value = target;
            self.velocity = 0.0;
            return false;
        }
        let exp = (-omega * dt).exp();
        let temp = (self.velocity + omega * x) * dt;
        self.velocity = (self.velocity - omega * temp) * exp;
        self.value = target + (x + temp) * exp;
        true
    }
}

/// Smooth Gaussian bell curve for macOS dock magnification.
#[inline]
pub fn gaussian_magnify(distance_px: f32, max_scale: f32, radius_px: f32) -> f32 {
    if max_scale <= 1.0 || radius_px <= 1.0 {
        return 1.0;
    }
    let sigma = radius_px * 0.55;
    let d2 = distance_px * distance_px;
    let weight = (-d2 / (2.0 * sigma * sigma)).exp();
    1.0 + (max_scale - 1.0) * weight
}

/// macOS-style damped bounce height in pixels for an app launch.
#[inline]
pub fn launch_bounce_offset(elapsed_secs: f32, duration_secs: f32, amplitude: f32) -> f32 {
    if elapsed_secs < 0.0 || elapsed_secs >= duration_secs {
        return 0.0;
    }
    let progress = elapsed_secs / duration_secs;
    let decay = (1.0 - progress).powf(1.35);
    let wave = (progress * std::f32::consts::PI * 3.0).sin().abs();
    amplitude * decay * wave
}
