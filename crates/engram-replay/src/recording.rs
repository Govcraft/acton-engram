use std::error::Error;
use std::fmt;

/// Everything recorded for one data set.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Recording {
    /// The length of every embedding.
    length: usize,
    vectors: Vec<f32>,
    /// The word numbers of each text.
    words: Vec<Vec<u32>>,
    /// The conversations, each with a memory of its own.
    pub cases: Vec<Case>,
}

/// One conversation.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Case {
    /// Whose result it counts towards.
    pub group: u32,
    /// What happens, in order.
    pub steps: Vec<Step>,
}

/// One moment in a conversation.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    /// The tokens of the conversation so far.
    pub activity: f64,
    /// Real time, in days.
    pub day: f64,
    /// The text to wake on, or nothing if this step only stores.
    pub cue: Option<usize>,
    /// Whether what woke is settled. If not, the step changes nothing.
    pub settles: bool,
    /// The gist of the engram that this step can form.
    pub gist: Option<Piece>,
    /// Details that this step needs. Each was stored under the same place.
    pub needed: Vec<(usize, Piece)>,
    /// Details that this step stores, each with its place.
    pub fresh: Vec<(usize, Piece)>,
}

/// A stored text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    /// What it costs to show.
    pub tokens: u32,
    /// Which text it is.
    pub text: usize,
    /// How slowly it fades, compared with others.
    pub viscosity: f64,
}

/// The error for a recording that doesn't have the expected form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BadRecording {
    /// The line of the events that can't be used, counted from 1.
    pub line: usize,
}

impl fmt::Display for BadRecording {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "line {} of the events doesn't have the expected form, or names a text that isn't \
             there; write the files again with the script that made them",
            self.line
        )
    }
}

impl Error for BadRecording {}

impl Recording {
    /// Reads the events, the embeddings and the word numbers of a data set.
    ///
    /// # Errors
    ///
    /// Returns [`BadRecording`] with the first line that can't be used.
    pub fn read(events: &str, vectors: Vec<f32>, words: &str) -> Result<Self, BadRecording> {
        let words = words
            .lines()
            .map(|line| {
                line.split(' ')
                    .filter_map(|word| word.parse().ok())
                    .collect()
            })
            .collect();
        let mut recording = Self {
            length: 0,
            vectors,
            words,
            cases: Vec::new(),
        };
        for (number, line) in (1..).zip(events.lines()) {
            recording.add(line).ok_or(BadRecording { line: number })?;
        }
        Ok(recording)
    }

    fn add(&mut self, line: &str) -> Option<()> {
        let fields: Vec<&str> = line.split(' ').collect();
        match fields.as_slice() {
            ["D", length] => self.length = length.parse().ok().filter(|length| *length > 0)?,
            ["U", group] => self.cases.push(Case {
                group: group.parse().ok()?,
                steps: Vec::new(),
            }),
            ["M", activity, day, cue] => {
                let cue = Some(self.text(cue)?);
                self.step(activity.parse().ok()?, day.parse().ok()?, cue, true)?;
            }
            ["S", activity, day] => {
                self.step(activity.parse().ok()?, day.parse().ok()?, None, false)?;
            }
            // A question comes at the moment of the step before it.
            ["Q", cue] => {
                let cue = Some(self.text(cue)?);
                let (activity, day) = self
                    .last()
                    .map_or((0.0, 0.0), |step| (step.activity, step.day));
                self.step(activity, day, cue, false)?;
            }
            ["G", tokens, text] => {
                let gist = self.piece(tokens, text)?;
                self.last()?.gist = Some(gist);
            }
            ["N", place, tokens, text] => {
                let needed = (place.parse().ok()?, self.piece(tokens, text)?);
                self.last()?.needed.push(needed);
            }
            ["F", place, tokens, text] => {
                let fresh = (place.parse().ok()?, self.piece(tokens, text)?);
                self.last()?.fresh.push(fresh);
            }
            ["F", place, tokens, text, viscosity] => {
                let mut piece = self.piece(tokens, text)?;
                piece.viscosity = viscosity.parse().ok()?;
                self.last()?.fresh.push((place.parse().ok()?, piece));
            }
            _ => return None,
        }
        Some(())
    }

    fn step(&mut self, activity: f64, day: f64, cue: Option<usize>, settles: bool) -> Option<()> {
        let step = Step {
            activity,
            day,
            cue,
            settles,
            gist: None,
            needed: Vec::new(),
            fresh: Vec::new(),
        };
        self.cases.last_mut()?.steps.push(step);
        Some(())
    }

    fn last(&mut self) -> Option<&mut Step> {
        self.cases.last_mut()?.steps.last_mut()
    }

    fn text(&self, text: &str) -> Option<usize> {
        let text = text.parse().ok()?;
        let known =
            self.length > 0 && text < self.words.len() && text < self.vectors.len() / self.length;
        known.then_some(text)
    }

    fn piece(&self, tokens: &str, text: &str) -> Option<Piece> {
        Some(Piece {
            tokens: tokens.parse().ok()?,
            text: self.text(text)?,
            viscosity: 1.0,
        })
    }

    /// The length of every embedding.
    #[must_use]
    pub const fn length(&self) -> usize {
        self.length
    }

    /// The embedding of a text. It has length 1.
    #[must_use]
    pub fn vector(&self, text: usize) -> &[f32] {
        let start = text * self.length;
        self.vectors
            .get(start..start + self.length)
            .unwrap_or_default()
    }

    /// The word numbers of a text.
    #[must_use]
    pub fn words(&self, text: usize) -> &[u32] {
        self.words.get(text).map_or(&[], Vec::as_slice)
    }

    /// How alike two texts are, from -1 to 1.
    #[must_use]
    pub fn similarity(&self, a: usize, b: usize) -> f64 {
        let both = self.vector(a).iter().zip(self.vector(b));
        f64::from(both.map(|(a, b)| a * b).sum::<f32>())
    }
}
