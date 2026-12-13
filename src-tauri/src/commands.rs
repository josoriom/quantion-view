use std::path::PathBuf;
use std::sync::Arc;

use quantion::{
    AnnotateFeaturesOptions, Feature, FromTo, GetScansOptions, Header, Position, Scan, ScanQuery,
    annotate_features, get_scans,
};
use serde::{Deserialize, Serialize};
use tauri::ipc::Response;
use tauri::{AppHandle, Manager, State};

use crate::samples::{EicWindow, OpenSample, SampleInfo, Samples};
use crate::traces::{self, PeakOut, PeakSettings};

type Shared<'a> = State<'a, Arc<Samples>>;

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| error.to_string())?
}

#[derive(Deserialize)]
pub struct HeaderIn {
    name: String,
    value: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderEntry {
    name: String,
    path: String,
    is_folder: bool,
    is_sample: bool,
}

fn is_sample_path(path: &std::path::Path) -> bool {
    let lower = path.to_string_lossy().to_lowercase();
    path.is_file() && (lower.ends_with(".ion") || lower.ends_with(".mzml"))
}

#[tauri::command]
pub async fn list_folder(path: String) -> Result<Vec<FolderEntry>, String> {
    blocking(move || {
        let folder = crate::samples::expand_home(&path);
        if !folder.is_dir() {
            return Err(format!("{path} is not a folder on this computer"));
        }
        let entries = std::fs::read_dir(&folder).map_err(|error| format!("{path}: {error}"))?;
        let mut found: Vec<FolderEntry> = entries
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with('.') {
                    return None;
                }
                let is_sample = is_sample_path(&path);
                let is_folder = path.is_dir() && !is_sample;
                if !is_sample && !is_folder {
                    return None;
                }
                Some(FolderEntry {
                    name,
                    path: path.to_string_lossy().to_string(),
                    is_folder,
                    is_sample,
                })
            })
            .collect();
        found.sort_by(|left, right| left.name.cmp(&right.name));
        Ok(found)
    })
    .await
}

#[tauri::command]
pub async fn open_sample(
    samples: Shared<'_>,
    url: String,
    headers: Option<Vec<HeaderIn>>,
) -> Result<SampleInfo, String> {
    let samples = samples.inner().clone();
    let headers = headers
        .unwrap_or_default()
        .into_iter()
        .map(|header| Header {
            name: header.name,
            value: header.value,
        })
        .collect();
    blocking(move || samples.open(&url, headers)).await
}

#[tauri::command]
pub fn close_sample(samples: Shared<'_>, url: String) {
    samples.close(&url);
}

#[tauri::command]
pub fn list_open(samples: Shared<'_>) -> Vec<OpenSample> {
    samples.list_open()
}

/// The EIC as f64 little-endian: all x, then all y.
#[tauri::command]
pub async fn read_eic(samples: Shared<'_>, url: String, window: EicWindow) -> Result<Response, String> {
    let samples = samples.inner().clone();
    blocking(move || {
        let trace = samples.eic(&url, window)?;
        Ok(Response::new(traces::to_bytes(&[&trace.x, &trace.y])))
    })
    .await
}

#[tauri::command]
pub async fn get_peak(
    samples: Shared<'_>,
    url: String,
    window: EicWindow,
    rt: f64,
    range: f64,
    settings: PeakSettings,
) -> Result<PeakOut, String> {
    let samples = samples.inner().clone();
    blocking(move || {
        let trace = samples.eic(&url, window)?;
        traces::target_peak(&trace, rt, range, &settings)
    })
    .await
}

/// The baseline of the EIC as f64 little-endian.
#[tauri::command]
pub async fn get_baseline(samples: Shared<'_>, url: String, window: EicWindow) -> Result<Response, String> {
    let samples = samples.inner().clone();
    blocking(move || {
        let trace = samples.eic(&url, window)?;
        let line = traces::baseline(&trace)?;
        Ok(Response::new(traces::to_bytes(&[&line])))
    })
    .await
}

#[derive(Deserialize)]
#[serde(untagged)]
pub enum PositionIn {
    Closest(f64),
    Range { from: f64, to: f64 },
}

fn to_position(found: Option<PositionIn>) -> Position {
    match found {
        None => Position::Any,
        Some(PositionIn::Closest(value)) => Position::Closest(value),
        Some(PositionIn::Range { from, to }) => Position::Range(FromTo { from, to }),
    }
}

#[derive(Deserialize)]
pub struct QueryIn {
    rt: Option<PositionIn>,
    mz: Option<PositionIn>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ScanFilter {
    mz_from: Option<f64>,
    mz_to: Option<f64>,
    precursor_mz: Option<f64>,
    precursor_tolerance: Option<f64>,
}

fn read_precursor(scan: &Scan) -> Option<f64> {
    (scan.precursor_mz.is_finite() && scan.precursor_mz > 0.0).then_some(scan.precursor_mz)
}

fn filter_by_precursor(scans: Vec<Scan>, filter: &ScanFilter) -> Vec<Scan> {
    let Some(target) = filter.precursor_mz else {
        return scans;
    };
    if !scans.iter().any(|scan| read_precursor(scan).is_some()) {
        return scans;
    }
    let tolerance = filter.precursor_tolerance.unwrap_or(0.0);
    scans
        .into_iter()
        .filter(|scan| read_precursor(scan).is_some_and(|mz| (mz - target).abs() <= tolerance))
        .collect()
}

/// Scans as f64 little-endian: count, then per scan rt, precursor (NaN if none), n, n m/z, n intensities.
fn encode_scans(scans: &[Scan], filter: &ScanFilter) -> Vec<u8> {
    let from = filter.mz_from.unwrap_or(f64::NEG_INFINITY);
    let to = filter.mz_to.unwrap_or(f64::INFINITY);
    let mut values = vec![scans.len() as f64];
    for scan in scans {
        let kept: Vec<usize> = (0..scan.mz.len())
            .filter(|&at| scan.mz[at] >= from && scan.mz[at] <= to)
            .collect();
        values.push(scan.rt);
        values.push(read_precursor(scan).unwrap_or(f64::NAN));
        values.push(kept.len() as f64);
        values.extend(kept.iter().map(|&at| scan.mz[at]));
        values.extend(kept.iter().map(|&at| scan.intensity[at]));
    }
    traces::to_bytes(&[&values])
}

#[tauri::command]
pub async fn read_scans(
    samples: Shared<'_>,
    url: String,
    query: QueryIn,
    level: u8,
    filter: Option<ScanFilter>,
) -> Result<Response, String> {
    let samples = samples.inner().clone();
    blocking(move || {
        let filter = filter.unwrap_or_default();
        let query = ScanQuery {
            rt: to_position(query.rt),
            mz: to_position(query.mz),
        };
        let scans = samples.with_file(&url, |file| {
            get_scans(file, query, GetScansOptions { level, ..Default::default() })
                .map_err(|error| error.to_string())
        })?;
        let scans = filter_by_precursor(scans, &filter);
        Ok(Response::new(encode_scans(&scans, &filter)))
    })
    .await
}

#[derive(Serialize)]
pub struct ScanOut {
    rt: f64,
    #[serde(rename = "precursorMz")]
    precursor_mz: Option<f64>,
    mz: Vec<f64>,
    intensity: Vec<f64>,
}

#[derive(Serialize)]
pub struct MatchOut {
    label: String,
    id: String,
    database: String,
    score: f64,
    cosine: f64,
    formula: String,
    smiles: String,
    mz: Vec<f64>,
    intensity: Vec<f64>,
}

#[derive(Serialize)]
pub struct FeatureMatches {
    query: Option<ScanOut>,
    matches: Vec<MatchOut>,
}

fn resolve_model(app: &AppHandle, model: &str) -> String {
    if model.starts_with("http") || PathBuf::from(model).is_absolute() {
        return model.to_string();
    }
    let name = model.trim_start_matches("./").trim_start_matches('/');
    app.path()
        .resource_dir()
        .map(|dir| dir.join("resources").join(name).to_string_lossy().to_string())
        .unwrap_or_else(|_| model.to_string())
}

#[tauri::command]
pub async fn annotate_feature(
    app: AppHandle,
    samples: Shared<'_>,
    url: String,
    mz: f64,
    rt: f64,
    library: String,
    model: String,
    matches: usize,
) -> Result<FeatureMatches, String> {
    let samples = samples.inner().clone();
    let model = resolve_model(&app, &model);
    blocking(move || {
        samples.with_file(&url, |file| {
            let options = AnnotateFeaturesOptions {
                library,
                model,
                matches,
                ..Default::default()
            };
            let feature = Feature::new(mz, rt);
            let found = annotate_features(std::slice::from_mut(file), &[feature], options)
                .map_err(|error| error.to_string())?;
            let Some(result) = found.into_iter().next().and_then(|one| one.files.into_iter().next())
            else {
                return Ok(FeatureMatches { query: None, matches: vec![] });
            };
            let query = match result.scan_index {
                None => None,
                Some(index) => {
                    let window = (mz * 20e-6).max(0.005);
                    let query = ScanQuery {
                        rt: Position::Any,
                        mz: Position::Range(FromTo { from: mz - window, to: mz + window }),
                    };
                    let scans = get_scans(file, query, GetScansOptions { level: 2, ..Default::default() })
                        .map_err(|error| error.to_string())?;
                    scans.into_iter().find(|scan| scan.index == index).map(|scan| ScanOut {
                        rt: scan.rt,
                        precursor_mz: read_precursor(&scan),
                        mz: scan.mz,
                        intensity: scan.intensity,
                    })
                }
            };
            let matches = result
                .matches
                .into_iter()
                .map(|found| MatchOut {
                    formula: found.metadata.get("formula").cloned().unwrap_or_default(),
                    smiles: found.metadata.get("smiles").cloned().unwrap_or_default(),
                    label: found.label,
                    id: found.id,
                    database: found.database,
                    score: found.score,
                    cosine: found.cosine,
                    mz: found.mz,
                    intensity: found.intensity,
                })
                .collect();
            Ok(FeatureMatches { query, matches })
        })
    })
    .await
}
