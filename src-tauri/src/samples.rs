use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use quantion::{
    CalculateEicOptions, DataXY, Header, ParseIonOptions, SampleFile, calculate_eic, parse_ion,
    parse_mzml,
};
use serde::Serialize;


const CACHE_BYTES: usize = 64 * 1024 * 1024;
const MAX_EICS: usize = 512;

#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EicWindow {
    pub mz: f64,
    pub from: f64,
    pub to: f64,
    pub ppm: f64,
    pub mz_tol: f64,
}

impl EicWindow {
    fn key(&self, source: &str) -> String {
        format!(
            "{source}|{}|{}|{}|{}|{}",
            self.mz, self.from, self.to, self.ppm, self.mz_tol
        )
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SampleInfo {
    pub source: String,
    pub name: String,
    pub kind: &'static str,
    pub bytes: u64,
    pub open_ms: f64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenSample {
    #[serde(flatten)]
    pub info: SampleInfo,
    pub eics: usize,
    pub last_eic_ms: f64,
}

struct Sample {
    file: Mutex<SampleFile>,
    info: SampleInfo,
    last_eic_ms: Mutex<f64>,
}

#[derive(Default)]
pub struct Samples {
    open: Mutex<HashMap<String, Arc<Sample>>>,
    eics: Mutex<EicCache>,
}

#[derive(Default)]
struct EicCache {
    order: Vec<String>,
    traces: HashMap<String, Arc<DataXY>>,
}

impl EicCache {
    fn get(&self, key: &str) -> Option<Arc<DataXY>> {
        self.traces.get(key).cloned()
    }

    fn put(&mut self, key: String, trace: Arc<DataXY>) {
        if self.traces.insert(key.clone(), trace).is_none() {
            self.order.push(key);
        }
        while self.order.len() > MAX_EICS {
            let oldest = self.order.remove(0);
            self.traces.remove(&oldest);
        }
    }

    fn forget(&mut self, source: &str) {
        let prefix = format!("{source}|");
        self.order.retain(|key| !key.starts_with(&prefix));
        self.traces.retain(|key, _| !key.starts_with(&prefix));
    }

    fn count(&self, source: &str) -> usize {
        let prefix = format!("{source}|");
        self.order.iter().filter(|key| key.starts_with(&prefix)).count()
    }
}

pub fn is_url(source: &str) -> bool {
    source.starts_with("http://") || source.starts_with("https://")
}

pub fn read_name(source: &str) -> String {
    let trimmed = source.trim_end_matches(['/', '\\']);
    let cut = trimmed.rfind(['/', '\\']).map(|at| at + 1).unwrap_or(0);
    trimmed[cut..].to_string()
}

/// A local path, with a leading ~ turned into the home folder.
pub fn expand_home(path: &str) -> PathBuf {
    let trimmed = path.trim();
    match trimmed.strip_prefix('~') {
        Some(rest) => match std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
            Some(home) => PathBuf::from(home).join(rest.trim_start_matches(['/', '\\'])),
            None => PathBuf::from(trimmed),
        },
        None => PathBuf::from(trimmed),
    }
}

fn read_kind(path: &Path) -> Option<&'static str> {
    let lower = path.to_string_lossy().to_lowercase();
    if lower.ends_with(".mzml") {
        Some("mzML")
    } else if lower.ends_with(".ion") {
        Some("ion")
    } else {
        None
    }
}

fn millis(started: Instant) -> f64 {
    started.elapsed().as_secs_f64() * 1000.0
}

impl Samples {
    pub fn open(&self, source: &str, headers: Vec<Header>) -> Result<SampleInfo, String> {
        if let Some(found) = self.open.lock().unwrap().get(source) {
            return Ok(found.info.clone());
        }
        let started = Instant::now();
        let (file, kind, bytes) = open_file(source, headers)?;
        let info = SampleInfo {
            source: source.to_string(),
            name: read_name(source),
            kind,
            bytes,
            open_ms: millis(started),
        };
        let sample = Arc::new(Sample {
            file: Mutex::new(file),
            info: info.clone(),
            last_eic_ms: Mutex::new(0.0),
        });
        self.open
            .lock()
            .unwrap()
            .entry(source.to_string())
            .or_insert(sample);
        Ok(info)
    }

    pub fn close(&self, source: &str) {
        self.open.lock().unwrap().remove(source);
        self.eics.lock().unwrap().forget(source);
    }

    pub fn list_open(&self) -> Vec<OpenSample> {
        let open = self.open.lock().unwrap();
        let eics = self.eics.lock().unwrap();
        let mut found: Vec<OpenSample> = open
            .values()
            .map(|sample| OpenSample {
                info: sample.info.clone(),
                eics: eics.count(&sample.info.source),
                last_eic_ms: *sample.last_eic_ms.lock().unwrap(),
            })
            .collect();
        found.sort_by(|left, right| left.info.name.cmp(&right.info.name));
        found
    }

    fn get(&self, source: &str) -> Result<Arc<Sample>, String> {
        self.open
            .lock()
            .unwrap()
            .get(source)
            .cloned()
            .ok_or_else(|| format!("{} is not open", read_name(source)))
    }

    /// The EIC of one m/z, from the cache when it was read before.
    pub fn eic(&self, source: &str, window: EicWindow) -> Result<Arc<DataXY>, String> {
        let key = window.key(source);
        if let Some(found) = self.eics.lock().unwrap().get(&key) {
            return Ok(found);
        }
        let sample = self.get(source)?;
        let started = Instant::now();
        let options = CalculateEicOptions {
            from: window.from,
            to: window.to,
            ppm_tolerance: window.ppm,
            mz_tolerance: window.mz_tol,
            ..Default::default()
        };
        let trace = {
            let mut file = sample.file.lock().unwrap();
            calculate_eic(&mut file, window.mz, options).map_err(|error| error.to_string())?
        };
        *sample.last_eic_ms.lock().unwrap() = millis(started);
        let trace = Arc::new(trace);
        self.eics.lock().unwrap().put(key, trace.clone());
        Ok(trace)
    }

    /// Runs a read on the open file. The file stays locked while it runs.
    pub fn with_file<T>(
        &self,
        source: &str,
        read: impl FnOnce(&mut SampleFile) -> Result<T, String>,
    ) -> Result<T, String> {
        let sample = self.get(source)?;
        let mut file = sample.file.lock().unwrap();
        read(&mut file)
    }
}

fn open_file(
    source: &str,
    headers: Vec<Header>,
) -> Result<(SampleFile, &'static str, u64), String> {
    let options = ParseIonOptions {
        headers,
        max_cache_size: CACHE_BYTES,
    };
    if is_url(source) {
        let file = parse_ion(source, options).map_err(|error| error.to_string())?;
        return Ok((file, "ion", 0));
    }
    let path = expand_home(source);
    if !path.exists() {
        return Err(format!("{source} does not exist"));
    }
    let kind = read_kind(&path).ok_or_else(|| format!("{source}: only .ion and .mzML files can be opened"))?;
    let bytes = path.metadata().map(|meta| meta.len()).unwrap_or(0);
    let file = match kind {
        "mzML" => parse_mzml(path).map_err(|error| error.to_string())?,
        _ => parse_ion(path, options).map_err(|error| error.to_string())?,
    };
    Ok((file, kind, bytes))
}
