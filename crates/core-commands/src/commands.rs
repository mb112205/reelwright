//! The built-in commands. Each one edits the working copy; the bus checks the result and records
//! the undo step.

use reelwright_core_model::project::{Id, Media, Project, Sequence, Track, TrackKind};
use reelwright_core_model::time::Rational;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use crate::{Bus, CommandError, Ctx, invalid_params, refused};

pub(crate) fn register_all(bus: &mut Bus) {
    bus.register(
        "project.set_settings",
        "Set the project's name and default settings. Give at least one field.",
        project_set_settings,
    );
    bus.register(
        "media.import",
        "Add a media file to the project, reading its duration and frame rate from the file.",
        media_import,
    );
    bus.register(
        "media.relink",
        "Point a media object at another file, re-reading its duration and frame rate.",
        media_relink,
    );
    bus.register(
        "media.set_color_space",
        "Set a media object's color space (an OpenColorIO name), or null to detect it from the file.",
        media_set_color_space,
    );
    bus.register(
        "media.remove",
        "Remove a media object that no clip uses.",
        media_remove,
    );
    bus.register(
        "sequence.create",
        "Add an empty sequence; unset settings come from the project.",
        sequence_create,
    );
    bus.register(
        "sequence.set_settings",
        "Set a sequence's name, frame rate or size. Give at least one field.",
        sequence_set_settings,
    );
    bus.register(
        "track.add",
        "Insert a video or audio track into a sequence.",
        track_add,
    );
    bus.register(
        "track.remove",
        "Remove an unlocked track with its clips and transitions.",
        track_remove,
    );
    bus.register(
        "track.set_state",
        "Set a track's muted, solo and locked flags. Give at least one.",
        track_set_state,
    );
    bus.register(UNDO_ID, "Undo the last applied step.", no_op);
    bus.register(REDO_ID, "Redo the next undone step.", no_op);
}

const UNDO_ID: &str = crate::UNDO;
const REDO_ID: &str = crate::REDO;

/// `history.undo` and `history.redo` take no parameters.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct NoParams {}

/// The bus handles undo and redo itself; this only gives them a registry entry and schema.
fn no_op(_: &mut Ctx<'_>, _: NoParams) -> Result<(), CommandError> {
    Err(refused("history commands run only through Bus::call"))
}

pub(crate) fn no_params(params: Value) -> Result<(), CommandError> {
    serde_json::from_value::<NoParams>(params)
        .map(|_| ())
        .map_err(|e| invalid_params(e.to_string()))
}

// ---------------------------------------------------------------------------------------------
// Helpers

/// A rational in the file format's encoding: lowest terms, positive denominator, `"num"` when the
/// denominator is 1, no signs other than a leading `-`, no spaces or leading zeros.
fn rational(field: &str, text: &str) -> Result<Rational, CommandError> {
    let bad = || {
        invalid_params(format!(
            "{field}: expected a rational in lowest terms such as \"24000/1001\" or \"25\", got {text:?}"
        ))
    };
    let value = match text.split_once('/') {
        Some((n, d)) => Rational::new(n.parse().map_err(|_| bad())?, d.parse().map_err(|_| bad())?)
            .map_err(|_| bad())?,
        None => Rational::from_int(text.parse().map_err(|_| bad())?),
    };
    if value.to_string() == text {
        Ok(value)
    } else {
        Err(bad())
    }
}

fn opt_rational(field: &str, text: &Option<String>) -> Result<Option<Rational>, CommandError> {
    text.as_deref().map(|t| rational(field, t)).transpose()
}

fn require_any(fields: &[bool], names: &str) -> Result<(), CommandError> {
    if fields.iter().any(|&f| f) {
        Ok(())
    } else {
        Err(invalid_params(format!("give at least one of {names}")))
    }
}

fn media_mut(project: &mut Project, id: u64) -> Result<&mut Media, CommandError> {
    project
        .media
        .iter_mut()
        .find(|m| m.id == Id(id))
        .ok_or_else(|| refused(format!("no media with ID {id}")))
}

fn sequence_mut(project: &mut Project, id: u64) -> Result<&mut Sequence, CommandError> {
    project
        .sequences
        .iter_mut()
        .find(|s| s.id == Id(id))
        .ok_or_else(|| refused(format!("no sequence with ID {id}")))
}

/// The sequence index and track index of a track.
fn find_track(project: &Project, id: u64) -> Result<(usize, usize), CommandError> {
    project
        .sequences
        .iter()
        .enumerate()
        .find_map(|(si, s)| {
            s.tracks
                .iter()
                .position(|t| t.id == Id(id))
                .map(|ti| (si, ti))
        })
        .ok_or_else(|| refused(format!("no track with ID {id}")))
}

fn track_mut(project: &mut Project, id: u64) -> Result<&mut Track, CommandError> {
    let (si, ti) = find_track(project, id)?;
    Ok(&mut project.sequences[si].tracks[ti])
}

/// IDs of the clips that use a media object, in document order.
fn clips_using(project: &Project, media: Id) -> Vec<(Id, Rational, Rational)> {
    project
        .sequences
        .iter()
        .flat_map(|s| &s.tracks)
        .flat_map(|t| &t.clips)
        .filter(|c| c.media == media)
        .map(|c| (c.id, c.source_in, c.duration))
        .collect()
}

fn list_ids(ids: impl IntoIterator<Item = Id>) -> String {
    ids.into_iter()
        .map(|i| i.0.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

fn probe(ctx: &Ctx<'_>, path: &str) -> Result<crate::ProbedMedia, CommandError> {
    ctx.probe
        .probe(path)
        .map_err(|e| refused(format!("cannot read media {path:?}: {e}")))
}

// ---------------------------------------------------------------------------------------------
// Project and media

/// Project settings to change. Rationals are strings such as "24000/1001".
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ProjectSettingsParams {
    name: Option<String>,
    frame_rate: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    sample_rate: Option<u32>,
    working_color_space: Option<String>,
    output_color_space: Option<String>,
}

fn project_set_settings(ctx: &mut Ctx<'_>, p: ProjectSettingsParams) -> Result<(), CommandError> {
    require_any(
        &[
            p.name.is_some(),
            p.frame_rate.is_some(),
            p.width.is_some(),
            p.height.is_some(),
            p.sample_rate.is_some(),
            p.working_color_space.is_some(),
            p.output_color_space.is_some(),
        ],
        "name, frame_rate, width, height, sample_rate, working_color_space, output_color_space",
    )?;
    let frame_rate = opt_rational("frame_rate", &p.frame_rate)?;
    let project = &mut *ctx.project;
    let s = &mut project.settings;
    if let Some(v) = p.name {
        project.name = v;
    }
    if let Some(v) = frame_rate {
        s.frame_rate = v;
    }
    if let Some(v) = p.width {
        s.width = v;
    }
    if let Some(v) = p.height {
        s.height = v;
    }
    if let Some(v) = p.sample_rate {
        s.sample_rate = v;
    }
    if let Some(v) = p.working_color_space {
        s.working_color_space = v;
    }
    if let Some(v) = p.output_color_space {
        s.output_color_space = v;
    }
    Ok(())
}

/// The file to import.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ImportParams {
    path: String,
}

fn media_import(ctx: &mut Ctx<'_>, p: ImportParams) -> Result<(), CommandError> {
    let probed = probe(ctx, &p.path)?;
    // The last non-empty component: "a/b/" is named "b".
    let name = p
        .path
        .trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(&p.path)
        .to_owned();
    let id = ctx.project.allocate_id();
    ctx.project.media.push(Media {
        id,
        name,
        path: p.path,
        duration: probed.duration,
        frame_rate: probed.frame_rate,
        color_space: None,
    });
    Ok(())
}

/// The media object and its new file.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct RelinkParams {
    media: u64,
    path: String,
}

fn media_relink(ctx: &mut Ctx<'_>, p: RelinkParams) -> Result<(), CommandError> {
    media_mut(ctx.project, p.media)?;
    let probed = probe(ctx, &p.path)?;
    let too_short: Vec<Id> = clips_using(ctx.project, Id(p.media))
        .into_iter()
        .filter(|&(_, source_in, duration)| {
            source_in
                .checked_add(duration)
                .is_ok_and(|end| end > probed.duration)
        })
        .map(|(id, _, _)| id)
        .collect();
    if !too_short.is_empty() {
        return Err(refused(format!(
            "{:?} is {} s long; clips {} of media {} would run past its end",
            p.path,
            probed.duration,
            list_ids(too_short),
            p.media
        )));
    }
    let m = media_mut(ctx.project, p.media)?;
    m.path = p.path;
    m.duration = probed.duration;
    m.frame_rate = probed.frame_rate;
    Ok(())
}

/// The media object, and its color space or null to detect it from the file.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ColorSpaceParams {
    media: u64,
    #[serde(deserialize_with = "required_nullable")]
    #[schemars(required, schema_with = "string_or_null")]
    color_space: Option<String>,
}

/// schemars drops `null` from an `Option` marked required, so spell the schema out.
fn string_or_null(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({ "type": ["string", "null"] })
}

/// Present but possibly null: serde treats a missing `Option` as `None`, which would make the
/// parameter optional.
fn required_nullable<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    Option::<String>::deserialize(d)
}

fn media_set_color_space(ctx: &mut Ctx<'_>, p: ColorSpaceParams) -> Result<(), CommandError> {
    media_mut(ctx.project, p.media)?.color_space = p.color_space;
    Ok(())
}

/// The media object to remove.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct MediaParams {
    media: u64,
}

fn media_remove(ctx: &mut Ctx<'_>, p: MediaParams) -> Result<(), CommandError> {
    media_mut(ctx.project, p.media)?;
    let users = clips_using(ctx.project, Id(p.media));
    if !users.is_empty() {
        return Err(refused(format!(
            "media {} is used by clips {}",
            p.media,
            list_ids(users.into_iter().map(|(id, _, _)| id))
        )));
    }
    ctx.project.media.retain(|m| m.id != Id(p.media));
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Sequences and tracks

/// A new sequence; unset settings come from the project.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct SequenceCreateParams {
    name: String,
    frame_rate: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
}

fn sequence_create(ctx: &mut Ctx<'_>, p: SequenceCreateParams) -> Result<(), CommandError> {
    let frame_rate = opt_rational("frame_rate", &p.frame_rate)?;
    let s = &ctx.project.settings;
    let sequence = Sequence {
        id: Id(0),
        name: p.name,
        frame_rate: frame_rate.unwrap_or(s.frame_rate),
        width: p.width.unwrap_or(s.width),
        height: p.height.unwrap_or(s.height),
        tracks: Vec::new(),
    };
    let id = ctx.project.allocate_id();
    ctx.project.sequences.push(Sequence { id, ..sequence });
    Ok(())
}

/// Sequence settings to change.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct SequenceSettingsParams {
    sequence: u64,
    name: Option<String>,
    frame_rate: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
}

fn sequence_set_settings(ctx: &mut Ctx<'_>, p: SequenceSettingsParams) -> Result<(), CommandError> {
    require_any(
        &[
            p.name.is_some(),
            p.frame_rate.is_some(),
            p.width.is_some(),
            p.height.is_some(),
        ],
        "name, frame_rate, width, height",
    )?;
    let frame_rate = opt_rational("frame_rate", &p.frame_rate)?;
    let s = sequence_mut(ctx.project, p.sequence)?;
    if let Some(v) = p.name {
        s.name = v;
    }
    if let Some(v) = frame_rate {
        s.frame_rate = v;
    }
    if let Some(v) = p.width {
        s.width = v;
    }
    if let Some(v) = p.height {
        s.height = v;
    }
    Ok(())
}

#[derive(Deserialize, JsonSchema, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
enum KindParam {
    Video,
    Audio,
}

/// Where to add a track, and what kind. Default name: V<n> or A<n>.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct TrackAddParams {
    sequence: u64,
    kind: KindParam,
    name: Option<String>,
    index: Option<usize>,
}

fn track_add(ctx: &mut Ctx<'_>, p: TrackAddParams) -> Result<(), CommandError> {
    let kind = match p.kind {
        KindParam::Video => TrackKind::Video,
        KindParam::Audio => TrackKind::Audio,
    };
    let sequence_id = p.sequence;
    let count = sequence_mut(ctx.project, sequence_id)?.tracks.len();
    let index = p.index.unwrap_or(count);
    if index > count {
        return Err(refused(format!(
            "index {index} is past the end: sequence {sequence_id} has {count} tracks"
        )));
    }
    let id = ctx.project.allocate_id();
    let s = sequence_mut(ctx.project, sequence_id)?;
    let same_kind = s.tracks.iter().filter(|t| t.kind == kind).count() + 1;
    let name = p.name.unwrap_or_else(|| {
        let letter = if kind == TrackKind::Video { 'V' } else { 'A' };
        format!("{letter}{same_kind}")
    });
    s.tracks.insert(
        index,
        Track {
            id,
            kind,
            name,
            muted: false,
            solo: false,
            locked: false,
            clips: Vec::new(),
            transitions: Vec::new(),
        },
    );
    Ok(())
}

/// The track to remove.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct TrackParams {
    track: u64,
}

fn track_remove(ctx: &mut Ctx<'_>, p: TrackParams) -> Result<(), CommandError> {
    let (si, ti) = find_track(ctx.project, p.track)?;
    if ctx.project.sequences[si].tracks[ti].locked {
        return Err(refused(format!("track {} is locked", p.track)));
    }
    ctx.project.sequences[si].tracks.remove(ti);
    Ok(())
}

/// Track flags to change.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct TrackStateParams {
    track: u64,
    muted: Option<bool>,
    solo: Option<bool>,
    locked: Option<bool>,
}

fn track_set_state(ctx: &mut Ctx<'_>, p: TrackStateParams) -> Result<(), CommandError> {
    require_any(
        &[p.muted.is_some(), p.solo.is_some(), p.locked.is_some()],
        "muted, solo, locked",
    )?;
    let t = track_mut(ctx.project, p.track)?;
    if let Some(v) = p.muted {
        t.muted = v;
    }
    if let Some(v) = p.solo {
        t.solo = v;
    }
    if let Some(v) = p.locked {
        t.locked = v;
    }
    Ok(())
}
