use std::f32::consts::PI;

pub const EQ_BANDS_HZ: [f32; 10] = [
    31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

#[derive(Clone, Copy)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1_l: f32,
    z2_l: f32,
    z1_r: f32,
    z2_r: f32,
}

impl Biquad {
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1_l: 0.0,
            z2_l: 0.0,
            z1_r: 0.0,
            z2_r: 0.0,
        }
    }

    fn set_peaking(&mut self, sample_rate: f32, freq: f32, q: f32, gain_db: f32) {
        if sample_rate <= 0.0 || freq >= sample_rate * 0.49 || gain_db.abs() < 0.05 {
            self.b0 = 1.0;
            self.b1 = 0.0;
            self.b2 = 0.0;
            self.a1 = 0.0;
            self.a2 = 0.0;
            return;
        }

        let a = 10.0_f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / sample_rate;
        let sin_w0 = w0.sin();
        let cos_w0 = w0.cos();
        let alpha = sin_w0 / (2.0 * q);

        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;

        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = a1 / a0;
        self.a2 = a2 / a0;
    }

    #[inline]
    fn process_l(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1_l;
        self.z1_l = self.b1 * x - self.a1 * y + self.z2_l;
        self.z2_l = self.b2 * x - self.a2 * y;
        y
    }

    #[inline]
    fn process_r(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1_r;
        self.z1_r = self.b1 * x - self.a1 * y + self.z2_r;
        self.z2_r = self.b2 * x - self.a2 * y;
        y
    }

    fn reset(&mut self) {
        self.z1_l = 0.0;
        self.z2_l = 0.0;
        self.z1_r = 0.0;
        self.z2_r = 0.0;
    }
}

pub struct Equalizer {
    sample_rate: f32,
    enabled: bool,
    preamp_gain: f32,
    filters: [Biquad; 10],
}

impl Equalizer {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            enabled: false,
            preamp_gain: 1.0,
            filters: [Biquad::identity(); 10],
        }
    }

    pub fn update(&mut self, sample_rate: f32, enabled: bool, preamp_db: f32, bands: [f32; 10]) {
        self.sample_rate = sample_rate;
        self.enabled = enabled;
        self.preamp_gain = 10.0_f32.powf(preamp_db.clamp(-12.0, 12.0) / 20.0);
        for (i, filter) in self.filters.iter_mut().enumerate() {
            let gain = bands[i].clamp(-12.0, 12.0);
            filter.set_peaking(sample_rate, EQ_BANDS_HZ[i], 1.414, gain);
        }
    }

    #[inline]
    pub fn process_stereo(&mut self, mut l: f32, mut r: f32) -> (f32, f32) {
        if !self.enabled {
            return (l, r);
        }
        l *= self.preamp_gain;
        r *= self.preamp_gain;
        for f in &mut self.filters {
            l = f.process_l(l);
            r = f.process_r(r);
        }
        (soft_limit(l), soft_limit(r))
    }

    pub fn reset_state(&mut self) {
        for f in &mut self.filters {
            f.reset();
        }
    }
}

#[inline]
fn soft_limit(x: f32) -> f32 {
    if x > 0.98 {
        0.98 + 0.02 * ((x - 0.98) * 5.0).tanh()
    } else if x < -0.98 {
        -0.98 + 0.02 * ((x + 0.98) * 5.0).tanh()
    } else {
        x
    }
}
