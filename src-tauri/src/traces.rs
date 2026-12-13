use quantion::{
    CalculateBaselineOptions, DataXY, FindPeaksOptions, GetPeakOptions, Peak, calculate_baseline,
    find_peaks, get_peak,
};
use serde::{Deserialize, Serialize};

/// Peak-picking settings as the UI and MCP clients send them. Missing fields keep quantion's defaults.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PeakSettings {
    pub min_intensity: Option<f64>,
    pub min_integral: Option<f64>,
    pub min_peak_width_points: Option<usize>,
    pub min_snr: Option<f64>,
    pub auto_noise: Option<bool>,
    pub auto_baseline: Option<bool>,
    pub allow_overlap: Option<bool>,
}

impl PeakSettings {
    pub fn to_options(&self) -> FindPeaksOptions {
        let base = FindPeaksOptions::default();
        FindPeaksOptions {
            min_intensity: self.min_intensity.unwrap_or(base.min_intensity),
            min_integral: self.min_integral.filter(|value| *value > 0.0),
            min_peak_width_points: self
                .min_peak_width_points
                .unwrap_or(base.min_peak_width_points),
            min_snr: self.min_snr.unwrap_or(base.min_snr),
            auto_noise: self.auto_noise.unwrap_or(base.auto_noise),
            auto_baseline: self.auto_baseline.unwrap_or(base.auto_baseline),
            allow_overlap: self.allow_overlap.unwrap_or(base.allow_overlap),
            ..base
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeakOut {
    pub from: f64,
    pub to: f64,
    pub rt: f64,
    pub integral: f64,
    pub intensity: f64,
    pub n_points: usize,
}

impl From<Peak> for PeakOut {
    fn from(peak: Peak) -> Self {
        Self {
            from: peak.from,
            to: peak.to,
            rt: peak.rt,
            integral: peak.integral,
            intensity: peak.intensity,
            n_points: peak.n_points,
        }
    }
}

/// The peak closest to rt, or an empty peak when the trace is too short or has no peak.
pub fn target_peak(trace: &DataXY, rt: f64, range: f64, settings: &PeakSettings) -> Result<PeakOut, String> {
    if trace.x.len() < 3 {
        return Ok(PeakOut::default());
    }
    let options = GetPeakOptions {
        range,
        find_peaks: settings.to_options(),
    };
    get_peak(trace, rt, options)
        .map(PeakOut::from)
        .map_err(|error| error.to_string())
}

pub fn all_peaks(trace: &DataXY, settings: &PeakSettings) -> Result<Vec<PeakOut>, String> {
    if trace.x.len() < 3 {
        return Ok(Vec::new());
    }
    find_peaks(trace, settings.to_options())
        .map(|peaks| peaks.into_iter().map(PeakOut::from).collect())
        .map_err(|error| error.to_string())
}

pub fn baseline(trace: &DataXY) -> Result<Vec<f64>, String> {
    if trace.y.is_empty() {
        return Ok(Vec::new());
    }
    calculate_baseline(&trace.y, CalculateBaselineOptions::default()).map_err(|error| error.to_string())
}

/// Keeps at most `points` points: the min and max of each bucket, so peaks stay visible.
pub fn downsample(trace: &DataXY, points: usize) -> DataXY {
    let n = trace.x.len();
    if points < 4 || n <= points {
        return trace.clone();
    }
    let buckets = points / 2;
    let mut out = DataXY::default();
    for bucket in 0..buckets {
        let start = bucket * n / buckets;
        let end = ((bucket + 1) * n / buckets).max(start + 1);
        let mut low = start;
        let mut high = start;
        for at in start..end {
            if trace.y[at] < trace.y[low] {
                low = at;
            }
            if trace.y[at] > trace.y[high] {
                high = at;
            }
        }
        let (first, second) = if low <= high { (low, high) } else { (high, low) };
        out.x.push(trace.x[first]);
        out.y.push(trace.y[first]);
        if second != first {
            out.x.push(trace.x[second]);
            out.y.push(trace.y[second]);
        }
    }
    out
}

/// Little-endian f64 values, for binary IPC responses.
pub fn to_bytes(parts: &[&[f64]]) -> Vec<u8> {
    let total: usize = parts.iter().map(|part| part.len()).sum();
    let mut bytes = Vec::with_capacity(total * 8);
    for part in parts {
        for value in part.iter() {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
    }
    bytes
}
