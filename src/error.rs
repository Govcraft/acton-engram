use std::fmt;

use crate::analysis_error::AnalysisError;
use crate::corpus_error::CorpusError;
use crate::degradation_error::DegradationError;
use crate::evaluation_error::EvaluationError;
use crate::run_record_error::RunRecordError;
use crate::salience_error::SalienceError;
use crate::scoring_error::ScoringError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineError {
    Analysis(AnalysisError),
    Corpus(CorpusError),
    Scoring(ScoringError),
    Degradation(DegradationError),
    Salience(SalienceError),
    Evaluation(EvaluationError),
    RunRecord(RunRecordError),
    Cli { message: String },
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Analysis(e) => write!(f, "analysis: {e}"),
            Self::Corpus(e) => write!(f, "corpus: {e}"),
            Self::Scoring(e) => write!(f, "scoring: {e}"),
            Self::Degradation(e) => write!(f, "degradation: {e}"),
            Self::Salience(e) => write!(f, "salience: {e}"),
            Self::Evaluation(e) => write!(f, "evaluation: {e}"),
            Self::RunRecord(e) => write!(f, "run record: {e}"),
            Self::Cli { message } => write!(f, "cli: {message}"),
        }
    }
}

impl std::error::Error for EngineError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Analysis(e) => Some(e),
            Self::Corpus(e) => Some(e),
            Self::Scoring(e) => Some(e),
            Self::Degradation(e) => Some(e),
            Self::Salience(e) => Some(e),
            Self::Evaluation(e) => Some(e),
            Self::RunRecord(e) => Some(e),
            Self::Cli { .. } => None,
        }
    }
}

impl From<CorpusError> for EngineError {
    fn from(e: CorpusError) -> Self {
        Self::Corpus(e)
    }
}

impl From<ScoringError> for EngineError {
    fn from(e: ScoringError) -> Self {
        Self::Scoring(e)
    }
}

impl From<DegradationError> for EngineError {
    fn from(e: DegradationError) -> Self {
        Self::Degradation(e)
    }
}

impl From<SalienceError> for EngineError {
    fn from(e: SalienceError) -> Self {
        Self::Salience(e)
    }
}

impl From<EvaluationError> for EngineError {
    fn from(e: EvaluationError) -> Self {
        Self::Evaluation(e)
    }
}

impl From<AnalysisError> for EngineError {
    fn from(e: AnalysisError) -> Self {
        Self::Analysis(e)
    }
}

impl From<RunRecordError> for EngineError {
    fn from(e: RunRecordError) -> Self {
        Self::RunRecord(e)
    }
}
