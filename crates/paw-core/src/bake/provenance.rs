//! What a kept result was made by and from (ADR 0025): its recipe, and the
//! hashes of its sources.
//!
//! A kept result holds no state of freshness. Freshness is computed: a
//! result is fresh for a job when the job has the input key of the result.
//! Otherwise it is stale, because the sources changed (the same recipe on
//! other bytes) or because the recipe changed.

use serde::{Deserialize, Serialize};

use super::key::{BakeJob, Digest, Input, Operation, Output};
use crate::media::SourceHash;

/// How a result is made: the operation and its parameters, its version,
/// who makes it, and what it makes. The inputs are not in the recipe.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Recipe {
    #[serde(flatten)]
    pub operation: Operation,
    pub version: u32,
    /// Who makes the result ("paw.stretch/1"): a new baker is a new recipe.
    pub tool: String,
    pub output: Output,
}

/// The recipe of a kept result, the hashes of the sources it was made
/// from, and the input key of the whole job.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Provenance {
    pub recipe: Recipe,
    /// The sources, by the hash of their bytes, in the order of the inputs.
    pub sources: Vec<SourceHash>,
    /// The results of other bakes that it was made from, by their keys.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chained: Vec<Digest>,
    pub input_key: Digest,
}

/// Whether a kept result is the result of a job.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Freshness {
    /// The job has the input key of the result.
    Fresh,
    /// The same recipe, made from other sources: a source changed.
    StaleSources,
    /// Another recipe: a parameter, the version or the baker changed.
    StaleRecipe,
}

impl Provenance {
    /// The provenance of the result of `job`, made by `tool`.
    pub(crate) fn of(job: &BakeJob, tool: &str) -> Self {
        let mut sources = Vec::new();
        let mut chained = Vec::new();
        for input in &job.inputs {
            match input {
                Input::File { source } => sources.push(*source),
                Input::Range { hash, .. } => sources.push(*hash),
                Input::Bake { key } => chained.push(*key),
            }
        }
        Self {
            recipe: Recipe {
                operation: job.operation.clone(),
                version: job.version,
                tool: tool.to_owned(),
                output: job.output.clone(),
            },
            sources,
            chained,
            input_key: job.input_key(),
        }
    }

    /// Whether the result that this provenance names is the result of
    /// `job` made by `tool` now.
    pub(crate) fn freshness(&self, job: &BakeJob, tool: &str) -> Freshness {
        let now = Self::of(job, tool);
        if now.input_key == self.input_key && now.recipe.tool == self.recipe.tool {
            Freshness::Fresh
        } else if now.recipe == self.recipe {
            Freshness::StaleSources
        } else {
            Freshness::StaleRecipe
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bake::key::{PeaksParams, Stream};

    fn peaks(source: SourceHash, block: usize) -> BakeJob {
        BakeJob {
            operation: Operation::Peaks(PeaksParams { block }),
            version: 1,
            inputs: vec![Input::File { source }],
            output: Output { stream: Stream::Data, rate: None, format: Some("peaks".into()) },
        }
    }

    #[test]
    fn a_result_is_fresh_for_its_own_job_and_stale_when_a_source_or_the_recipe_changed() {
        let (a, b) = (SourceHash::from_bytes([1; 32]), SourceHash::from_bytes([2; 32]));
        let made = Provenance::of(&peaks(a, 256), "paw.peaks/1");
        assert_eq!(made.sources, [a]);
        let cases = [
            (peaks(a, 256), "paw.peaks/1", Freshness::Fresh),
            (peaks(b, 256), "paw.peaks/1", Freshness::StaleSources),
            (peaks(a, 512), "paw.peaks/1", Freshness::StaleRecipe),
            (peaks(a, 256), "paw.peaks/2", Freshness::StaleRecipe),
        ];
        for (job, tool, want) in cases {
            assert_eq!(made.freshness(&job, tool), want, "{job:?} by {tool}");
        }
    }

    #[test]
    fn a_provenance_reads_back_from_the_json_of_its_entry() {
        let made = Provenance::of(&peaks(SourceHash::from_bytes([3; 32]), 256), "paw.peaks/1");
        let text = serde_json::to_string(&made).expect("plain data");
        let read: Provenance = serde_json::from_str(&text).expect("it reads back");
        assert_eq!(read, made);
    }
}
