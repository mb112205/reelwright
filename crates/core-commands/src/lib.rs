//! Command bus: every change to a project goes through here (design principle 1).
//!
//! Commands are named, take JSON parameters described by a JSON Schema generated from their Rust
//! parameter types, and run as transactions: on a copy of the document, checked against every
//! rule of the file format, kept only if the check passes. The undo step is the JSON Patch between
//! the document before and after (decision 0003).

mod commands;
mod patch;

use std::collections::BTreeMap;
use std::fmt;
use std::marker::PhantomData;

use reelwright_core_model::project::{Author, HistoryEntry, Project};
use reelwright_core_model::time::Rational;
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde_json::Value;

pub use patch::Outcome;

/// Reads facts about a media file. The bus uses it for `media.import` and `media.relink`, so a
/// headless session, the app and tests can each supply their own.
pub trait MediaProbe: Send + Sync {
    fn probe(&self, path: &str) -> Result<ProbedMedia, String>;
}

/// What a probe reports about a media file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProbedMedia {
    pub duration: Rational,
    pub frame_rate: Rational,
}

/// A registered command, as listed to scripts and the AI operator.
#[derive(Debug, Clone, PartialEq)]
pub struct CommandInfo {
    pub id: String,
    pub description: String,
    /// JSON Schema (draft 2020-12) of the parameters.
    pub params_schema: Value,
}

/// Why a command did nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandError {
    UnknownCommand {
        id: String,
    },
    /// The parameters do not match the command's schema.
    InvalidParams {
        message: String,
    },
    /// The parameters are well-formed, but the command cannot apply to this project.
    Refused {
        reason: String,
    },
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CommandError::UnknownCommand { id } => write!(f, "no command named {id:?}"),
            CommandError::InvalidParams { message } => write!(f, "invalid parameters: {message}"),
            CommandError::Refused { reason } => f.write_str(reason),
        }
    }
}

impl std::error::Error for CommandError {}

/// A failed transaction: which step failed, and why. The project is unchanged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchError {
    /// Counted from 0.
    pub step: usize,
    pub error: CommandError,
}

impl fmt::Display for BatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "step {}: {}", self.step, self.error)
    }
}

impl std::error::Error for BatchError {}

pub(crate) fn refused(reason: impl Into<String>) -> CommandError {
    CommandError::Refused {
        reason: reason.into(),
    }
}

pub(crate) fn invalid_params(message: impl Into<String>) -> CommandError {
    CommandError::InvalidParams {
        message: message.into(),
    }
}

/// What a command sees while it runs: the working copy of the project and the media probe.
pub(crate) struct Ctx<'a> {
    pub project: &'a mut Project,
    pub probe: &'a dyn MediaProbe,
}

trait Command: Send + Sync {
    fn info(&self) -> CommandInfo;
    fn run(&self, ctx: &mut Ctx<'_>, params: Value) -> Result<(), CommandError>;
}

/// A command whose parameters are the Rust type `P`.
struct Typed<P> {
    id: &'static str,
    description: &'static str,
    run: fn(&mut Ctx<'_>, P) -> Result<(), CommandError>,
    params: PhantomData<fn() -> P>,
}

impl<P: DeserializeOwned + JsonSchema> Command for Typed<P> {
    fn info(&self) -> CommandInfo {
        CommandInfo {
            id: self.id.to_owned(),
            description: self.description.to_owned(),
            params_schema: serde_json::to_value(schemars::schema_for!(P))
                .expect("a generated schema is valid JSON"),
        }
    }

    fn run(&self, ctx: &mut Ctx<'_>, params: Value) -> Result<(), CommandError> {
        let params: P =
            serde_json::from_value(params).map_err(|e| invalid_params(e.to_string()))?;
        (self.run)(ctx, params)
    }
}

const UNDO: &str = "history.undo";
const REDO: &str = "history.redo";

/// The command bus. Holds the registry; the project is passed to each call.
pub struct Bus {
    probe: Box<dyn MediaProbe>,
    commands: BTreeMap<&'static str, Box<dyn Command>>,
}

impl Bus {
    /// A bus with every built-in command.
    pub fn new(probe: Box<dyn MediaProbe>) -> Bus {
        let mut bus = Bus {
            probe,
            commands: BTreeMap::new(),
        };
        commands::register_all(&mut bus);
        bus
    }

    pub(crate) fn register<P: DeserializeOwned + JsonSchema + 'static>(
        &mut self,
        id: &'static str,
        description: &'static str,
        run: fn(&mut Ctx<'_>, P) -> Result<(), CommandError>,
    ) {
        let previous = self.commands.insert(
            id,
            Box::new(Typed {
                id,
                description,
                run,
                params: PhantomData,
            }),
        );
        assert!(previous.is_none(), "command {id} registered twice");
    }

    /// Every command, sorted by ID.
    pub fn commands(&self) -> Vec<CommandInfo> {
        self.commands.values().map(|c| c.info()).collect()
    }

    /// Run one command as its own undo step.
    pub fn call(
        &self,
        project: &mut Project,
        id: &str,
        params: Value,
        author: Author,
    ) -> Result<Outcome, CommandError> {
        match id {
            UNDO | REDO => {
                commands::no_params(params)?;
                self.step_history(project, id == UNDO)
            }
            _ => self
                .transact(project, id, vec![(id.to_owned(), params)], author)
                .map_err(|e| e.error),
        }
    }

    /// Run `steps` in order as one transaction and one undo step labelled `label`. If any step
    /// fails, the project is unchanged.
    pub fn batch(
        &self,
        project: &mut Project,
        label: &str,
        steps: Vec<(String, Value)>,
        author: Author,
    ) -> Result<Outcome, BatchError> {
        if steps.is_empty() {
            return Err(BatchError {
                step: 0,
                error: refused("a batch needs at least one step"),
            });
        }
        if let Some(step) = steps.iter().position(|(id, _)| id == UNDO || id == REDO) {
            return Err(BatchError {
                step,
                error: refused("history.undo and history.redo cannot run inside a batch"),
            });
        }
        self.transact(project, label, steps, author)
    }

    fn transact(
        &self,
        project: &mut Project,
        label: &str,
        steps: Vec<(String, Value)>,
        author: Author,
    ) -> Result<Outcome, BatchError> {
        let before = project.document_value();
        let mut work = project.clone();
        for (step, (id, params)) in steps.into_iter().enumerate() {
            let fail = |error| BatchError { step, error };
            let command = self
                .commands
                .get(id.as_str())
                .ok_or_else(|| fail(CommandError::UnknownCommand { id: id.clone() }))?;
            let mut ctx = Ctx {
                project: &mut work,
                probe: self.probe.as_ref(),
            };
            command.run(&mut ctx, params).map_err(fail)?;
            work.validate().map_err(|e| {
                fail(refused(format!(
                    "{id} would break a rule of the project format: {e}"
                )))
            })?;
        }
        let after = work.document_value();
        let history = &mut work.history;
        history.entries.truncate(history.position);
        history.entries.push(HistoryEntry {
            label: label.to_owned(),
            author,
            forward: patch::diff(&before, &after),
            backward: patch::diff(&after, &before),
        });
        history.position = history.entries.len();
        *project = work;
        Ok(patch::outcome(&before, &after))
    }

    fn step_history(&self, project: &mut Project, undo: bool) -> Result<Outcome, CommandError> {
        let history = &project.history;
        let index = if undo {
            history
                .position
                .checked_sub(1)
                .ok_or_else(|| refused("nothing to undo"))?
        } else if history.position < history.entries.len() {
            history.position
        } else {
            return Err(refused("nothing to redo"));
        };
        let entry = &history.entries[index];
        let ops = if undo {
            &entry.backward
        } else {
            &entry.forward
        };
        let before = project.document_value();
        let mut doc = before.clone();
        let broken = |e: String| {
            refused(format!(
                "history entry {index} ({}) does not apply to this project: {e}",
                entry.label
            ))
        };
        patch::apply(&mut doc, ops).map_err(broken)?;
        let mut work = project.clone();
        work.replace_document(&doc)
            .map_err(|e| broken(e.to_string()))?;
        work.history.position = if undo { index } else { index + 1 };
        let after = work.document_value();
        *project = work;
        Ok(patch::outcome(&before, &after))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reelwright_core_model::project::Settings;
    use serde_json::json;

    struct Fixed;
    impl MediaProbe for Fixed {
        fn probe(&self, path: &str) -> Result<ProbedMedia, String> {
            if path.ends_with(".bad") {
                return Err("unreadable".into());
            }
            Ok(ProbedMedia {
                duration: Rational::from_int(10),
                frame_rate: Rational::from_int(25),
            })
        }
    }

    fn project() -> Project {
        Project::new(
            "t",
            Settings {
                frame_rate: Rational::from_int(25),
                width: 1920,
                height: 1080,
                sample_rate: 48000,
                working_color_space: "ACEScg".into(),
                output_color_space: "sRGB".into(),
            },
        )
    }

    /// The document without `next_id` (undo keeps it) and `history`.
    fn doc(p: &Project) -> Value {
        let mut v = p.document_value();
        v.as_object_mut().unwrap().remove("next_id");
        v
    }

    #[test]
    fn undo_redo_restore_documents_and_ids_stay_unique() {
        let bus = Bus::new(Box::new(Fixed));
        let mut p = project();
        let s0 = doc(&p);
        let o = bus
            .call(
                &mut p,
                "sequence.create",
                json!({"name": "S"}),
                Author::User,
            )
            .unwrap();
        assert_eq!(o.created, vec![reelwright_core_model::project::Id(1)]);
        let s1 = doc(&p);
        bus.call(
            &mut p,
            "track.add",
            json!({"sequence": 1, "kind": "video"}),
            Author::Ai,
        )
        .unwrap();
        assert_eq!(p.sequences[0].tracks[0].name, "V1");
        bus.call(&mut p, "history.undo", json!({}), Author::User)
            .unwrap();
        assert_eq!(doc(&p), s1);
        bus.call(&mut p, "history.undo", json!({}), Author::User)
            .unwrap();
        assert_eq!(doc(&p), s0);
        bus.call(&mut p, "history.redo", json!({}), Author::User)
            .unwrap();
        assert_eq!(doc(&p), s1);
        // A new call drops the redo entry and gets a fresh ID.
        bus.call(
            &mut p,
            "track.add",
            json!({"sequence": 1, "kind": "audio"}),
            Author::User,
        )
        .unwrap();
        assert_eq!(p.history.entries.len(), 2);
        assert_eq!(p.sequences[0].tracks[0].id.0, 3);
        // History survives save and load.
        let mut q = Project::from_json(&p.to_json().unwrap()).unwrap();
        assert_eq!(q, p);
        bus.call(&mut q, "history.undo", json!({}), Author::User)
            .unwrap();
        assert_eq!(doc(&q), s1);
    }

    #[test]
    fn failed_batch_leaves_project_unchanged() {
        let bus = Bus::new(Box::new(Fixed));
        let mut p = project();
        let before = p.to_json().unwrap();
        let err = bus
            .batch(
                &mut p,
                "setup",
                vec![
                    ("sequence.create".into(), json!({"name": "S"})),
                    ("track.add".into(), json!({"sequence": 1, "kind": "video"})),
                    ("media.import".into(), json!({"path": "x.bad"})),
                ],
                Author::Script,
            )
            .unwrap_err();
        assert_eq!(err.step, 2);
        assert_eq!(p.to_json().unwrap(), before);
    }

    #[test]
    fn schemas_mark_required_and_unknown_fields() {
        let bus = Bus::new(Box::new(Fixed));
        let info = bus.commands();
        let color = info
            .iter()
            .find(|c| c.id == "media.set_color_space")
            .unwrap();
        let required = color.params_schema["required"].as_array().unwrap();
        assert!(
            required.contains(&json!("color_space")),
            "{}",
            color.params_schema
        );
        assert_eq!(color.params_schema["additionalProperties"], json!(false));
        assert_eq!(
            color.params_schema["properties"]["color_space"]["type"],
            json!(["string", "null"])
        );
        assert_eq!(info.len(), 12);
    }
}
