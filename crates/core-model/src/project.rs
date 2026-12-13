//! The project document and its file format (`docs/format/project-v1.md`).

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;

use serde_json::{Map, Value};

use crate::canonical::{J, write_document};
use crate::keyframe::{Curve, Interpolation, Keyframe};
use crate::time::{Rational, cmp_sum};

/// The newest schema version this build reads and writes.
pub const SCHEMA_VERSION: u64 = 1;
const FORMAT: &str = "reelwright-project";

/// A stable object ID, unique across a project and never reused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Id(pub u64);

#[derive(Debug, Clone, PartialEq)]
pub struct Project {
    /// The next ID [`Project::allocate_id`] hands out; greater than every ID in the project.
    pub next_id: u64,
    pub name: String,
    pub settings: Settings,
    pub media: Vec<Media>,
    pub sequences: Vec<Sequence>,
    /// The undo history, saved with the project.
    pub history: History,
}

/// The undo history: entries before `position` are applied, the rest can be redone.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct History {
    pub position: usize,
    pub entries: Vec<HistoryEntry>,
}

/// One undo step: a command or a transaction.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryEntry {
    pub label: String,
    pub author: Author,
    /// From the state before the step to the state after it.
    pub forward: Vec<PatchOp>,
    /// From the state after the step back to the state before it.
    pub backward: Vec<PatchOp>,
}

/// Who made a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Author {
    User,
    Script,
    Ai,
}

/// One JSON Patch (RFC 6902) operation on the file's top-level object.
#[derive(Debug, Clone, PartialEq)]
pub struct PatchOp {
    pub op: PatchKind,
    /// A JSON Pointer, such as `/project/sequences/0`.
    pub path: String,
    /// The new value; `None` for `Remove`.
    pub value: Option<Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PatchKind {
    Add,
    Remove,
    Replace,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub frame_rate: Rational,
    pub width: u32,
    pub height: u32,
    pub sample_rate: u32,
    pub working_color_space: String,
    pub output_color_space: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Media {
    pub id: Id,
    pub name: String,
    pub path: String,
    pub duration: Rational,
    pub frame_rate: Rational,
    /// `None`: detect from the file.
    pub color_space: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Sequence {
    pub id: Id,
    pub name: String,
    pub frame_rate: Rational,
    pub width: u32,
    pub height: u32,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrackKind {
    Video,
    Audio,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    pub id: Id,
    pub kind: TrackKind,
    pub name: String,
    pub muted: bool,
    pub solo: bool,
    pub locked: bool,
    /// Sorted by `start`, not overlapping.
    pub clips: Vec<Clip>,
    /// Sorted by the start of `from_clip`.
    pub transitions: Vec<Transition>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    pub id: Id,
    pub media: Id,
    pub start: Rational,
    pub source_in: Rational,
    pub duration: Rational,
    pub gain_db: Curve,
    pub graph: Graph,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransitionKind {
    Dissolve,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Transition {
    pub id: Id,
    pub kind: TransitionKind,
    pub from_clip: Id,
    pub to_clip: Id,
    pub duration: Rational,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Graph {
    pub nodes: Vec<Node>,
    /// Sorted by `to`, then `input`.
    pub connections: Vec<Connection>,
    /// `None`: the clip's source unchanged.
    pub output: Option<Id>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub id: Id,
    pub kind: String,
    pub enabled: bool,
    pub params: BTreeMap<String, Param>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Connection {
    pub from: Id,
    pub to: Id,
    pub input: u32,
}

/// A node parameter. A constant float is a curve with no keys whose default is the value.
#[derive(Debug, Clone, PartialEq)]
pub enum Param {
    Float(Curve),
    Int(i64),
    Bool(bool),
    Text(String),
}

/// Why a file could not be loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadError {
    /// Not valid JSON.
    Parse { message: String },
    /// Valid JSON, but not a Reelwright project.
    NotAProject,
    /// Written by a newer Reelwright.
    NewerVersion { found: u64, newest: u64 },
    /// A schema version this build cannot upgrade.
    UnsupportedVersion { found: u64 },
    /// A value breaks a rule of the format; `path` names it.
    Invalid { path: String, reason: String },
}

/// Why a project could not be saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveError {
    NonFinite { path: String },
    Invalid { path: String, reason: String },
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::Parse { message } => write!(f, "not valid JSON: {message}"),
            LoadError::NotAProject => f.write_str("not a Reelwright project"),
            LoadError::NewerVersion { found, newest } => write!(
                f,
                "saved by a newer Reelwright (schema {found}; this build reads up to {newest})"
            ),
            LoadError::UnsupportedVersion { found } => {
                write!(f, "unsupported schema version {found}")
            }
            LoadError::Invalid { path, reason } => write!(f, "{path}: {reason}"),
        }
    }
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SaveError::NonFinite { path } => write!(f, "{path}: not a finite number"),
            SaveError::Invalid { path, reason } => write!(f, "{path}: {reason}"),
        }
    }
}

impl std::error::Error for LoadError {}
impl std::error::Error for SaveError {}

/// A rule broken by an in-memory project.
enum Problem {
    NonFinite(String),
    Invalid(String, String),
}

fn invalid(path: impl Into<String>, reason: impl Into<String>) -> Problem {
    Problem::Invalid(path.into(), reason.into())
}

impl Project {
    /// An empty project; the first allocated ID is 1.
    pub fn new(name: &str, settings: Settings) -> Project {
        Project {
            next_id: 1,
            name: name.to_owned(),
            settings,
            media: Vec::new(),
            sequences: Vec::new(),
            history: History::default(),
        }
    }

    /// A new ID, never handed out before by this project.
    pub fn allocate_id(&mut self) -> Id {
        let id = Id(self.next_id);
        self.next_id += 1;
        id
    }

    /// Load a project file, upgrading older schema versions and checking every rule.
    pub fn from_json(text: &str) -> Result<Project, LoadError> {
        let value: Value = serde_json::from_str(text).map_err(|e| LoadError::Parse {
            message: e.to_string(),
        })?;
        let Some(top) = value.as_object() else {
            return Err(LoadError::NotAProject);
        };
        if top.get("format").and_then(Value::as_str) != Some(FORMAT) {
            return Err(LoadError::NotAProject);
        }
        let version = match top.get("schema_version") {
            None => return Err(load_invalid("schema_version", "missing")),
            Some(v) => v
                .as_u64()
                .ok_or_else(|| load_invalid("schema_version", "expected a non-negative integer"))?,
        };
        if version > SCHEMA_VERSION {
            return Err(LoadError::NewerVersion {
                found: version,
                newest: SCHEMA_VERSION,
            });
        }
        let value = migrate(value, version)?;
        let project = read_document(&value)?;
        project.check().map_err(|p| match p {
            Problem::NonFinite(path) => load_invalid(path, "not a finite number"),
            Problem::Invalid(path, reason) => LoadError::Invalid { path, reason },
        })?;
        Ok(project)
    }

    /// Check every rule of the format, as saving does.
    pub fn validate(&self) -> Result<(), SaveError> {
        self.check().map_err(|p| match p {
            Problem::NonFinite(path) => SaveError::NonFinite { path },
            Problem::Invalid(path, reason) => SaveError::Invalid { path, reason },
        })
    }

    /// The document as the file's top-level JSON object, without `history`.
    pub fn document_value(&self) -> Value {
        j_to_value(&self.encode_document())
    }

    /// Replace the document with `value` (a top-level object as from [`Project::document_value`]),
    /// checking every rule. Keeps the history, and never lowers `next_id`.
    pub fn replace_document(&mut self, value: &Value) -> Result<(), LoadError> {
        let mut next = read_document(value)?;
        next.history = self.history.clone();
        next.next_id = next.next_id.max(self.next_id);
        next.check().map_err(|p| match p {
            Problem::NonFinite(path) => load_invalid(path, "not a finite number"),
            Problem::Invalid(path, reason) => LoadError::Invalid { path, reason },
        })?;
        *self = next;
        Ok(())
    }

    /// The canonical file contents. Refuses a project that breaks a rule of the format.
    pub fn to_json(&self) -> Result<String, SaveError> {
        self.check().map_err(|p| match p {
            Problem::NonFinite(path) => SaveError::NonFinite { path },
            Problem::Invalid(path, reason) => SaveError::Invalid { path, reason },
        })?;
        Ok(write_document(&self.encode()))
    }
}

fn load_invalid(path: impl Into<String>, reason: impl Into<String>) -> LoadError {
    LoadError::Invalid {
        path: path.into(),
        reason: reason.into(),
    }
}

// ---------------------------------------------------------------------------------------------
// Versions

/// Upgrades version n to n + 1. `MIGRATIONS[i]` upgrades version `i + 1`.
type Migration = fn(Value) -> Result<Value, LoadError>;
const MIGRATIONS: &[Migration] = &[];

fn migrate(value: Value, version: u64) -> Result<Value, LoadError> {
    run_migrations(value, version, MIGRATIONS)
}

fn run_migrations(mut value: Value, version: u64, chain: &[Migration]) -> Result<Value, LoadError> {
    let newest = chain.len() as u64 + 1;
    if version == 0 || version > newest {
        return Err(LoadError::UnsupportedVersion { found: version });
    }
    for step in &chain[(version - 1) as usize..] {
        value = step(value)?;
    }
    Ok(value)
}

// ---------------------------------------------------------------------------------------------
// Reading: structure and types, with the JSON path of every problem.

struct Obj<'a> {
    map: &'a Map<String, Value>,
    path: String,
}

fn child(path: &str, key: &str) -> String {
    if path.is_empty() {
        key.to_owned()
    } else {
        format!("{path}.{key}")
    }
}

fn as_obj<'a>(value: &'a Value, path: &str, keys: &[&str]) -> Result<Obj<'a>, LoadError> {
    let map = value
        .as_object()
        .ok_or_else(|| load_invalid(path, "expected an object"))?;
    // Unknown keys first, in key order, so the error is the same whatever else is wrong.
    if let Some(extra) = map.keys().find(|k| !keys.contains(&k.as_str())) {
        return Err(load_invalid(child(path, extra), "unknown key"));
    }
    Ok(Obj {
        map,
        path: path.to_owned(),
    })
}

impl<'a> Obj<'a> {
    fn path(&self, key: &str) -> String {
        child(&self.path, key)
    }

    fn get(&self, key: &str) -> Result<&'a Value, LoadError> {
        self.map
            .get(key)
            .ok_or_else(|| load_invalid(self.path(key), "missing"))
    }

    fn str(&self, key: &str) -> Result<String, LoadError> {
        self.get(key)?
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| load_invalid(self.path(key), "expected a string"))
    }

    fn opt_str(&self, key: &str) -> Result<Option<String>, LoadError> {
        match self.get(key)? {
            Value::Null => Ok(None),
            Value::String(s) => Ok(Some(s.clone())),
            _ => Err(load_invalid(self.path(key), "expected a string or null")),
        }
    }

    fn bool(&self, key: &str) -> Result<bool, LoadError> {
        self.get(key)?
            .as_bool()
            .ok_or_else(|| load_invalid(self.path(key), "expected true or false"))
    }

    fn u64(&self, key: &str) -> Result<u64, LoadError> {
        self.get(key)?
            .as_u64()
            .ok_or_else(|| load_invalid(self.path(key), "expected a non-negative integer"))
    }

    fn u32(&self, key: &str) -> Result<u32, LoadError> {
        u32::try_from(self.u64(key)?).map_err(|_| load_invalid(self.path(key), "integer too large"))
    }

    fn id(&self, key: &str) -> Result<Id, LoadError> {
        self.u64(key).map(Id)
    }

    fn opt_id(&self, key: &str) -> Result<Option<Id>, LoadError> {
        match self.get(key)? {
            Value::Null => Ok(None),
            v => v
                .as_u64()
                .map(|n| Some(Id(n)))
                .ok_or_else(|| load_invalid(self.path(key), "expected an ID or null")),
        }
    }

    fn real(&self, key: &str) -> Result<f64, LoadError> {
        read_real(self.get(key)?, &self.path(key))
    }

    fn rational(&self, key: &str) -> Result<Rational, LoadError> {
        let path = self.path(key);
        let text = self.get(key)?.as_str().ok_or_else(|| {
            load_invalid(&path, "expected a rational string such as \"24000/1001\"")
        })?;
        parse_rational(text).ok_or_else(|| {
            load_invalid(
                &path,
                "expected a rational \"num/den\" in lowest terms with a positive denominator, or an integer",
            )
        })
    }

    fn list(&self, key: &str) -> Result<Vec<(String, &'a Value)>, LoadError> {
        let path = self.path(key);
        let items = self
            .get(key)?
            .as_array()
            .ok_or_else(|| load_invalid(&path, "expected a list"))?;
        Ok(items
            .iter()
            .enumerate()
            .map(|(i, v)| (format!("{path}[{i}]"), v))
            .collect())
    }
}

fn read_real(value: &Value, path: &str) -> Result<f64, LoadError> {
    value
        .as_f64()
        .filter(|x| x.is_finite())
        .ok_or_else(|| load_invalid(path, "expected a number"))
}

/// Accepts only the canonical text, so a loaded file saves back to the same bytes.
fn parse_rational(text: &str) -> Option<Rational> {
    let value = match text.split_once('/') {
        Some((n, d)) => Rational::new(n.parse().ok()?, d.parse().ok()?).ok()?,
        None => Rational::from_int(text.parse().ok()?),
    };
    (value.to_string() == text).then_some(value)
}

fn read_document(value: &Value) -> Result<Project, LoadError> {
    let top = as_obj(
        value,
        "",
        &["format", "schema_version", "next_id", "project", "history"],
    )?;
    let next_id = top.u64("next_id")?;
    let p = as_obj(
        top.get("project")?,
        "project",
        &["name", "settings", "media", "sequences"],
    )?;
    let s = as_obj(
        p.get("settings")?,
        &p.path("settings"),
        &[
            "frame_rate",
            "width",
            "height",
            "sample_rate",
            "working_color_space",
            "output_color_space",
        ],
    )?;
    let settings = Settings {
        frame_rate: s.rational("frame_rate")?,
        width: s.u32("width")?,
        height: s.u32("height")?,
        sample_rate: s.u32("sample_rate")?,
        working_color_space: s.str("working_color_space")?,
        output_color_space: s.str("output_color_space")?,
    };
    let media = p
        .list("media")?
        .into_iter()
        .map(|(path, v)| read_media(v, &path))
        .collect::<Result<_, _>>()?;
    let sequences = p
        .list("sequences")?
        .into_iter()
        .map(|(path, v)| read_sequence(v, &path))
        .collect::<Result<_, _>>()?;
    let history = match top.map.get("history") {
        None => History::default(),
        Some(v) => read_history(v, "history")?,
    };
    Ok(Project {
        next_id,
        name: p.str("name")?,
        settings,
        media,
        sequences,
        history,
    })
}

fn read_history(v: &Value, path: &str) -> Result<History, LoadError> {
    let o = as_obj(v, path, &["position", "entries"])?;
    let position = usize::try_from(o.u64("position")?)
        .map_err(|_| load_invalid(o.path("position"), "integer too large"))?;
    let entries = o
        .list("entries")?
        .into_iter()
        .map(|(epath, ev)| {
            let e = as_obj(ev, &epath, &["label", "author", "forward", "backward"])?;
            let author = match e.str("author")?.as_str() {
                "user" => Author::User,
                "script" => Author::Script,
                "ai" => Author::Ai,
                _ => {
                    return Err(load_invalid(
                        e.path("author"),
                        "expected \"user\", \"script\" or \"ai\"",
                    ));
                }
            };
            Ok(HistoryEntry {
                label: e.str("label")?,
                author,
                forward: read_patch(&e, "forward")?,
                backward: read_patch(&e, "backward")?,
            })
        })
        .collect::<Result<Vec<_>, LoadError>>()?;
    if entries.is_empty() {
        return Err(load_invalid(
            o.path("entries"),
            "a history has at least one entry; leave the history out instead",
        ));
    }
    Ok(History { position, entries })
}

fn read_patch(entry: &Obj<'_>, key: &str) -> Result<Vec<PatchOp>, LoadError> {
    entry
        .list(key)?
        .into_iter()
        .map(|(path, v)| {
            let kind = v.get("op").and_then(Value::as_str);
            let allowed: &[&str] = if kind == Some("remove") {
                &["op", "path"]
            } else {
                &["op", "path", "value"]
            };
            let o = as_obj(v, &path, allowed)?;
            let op = match o.str("op")?.as_str() {
                "add" => PatchKind::Add,
                "remove" => PatchKind::Remove,
                "replace" => PatchKind::Replace,
                _ => {
                    return Err(load_invalid(
                        o.path("op"),
                        "expected \"add\", \"remove\" or \"replace\"",
                    ));
                }
            };
            let pointer = o.str("path")?;
            if !pointer.starts_with('/') {
                return Err(load_invalid(
                    o.path("path"),
                    "expected a JSON Pointer starting with /",
                ));
            }
            let value = match op {
                PatchKind::Remove => None,
                _ => Some(o.get("value")?.clone()),
            };
            Ok(PatchOp {
                op,
                path: pointer,
                value,
            })
        })
        .collect()
}

fn read_media(v: &Value, path: &str) -> Result<Media, LoadError> {
    let o = as_obj(
        v,
        path,
        &[
            "id",
            "name",
            "path",
            "duration",
            "frame_rate",
            "color_space",
        ],
    )?;
    Ok(Media {
        id: o.id("id")?,
        name: o.str("name")?,
        path: o.str("path")?,
        duration: o.rational("duration")?,
        frame_rate: o.rational("frame_rate")?,
        color_space: o.opt_str("color_space")?,
    })
}

fn read_sequence(v: &Value, path: &str) -> Result<Sequence, LoadError> {
    let o = as_obj(
        v,
        path,
        &["id", "name", "frame_rate", "width", "height", "tracks"],
    )?;
    Ok(Sequence {
        id: o.id("id")?,
        name: o.str("name")?,
        frame_rate: o.rational("frame_rate")?,
        width: o.u32("width")?,
        height: o.u32("height")?,
        tracks: o
            .list("tracks")?
            .into_iter()
            .map(|(path, v)| read_track(v, &path))
            .collect::<Result<_, _>>()?,
    })
}

fn read_track(v: &Value, path: &str) -> Result<Track, LoadError> {
    let o = as_obj(
        v,
        path,
        &[
            "id",
            "kind",
            "name",
            "muted",
            "solo",
            "locked",
            "clips",
            "transitions",
        ],
    )?;
    let kind = match o.str("kind")?.as_str() {
        "video" => TrackKind::Video,
        "audio" => TrackKind::Audio,
        _ => {
            return Err(load_invalid(
                o.path("kind"),
                "expected \"video\" or \"audio\"",
            ));
        }
    };
    Ok(Track {
        id: o.id("id")?,
        kind,
        name: o.str("name")?,
        muted: o.bool("muted")?,
        solo: o.bool("solo")?,
        locked: o.bool("locked")?,
        clips: o
            .list("clips")?
            .into_iter()
            .map(|(path, v)| read_clip(v, &path))
            .collect::<Result<_, _>>()?,
        transitions: o
            .list("transitions")?
            .into_iter()
            .map(|(path, v)| read_transition(v, &path))
            .collect::<Result<_, _>>()?,
    })
}

fn read_clip(v: &Value, path: &str) -> Result<Clip, LoadError> {
    let o = as_obj(
        v,
        path,
        &[
            "id",
            "media",
            "start",
            "source_in",
            "duration",
            "gain_db",
            "graph",
        ],
    )?;
    let gain_path = o.path("gain_db");
    let gain_db = match read_param(o.get("gain_db")?, &gain_path)? {
        Param::Float(curve) => curve,
        _ => {
            return Err(load_invalid(
                child(&gain_path, "type"),
                "expected \"float\"",
            ));
        }
    };
    Ok(Clip {
        id: o.id("id")?,
        media: o.id("media")?,
        start: o.rational("start")?,
        source_in: o.rational("source_in")?,
        duration: o.rational("duration")?,
        gain_db,
        graph: read_graph(o.get("graph")?, &o.path("graph"))?,
    })
}

fn read_transition(v: &Value, path: &str) -> Result<Transition, LoadError> {
    let o = as_obj(v, path, &["id", "kind", "from_clip", "to_clip", "duration"])?;
    if o.str("kind")? != "dissolve" {
        return Err(load_invalid(o.path("kind"), "expected \"dissolve\""));
    }
    Ok(Transition {
        id: o.id("id")?,
        kind: TransitionKind::Dissolve,
        from_clip: o.id("from_clip")?,
        to_clip: o.id("to_clip")?,
        duration: o.rational("duration")?,
    })
}

fn read_graph(v: &Value, path: &str) -> Result<Graph, LoadError> {
    let o = as_obj(v, path, &["nodes", "connections", "output"])?;
    let nodes = o
        .list("nodes")?
        .into_iter()
        .map(|(path, v)| {
            let n = as_obj(v, &path, &["id", "kind", "enabled", "params"])?;
            let params_path = n.path("params");
            let params = n
                .get("params")?
                .as_object()
                .ok_or_else(|| load_invalid(&params_path, "expected an object"))?
                .iter()
                .map(|(name, v)| Ok((name.clone(), read_param(v, &child(&params_path, name))?)))
                .collect::<Result<_, LoadError>>()?;
            Ok(Node {
                id: n.id("id")?,
                kind: n.str("kind")?,
                enabled: n.bool("enabled")?,
                params,
            })
        })
        .collect::<Result<_, LoadError>>()?;
    let connections = o
        .list("connections")?
        .into_iter()
        .map(|(path, v)| {
            let c = as_obj(v, &path, &["from", "to", "input"])?;
            Ok(Connection {
                from: c.id("from")?,
                to: c.id("to")?,
                input: c.u32("input")?,
            })
        })
        .collect::<Result<_, LoadError>>()?;
    Ok(Graph {
        nodes,
        connections,
        output: o.opt_id("output")?,
    })
}

fn read_param(v: &Value, path: &str) -> Result<Param, LoadError> {
    let ty = v
        .as_object()
        .ok_or_else(|| load_invalid(path, "expected an object"))?
        .get("type")
        .and_then(Value::as_str)
        .ok_or_else(|| load_invalid(child(path, "type"), "missing or not a string"))?;
    match ty {
        "float" => {
            let has_curve = v.get("curve").is_some();
            if has_curve && v.get("value").is_some() {
                return Err(load_invalid(
                    path,
                    "a float parameter has either \"value\" or \"curve\", not both",
                ));
            }
            if has_curve {
                let o = as_obj(v, path, &["type", "curve"])?;
                read_curve(o.get("curve")?, &o.path("curve")).map(Param::Float)
            } else {
                let o = as_obj(v, path, &["type", "value"])?;
                Ok(Param::Float(Curve::new(o.real("value")?)))
            }
        }
        "int" => {
            let o = as_obj(v, path, &["type", "value"])?;
            o.get("value")?
                .as_i64()
                .map(Param::Int)
                .ok_or_else(|| load_invalid(o.path("value"), "expected a 64-bit integer"))
        }
        "bool" => {
            let o = as_obj(v, path, &["type", "value"])?;
            o.bool("value").map(Param::Bool)
        }
        "text" => {
            let o = as_obj(v, path, &["type", "value"])?;
            o.str("value").map(Param::Text)
        }
        _ => Err(load_invalid(
            child(path, "type"),
            "expected \"float\", \"int\", \"bool\" or \"text\"",
        )),
    }
}

fn read_curve(v: &Value, path: &str) -> Result<Curve, LoadError> {
    let o = as_obj(v, path, &["default", "keys"])?;
    let mut curve = Curve::new(o.real("default")?);
    let keys = o.list("keys")?;
    if keys.is_empty() {
        return Err(load_invalid(
            o.path("keys"),
            "an animated parameter needs at least one key; write a constant as \"value\"",
        ));
    }
    let mut previous: Option<Rational> = None;
    for (kpath, kv) in keys {
        let is_bezier = kv.get("interpolation").and_then(Value::as_str) == Some("bezier");
        let allowed: &[&str] = if is_bezier {
            &["time", "value", "interpolation", "handles"]
        } else {
            &["time", "value", "interpolation"]
        };
        let k = as_obj(kv, &kpath, allowed)?;
        let time = k.rational("time")?;
        if previous.is_some_and(|p| time <= p) {
            return Err(load_invalid(
                k.path("time"),
                "keys must be sorted by time, with no two at the same time",
            ));
        }
        previous = Some(time);
        let interpolation = match k.str("interpolation")?.as_str() {
            "linear" => Interpolation::Linear,
            "hold" => Interpolation::Hold,
            "bezier" => {
                let hpath = k.path("handles");
                let h = k.list("handles")?;
                if h.len() != 4 {
                    return Err(load_invalid(&hpath, "expected [out_x, out_y, in_x, in_y]"));
                }
                let h = h
                    .iter()
                    .map(|(p, v)| read_real(v, p))
                    .collect::<Result<Vec<_>, _>>()?;
                Interpolation::Bezier {
                    out_x: h[0],
                    out_y: h[1],
                    in_x: h[2],
                    in_y: h[3],
                }
            }
            _ => {
                return Err(load_invalid(
                    k.path("interpolation"),
                    "expected \"linear\", \"hold\" or \"bezier\"",
                ));
            }
        };
        curve.set(Keyframe {
            time,
            value: k.real("value")?,
            interpolation,
        });
    }
    Ok(curve)
}

// ---------------------------------------------------------------------------------------------
// Rules: checked after loading and before saving.

impl Project {
    fn check(&self) -> Result<(), Problem> {
        let mut ids = IdSet {
            seen: HashSet::new(),
            next_id: self.next_id,
        };
        let s = &self.settings;
        positive_rate(s.frame_rate, "project.settings.frame_rate")?;
        positive_int(s.width, "project.settings.width")?;
        positive_int(s.height, "project.settings.height")?;
        positive_int(s.sample_rate, "project.settings.sample_rate")?;

        let mut media_duration = HashMap::new();
        for (i, m) in self.media.iter().enumerate() {
            let path = format!("project.media[{i}]");
            ids.claim(m.id, &format!("{path}.id"))?;
            positive(m.duration, &format!("{path}.duration"))?;
            positive_rate(m.frame_rate, &format!("{path}.frame_rate"))?;
            media_duration.insert(m.id, m.duration);
        }
        for (si, seq) in self.sequences.iter().enumerate() {
            let path = format!("project.sequences[{si}]");
            ids.claim(seq.id, &format!("{path}.id"))?;
            positive_rate(seq.frame_rate, &format!("{path}.frame_rate"))?;
            positive_int(seq.width, &format!("{path}.width"))?;
            positive_int(seq.height, &format!("{path}.height"))?;
            for (ti, track) in seq.tracks.iter().enumerate() {
                check_track(
                    track,
                    &format!("{path}.tracks[{ti}]"),
                    &mut ids,
                    &media_duration,
                )?;
            }
        }
        if self.history.position > self.history.entries.len() {
            return Err(invalid(
                "history.position",
                "greater than the number of entries",
            ));
        }
        Ok(())
    }
}

struct IdSet {
    seen: HashSet<Id>,
    next_id: u64,
}

impl IdSet {
    fn claim(&mut self, id: Id, path: &str) -> Result<(), Problem> {
        if id.0 == 0 {
            return Err(invalid(path, "IDs start at 1"));
        }
        if id.0 >= self.next_id {
            return Err(invalid(path, "ID is not below next_id"));
        }
        if !self.seen.insert(id) {
            return Err(invalid(path, "duplicate ID"));
        }
        Ok(())
    }
}

fn positive(r: Rational, path: &str) -> Result<(), Problem> {
    if r > Rational::ZERO {
        Ok(())
    } else {
        Err(invalid(path, "must be greater than zero"))
    }
}

fn non_negative(r: Rational, path: &str) -> Result<(), Problem> {
    if r >= Rational::ZERO {
        Ok(())
    } else {
        Err(invalid(path, "must not be negative"))
    }
}

fn positive_rate(r: Rational, path: &str) -> Result<(), Problem> {
    positive(r, path)
}

fn positive_int(n: u32, path: &str) -> Result<(), Problem> {
    if n > 0 {
        Ok(())
    } else {
        Err(invalid(path, "must be greater than zero"))
    }
}

fn check_track(
    track: &Track,
    path: &str,
    ids: &mut IdSet,
    media_duration: &HashMap<Id, Rational>,
) -> Result<(), Problem> {
    ids.claim(track.id, &format!("{path}.id"))?;
    let mut clip_index = HashMap::new();
    let mut previous: Option<&Clip> = None;
    for (ci, clip) in track.clips.iter().enumerate() {
        let cpath = format!("{path}.clips[{ci}]");
        ids.claim(clip.id, &format!("{cpath}.id"))?;
        let Some(&available) = media_duration.get(&clip.media) else {
            return Err(invalid(format!("{cpath}.media"), "no media with this ID"));
        };
        non_negative(clip.start, &format!("{cpath}.start"))?;
        non_negative(clip.source_in, &format!("{cpath}.source_in"))?;
        positive(clip.duration, &format!("{cpath}.duration"))?;
        if cmp_sum(clip.source_in, clip.duration, available) == Ordering::Greater {
            return Err(invalid(
                format!("{cpath}.duration"),
                "clip runs past the end of its media",
            ));
        }
        // The clip must start at or after the end of the one before.
        if previous.is_some_and(|p| cmp_sum(p.start, p.duration, clip.start) == Ordering::Greater) {
            return Err(invalid(
                format!("{cpath}.start"),
                "clips must be sorted by start and must not overlap",
            ));
        }
        previous = Some(clip);
        check_curve(&clip.gain_db, &format!("{cpath}.gain_db"))?;
        check_graph(&clip.graph, &format!("{cpath}.graph"), ids)?;
        clip_index.insert(clip.id, ci);
    }

    let mut previous_from: Option<usize> = None;
    for (i, t) in track.transitions.iter().enumerate() {
        let tpath = format!("{path}.transitions[{i}]");
        ids.claim(t.id, &format!("{tpath}.id"))?;
        let Some(&from) = clip_index.get(&t.from_clip) else {
            return Err(invalid(
                format!("{tpath}.from_clip"),
                "no clip with this ID on this track",
            ));
        };
        let Some(&to) = clip_index.get(&t.to_clip) else {
            return Err(invalid(
                format!("{tpath}.to_clip"),
                "no clip with this ID on this track",
            ));
        };
        let (a, b) = (&track.clips[from], &track.clips[to]);
        if cmp_sum(a.start, a.duration, b.start) != Ordering::Equal {
            return Err(invalid(
                format!("{tpath}.to_clip"),
                "must start exactly where from_clip ends",
            ));
        }
        positive(t.duration, &format!("{tpath}.duration"))?;
        if t.duration > a.duration.min(b.duration) {
            return Err(invalid(
                format!("{tpath}.duration"),
                "longer than the shorter of the two clips",
            ));
        }
        if previous_from.is_some_and(|p| from <= p) {
            return Err(invalid(
                format!("{tpath}.from_clip"),
                "transitions must be sorted by cut, at most one per cut",
            ));
        }
        previous_from = Some(from);
    }
    Ok(())
}

fn check_graph(graph: &Graph, path: &str, ids: &mut IdSet) -> Result<(), Problem> {
    let mut nodes = HashSet::new();
    for (i, node) in graph.nodes.iter().enumerate() {
        let npath = format!("{path}.nodes[{i}]");
        ids.claim(node.id, &format!("{npath}.id"))?;
        nodes.insert(node.id);
        for (name, param) in &node.params {
            if let Param::Float(curve) = param {
                check_curve(curve, &format!("{npath}.params.{name}"))?;
            }
        }
    }
    let mut edges: HashMap<Id, Vec<Id>> = HashMap::new();
    let mut previous: Option<(Id, u32)> = None;
    for (i, c) in graph.connections.iter().enumerate() {
        let cpath = format!("{path}.connections[{i}]");
        if !nodes.contains(&c.from) {
            return Err(invalid(
                format!("{cpath}.from"),
                "no node with this ID in this graph",
            ));
        }
        if !nodes.contains(&c.to) {
            return Err(invalid(
                format!("{cpath}.to"),
                "no node with this ID in this graph",
            ));
        }
        if previous.is_some_and(|p| (c.to, c.input) <= p) {
            return Err(invalid(
                cpath,
                "connections must be sorted by to and input, one per input",
            ));
        }
        previous = Some((c.to, c.input));
        edges.entry(c.from).or_default().push(c.to);
    }
    if let Some(cycle_at) = find_cycle(&graph.nodes, &edges) {
        let i = graph
            .connections
            .iter()
            .position(|c| c.from == cycle_at)
            .unwrap_or(0);
        return Err(invalid(
            format!("{path}.connections[{i}]"),
            "connections form a cycle",
        ));
    }
    if let Some(out) = graph.output
        && !nodes.contains(&out)
    {
        return Err(invalid(
            format!("{path}.output"),
            "no node with this ID in this graph",
        ));
    }
    Ok(())
}

/// A node on a cycle, if the graph has one.
fn find_cycle(nodes: &[Node], edges: &HashMap<Id, Vec<Id>>) -> Option<Id> {
    #[derive(Clone, Copy, PartialEq)]
    enum Mark {
        Visiting,
        Done,
    }
    let mut marks: HashMap<Id, Mark> = HashMap::new();
    for start in nodes {
        if marks.contains_key(&start.id) {
            continue;
        }
        // Iterative DFS: (node, index of the next edge to follow).
        let mut stack = vec![(start.id, 0usize)];
        marks.insert(start.id, Mark::Visiting);
        while let Some(&mut (node, ref mut next)) = stack.last_mut() {
            let targets = edges.get(&node).map(Vec::as_slice).unwrap_or(&[]);
            if let Some(&target) = targets.get(*next) {
                *next += 1;
                match marks.get(&target) {
                    Some(Mark::Visiting) => return Some(target),
                    Some(Mark::Done) => {}
                    None => {
                        marks.insert(target, Mark::Visiting);
                        stack.push((target, 0));
                    }
                }
            } else {
                marks.insert(node, Mark::Done);
                stack.pop();
            }
        }
    }
    None
}

fn check_curve(curve: &Curve, path: &str) -> Result<(), Problem> {
    let finite = |x: f64, p: String| {
        if x.is_finite() {
            Ok(())
        } else {
            Err(Problem::NonFinite(p))
        }
    };
    let keys = curve.keys();
    if keys.is_empty() {
        return finite(curve.default_value(), format!("{path}.value"));
    }
    finite(curve.default_value(), format!("{path}.curve.default"))?;
    for (i, k) in keys.iter().enumerate() {
        let kpath = format!("{path}.curve.keys[{i}]");
        finite(k.value, format!("{kpath}.value"))?;
        if let Interpolation::Bezier {
            out_x,
            out_y,
            in_x,
            in_y,
        } = k.interpolation
        {
            for (j, h) in [out_x, out_y, in_x, in_y].into_iter().enumerate() {
                finite(h, format!("{kpath}.handles[{j}]"))?;
            }
            for (j, x) in [(0, out_x), (2, in_x)] {
                if !(0.0..=1.0).contains(&x) {
                    return Err(invalid(
                        format!("{kpath}.handles[{j}]"),
                        "must be between 0 and 1",
                    ));
                }
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Writing: key order as in the format page.

fn rational(r: Rational) -> J {
    J::Str(r.to_string())
}

fn id(i: Id) -> J {
    J::Int(i.0 as i128)
}

fn text(s: &str) -> J {
    J::Str(s.to_owned())
}

impl Project {
    fn encode(&self) -> J {
        let mut doc = self.encode_document();
        if !self.history.entries.is_empty()
            && let J::Obj(fields) = &mut doc
        {
            fields.push(("history".to_owned(), encode_history(&self.history)));
        }
        doc
    }

    fn encode_document(&self) -> J {
        let s = &self.settings;
        J::obj(vec![
            ("format", text(FORMAT)),
            ("schema_version", J::Int(SCHEMA_VERSION as i128)),
            ("next_id", J::Int(self.next_id as i128)),
            (
                "project",
                J::obj(vec![
                    ("name", text(&self.name)),
                    (
                        "settings",
                        J::obj(vec![
                            ("frame_rate", rational(s.frame_rate)),
                            ("width", J::Int(s.width.into())),
                            ("height", J::Int(s.height.into())),
                            ("sample_rate", J::Int(s.sample_rate.into())),
                            ("working_color_space", text(&s.working_color_space)),
                            ("output_color_space", text(&s.output_color_space)),
                        ]),
                    ),
                    (
                        "media",
                        J::Arr(self.media.iter().map(encode_media).collect()),
                    ),
                    (
                        "sequences",
                        J::Arr(self.sequences.iter().map(encode_sequence).collect()),
                    ),
                ]),
            ),
        ])
    }
}

fn encode_media(m: &Media) -> J {
    J::obj(vec![
        ("id", id(m.id)),
        ("name", text(&m.name)),
        ("path", text(&m.path)),
        ("duration", rational(m.duration)),
        ("frame_rate", rational(m.frame_rate)),
        (
            "color_space",
            m.color_space.as_deref().map_or(J::Null, text),
        ),
    ])
}

fn encode_sequence(s: &Sequence) -> J {
    J::obj(vec![
        ("id", id(s.id)),
        ("name", text(&s.name)),
        ("frame_rate", rational(s.frame_rate)),
        ("width", J::Int(s.width.into())),
        ("height", J::Int(s.height.into())),
        (
            "tracks",
            J::Arr(s.tracks.iter().map(encode_track).collect()),
        ),
    ])
}

fn encode_track(t: &Track) -> J {
    J::obj(vec![
        ("id", id(t.id)),
        (
            "kind",
            text(match t.kind {
                TrackKind::Video => "video",
                TrackKind::Audio => "audio",
            }),
        ),
        ("name", text(&t.name)),
        ("muted", J::Bool(t.muted)),
        ("solo", J::Bool(t.solo)),
        ("locked", J::Bool(t.locked)),
        ("clips", J::Arr(t.clips.iter().map(encode_clip).collect())),
        (
            "transitions",
            J::Arr(
                t.transitions
                    .iter()
                    .map(|x| {
                        J::obj(vec![
                            ("id", id(x.id)),
                            ("kind", text("dissolve")),
                            ("from_clip", id(x.from_clip)),
                            ("to_clip", id(x.to_clip)),
                            ("duration", rational(x.duration)),
                        ])
                    })
                    .collect(),
            ),
        ),
    ])
}

fn encode_clip(c: &Clip) -> J {
    J::obj(vec![
        ("id", id(c.id)),
        ("media", id(c.media)),
        ("start", rational(c.start)),
        ("source_in", rational(c.source_in)),
        ("duration", rational(c.duration)),
        ("gain_db", encode_param(&Param::Float(c.gain_db.clone()))),
        (
            "graph",
            J::obj(vec![
                (
                    "nodes",
                    J::Arr(
                        c.graph
                            .nodes
                            .iter()
                            .map(|n| {
                                J::obj(vec![
                                    ("id", id(n.id)),
                                    ("kind", text(&n.kind)),
                                    ("enabled", J::Bool(n.enabled)),
                                    (
                                        "params",
                                        // BTreeMap<String, _> iterates in byte order, which for
                                        // UTF-8 is Unicode code point order.
                                        J::Obj(
                                            n.params
                                                .iter()
                                                .map(|(k, v)| (k.clone(), encode_param(v)))
                                                .collect(),
                                        ),
                                    ),
                                ])
                            })
                            .collect(),
                    ),
                ),
                (
                    "connections",
                    J::Arr(
                        c.graph
                            .connections
                            .iter()
                            .map(|x| {
                                J::obj(vec![
                                    ("from", id(x.from)),
                                    ("to", id(x.to)),
                                    ("input", J::Int(x.input.into())),
                                ])
                            })
                            .collect(),
                    ),
                ),
                ("output", c.graph.output.map_or(J::Null, id)),
            ]),
        ),
    ])
}

fn encode_param(p: &Param) -> J {
    match p {
        Param::Float(curve) if curve.keys().is_empty() => J::obj(vec![
            ("type", text("float")),
            ("value", J::Real(curve.default_value())),
        ]),
        Param::Float(curve) => J::obj(vec![
            ("type", text("float")),
            (
                "curve",
                J::obj(vec![
                    ("default", J::Real(curve.default_value())),
                    (
                        "keys",
                        J::Arr(curve.keys().iter().map(encode_key).collect()),
                    ),
                ]),
            ),
        ]),
        Param::Int(v) => J::obj(vec![("type", text("int")), ("value", J::Int(*v as i128))]),
        Param::Bool(v) => J::obj(vec![("type", text("bool")), ("value", J::Bool(*v))]),
        Param::Text(v) => J::obj(vec![("type", text("text")), ("value", text(v))]),
    }
}

fn encode_key(k: &Keyframe) -> J {
    let mut fields = vec![("time", rational(k.time)), ("value", J::Real(k.value))];
    match k.interpolation {
        Interpolation::Linear => fields.push(("interpolation", text("linear"))),
        Interpolation::Hold => fields.push(("interpolation", text("hold"))),
        Interpolation::Bezier {
            out_x,
            out_y,
            in_x,
            in_y,
        } => {
            fields.push(("interpolation", text("bezier")));
            fields.push((
                "handles",
                J::Arr(
                    [out_x, out_y, in_x, in_y]
                        .into_iter()
                        .map(J::Real)
                        .collect(),
                ),
            ));
        }
    }
    J::obj(fields)
}

fn encode_history(h: &History) -> J {
    let patch = |ops: &[PatchOp]| {
        J::Arr(
            ops.iter()
                .map(|op| {
                    let kind = match op.op {
                        PatchKind::Add => "add",
                        PatchKind::Remove => "remove",
                        PatchKind::Replace => "replace",
                    };
                    let mut fields = vec![("op", text(kind)), ("path", text(&op.path))];
                    if let Some(v) = &op.value {
                        fields.push(("value", value_to_j(v)));
                    }
                    J::obj(fields)
                })
                .collect(),
        )
    };
    J::obj(vec![
        ("position", J::Int(h.position as i128)),
        (
            "entries",
            J::Arr(
                h.entries
                    .iter()
                    .map(|e| {
                        J::obj(vec![
                            ("label", text(&e.label)),
                            (
                                "author",
                                text(match e.author {
                                    Author::User => "user",
                                    Author::Script => "script",
                                    Author::Ai => "ai",
                                }),
                            ),
                            ("forward", patch(&e.forward)),
                            ("backward", patch(&e.backward)),
                        ])
                    })
                    .collect(),
            ),
        ),
    ])
}

/// A parsed JSON value in the canonical encoding: object keys sorted by code point.
fn value_to_j(v: &Value) -> J {
    match v {
        Value::Null => J::Null,
        Value::Bool(b) => J::Bool(*b),
        Value::Number(n) => match (n.as_i64(), n.as_u64()) {
            (Some(i), _) => J::Int(i as i128),
            (_, Some(u)) => J::Int(u as i128),
            _ => J::Real(n.as_f64().unwrap_or(0.0)),
        },
        Value::String(s) => J::Str(s.clone()),
        Value::Array(items) => J::Arr(items.iter().map(value_to_j).collect()),
        Value::Object(map) => {
            let mut fields: Vec<(String, J)> = map
                .iter()
                .map(|(k, v)| (k.clone(), value_to_j(v)))
                .collect();
            fields.sort_by(|a, b| a.0.cmp(&b.0));
            J::Obj(fields)
        }
    }
}

/// The inverse of [`value_to_j`]: integers stay integers and reals stay reals.
fn j_to_value(j: &J) -> Value {
    match j {
        J::Null => Value::Null,
        J::Bool(b) => Value::Bool(*b),
        J::Int(i) => match (i64::try_from(*i), u64::try_from(*i)) {
            (Ok(v), _) => Value::from(v),
            (_, Ok(v)) => Value::from(v),
            _ => Value::Null,
        },
        J::Real(x) => serde_json::Number::from_f64(*x).map_or(Value::Null, Value::Number),
        J::Str(s) => Value::String(s.clone()),
        J::Arr(items) => Value::Array(items.iter().map(j_to_value).collect()),
        J::Obj(fields) => Value::Object(
            fields
                .iter()
                .map(|(k, v)| (k.clone(), j_to_value(v)))
                .collect(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> Settings {
        Settings {
            frame_rate: Rational::new(24000, 1001).unwrap(),
            width: 1920,
            height: 1080,
            sample_rate: 48000,
            working_color_space: "ACEScg".into(),
            output_color_space: "Rec.1886 Rec.709 - Display".into(),
        }
    }

    #[test]
    fn empty_project_round_trips() {
        let p = Project::new("Empty", settings());
        let text = p.to_json().unwrap();
        assert_eq!(Project::from_json(&text).unwrap(), p);
        assert_eq!(Project::from_json(&text).unwrap().to_json().unwrap(), text);
    }

    #[test]
    fn migration_chain_runs_each_step_once_in_order() {
        fn bump(mut v: Value) -> Result<Value, LoadError> {
            let n = v["steps"].as_u64().unwrap_or(0);
            v["steps"] = Value::from(n * 10 + 1);
            Ok(v)
        }
        let chain: &[Migration] = &[bump, bump];
        let v = run_migrations(serde_json::json!({}), 1, chain).unwrap();
        assert_eq!(v["steps"], 11);
        let v = run_migrations(serde_json::json!({}), 2, chain).unwrap();
        assert_eq!(v["steps"], 1);
        assert_eq!(
            run_migrations(serde_json::json!({}), 3, chain).unwrap(),
            serde_json::json!({})
        );
        assert_eq!(
            run_migrations(serde_json::json!({}), 0, chain),
            Err(LoadError::UnsupportedVersion { found: 0 })
        );
    }
}
