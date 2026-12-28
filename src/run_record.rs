//! What produced each output, written beside it without being asked.
//!
//! Every subcommand appends to a run log next to its output: `<output>.runs.jsonl`
//! for a file, `<dir>/runs.jsonl` for a directory. A `started` entry is written
//! before any work: the code commit, the binary's sha256, the command, the
//! hardware, every model with its revision and file hashes, the inputs with
//! their hashes, and the settings. A `finished` entry follows with the outcome
//! and the hashes of the outputs. The log is only ever appended to, so a run
//! that is resumed keeps an entry for every session, and a run that is stopped
//! still says what it was running.

use std::fmt;
use std::fs;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::str::FromStr;

use mti::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::run_record_error::RunRecordError;

const RUN_ID_PREFIX: &str = "run";

/// Identifies one invocation, shared by its `started` and `finished` entries.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RunId(MagicTypeId);

impl RunId {
    /// A new, time-ordered run identifier.
    #[must_use]
    pub fn new() -> Self {
        Self(RUN_ID_PREFIX.create_type_id::<V7>())
    }

    /// Parses a run identifier, checking its `run` prefix.
    ///
    /// # Errors
    ///
    /// Returns [`RunRecordError::InvalidRunId`] for a malformed identifier or
    /// one with another prefix.
    pub fn parse(s: &str) -> Result<Self, RunRecordError> {
        let id = MagicTypeId::from_str(s).map_err(|e| RunRecordError::InvalidRunId {
            value: s.to_owned(),
            reason: e.to_string(),
        })?;
        if id.prefix().as_str() != RUN_ID_PREFIX {
            return Err(RunRecordError::InvalidRunId {
                value: s.to_owned(),
                reason: format!("expected prefix {RUN_ID_PREFIX:?}"),
            });
        }
        Ok(Self(id))
    }
}

impl Default for RunId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for RunId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl FromStr for RunId {
    type Err = RunRecordError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

/// A sha256 digest written as 64 lowercase hex characters.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Sha256Digest(String);

impl Sha256Digest {
    /// The digest of `data`.
    #[must_use]
    pub fn of(data: &[u8]) -> Self {
        Self::from_hasher(Sha256::new_with_prefix(data))
    }

    fn from_hasher(hasher: Sha256) -> Self {
        let digest = hasher.finalize();
        let mut hex = String::with_capacity(64);
        for byte in digest.iter() {
            hex.push(hex_digit(byte >> 4));
            hex.push(hex_digit(byte & 0x0f));
        }
        Self(hex)
    }

    /// The digest as hex.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

const fn hex_digit(nibble: u8) -> char {
    match nibble {
        0..=9 => (b'0' + nibble) as char,
        _ => (b'a' + nibble - 10) as char,
    }
}

impl fmt::Display for Sha256Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for Sha256Digest {
    type Err = RunRecordError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let valid = s.len() == 64
            && s.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        if valid {
            Ok(Self(s.to_owned()))
        } else {
            Err(RunRecordError::InvalidDigest {
                value: s.to_owned(),
            })
        }
    }
}

impl TryFrom<String> for Sha256Digest {
    type Error = RunRecordError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        value.parse()
    }
}

impl From<Sha256Digest> for String {
    fn from(digest: Sha256Digest) -> Self {
        digest.0
    }
}

/// A moment in UTC, written as RFC 3339 to the second, such as `2026-12-28T21:04:11Z`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct UtcTimestamp(String);

impl UtcTimestamp {
    /// The moment `seconds` after 1970-01-01T00:00:00Z.
    #[must_use]
    pub fn from_unix_seconds(seconds: u64) -> Self {
        let days = seconds / 86_400;
        let rest = seconds % 86_400;
        let (year, month, day) = civil_from_days(days);
        Self(format!(
            "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
            rest / 3600,
            rest % 3600 / 60,
            rest % 60
        ))
    }

    /// The current moment from the system clock.
    #[must_use]
    pub fn now() -> Self {
        let seconds = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        Self::from_unix_seconds(seconds)
    }

    /// The timestamp as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for UtcTimestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Year, month and day of a count of days since 1970-01-01 (proleptic Gregorian),
/// after Howard Hinnant's `civil_from_days`.
const fn civil_from_days(days: u64) -> (u64, u64, u64) {
    let z = days + 719_468;
    let era = z / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + if month <= 2 { 1 } else { 0 };
    (year, month, day)
}

/// A file named as the record should show it, with its size and sha256.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileRecord {
    /// The path as given on the command line, or a name within a model repository.
    pub path: String,
    /// Size in bytes.
    pub bytes: u64,
    /// The sha256 of the contents.
    pub sha256: Sha256Digest,
}

impl FileRecord {
    /// Hashes the file at `path` and names it by that path.
    ///
    /// # Errors
    ///
    /// Returns [`RunRecordError::Io`] if the file cannot be read.
    pub fn hash(path: &Path) -> Result<Self, RunRecordError> {
        Self::hash_as(path, &path.display().to_string())
    }

    /// Hashes the file at `path` and names it `name` in the record.
    ///
    /// # Errors
    ///
    /// Returns [`RunRecordError::Io`] if the file cannot be read.
    pub fn hash_as(path: &Path, name: &str) -> Result<Self, RunRecordError> {
        let mut file = fs::File::open(path).map_err(|e| RunRecordError::io(path, &e))?;
        let mut hasher = Sha256::new();
        let mut buffer = vec![0_u8; 1 << 20];
        let mut bytes: u64 = 0;
        loop {
            let read = file
                .read(&mut buffer)
                .map_err(|e| RunRecordError::io(path, &e))?;
            if read == 0 {
                break;
            }
            hasher.update(&buffer[..read]);
            bytes += read as u64;
        }
        Ok(Self {
            path: name.to_owned(),
            bytes,
            sha256: Sha256Digest::from_hasher(hasher),
        })
    }
}

/// The build of this program.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildInfo {
    /// The crate version.
    pub package_version: String,
    /// The git commit it was built from, if the build saw a git checkout.
    pub git_commit: Option<String>,
    /// Whether tracked files had changes not yet committed, if known.
    pub git_dirty: Option<bool>,
    /// The sha256 of the running binary, if it could be read.
    pub binary_sha256: Option<Sha256Digest>,
}

impl BuildInfo {
    /// Builds the record from the values stamped in at compile time.
    #[must_use]
    pub fn from_stamp(
        package_version: &str,
        commit: &str,
        dirty: &str,
        binary_sha256: Option<Sha256Digest>,
    ) -> Self {
        Self {
            package_version: package_version.to_owned(),
            git_commit: (!commit.is_empty()).then(|| commit.to_owned()),
            git_dirty: match dirty {
                "true" => Some(true),
                "false" => Some(false),
                _ => None,
            },
            binary_sha256,
        }
    }

    /// Describes the running binary.
    #[must_use]
    pub fn current() -> Self {
        let binary = std::env::current_exe()
            .ok()
            .and_then(|path| FileRecord::hash(&path).ok())
            .map(|file| file.sha256);
        Self::from_stamp(
            env!("CARGO_PKG_VERSION"),
            env!("ENGRAM_GIT_COMMIT"),
            env!("ENGRAM_GIT_DIRTY"),
            binary,
        )
    }
}

/// The computer, without its name.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Hardware {
    /// The operating system and architecture, such as `linux x86_64`.
    pub os: String,
    /// The CPU model.
    pub cpu: Option<String>,
    /// Logical CPUs.
    pub logical_cpus: Option<usize>,
    /// Total memory in bytes.
    pub memory_bytes: Option<u64>,
    /// One line per GPU: name, driver version and memory, from `nvidia-smi`.
    pub gpus: Vec<String>,
}

impl Hardware {
    /// Reads the hardware from `/proc` and `nvidia-smi`. Anything that cannot be
    /// read is left empty rather than guessed.
    #[must_use]
    pub fn detect() -> Self {
        let cpuinfo = fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
        let meminfo = fs::read_to_string("/proc/meminfo").unwrap_or_default();
        let gpus = std::process::Command::new("nvidia-smi")
            .args([
                "--query-gpu=name,driver_version,memory.total",
                "--format=csv,noheader",
            ])
            .output()
            .ok()
            .filter(|output| output.status.success())
            .map(|output| parse_gpus(&String::from_utf8_lossy(&output.stdout)))
            .unwrap_or_default();
        Self {
            os: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
            cpu: parse_cpu_model(&cpuinfo),
            logical_cpus: parse_logical_cpus(&cpuinfo),
            memory_bytes: parse_mem_total(&meminfo),
            gpus,
        }
    }
}

/// The CPU model from `/proc/cpuinfo`.
#[must_use]
pub fn parse_cpu_model(cpuinfo: &str) -> Option<String> {
    cpuinfo
        .lines()
        .find(|line| line.starts_with("model name"))
        .and_then(|line| line.split_once(':'))
        .map(|(_, value)| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

/// The number of logical CPUs listed in `/proc/cpuinfo`.
#[must_use]
pub fn parse_logical_cpus(cpuinfo: &str) -> Option<usize> {
    let count = cpuinfo
        .lines()
        .filter(|line| {
            line.split_once(':')
                .is_some_and(|(key, _)| key.trim() == "processor")
        })
        .count();
    (count > 0).then_some(count)
}

/// Total memory in bytes from `/proc/meminfo`.
#[must_use]
pub fn parse_mem_total(meminfo: &str) -> Option<u64> {
    let line = meminfo.lines().find(|line| line.starts_with("MemTotal:"))?;
    let mut parts = line.trim_start_matches("MemTotal:").split_whitespace();
    let value: u64 = parts.next()?.parse().ok()?;
    match parts.next() {
        Some("kB") => value.checked_mul(1024),
        None => Some(value),
        Some(_) => None,
    }
}

/// One entry per non-empty line of `nvidia-smi` CSV output.
#[must_use]
pub fn parse_gpus(csv: &str) -> Vec<String> {
    csv.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}

/// A model a run used, as exactly as its source can describe it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "backend", rename_all = "kebab-case")]
pub enum ModelRecord {
    /// A model or tokenizer read from the Hugging Face hub cache.
    HuggingFace {
        /// The repository, such as `meta-llama/Llama-3.1-8B-Instruct`.
        model_id: String,
        /// The repository commit the cached files came from.
        revision: Option<String>,
        /// The `--quantization` asked for, when weights were loaded.
        requested_quantization: Option<String>,
        /// The precision the weights were actually loaded at.
        loaded_dtype: Option<String>,
        /// The device the weights were loaded on.
        device: Option<String>,
        /// Every file read, by its name in the repository.
        files: Vec<FileRecord>,
    },
    /// A model served by Ollama.
    Ollama {
        /// The server address.
        base_url: String,
        /// The model name as asked for.
        name: String,
        /// The digest of the model's manifest, from `/api/tags`.
        digest: Option<String>,
        /// The Ollama version, from `/api/version`.
        server_version: Option<String>,
        /// Format, family, size and quantization, from `/api/show`.
        details: Value,
        /// The model's default parameters.
        parameters: Value,
        /// The chat template the server applies.
        template: Value,
        /// When the model was last pulled or changed.
        modified_at: Value,
        /// The `general.*` metadata of the model file.
        general: Value,
    },
    /// A model served by llama.cpp's `llama-server`, from its `/props`.
    LlamaServer {
        /// The server address.
        base_url: String,
        /// The model file the server loaded.
        model_path: Value,
        /// The alias the server reports.
        model_alias: Value,
        /// The file type, such as a quantization.
        quantization: Value,
        /// The server build.
        build: Value,
        /// Default generation settings, including context size.
        generation_settings: Value,
        /// How many requests the server runs at once.
        total_slots: Value,
        /// The chat template the server applies.
        chat_template: Value,
        /// Any LoRA adapters loaded.
        lora_adapters: Value,
    },
}

/// The repository commit of a file in a Hugging Face hub cache, taken from the
/// directory after `snapshots/` in its path.
#[must_use]
pub fn snapshot_revision(path: &Path) -> Option<String> {
    let mut components = path.components();
    components
        .by_ref()
        .find(|c| matches!(c, Component::Normal(name) if *name == "snapshots"))?;
    match components.next() {
        Some(Component::Normal(revision)) => revision.to_str().map(str::to_owned),
        _ => None,
    }
}

/// How a run ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "kebab-case")]
pub enum Outcome {
    /// Every item was processed and the output was written.
    Completed,
    /// The run stopped with an error.
    Failed {
        /// The error.
        message: String,
    },
}

/// The `started` entry: everything that could change the output.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunStart {
    /// Shared with the matching `finished` entry.
    pub run_id: RunId,
    /// The subcommand, such as `evaluate`.
    pub step: String,
    /// When the run started.
    pub started_at: UtcTimestamp,
    /// The command line, with the program named by its file name only.
    pub command: Vec<String>,
    /// The build of this program.
    pub build: BuildInfo,
    /// The computer.
    pub hardware: Hardware,
    /// Every model used.
    pub models: Vec<ModelRecord>,
    /// Every input file, with its hash.
    pub inputs: Vec<FileRecord>,
    /// Settings that can change the output.
    pub settings: Value,
}

/// The `finished` entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunFinish {
    /// Shared with the matching `started` entry.
    pub run_id: RunId,
    /// When the run ended.
    pub finished_at: UtcTimestamp,
    /// How it ended.
    pub outcome: Outcome,
    /// The output files that exist at the end, with their hashes.
    pub outputs: Vec<FileRecord>,
}

/// One line of a run log.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "kebab-case")]
pub enum RunEntry {
    /// Written before any work.
    Started(Box<RunStart>),
    /// Written when the run ends.
    Finished(RunFinish),
}

impl RunEntry {
    /// The entry as one line of JSON, without the newline.
    ///
    /// # Errors
    ///
    /// Returns [`RunRecordError::Serialize`] if a value cannot be written as JSON.
    pub fn to_line(&self) -> Result<String, RunRecordError> {
        serde_json::to_string(self).map_err(|e| RunRecordError::Serialize {
            message: e.to_string(),
        })
    }
}

/// The run log beside an output file: `results/x.json` logs to `results/x.runs.jsonl`.
#[must_use]
pub fn run_log_path(output: &Path) -> PathBuf {
    output.with_extension("runs.jsonl")
}

/// The run log inside an output directory.
#[must_use]
pub fn run_log_path_in_dir(dir: &Path) -> PathBuf {
    dir.join("runs.jsonl")
}

/// The command line with the program named by its file name, so the record
/// does not show where the binary was installed.
#[must_use]
pub fn command_line(args: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut args = args.into_iter();
    let program = args.next().map(|program| {
        Path::new(&program)
            .file_name()
            .map_or(program.clone(), |name| name.to_string_lossy().into_owned())
    });
    program.into_iter().chain(args).collect()
}

/// What a run is about to do, gathered before any work starts.
#[derive(Debug, Clone, PartialEq)]
pub struct RunPlan {
    /// The subcommand.
    pub step: &'static str,
    /// Every model used.
    pub models: Vec<ModelRecord>,
    /// Input files, hashed at the start.
    pub inputs: Vec<PathBuf>,
    /// Output files, hashed at the end if they exist.
    pub outputs: Vec<PathBuf>,
    /// Settings that can change the output.
    pub settings: Value,
}

/// An open run: its `started` entry is written, its `finished` entry is not.
#[derive(Debug)]
pub struct RunLog {
    path: PathBuf,
    run_id: RunId,
    outputs: Vec<PathBuf>,
}

impl RunLog {
    /// Hashes the inputs, describes the build and hardware, and appends the
    /// `started` entry to the log at `path`.
    ///
    /// # Errors
    ///
    /// Returns an error if an input cannot be hashed or the log cannot be written.
    pub fn start(path: PathBuf, plan: RunPlan) -> Result<Self, RunRecordError> {
        let inputs = plan
            .inputs
            .iter()
            .map(|input| FileRecord::hash(input))
            .collect::<Result<Vec<_>, _>>()?;
        let start = RunStart {
            run_id: RunId::new(),
            step: plan.step.to_owned(),
            started_at: UtcTimestamp::now(),
            command: command_line(std::env::args()),
            build: BuildInfo::current(),
            hardware: Hardware::detect(),
            models: plan.models,
            inputs,
            settings: plan.settings,
        };
        let run_id = start.run_id.clone();
        append_entry(&path, &RunEntry::Started(Box::new(start)))?;
        eprintln!("Recording this run in {}", path.display());
        Ok(Self {
            path,
            run_id,
            outputs: plan.outputs,
        })
    }

    /// Hashes the outputs that exist and appends the `finished` entry.
    ///
    /// # Errors
    ///
    /// Returns an error if an output cannot be hashed or the log cannot be written.
    pub fn finish(self, outcome: Outcome) -> Result<(), RunRecordError> {
        let outputs = self
            .outputs
            .iter()
            .filter(|output| output.is_file())
            .map(|output| FileRecord::hash(output))
            .collect::<Result<Vec<_>, _>>()?;
        let entry = RunEntry::Finished(RunFinish {
            run_id: self.run_id,
            finished_at: UtcTimestamp::now(),
            outcome,
            outputs,
        });
        append_entry(&self.path, &entry)
    }
}

/// Appends one entry as a line, creating the log and its folder if needed.
fn append_entry(path: &Path, entry: &RunEntry) -> Result<(), RunRecordError> {
    let line = entry.to_line()?;
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(|e| RunRecordError::io(parent, &e))?;
    }
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| RunRecordError::io(path, &e))?;
    writeln!(file, "{line}").map_err(|e| RunRecordError::io(path, &e))?;
    file.flush().map_err(|e| RunRecordError::io(path, &e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digest_of_empty_input_is_the_known_value() {
        assert_eq!(
            Sha256Digest::of(b"").as_str(),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            Sha256Digest::of(b"abc").as_str(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn digest_parsing_accepts_only_lowercase_hex_of_the_right_length() {
        let good = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        assert!(good.parse::<Sha256Digest>().is_ok());
        assert!(good.to_uppercase().parse::<Sha256Digest>().is_err());
        assert!(good[..63].parse::<Sha256Digest>().is_err());
        assert!(format!("{}g", &good[..63]).parse::<Sha256Digest>().is_err());
    }

    #[test]
    fn digest_serializes_as_a_plain_string_and_rejects_bad_input() {
        let digest = Sha256Digest::of(b"abc");
        let json = serde_json::to_string(&digest).unwrap_or_default();
        assert_eq!(json, format!("\"{digest}\""));
        assert!(serde_json::from_str::<Sha256Digest>("\"nothex\"").is_err());
    }

    #[test]
    fn file_hash_matches_the_digest_of_its_contents() {
        let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
        let path = dir.path().join("input.json");
        fs::write(&path, b"abc").unwrap_or_else(|e| panic!("{e}"));
        let record = FileRecord::hash_as(&path, "input.json").unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(record.path, "input.json");
        assert_eq!(record.bytes, 3);
        assert_eq!(record.sha256, Sha256Digest::of(b"abc"));
    }

    #[test]
    fn hashing_a_missing_file_names_it() {
        let error = FileRecord::hash(Path::new("no/such/file.json"));
        assert!(
            matches!(error, Err(RunRecordError::Io { ref path, .. }) if path == Path::new("no/such/file.json"))
        );
    }

    #[test]
    fn timestamps_match_known_dates() {
        assert_eq!(
            UtcTimestamp::from_unix_seconds(0).as_str(),
            "1970-01-01T00:00:00Z"
        );
        // 2000-02-29 is a leap day in a century year divisible by 400.
        assert_eq!(
            UtcTimestamp::from_unix_seconds(951_782_400).as_str(),
            "2000-02-29T00:00:00Z"
        );
        assert_eq!(
            UtcTimestamp::from_unix_seconds(1_798_491_851).as_str(),
            "2026-12-28T21:04:11Z"
        );
        assert_eq!(
            UtcTimestamp::from_unix_seconds(4_107_542_399).as_str(),
            "2100-02-28T23:59:59Z"
        );
    }

    #[test]
    fn run_ids_parse_back_and_reject_other_prefixes() {
        let id = RunId::new();
        assert!(id.to_string().starts_with("run_"));
        assert_eq!(RunId::parse(&id.to_string()).ok(), Some(id));
        assert!(RunId::parse("user_01h455vb4pex5vsknk084sn02q").is_err());
        assert!(RunId::parse("not an id").is_err());
    }

    #[test]
    fn build_stamp_marks_missing_values_unknown() {
        let unknown = BuildInfo::from_stamp("0.2.0", "", "", None);
        assert_eq!(unknown.git_commit, None);
        assert_eq!(unknown.git_dirty, None);
        let known = BuildInfo::from_stamp("0.2.0", "abc123", "true", None);
        assert_eq!(known.git_commit.as_deref(), Some("abc123"));
        assert_eq!(known.git_dirty, Some(true));
        assert_eq!(
            BuildInfo::from_stamp("0.2.0", "a", "false", None).git_dirty,
            Some(false)
        );
    }

    const CPUINFO: &str = "processor\t: 0\nvendor_id\t: AuthenticAMD\nmodel name\t: AMD Ryzen 9 7950X 16-Core Processor\n\nprocessor\t: 1\nmodel name\t: AMD Ryzen 9 7950X 16-Core Processor\n";

    #[test]
    fn cpu_details_come_from_cpuinfo() {
        assert_eq!(
            parse_cpu_model(CPUINFO).as_deref(),
            Some("AMD Ryzen 9 7950X 16-Core Processor")
        );
        assert_eq!(parse_logical_cpus(CPUINFO), Some(2));
        assert_eq!(parse_cpu_model(""), None);
        assert_eq!(parse_logical_cpus(""), None);
    }

    #[test]
    fn memory_total_is_converted_from_kilobytes() {
        let meminfo = "MemTotal:       65536 kB\nMemFree:        1024 kB\n";
        assert_eq!(parse_mem_total(meminfo), Some(65536 * 1024));
        assert_eq!(parse_mem_total("MemFree: 1 kB\n"), None);
        assert_eq!(parse_mem_total("MemTotal: 12 MB\n"), None);
    }

    #[test]
    fn each_gpu_line_is_kept() {
        let csv = "NVIDIA RTX PRO 5000, 580.1, 49152 MiB\n\n";
        assert_eq!(
            parse_gpus(csv),
            vec!["NVIDIA RTX PRO 5000, 580.1, 49152 MiB"]
        );
        assert!(parse_gpus("").is_empty());
    }

    #[test]
    fn revision_is_the_folder_after_snapshots() {
        let path = Path::new(
            "/cache/hub/models--meta-llama--Llama-3.1-8B-Instruct/snapshots/0e9e39f2/config.json",
        );
        assert_eq!(snapshot_revision(path).as_deref(), Some("0e9e39f2"));
        assert_eq!(snapshot_revision(Path::new("/cache/hub/config.json")), None);
        assert_eq!(snapshot_revision(Path::new("/cache/snapshots")), None);
    }

    #[test]
    fn log_paths_sit_beside_or_inside_the_output() {
        assert_eq!(
            run_log_path(Path::new("results/evaluations/evaluations.json")),
            PathBuf::from("results/evaluations/evaluations.runs.jsonl")
        );
        assert_eq!(
            run_log_path_in_dir(Path::new("results/analysis")),
            PathBuf::from("results/analysis/runs.jsonl")
        );
    }

    #[test]
    fn command_line_names_the_program_by_file_name_only() {
        let args = ["/opt/build/engram-experiment-1", "evaluate", "--model", "x"].map(String::from);
        assert_eq!(
            command_line(args),
            vec!["engram-experiment-1", "evaluate", "--model", "x"]
        );
        assert!(command_line(Vec::new()).is_empty());
    }

    fn sample_start() -> RunStart {
        RunStart {
            run_id: RunId::new(),
            step: "evaluate".to_owned(),
            started_at: UtcTimestamp::from_unix_seconds(0),
            command: vec!["engram-experiment-1".to_owned()],
            build: BuildInfo::from_stamp("0.2.0", "abc", "false", None),
            hardware: Hardware::default(),
            models: vec![ModelRecord::Ollama {
                base_url: "http://localhost:11434".to_owned(),
                name: "glm-4.7-flash".to_owned(),
                digest: None,
                server_version: Some("0.5.1".to_owned()),
                details: Value::Null,
                parameters: Value::Null,
                template: Value::Null,
                modified_at: Value::Null,
                general: Value::Null,
            }],
            inputs: Vec::new(),
            settings: serde_json::json!({"temperature": 0.0}),
        }
    }

    #[test]
    fn entries_are_single_tagged_lines_that_round_trip() {
        let entry = RunEntry::Started(Box::new(sample_start()));
        let line = entry.to_line().unwrap_or_default();
        assert!(!line.contains('\n'));
        let value: Value = serde_json::from_str(&line).unwrap_or_default();
        assert_eq!(value["event"], "started");
        assert_eq!(value["models"][0]["backend"], "ollama");
        assert_eq!(serde_json::from_str::<RunEntry>(&line).ok(), Some(entry));
    }

    #[test]
    fn appending_keeps_every_earlier_entry() {
        let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
        let log = dir.path().join("nested/out.runs.jsonl");
        let first = RunEntry::Started(Box::new(sample_start()));
        let second = RunEntry::Finished(RunFinish {
            run_id: RunId::new(),
            finished_at: UtcTimestamp::from_unix_seconds(60),
            outcome: Outcome::Failed {
                message: "stopped".to_owned(),
            },
            outputs: Vec::new(),
        });
        append_entry(&log, &first).unwrap_or_else(|e| panic!("{e}"));
        append_entry(&log, &second).unwrap_or_else(|e| panic!("{e}"));
        let text = fs::read_to_string(&log).unwrap_or_default();
        let entries: Vec<RunEntry> = text
            .lines()
            .map(|line| serde_json::from_str(line).unwrap_or_else(|e| panic!("{e}")))
            .collect();
        assert_eq!(entries, vec![first, second]);
    }

    #[test]
    fn a_run_log_records_start_and_finish_with_output_hashes() {
        let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
        let input = dir.path().join("in.json");
        let output = dir.path().join("out.json");
        fs::write(&input, b"in").unwrap_or_else(|e| panic!("{e}"));
        let log_path = run_log_path(&output);
        let plan = RunPlan {
            step: "degrade",
            models: Vec::new(),
            inputs: vec![input],
            outputs: vec![output.clone(), dir.path().join("never-written.json")],
            settings: Value::Null,
        };
        let log = RunLog::start(log_path.clone(), plan).unwrap_or_else(|e| panic!("{e}"));
        fs::write(&output, b"out").unwrap_or_else(|e| panic!("{e}"));
        log.finish(Outcome::Completed)
            .unwrap_or_else(|e| panic!("{e}"));

        let text = fs::read_to_string(&log_path).unwrap_or_default();
        let entries: Vec<RunEntry> = text
            .lines()
            .map(|line| serde_json::from_str(line).unwrap_or_else(|e| panic!("{e}")))
            .collect();
        let [RunEntry::Started(start), RunEntry::Finished(finish)] = entries.as_slice() else {
            panic!("expected a started and a finished entry, got {entries:?}");
        };
        assert_eq!(start.run_id, finish.run_id);
        assert_eq!(start.inputs[0].sha256, Sha256Digest::of(b"in"));
        assert_eq!(finish.outcome, Outcome::Completed);
        assert_eq!(finish.outputs.len(), 1, "missing outputs are left out");
        assert_eq!(finish.outputs[0].sha256, Sha256Digest::of(b"out"));
    }

    #[test]
    fn starting_fails_when_an_input_is_missing() {
        let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
        let log_path = dir.path().join("out.runs.jsonl");
        let plan = RunPlan {
            step: "degrade",
            models: Vec::new(),
            inputs: vec![dir.path().join("missing.json")],
            outputs: Vec::new(),
            settings: Value::Null,
        };
        assert!(RunLog::start(log_path.clone(), plan).is_err());
        assert!(
            !log_path.exists(),
            "nothing is logged for a run that never started"
        );
    }
}
