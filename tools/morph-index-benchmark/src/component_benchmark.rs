use std::fs::{self, File};
use std::hint::black_box;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{Context, Result, ensure};
use clap::ValueEnum;
use kfind_data::{
    ComponentAnalysis, ComponentResource as ProductComponentResource, DecodedMorphologyResource,
    MecabSourceMorphologyEntry, MorphologyAnalysis, MorphologyExpressionAlignmentKind,
    align_morphology_expression, decode_component_resource, decode_morphology_resource,
    encode_component_resource, encode_morphology_resource, extract_mecab_source_morphology,
    parse_mecab_connection_matrix,
};
use serde::Serialize;

use crate::dataset::Workload;
use crate::storage::{ArtifactBytes, StorageMode, peak_rss_bytes};

const WORKLOAD_SIZE: usize = 10_000;
pub const FULL_ARTIFACT_NAME: &str = "morphology-full.kfm";
pub const COMPACT_ARTIFACT_NAME: &str = "morphology-component-compact.kfc";
pub const WORKLOAD_NAME: &str = "component-queries.json";

#[derive(Clone, Copy, Debug, Serialize, ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum ComponentFormat {
    Full,
    Compact,
}

#[derive(Debug, Serialize)]
pub struct ComponentBuildReport<'a> {
    pub schema_version: u32,
    pub source_sha256: &'a str,
    pub surface_count: u32,
    pub source_analysis_count: u32,
    pub compact_analysis_count: u32,
    pub component_count: u32,
    pub full_artifact_bytes: usize,
    pub compact_artifact_bytes: usize,
    pub compact_to_full_percent: f64,
    pub exact_structural_equivalence: LookupTotals,
    pub prefix_structural_equivalence: LookupTotals,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
pub struct LookupTotals {
    pub queries: usize,
    pub matches: usize,
    pub analyses: usize,
    pub checksum: u64,
}

#[derive(Debug, Serialize)]
pub struct ComponentProbeReport {
    pub schema_version: u32,
    pub format: ComponentFormat,
    pub storage: StorageMode,
    pub artifact_bytes: usize,
    pub surface_count: u32,
    pub analysis_count: u32,
    pub component_count: Option<u32>,
    pub initialization_ms: f64,
    pub exact: LookupMeasurement,
    pub prefix: LookupMeasurement,
    pub peak_rss_bytes: u64,
}

#[derive(Debug, Serialize)]
pub struct LookupMeasurement {
    pub queries: usize,
    pub ns_per_query: f64,
    pub matches: usize,
    pub analyses: usize,
    pub checksum: u64,
}

pub struct ComponentBuildInput<'a> {
    pub source_sha256: &'a str,
    pub source_digest: [u8; 32],
    pub output: &'a Path,
    pub matrix: &'a Path,
    pub char_def: &'a Path,
    pub unk_def: &'a Path,
    pub csv: &'a [PathBuf],
}

pub fn build_component_resources(input: ComponentBuildInput<'_>) -> Result<()> {
    ensure!(!input.csv.is_empty(), "at least one MeCab CSV is required");
    let matrix = parse_mecab_connection_matrix(
        &input.matrix.display().to_string(),
        BufReader::new(File::open(input.matrix)?),
    )?;
    let char_def = fs::read(input.char_def)
        .with_context(|| format!("failed to read {}", input.char_def.display()))?;
    let unk_def = fs::read(input.unk_def)
        .with_context(|| format!("failed to read {}", input.unk_def.display()))?;
    let mut entries = load_entries(input.csv)?;
    let compact = encode_component_resource(input.source_digest, &entries)?;
    // 제품 인코더는 원본을 받는다. 비교용 전체 사전에는 같은 표기에서
    // 사이시옷을 관형사로 잘못 분류한 행만 제외하고 다른 분석을 남긴다.
    entries.retain(|entry| !saisiot_determiner(&entry.surface, &entry.pos));
    let full =
        encode_morphology_resource(input.source_digest, &entries, &matrix, &char_def, &unk_def)?;
    let full_view =
        decode_morphology_resource("full benchmark resource", &full, &input.source_digest)?;
    let compact_view = decode_component_resource(
        "compact benchmark resource",
        compact.clone(),
        &input.source_digest,
    )?;
    ensure!(
        full_view.stats().surface_count == compact_view.stats().surface_count,
        "compact surface index differs from full source resource"
    );
    let workload = build_workload(&entries);
    let full_resource = BenchmarkResource::Full(full_view);
    let compact_resource = BenchmarkResource::Compact(compact_view);
    let full_exact = measure_workload(&full_resource, &workload.exact, true, 1).0;
    let compact_exact = measure_workload(&compact_resource, &workload.exact, true, 1).0;
    ensure!(
        full_exact == compact_exact,
        "component exact structural lookup differs from full source resource"
    );
    let full_prefix = measure_workload(&full_resource, &workload.prefix, false, 1).0;
    let compact_prefix = measure_workload(&compact_resource, &workload.prefix, false, 1).0;
    ensure!(
        full_prefix == compact_prefix,
        "component prefix structural lookup differs from full source resource"
    );

    fs::create_dir_all(input.output)
        .with_context(|| format!("failed to create {}", input.output.display()))?;
    fs::write(input.output.join(FULL_ARTIFACT_NAME), &full)?;
    fs::write(input.output.join(COMPACT_ARTIFACT_NAME), &compact)?;
    fs::write(
        input.output.join(WORKLOAD_NAME),
        serde_json::to_vec_pretty(&workload)?,
    )?;
    let report = ComponentBuildReport {
        schema_version: 2,
        source_sha256: input.source_sha256,
        surface_count: compact_resource.surface_count(),
        source_analysis_count: full_resource.analysis_count(),
        compact_analysis_count: compact_resource.analysis_count(),
        component_count: compact_resource.component_count().unwrap_or(0),
        full_artifact_bytes: full.len(),
        compact_artifact_bytes: compact.len(),
        compact_to_full_percent: compact.len() as f64 / full.len() as f64 * 100.0,
        exact_structural_equivalence: full_exact,
        prefix_structural_equivalence: full_prefix,
    };
    fs::write(
        input.output.join("component-build-report.json"),
        serde_json::to_vec_pretty(&report)?,
    )?;
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}

pub fn probe_component_resource(
    format: ComponentFormat,
    artifact_path: &Path,
    query_path: &Path,
    expected_source_digest: &[u8; 32],
    storage: StorageMode,
    iterations: usize,
) -> Result<ComponentProbeReport> {
    ensure!(iterations > 0, "iterations must be greater than zero");
    let workload: Workload = serde_json::from_slice(
        &fs::read(query_path)
            .with_context(|| format!("failed to read {}", query_path.display()))?,
    )?;
    ensure!(
        !workload.exact.is_empty(),
        "component exact workload is empty"
    );
    ensure!(
        !workload.prefix.is_empty(),
        "component prefix workload is empty"
    );

    let initialization_started = Instant::now();
    let bytes = ArtifactBytes::load(artifact_path, storage)?;
    let resource = match format {
        ComponentFormat::Full => BenchmarkResource::Full(decode_morphology_resource(
            &artifact_path.display().to_string(),
            bytes.as_ref(),
            expected_source_digest,
        )?),
        ComponentFormat::Compact => BenchmarkResource::Compact(decode_component_resource(
            &artifact_path.display().to_string(),
            bytes.as_ref().to_vec(),
            expected_source_digest,
        )?),
    };
    let initialization_ms = initialization_started.elapsed().as_secs_f64() * 1_000.0;
    let (exact, exact_elapsed) = measure_workload(&resource, &workload.exact, true, iterations);
    let (prefix, prefix_elapsed) = measure_workload(&resource, &workload.prefix, false, iterations);
    black_box((exact.checksum, prefix.checksum));
    Ok(ComponentProbeReport {
        schema_version: 2,
        format,
        storage,
        artifact_bytes: bytes.as_ref().len(),
        surface_count: resource.surface_count(),
        analysis_count: resource.analysis_count(),
        component_count: resource.component_count(),
        initialization_ms,
        exact: LookupMeasurement {
            queries: exact.queries,
            ns_per_query: exact_elapsed.as_nanos() as f64 / exact.queries as f64,
            matches: exact.matches,
            analyses: exact.analyses,
            checksum: exact.checksum,
        },
        prefix: LookupMeasurement {
            queries: prefix.queries,
            ns_per_query: prefix_elapsed.as_nanos() as f64 / prefix.queries as f64,
            matches: prefix.matches,
            analyses: prefix.analyses,
            checksum: prefix.checksum,
        },
        peak_rss_bytes: peak_rss_bytes()?,
    })
}

fn load_entries(paths: &[PathBuf]) -> Result<Vec<MecabSourceMorphologyEntry>> {
    let mut entries = Vec::new();
    for path in paths {
        let extraction = extract_mecab_source_morphology(
            &path.display().to_string(),
            BufReader::new(File::open(path)?),
        )?;
        entries.extend_from_slice(extraction.entries());
    }
    entries.sort_unstable();
    entries.dedup();
    Ok(entries)
}

fn build_workload(entries: &[MecabSourceMorphologyEntry]) -> Workload {
    let mut surfaces = entries
        .iter()
        .map(|entry| entry.surface.as_str())
        .collect::<Vec<_>>();
    surfaces.sort_unstable();
    surfaces.dedup();
    let step = surfaces.len().div_ceil(WORKLOAD_SIZE).max(1);
    let mut exact = Vec::new();
    let mut prefix = Vec::new();
    for (index, surface) in surfaces
        .into_iter()
        .step_by(step)
        .take(WORKLOAD_SIZE)
        .enumerate()
    {
        exact.push(if index % 2 == 0 {
            surface.to_owned()
        } else {
            format!("{surface}없는표면")
        });
        prefix.push(format!("{surface}에서"));
    }
    Workload { exact, prefix }
}

enum BenchmarkResource<'a> {
    Full(DecodedMorphologyResource<'a>),
    Compact(ProductComponentResource),
}

impl BenchmarkResource<'_> {
    fn surface_count(&self) -> u32 {
        match self {
            Self::Full(resource) => resource.stats().surface_count,
            Self::Compact(resource) => resource.stats().surface_count,
        }
    }

    fn analysis_count(&self) -> u32 {
        match self {
            Self::Full(resource) => resource.stats().analysis_count,
            Self::Compact(resource) => resource.stats().analysis_count,
        }
    }

    fn component_count(&self) -> Option<u32> {
        match self {
            Self::Full(_) => None,
            Self::Compact(resource) => Some(resource.stats().component_count),
        }
    }

    fn lookup(&self, input: &[u8], exact: bool) -> LookupTotals {
        let mut totals = LookupTotals::default();
        match self {
            Self::Full(resource) => resource.common_prefixes(input, |length, analyses| {
                if !exact || length == input.len() {
                    let surface = std::str::from_utf8(&input[..length])
                        .expect("benchmark workload surfaces are valid UTF-8");
                    totals.record(
                        length,
                        analyses
                            .iter()
                            .map(|analysis| source_signature(surface, analysis))
                            .collect(),
                    );
                }
            }),
            Self::Compact(resource) => resource.common_prefixes(input, |length, analyses| {
                if !exact || length == input.len() {
                    totals.record(length, analyses.iter().map(compact_signature).collect());
                }
            }),
        }
        totals
    }
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct StructuralSignature {
    pos: String,
    components: Vec<(usize, usize, String)>,
}

fn saisiot_determiner(surface: &str, pos: &str) -> bool {
    const SURFACES: &[&str] = include!("../../../data/rules/mecab-saisiot-determiner-surfaces.rs");
    pos == "MM" && SURFACES.contains(&surface)
}

fn source_signature(surface: &str, analysis: &MorphologyAnalysis<'_>) -> StructuralSignature {
    let aligned = align_morphology_expression(surface, analysis.expression);
    // 기초사전 85033·85037의 현재 평서형은 인용 앞에서도 종결 어미다.
    let final_ending = |s: &str| matches!(s, "ᆫ다" | "ㄴ다" | "는다");
    let inflection = analysis.pos.rsplit_once('+').filter(|&(_, tag)| {
        analysis.analysis_type == "Inflect"
            && matches!(tag, "EC" | "ETM")
            && aligned
                .components
                .last()
                .is_some_and(|c| c.pos == tag && final_ending(c.surface))
    });
    let count = aligned.components.len();
    let components = if aligned.kind == MorphologyExpressionAlignmentKind::SpanAligned {
        aligned
            .components
            .into_iter()
            .enumerate()
            .filter_map(|(i, component)| {
                let span = component.span?;
                let tag = if inflection.is_some() && i + 1 == count {
                    "EF"
                } else if analysis.analysis_type == "Compound"
                    && analysis.pos == "NNG"
                    && saisiot_determiner(&surface[span.clone()], component.pos)
                {
                    "NA"
                } else {
                    component.pos
                };
                Some((span.start, span.end, tag.to_owned()))
            })
            .collect()
    } else {
        Vec::new()
    };
    StructuralSignature {
        pos: match inflection {
            Some((prefix, _)) => format!("{prefix}+EF"),
            None if matches!(analysis.pos, "EC" | "ETM") && final_ending(surface) => {
                "EF".to_owned()
            }
            None => analysis.pos.to_owned(),
        },
        components,
    }
}

fn compact_signature(analysis: &ComponentAnalysis<'_>) -> StructuralSignature {
    StructuralSignature {
        pos: analysis.pos.to_owned(),
        components: analysis
            .components
            .iter()
            .map(|component| {
                (
                    component.span.start,
                    component.span.end,
                    component.pos.to_owned(),
                )
            })
            .collect(),
    }
}

impl LookupTotals {
    fn record(&mut self, length: usize, mut analyses: Vec<StructuralSignature>) {
        analyses.sort_unstable();
        analyses.dedup();
        self.matches += 1;
        self.checksum = mix(self.checksum, u64::try_from(length).unwrap_or(u64::MAX));
        for analysis in analyses {
            self.analyses += 1;
            self.checksum = mix_signature(self.checksum, &analysis);
        }
    }
}

fn measure_workload(
    resource: &BenchmarkResource<'_>,
    queries: &[String],
    exact: bool,
    iterations: usize,
) -> (LookupTotals, std::time::Duration) {
    let started = Instant::now();
    let mut totals = LookupTotals::default();
    for _ in 0..iterations {
        for query in queries {
            let result = resource.lookup(query.as_bytes(), exact);
            totals.queries += 1;
            totals.matches += result.matches;
            totals.analyses += result.analyses;
            totals.checksum = mix(totals.checksum, result.checksum);
        }
    }
    (totals, started.elapsed())
}

fn mix_signature(mut checksum: u64, analysis: &StructuralSignature) -> u64 {
    for byte in analysis.pos.as_bytes() {
        checksum = mix(checksum, u64::from(*byte));
    }
    for (start, end, pos) in &analysis.components {
        checksum = mix(checksum, u64::try_from(*start).unwrap_or(u64::MAX));
        checksum = mix(checksum, u64::try_from(*end).unwrap_or(u64::MAX));
        for byte in pos.as_bytes() {
            checksum = mix(checksum, u64::from(*byte));
        }
    }
    checksum
}

fn mix(checksum: u64, value: u64) -> u64 {
    checksum.rotate_left(7) ^ value.wrapping_mul(0x9E37_79B1_85EB_CA87)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_corrects_only_the_attested_tags() {
        assert!(saisiot_determiner("뒷", "MM"));
        assert!(saisiot_determiner("아랫", "MM"));
        assert!(!saisiot_determiner("뒷", "NNG"));
        assert!(!saisiot_determiner("새", "MM"));
        let mut row = MorphologyAnalysis {
            pos: "NNG",
            analysis_type: "Compound",
            expression: "뒷/MM/~명사+거래/NNG/*",
            left_id: 1,
            right_id: 1,
            word_cost: 1,
            start_pos: "*",
            end_pos: "*",
        };
        assert_eq!(
            source_signature("뒷거래", &row).components,
            [(0, 3, "NA".to_owned()), (3, 9, "NNG".to_owned())]
        );
        row.pos = "VV+EC";
        row.analysis_type = "Inflect";
        row.expression = "먹/VV/*+는다/EC/*";
        let present = source_signature("먹는다", &row);
        assert_eq!(present.pos, "VV+EF");
        assert_eq!(present.components[1], (3, 9, "EF".to_owned()));
        row.expression = "먹/VV/*+고/EC/*";
        let connective = source_signature("먹고", &row);
        assert_eq!(connective.pos, "VV+EC");
        assert_eq!(connective.components[1], (3, 6, "EC".to_owned()));
    }
}
