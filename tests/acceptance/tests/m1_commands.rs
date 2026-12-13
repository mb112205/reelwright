// SPDX-License-Identifier: GPL-3.0-or-later
//! Acceptance tests for the command bus and history (docs/requirements/m1.md,
//! "Build step 2 detail: command bus and history"): the detail rows of
//! M1-CMD-001 and M1-CMD-002, M1-CMD-010 to M1-CMD-015, and every row of the
//! "Commands in this batch" table. History format: "History" in
//! docs/format/project-v1.md.
//!
//! Written blind from the requirement, the format page and decision 0003.
//!
//! Truth sources:
//! - M1-CMD-001/002: the document's own canonical bytes. Before and after
//!   bytes are compared as text; `next_id` and `history` are removed by
//!   cutting their lines out of the canonical layout (the format page fixes
//!   that layout: `next_id` is the third top-level key on its own line,
//!   `history` the last), so the rest is still compared byte for byte.
//! - Effects: the command table, applied by this file to the parsed JSON of
//!   the document before the call.
//! - Outcomes: the definitions of `created`, `changed`, `removed` and
//!   `project_changed`, computed from the parsed documents before and after.
//! - Patches in the saved history: RFC 6902, applied by the small JSON Patch
//!   implementation below.
//! - Schemas: Python `jsonschema` (Draft 2020-12), run by
//!   vectors/check_m1_cmd_schemas.py through `uv`.

// The requirement does not say whether `Bus` methods take `&self` or `&mut self`;
// buses are declared `mut` so the tests compile under either.
#![allow(unused_mut)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use reelwright_core_commands::{Bus, CommandError, MediaProbe, Outcome, ProbedMedia};
use reelwright_core_model::project::{Author, Project};
use reelwright_core_model::time::Rational;
use serde_json::{Value, json};

// ---------------------------------------------------------------------------
// Test media probe
// ---------------------------------------------------------------------------

/// (path, Ok((duration num, den, frame rate num, den)) or Err(message)).
/// Every rational is in lowest terms.
type ProbeRow = (&'static str, Result<(i64, i64, i64, i64), &'static str>);

const PROBES: &[ProbeRow] = &[
    ("/media/new.mov", Ok((90, 1, 24000, 1001))),
    ("/media/long.mov", Ok((120, 1, 25, 1))),
    ("/media/exact.mov", Ok((30, 1, 30000, 1001))),
    ("/media/short.mov", Ok((25, 1, 24, 1))),
    ("/media/tiny.wav", Ok((1001, 48000, 48000, 1))),
    ("C:\\Users\\ed\\clip.MOV", Ok((5, 1, 50, 1))),
    ("relative.wav", Ok((2, 1, 25, 1))),
    ("/a\\b/c d.mov", Ok((7, 2, 24, 1))),
    ("/a/b\\Ünï 🎬.mov", Ok((i64::MAX, 1000, 60000, 1001))),
    ("/media/broken.mov", Err("codec not supported: xyz-42")),
    (
        "/media/missing.mov",
        Err("no such file: /media/missing.mov"),
    ),
];

struct TestProbe;

impl MediaProbe for TestProbe {
    fn probe(&self, path: &str) -> Result<ProbedMedia, String> {
        match PROBES.iter().find(|(p, _)| *p == path) {
            Some((_, Ok((dn, dd, rn, rd)))) => Ok(ProbedMedia {
                duration: rat(*dn, *dd),
                frame_rate: rat(*rn, *rd),
            }),
            Some((_, Err(msg))) => Err(msg.to_string()),
            None => Err(format!("test probe has no file at {path}")),
        }
    }
}

fn probe_row(path: &str) -> (i64, i64, i64, i64) {
    match PROBES.iter().find(|(p, _)| *p == path) {
        Some((_, Ok(v))) => *v,
        _ => panic!("{path} is not a probe success"),
    }
}

fn rat(n: i64, d: i64) -> Rational {
    match Rational::new(n, d) {
        Ok(r) => r,
        Err(_) => panic!("Rational::new({n}, {d})"),
    }
}

/// Canonical rational text of the format page, for values given in lowest terms.
fn rtext(n: i64, d: i64) -> String {
    if d == 1 {
        n.to_string()
    } else {
        format!("{n}/{d}")
    }
}

/// The media name rule of `media.import`: the last component of `path`,
/// after the final `/` or `\`.
fn last_component(path: &str) -> &str {
    match path.rfind(['/', '\\']) {
        Some(i) => &path[i + 1..],
        None => path,
    }
}

// ---------------------------------------------------------------------------
// Canonical-bytes helpers (M1-CMD-001)
// ---------------------------------------------------------------------------

/// Removes the top-level `history` member from canonical text. In the
/// canonical layout it is the last top-level key, on a line starting with
/// two spaces; string contents never hold a raw newline.
fn strip_history(t: &str) -> String {
    assert!(t.ends_with("\n}\n"), "not canonical (no final \"}}\\n\")");
    match t.find("\n  \"history\": ") {
        None => t.to_string(),
        Some(i) => {
            assert_eq!(&t[i - 1..i], ",", "history is not preceded by a comma");
            format!("{}\n}}\n", &t[..i - 1])
        }
    }
}

/// Removes the `  "next_id": N,` line.
fn strip_next_id(t: &str) -> String {
    let start = t.find("\n  \"next_id\": ").expect("no next_id line") + 1;
    let end = start + t[start..].find('\n').expect("next_id line end") + 1;
    format!("{}{}", &t[..start], &t[end..])
}

fn strip_both(t: &str) -> String {
    strip_next_id(&strip_history(t))
}

fn next_id_of(t: &str) -> u64 {
    parse(t)["next_id"].as_u64().expect("next_id")
}

fn parse(t: &str) -> Value {
    serde_json::from_str(t).expect("to_json output is JSON")
}

/// The parsed document without `next_id` and `history`.
fn doc(t: &str) -> Value {
    let mut v = parse(t);
    let o = v.as_object_mut().unwrap();
    o.remove("next_id");
    o.remove("history");
    v
}

fn first_difference(a: &str, b: &str) -> String {
    for (i, (x, y)) in a.lines().zip(b.lines()).enumerate() {
        if x != y {
            return format!("line {}: {x:?} vs {y:?}", i + 1);
        }
    }
    format!("lengths {} vs {}", a.len(), b.len())
}

// ---------------------------------------------------------------------------
// JSON Patch (RFC 6902: add, remove, replace) and JSON Pointer (RFC 6901)
// ---------------------------------------------------------------------------

fn pointer_tokens(p: &str) -> Result<Vec<String>, String> {
    if p.is_empty() {
        return Ok(vec![]);
    }
    if !p.starts_with('/') {
        return Err(format!("pointer {p:?} does not start with /"));
    }
    Ok(p[1..]
        .split('/')
        .map(|t| t.replace("~1", "/").replace("~0", "~"))
        .collect())
}

fn apply_patch(doc: &mut Value, patch: &Value) -> Result<(), String> {
    for op in patch.as_array().ok_or("patch is not a list")? {
        let kind = op["op"].as_str().ok_or("op without \"op\"")?;
        let path = op["path"].as_str().ok_or("op without \"path\"")?;
        let toks = pointer_tokens(path)?;
        if toks
            .first()
            .is_some_and(|t| t == "next_id" || t == "history")
        {
            return Err(format!("patch touches {path}"));
        }
        let (last, parents) = toks
            .split_last()
            .ok_or(format!("{kind} on the whole document"))?;
        let mut cur = &mut *doc;
        for t in parents {
            cur = match cur {
                Value::Object(m) => m.get_mut(t).ok_or(format!("{path}: no {t}"))?,
                Value::Array(a) => {
                    let i: usize = t.parse().map_err(|_| format!("{path}: bad index {t}"))?;
                    a.get_mut(i)
                        .ok_or(format!("{path}: index {i} out of range"))?
                }
                _ => return Err(format!("{path}: cannot descend into a scalar")),
            };
        }
        match kind {
            "add" => {
                let v = op
                    .get("value")
                    .ok_or(format!("{path}: add without value"))?
                    .clone();
                match cur {
                    Value::Object(m) => {
                        m.insert(last.clone(), v);
                    }
                    Value::Array(a) => {
                        if last == "-" {
                            a.push(v);
                        } else {
                            let i: usize =
                                last.parse().map_err(|_| format!("{path}: bad index"))?;
                            if i > a.len() {
                                return Err(format!("{path}: add index out of range"));
                            }
                            a.insert(i, v);
                        }
                    }
                    _ => return Err(format!("{path}: add into a scalar")),
                }
            }
            "remove" => {
                if op.get("value").is_some() {
                    return Err(format!("{path}: remove with a value"));
                }
                match cur {
                    Value::Object(m) => {
                        m.remove(last)
                            .ok_or(format!("{path}: remove of a missing key"))?;
                    }
                    Value::Array(a) => {
                        let i: usize = last.parse().map_err(|_| format!("{path}: bad index"))?;
                        if i >= a.len() {
                            return Err(format!("{path}: remove index out of range"));
                        }
                        a.remove(i);
                    }
                    _ => return Err(format!("{path}: remove from a scalar")),
                }
            }
            "replace" => {
                let v = op
                    .get("value")
                    .ok_or(format!("{path}: replace without value"))?
                    .clone();
                let slot = match cur {
                    Value::Object(m) => m
                        .get_mut(last)
                        .ok_or(format!("{path}: replace of a missing key"))?,
                    Value::Array(a) => {
                        let i: usize = last.parse().map_err(|_| format!("{path}: bad index"))?;
                        a.get_mut(i)
                            .ok_or(format!("{path}: replace index out of range"))?
                    }
                    _ => return Err(format!("{path}: replace in a scalar")),
                };
                *slot = v;
            }
            other => {
                return Err(format!(
                    "{path}: op {other:?} is not add, remove or replace"
                ));
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Outcome truth from the definitions
// ---------------------------------------------------------------------------

#[derive(Debug, PartialEq, Clone, Default)]
struct Out {
    created: Vec<u64>,
    changed: Vec<u64>,
    removed: Vec<u64>,
    project_changed: bool,
}

fn out(o: &Outcome) -> Out {
    Out {
        created: o.created.iter().map(|i| i.0).collect(),
        changed: o.changed.iter().map(|i| i.0).collect(),
        removed: o.removed.iter().map(|i| i.0).collect(),
        project_changed: o.project_changed,
    }
}

fn reverse(o: &Out) -> Out {
    Out {
        created: o.removed.clone(),
        changed: o.changed.clone(),
        removed: o.created.clone(),
        project_changed: o.project_changed,
    }
}

/// Every object with an ID, mapped to its own fields (child object lists
/// removed: a parent whose child list changed is not "changed").
fn objects(d: &Value) -> BTreeMap<u64, Value> {
    fn own(v: &Value) -> Value {
        let mut v = v.clone();
        let o = v.as_object_mut().unwrap();
        for k in ["tracks", "clips", "transitions"] {
            o.remove(k);
        }
        if let Some(g) = o.get_mut("graph").and_then(|g| g.as_object_mut()) {
            g.remove("nodes");
        }
        v
    }
    let mut out = BTreeMap::new();
    let p = &d["project"];
    let mut put = |v: &Value| {
        out.insert(v["id"].as_u64().unwrap(), own(v));
    };
    for m in p["media"].as_array().unwrap() {
        put(m);
    }
    for s in p["sequences"].as_array().unwrap() {
        put(s);
        for t in s["tracks"].as_array().unwrap() {
            put(t);
            for c in t["clips"].as_array().unwrap() {
                put(c);
                for n in c["graph"]["nodes"].as_array().unwrap() {
                    put(n);
                }
            }
            for x in t["transitions"].as_array().unwrap() {
                put(x);
            }
        }
    }
    out
}

fn expected_outcome(before: &Value, after: &Value) -> Out {
    let (a, b) = (objects(before), objects(after));
    Out {
        created: b.keys().filter(|k| !a.contains_key(k)).copied().collect(),
        removed: a.keys().filter(|k| !b.contains_key(k)).copied().collect(),
        changed: a
            .iter()
            .filter(|(k, v)| b.get(k).is_some_and(|w| w != *v))
            .map(|(k, _)| *k)
            .collect(),
        project_changed: before["project"]["name"] != after["project"]["name"]
            || before["project"]["settings"] != after["project"]["settings"],
    }
}

// ---------------------------------------------------------------------------
// Harness
// ---------------------------------------------------------------------------

fn describe(e: &CommandError) -> String {
    #[allow(unreachable_patterns)]
    match e {
        CommandError::UnknownCommand { id } => format!("UnknownCommand({id})"),
        CommandError::InvalidParams { message } => format!("InvalidParams({message})"),
        CommandError::Refused { reason } => format!("Refused({reason})"),
        _ => "<other CommandError>".to_string(),
    }
}

fn author_name(a: &Author) -> &'static str {
    #[allow(unreachable_patterns)]
    match a {
        Author::User => "user",
        Author::Script => "script",
        Author::Ai => "ai",
        _ => "<other>",
    }
}

/// True when the decimal number `id` appears in `text` as a whole number.
fn mentions_id(text: &str, id: u64) -> bool {
    text.split(|c: char| !c.is_ascii_digit())
        .any(|t| t == id.to_string())
}

#[derive(Clone, Copy, Debug)]
enum Want {
    Refused,
    InvalidParams,
    UnknownCommand,
    /// The requirement does not say which error (owner question); any error.
    AnyError,
}

fn vectors_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("vectors")
}

const START: &str = "m1_commands/start.rwproj";

struct H {
    bus: Bus,
    p: Project,
    /// Every call the bus accepted (for M1-CMD-010).
    accepted: Vec<(String, Value)>,
}

struct Done {
    out: Out,
    before: Value,
    after: Value,
}

impl H {
    fn new() -> H {
        let text = std::fs::read_to_string(vectors_dir().join(START)).expect("start.rwproj");
        let p = match Project::from_json(&text) {
            Ok(p) => p,
            Err(_) => panic!("start.rwproj does not load"),
        };
        let h = H {
            bus: Bus::new(Box::new(TestProbe)),
            p,
            accepted: Vec::new(),
        };
        assert!(
            h.text() == text,
            "start.rwproj does not save back byte for byte (M1-MODEL-002)"
        );
        h
    }

    fn text(&self) -> String {
        match self.p.to_json() {
            Ok(t) => t,
            Err(_) => panic!("to_json failed on a project the bus produced"),
        }
    }

    fn entries(&self) -> usize {
        self.p.history.entries.len()
    }

    fn position(&self) -> usize {
        self.p.history.position
    }

    fn raw(&mut self, id: &str, params: Value, author: Author) -> Result<Out, CommandError> {
        self.bus
            .call(&mut self.p, id, params, author)
            .map(|o| out(&o))
    }

    /// A call that must succeed. Checks M1-CMD-001 (undo/redo bytes),
    /// M1-CMD-011 (one labelled entry), M1-CMD-013 (outcome and its reverse)
    /// and the saved patches (RFC 6902), and leaves the call applied.
    fn ok(&mut self, id: &str, params: Value) -> Done {
        self.ok_as(id, params, Author::Script)
    }

    fn ok_as(&mut self, id: &str, params: Value, author: Author) -> Done {
        let want_author = author_name(&author);
        let b0 = self.text();
        let pos0 = self.position();
        let res = self.raw(id, params.clone(), author);
        let o = match res {
            Ok(o) => o,
            Err(e) => panic!("{id} {params}: expected success, got {}", describe(&e)),
        };
        self.accepted.push((id.to_string(), params.clone()));
        let what = format!("{id} {params}");
        self.after_success(&what, id, want_author, &b0, pos0, o)
    }

    fn after_success(
        &mut self,
        what: &str,
        label: &str,
        author: &str,
        b0: &str,
        pos0: usize,
        o: Out,
    ) -> Done {
        let b1 = self.text();
        // M1-CMD-011
        assert_eq!(self.position(), pos0 + 1, "{what}: position after the call");
        assert_eq!(
            self.entries(),
            pos0 + 1,
            "{what}: entries after the call (redo entries dropped)"
        );
        let e = self.p.history.entries.last().unwrap();
        assert_eq!(e.label, label, "{what}: entry label");
        assert_eq!(author_name(&e.author), author, "{what}: entry author");
        // M1-CMD-013
        let (before, after) = (doc(b0), doc(&b1));
        let want = expected_outcome(&before, &after);
        assert_eq!(o, want, "{what}: Outcome");
        // saved patches (format page "History", RFC 6902)
        check_entry_patches(what, b0, &b1);
        // M1-CMD-001: undo
        let u = match self.raw("history.undo", json!({}), Author::User) {
            Ok(u) => u,
            Err(e) => panic!("{what}: history.undo failed: {}", describe(&e)),
        };
        let bu = self.text();
        assert!(
            strip_both(&bu) == strip_both(b0),
            "{what}: undo does not restore the bytes before the call: {}",
            first_difference(&strip_both(&bu), &strip_both(b0))
        );
        assert_eq!(
            next_id_of(&bu),
            next_id_of(&b1),
            "{what}: undo must keep the newer next_id"
        );
        assert_eq!(
            u,
            reverse(&o),
            "{what}: undo Outcome is not the reverse of the call's"
        );
        assert_eq!(
            (self.position(), self.entries()),
            (pos0, pos0 + 1),
            "{what}: undo adds no entry"
        );
        // redo
        let r = match self.raw("history.redo", json!({}), Author::User) {
            Ok(r) => r,
            Err(e) => panic!("{what}: history.redo failed: {}", describe(&e)),
        };
        let br = self.text();
        assert!(
            strip_history(&br) == strip_history(&b1),
            "{what}: redo does not restore the bytes after the call: {}",
            first_difference(&strip_history(&br), &strip_history(&b1))
        );
        assert_eq!(r, o, "{what}: redo Outcome differs from the call's");
        assert_eq!(
            (self.position(), self.entries()),
            (pos0 + 1, pos0 + 1),
            "{what}: redo adds no entry"
        );
        Done {
            out: o,
            before,
            after,
        }
    }

    /// A call that must fail; the project bytes must not change (history included).
    fn fail(&mut self, id: &str, params: Value, want: Want) -> String {
        let b0 = self.text();
        let res = self.raw(id, params.clone(), Author::User);
        let msg = match (&res, want) {
            (Ok(_), _) => panic!("{id} {params}: expected {want:?}, got success"),
            (Err(CommandError::Refused { reason }), Want::Refused | Want::AnyError) => {
                reason.clone()
            }
            (
                Err(CommandError::InvalidParams { message }),
                Want::InvalidParams | Want::AnyError,
            ) => message.clone(),
            (Err(CommandError::UnknownCommand { id }), Want::UnknownCommand | Want::AnyError) => {
                id.clone()
            }
            (Err(e), _) => panic!("{id} {params}: expected {want:?}, got {}", describe(e)),
        };
        let b1 = self.text();
        assert!(
            b1 == b0,
            "{id} {params}: a failed call changed the project: {}",
            first_difference(&b1, &b0)
        );
        msg
    }

    fn next_id(&self) -> u64 {
        next_id_of(&self.text())
    }

    fn undo(&mut self) -> Out {
        match self.raw("history.undo", json!({}), Author::User) {
            Ok(o) => o,
            Err(e) => panic!("history.undo failed: {}", describe(&e)),
        }
    }

    fn redo(&mut self) -> Out {
        match self.raw("history.redo", json!({}), Author::User) {
            Ok(o) => o,
            Err(e) => panic!("history.redo failed: {}", describe(&e)),
        }
    }
}

/// The last applied entry's patches, read from the saved file, turn the
/// document before the call into the one after it and back (RFC 6902).
fn check_entry_patches(what: &str, b0: &str, b1: &str) {
    let saved = parse(b1);
    let h = &saved["history"];
    let pos = h["position"].as_u64().expect("history.position") as usize;
    let entry = &h["entries"][pos - 1];
    let (before, after) = (doc(b0), doc(b1));
    let mut fwd = before.clone();
    if let Err(e) = apply_patch(&mut fwd, &entry["forward"]) {
        panic!("{what}: forward patch does not apply: {e}");
    }
    assert!(
        fwd == after,
        "{what}: forward patch does not give the document after the call"
    );
    let mut back = after.clone();
    if let Err(e) = apply_patch(&mut back, &entry["backward"]) {
        panic!("{what}: backward patch does not apply: {e}");
    }
    assert!(
        back == before,
        "{what}: backward patch does not give the document before the call"
    );
}

fn ids_in(d: &Value) -> BTreeSet<u64> {
    objects(d).keys().copied().collect()
}

fn project_obj(d: &mut Value) -> &mut Value {
    &mut d["project"]
}

fn find_index(list: &Value, id: u64) -> usize {
    list.as_array()
        .unwrap()
        .iter()
        .position(|v| v["id"] == id)
        .expect("id in list")
}

fn seq_mut(d: &mut Value, id: u64) -> &mut Value {
    let i = find_index(&d["project"]["sequences"], id);
    &mut d["project"]["sequences"][i]
}

fn track_location(d: &Value, id: u64) -> (usize, usize) {
    for (si, s) in d["project"]["sequences"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        for (ti, t) in s["tracks"].as_array().unwrap().iter().enumerate() {
            if t["id"] == id {
                return (si, ti);
            }
        }
    }
    panic!("track {id} not found");
}

fn assert_effect(what: &str, done: &Done, expected: &Value) {
    assert!(
        &done.after == expected,
        "{what}: document after the call is not the table's effect.\n got: {}\nwant: {}",
        done.after["project"],
        expected["project"]
    );
}

// ---------------------------------------------------------------------------
// M1-CMD-001 per command row: successes (effect, outcome, undo/redo bytes)
// ---------------------------------------------------------------------------

#[test]
fn m1_cmd_001_project_set_settings_undo_restores_bytes() {
    let mut h = H::new();
    let cases = [
        json!({"name": "Renamed «ü» 🎬\n\"q\"\\"}),
        json!({"frame_rate": "30000/1001", "width": 3840, "height": 2160}),
        json!({"sample_rate": 96000, "working_color_space": "ACES2065-1", "output_color_space": "sRGB"}),
        json!({"name": "", "frame_rate": "25", "width": 1, "height": 1, "sample_rate": 1,
               "working_color_space": "", "output_color_space": "Ünï"}),
    ];
    for params in cases {
        let what = format!("project.set_settings {params}");
        let done = h.ok("project.set_settings", params.clone());
        let mut want = done.before.clone();
        for (k, v) in params.as_object().unwrap() {
            if k == "name" {
                want["project"]["name"] = v.clone();
            } else {
                want["project"]["settings"][k] = v.clone();
            }
        }
        assert_effect(&what, &done, &want);
        assert_eq!(
            done.out,
            Out {
                project_changed: true,
                ..Out::default()
            },
            "{what}"
        );
    }
}

#[test]
fn m1_cmd_001_media_import_undo_restores_bytes() {
    let mut h = H::new();
    for path in [
        "/media/new.mov",
        "/media/tiny.wav",
        "C:\\Users\\ed\\clip.MOV",
        "relative.wav",
        "/a\\b/c d.mov",
        "/a/b\\Ünï 🎬.mov",
        "/media/new.mov", // the same file twice is two media objects
    ] {
        let what = format!("media.import {path}");
        let next = h.next_id();
        let done = h.ok("media.import", json!({"path": path}));
        assert_eq!(done.out.created.len(), 1, "{what}: one created object");
        let id = done.out.created[0];
        assert!(id >= next, "{what}: new ID {id} below next_id {next}");
        let (dn, dd, rn, rd) = probe_row(path);
        let mut want = done.before.clone();
        project_obj(&mut want)["media"]
            .as_array_mut()
            .unwrap()
            .push(json!({
                "id": id, "name": last_component(path), "path": path,
                "duration": rtext(dn, dd), "frame_rate": rtext(rn, rd), "color_space": null
            }));
        assert_effect(&what, &done, &want);
        assert_eq!(
            done.out,
            Out {
                created: vec![id],
                ..Out::default()
            },
            "{what}"
        );
    }
}

#[test]
fn m1_cmd_001_media_relink_undo_restores_bytes() {
    let mut h = H::new();
    // 101 is used up to 30 s (clip 401: 10 + 20); exactly 30 s still fits
    for (media, path) in [
        (101u64, "/media/long.mov"),
        (101, "/media/exact.mov"),
        (103, "/media/tiny.wav"),
        (102, "/a/b\\Ünï 🎬.mov"),
    ] {
        let what = format!("media.relink {media} {path}");
        let done = h.ok("media.relink", json!({"media": media, "path": path}));
        let (dn, dd, rn, rd) = probe_row(path);
        let mut want = done.before.clone();
        let i = find_index(&want["project"]["media"], media);
        let m = &mut want["project"]["media"][i];
        m["path"] = json!(path);
        m["duration"] = json!(rtext(dn, dd));
        m["frame_rate"] = json!(rtext(rn, rd));
        assert_effect(&what, &done, &want);
        assert_eq!(
            done.out,
            Out {
                changed: vec![media],
                ..Out::default()
            },
            "{what}"
        );
    }
}

#[test]
fn m1_cmd_001_media_set_color_space_undo_restores_bytes() {
    let mut h = H::new();
    for (media, cs) in [
        (102u64, json!("Rec.709")),
        (101, Value::Null),
        (103, json!("ünï «x» \u{1b}")),
        (101, json!("")),
    ] {
        let what = format!("media.set_color_space {media} {cs}");
        let done = h.ok(
            "media.set_color_space",
            json!({"media": media, "color_space": cs}),
        );
        let mut want = done.before.clone();
        let i = find_index(&want["project"]["media"], media);
        want["project"]["media"][i]["color_space"] = cs.clone();
        assert_effect(&what, &done, &want);
        assert_eq!(
            done.out,
            Out {
                changed: vec![media],
                ..Out::default()
            },
            "{what}"
        );
    }
}

#[test]
fn m1_cmd_001_media_remove_undo_restores_bytes() {
    let mut h = H::new();
    let done = h.ok("media.remove", json!({"media": 103}));
    let mut want = done.before.clone();
    want["project"]["media"]
        .as_array_mut()
        .unwrap()
        .retain(|m| m["id"] != 103);
    assert_effect("media.remove 103", &done, &want);
    assert_eq!(
        done.out,
        Out {
            removed: vec![103],
            ..Out::default()
        }
    );
    // once its clips' track is gone, 101 can be removed too
    h.ok("track.remove", json!({"track": 301}));
    let done = h.ok("media.remove", json!({"media": 101}));
    assert_eq!(
        done.out,
        Out {
            removed: vec![101],
            ..Out::default()
        }
    );
}

#[test]
fn m1_cmd_001_sequence_create_undo_restores_bytes() {
    let mut h = H::new();
    let cases = [
        json!({"name": "New"}),
        json!({"name": "UHD", "frame_rate": "60000/1001", "width": 3840, "height": 2160}),
        json!({"name": "", "width": 640}),
        json!({"name": "Ünï 🎬", "frame_rate": "25"}),
    ];
    for params in cases {
        let what = format!("sequence.create {params}");
        let done = h.ok("sequence.create", params.clone());
        assert_eq!(done.out.created.len(), 1, "{what}");
        let id = done.out.created[0];
        let s = &done.before["project"]["settings"];
        let pick = |k: &str| params.get(k).cloned().unwrap_or_else(|| s[k].clone());
        let mut want = done.before.clone();
        project_obj(&mut want)["sequences"]
            .as_array_mut()
            .unwrap()
            .push(json!({
                "id": id, "name": params["name"], "frame_rate": pick("frame_rate"),
                "width": pick("width"), "height": pick("height"), "tracks": []
            }));
        assert_effect(&what, &done, &want);
        assert_eq!(
            done.out,
            Out {
                created: vec![id],
                ..Out::default()
            },
            "{what}"
        );
    }
    // defaults follow the project settings at the time of the call
    h.ok(
        "project.set_settings",
        json!({"frame_rate": "50", "width": 2048, "height": 858}),
    );
    let done = h.ok("sequence.create", json!({"name": "After settings"}));
    let id = done.out.created[0];
    let s = done.after["project"]["sequences"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    assert_eq!(
        s,
        json!({"id": id, "name": "After settings", "frame_rate": "50", "width": 2048, "height": 858, "tracks": []})
    );
}

#[test]
fn m1_cmd_001_sequence_set_settings_undo_restores_bytes() {
    let mut h = H::new();
    let cases = [
        (202u64, json!({"name": "Renamed"})),
        (
            201,
            json!({"frame_rate": "25", "width": 1280, "height": 720}),
        ),
        (
            201,
            json!({"name": "Ünï 🎬\t", "frame_rate": "60000/1001", "width": 1, "height": 1}),
        ),
    ];
    for (sq, fields) in cases {
        let mut params = fields.clone();
        params["sequence"] = json!(sq);
        let what = format!("sequence.set_settings {params}");
        let done = h.ok("sequence.set_settings", params);
        let mut want = done.before.clone();
        for (k, v) in fields.as_object().unwrap() {
            seq_mut(&mut want, sq)[k] = v.clone();
        }
        assert_effect(&what, &done, &want);
        assert_eq!(
            done.out,
            Out {
                changed: vec![sq],
                ..Out::default()
            },
            "{what}"
        );
    }
}

/// (sequence, kind, name, index, expected name, expected index)
type TrackAddCase = (
    u64,
    &'static str,
    Option<&'static str>,
    Option<usize>,
    &'static str,
    usize,
);

#[test]
fn m1_cmd_001_track_add_undo_restores_bytes() {
    let mut h = H::new();
    // (sequence, kind, name, index, expected name, expected index)
    let cases: Vec<TrackAddCase> = vec![
        (202, "video", None, None, "V1", 0),
        (202, "audio", None, None, "A1", 1),
        (202, "video", None, Some(0), "V2", 0),
        (202, "audio", None, Some(3), "A2", 3), // index == number of tracks
        (
            202,
            "audio",
            Some("Dialogue «ü»"),
            Some(1),
            "Dialogue «ü»",
            1,
        ),
        (201, "video", None, None, "V3", 3), // 201 has V1, A1 and a video track "Locked"
        (201, "audio", None, Some(0), "A2", 0),
    ];
    for (sq, kind, name, index, want_name, want_index) in cases {
        let mut params = json!({"sequence": sq, "kind": kind});
        if let Some(n) = name {
            params["name"] = json!(n);
        }
        if let Some(i) = index {
            params["index"] = json!(i);
        }
        let what = format!("track.add {params}");
        let done = h.ok("track.add", params);
        assert_eq!(done.out.created.len(), 1, "{what}");
        let id = done.out.created[0];
        let mut want = done.before.clone();
        seq_mut(&mut want, sq)["tracks"]
            .as_array_mut()
            .unwrap()
            .insert(
                want_index,
                json!({"id": id, "kind": kind, "name": want_name, "muted": false, "solo": false,
                   "locked": false, "clips": [], "transitions": []}),
            );
        assert_effect(&what, &done, &want);
        assert_eq!(
            done.out,
            Out {
                created: vec![id],
                ..Out::default()
            },
            "{what}: the sequence is not 'changed'"
        );
    }
}

#[test]
fn m1_cmd_001_track_remove_undo_restores_bytes() {
    let mut h = H::new();
    let done = h.ok("track.remove", json!({"track": 301}));
    let mut want = done.before.clone();
    seq_mut(&mut want, 201)["tracks"]
        .as_array_mut()
        .unwrap()
        .retain(|t| t["id"] != 301);
    assert_effect("track.remove 301", &done, &want);
    // the track with its clips, their nodes and its transition
    assert_eq!(
        done.out,
        Out {
            removed: vec![301, 401, 402, 501, 502, 601],
            ..Out::default()
        }
    );
    let done = h.ok("track.remove", json!({"track": 302}));
    assert_eq!(
        done.out,
        Out {
            removed: vec![302, 403],
            ..Out::default()
        }
    );
    // a locked track can be removed once unlocked
    h.ok("track.set_state", json!({"track": 303, "locked": false}));
    let done = h.ok("track.remove", json!({"track": 303}));
    assert_eq!(
        done.out,
        Out {
            removed: vec![303, 404],
            ..Out::default()
        }
    );
    assert_eq!(done.after["project"]["sequences"][0]["tracks"], json!([]));
}

#[test]
fn m1_cmd_001_track_set_state_undo_restores_bytes() {
    let mut h = H::new();
    let cases = [
        (301u64, json!({"muted": true})),
        (302, json!({"solo": true, "locked": true})),
        (303, json!({"locked": false})), // allowed on a locked track
        (303, json!({"locked": true, "muted": true, "solo": true})),
        (302, json!({"locked": true, "muted": true})), // allowed on a locked track
    ];
    for (track, flags) in cases {
        let mut params = flags.clone();
        params["track"] = json!(track);
        let what = format!("track.set_state {params}");
        let done = h.ok("track.set_state", params);
        let mut want = done.before.clone();
        let (si, ti) = track_location(&want, track);
        for (k, v) in flags.as_object().unwrap() {
            want["project"]["sequences"][si]["tracks"][ti][k] = v.clone();
        }
        assert_effect(&what, &done, &want);
        assert_eq!(
            done.out,
            Out {
                changed: vec![track],
                ..Out::default()
            },
            "{what}"
        );
    }
}

#[test]
fn m1_cmd_001_history_undo_and_redo_restore_bytes_through_a_chain() {
    let mut h = H::new();
    let mut snapshots = vec![h.text()];
    let calls = [
        ("media.import", json!({"path": "/media/new.mov"})),
        ("sequence.create", json!({"name": "S"})),
        ("track.add", json!({"sequence": 201, "kind": "audio"})),
        ("track.remove", json!({"track": 301})),
        ("project.set_settings", json!({"width": 1280})),
    ];
    let n = calls.len();
    for (id, params) in calls {
        h.ok(id, params);
        snapshots.push(h.text());
    }
    for k in (0..n).rev() {
        h.raw("history.undo", json!({}), Author::User)
            .unwrap_or_else(|e| panic!("undo: {}", describe(&e)));
        assert!(
            strip_both(&h.text()) == strip_both(&snapshots[k]),
            "undo to state {k}"
        );
    }
    h.fail("history.undo", json!({}), Want::Refused);
    for (k, snap) in snapshots.iter().enumerate().skip(1) {
        h.raw("history.redo", json!({}), Author::User)
            .unwrap_or_else(|e| panic!("redo: {}", describe(&e)));
        // next_id keeps its newest value, so compare without it
        assert!(
            strip_both(&h.text()) == strip_both(snap),
            "redo to state {k}"
        );
    }
    h.fail("history.redo", json!({}), Want::Refused);
}

// ---------------------------------------------------------------------------
// M1-CMD-001 per command row: refusals and invalid calls leave the bytes unchanged
// ---------------------------------------------------------------------------

#[test]
fn m1_cmd_001_project_set_settings_refusals_leave_bytes_unchanged() {
    let mut h = H::new();
    for p in [
        json!({"width": 0}),
        json!({"height": 0}),
        json!({"sample_rate": 0}),
        json!({"frame_rate": "0"}),
        json!({"frame_rate": "-24"}),
        json!({"name": "ok", "width": 0}), // one bad field refuses the whole call
    ] {
        h.fail("project.set_settings", p, Want::Refused);
    }
    h.fail(
        "project.set_settings",
        json!({"bogus": 1}),
        Want::InvalidParams,
    );
    h.fail(
        "project.set_settings",
        json!({"width": 1920, "colour": "red"}),
        Want::InvalidParams,
    );
    for p in [
        json!({}),
        json!({"width": "1920"}),
        json!({"width": -5}),
        json!({"frame_rate": "48/2"}),
        json!({"frame_rate": 24}),
    ] {
        h.fail("project.set_settings", p, Want::AnyError);
    }
}

#[test]
fn m1_cmd_001_media_import_refusals_leave_bytes_unchanged() {
    let mut h = H::new();
    let r = h.fail(
        "media.import",
        json!({"path": "/media/broken.mov"}),
        Want::Refused,
    );
    assert!(
        r.contains("codec not supported: xyz-42"),
        "reason {r:?} must include the probe's message"
    );
    let r = h.fail(
        "media.import",
        json!({"path": "/media/missing.mov"}),
        Want::Refused,
    );
    assert!(
        r.contains("no such file: /media/missing.mov"),
        "reason {r:?} must include the probe's message"
    );
    h.fail("media.import", json!({}), Want::InvalidParams);
    h.fail(
        "media.import",
        json!({"path": "/media/new.mov", "name": "x"}),
        Want::InvalidParams,
    );
    h.fail("media.import", json!({"path": 5}), Want::AnyError);
    // a failed probe does not use up an ID
    let next = h.next_id();
    let done = h.ok("media.import", json!({"path": "/media/new.mov"}));
    assert!(done.out.created[0] >= next);
}

#[test]
fn m1_cmd_001_media_relink_refusals_leave_bytes_unchanged() {
    let mut h = H::new();
    // clip 401 uses 101 up to 30 s; clips 403 and 404 use 102 up to 30 s
    h.fail(
        "media.relink",
        json!({"media": 101, "path": "/media/short.mov"}),
        Want::Refused,
    );
    h.fail(
        "media.relink",
        json!({"media": 102, "path": "/media/short.mov"}),
        Want::Refused,
    );
    h.fail(
        "media.relink",
        json!({"media": 101, "path": "/media/tiny.wav"}),
        Want::Refused,
    );
    h.fail(
        "media.relink",
        json!({"media": 103, "path": "/media/broken.mov"}),
        Want::Refused,
    );
    h.fail(
        "media.relink",
        json!({"media": 103, "path": "/media/nowhere.mov"}),
        Want::Refused,
    );
    h.fail("media.relink", json!({"media": 103}), Want::InvalidParams);
    h.fail(
        "media.relink",
        json!({"path": "/media/long.mov"}),
        Want::InvalidParams,
    );
    h.fail(
        "media.relink",
        json!({"media": 103, "path": "/media/long.mov", "keep": true}),
        Want::InvalidParams,
    );
}

#[test]
fn m1_cmd_001_media_set_color_space_refusals_leave_bytes_unchanged() {
    let mut h = H::new();
    h.fail(
        "media.set_color_space",
        json!({"media": 999, "color_space": "Rec.709"}),
        Want::Refused,
    );
    h.fail(
        "media.set_color_space",
        json!({"media": 201, "color_space": "Rec.709"}),
        Want::Refused,
    );
    h.fail(
        "media.set_color_space",
        json!({"media": 101}),
        Want::InvalidParams,
    );
    h.fail(
        "media.set_color_space",
        json!({"color_space": null}),
        Want::InvalidParams,
    );
    h.fail(
        "media.set_color_space",
        json!({"media": 101, "color_space": null, "x": 1}),
        Want::InvalidParams,
    );
    h.fail(
        "media.set_color_space",
        json!({"media": 101, "color_space": 7}),
        Want::AnyError,
    );
}

#[test]
fn m1_cmd_001_media_remove_refusals_leave_bytes_unchanged() {
    let mut h = H::new();
    let r = h.fail("media.remove", json!({"media": 101}), Want::Refused);
    assert!(
        mentions_id(&r, 401) && mentions_id(&r, 402),
        "reason {r:?} must list clips 401 and 402"
    );
    let r = h.fail("media.remove", json!({"media": 102}), Want::Refused);
    assert!(
        mentions_id(&r, 403) && mentions_id(&r, 404),
        "reason {r:?} must list clips 403 and 404"
    );
    h.fail("media.remove", json!({"media": 999}), Want::Refused);
    h.fail("media.remove", json!({"media": 401}), Want::Refused);
    h.fail("media.remove", json!({}), Want::InvalidParams);
    h.fail(
        "media.remove",
        json!({"media": 103, "force": true}),
        Want::InvalidParams,
    );
    // still refused when the only user is on a locked track (clip 404 uses 102)
    h.ok("track.remove", json!({"track": 302}));
    let r = h.fail("media.remove", json!({"media": 102}), Want::Refused);
    assert!(
        mentions_id(&r, 404) && !mentions_id(&r, 403),
        "reason {r:?} must list clip 404 only"
    );
}

#[test]
fn m1_cmd_001_sequence_create_refusals_leave_bytes_unchanged() {
    let mut h = H::new();
    h.fail("sequence.create", json!({}), Want::InvalidParams);
    h.fail(
        "sequence.create",
        json!({"frame_rate": "25"}),
        Want::InvalidParams,
    );
    h.fail(
        "sequence.create",
        json!({"name": "x", "tracks": []}),
        Want::InvalidParams,
    );
    for p in [
        json!({"name": "x", "width": 0}),
        json!({"name": "x", "frame_rate": "0"}),
        json!({"name": "x", "height": -1}),
    ] {
        h.fail("sequence.create", p, Want::AnyError);
    }
}

#[test]
fn m1_cmd_001_sequence_set_settings_refusals_leave_bytes_unchanged() {
    let mut h = H::new();
    h.fail(
        "sequence.set_settings",
        json!({"sequence": 201, "width": 0}),
        Want::Refused,
    );
    h.fail(
        "sequence.set_settings",
        json!({"sequence": 201, "height": 0}),
        Want::Refused,
    );
    h.fail(
        "sequence.set_settings",
        json!({"sequence": 201, "frame_rate": "-25"}),
        Want::Refused,
    );
    h.fail(
        "sequence.set_settings",
        json!({"sequence": 999, "name": "x"}),
        Want::Refused,
    );
    h.fail(
        "sequence.set_settings",
        json!({"sequence": 101, "name": "x"}),
        Want::Refused,
    );
    h.fail(
        "sequence.set_settings",
        json!({"name": "x"}),
        Want::InvalidParams,
    );
    h.fail(
        "sequence.set_settings",
        json!({"sequence": 201, "tracks": []}),
        Want::InvalidParams,
    );
    h.fail(
        "sequence.set_settings",
        json!({"sequence": 201}),
        Want::AnyError,
    );
}

#[test]
fn m1_cmd_001_track_add_refusals_leave_bytes_unchanged() {
    let mut h = H::new();
    // 201 has 3 tracks, 202 none
    h.fail(
        "track.add",
        json!({"sequence": 201, "kind": "video", "index": 4}),
        Want::Refused,
    );
    h.fail(
        "track.add",
        json!({"sequence": 202, "kind": "audio", "index": 1}),
        Want::Refused,
    );
    h.fail(
        "track.add",
        json!({"sequence": 202, "kind": "audio", "index": 1000000}),
        Want::Refused,
    );
    h.fail(
        "track.add",
        json!({"sequence": 999, "kind": "video"}),
        Want::Refused,
    );
    h.fail(
        "track.add",
        json!({"sequence": 301, "kind": "video"}),
        Want::Refused,
    );
    h.fail("track.add", json!({"sequence": 201}), Want::InvalidParams);
    h.fail("track.add", json!({"kind": "video"}), Want::InvalidParams);
    h.fail(
        "track.add",
        json!({"sequence": 201, "kind": "video", "locked": true}),
        Want::InvalidParams,
    );
    for p in [
        json!({"sequence": 201, "kind": "subtitle"}),
        json!({"sequence": 201, "kind": "video", "index": -1}),
    ] {
        h.fail("track.add", p, Want::AnyError);
    }
}

#[test]
fn m1_cmd_001_track_remove_refusals_leave_bytes_unchanged() {
    let mut h = H::new();
    h.fail("track.remove", json!({"track": 303}), Want::Refused); // locked
    h.fail("track.remove", json!({"track": 999}), Want::Refused);
    h.fail("track.remove", json!({"track": 201}), Want::Refused);
    h.fail("track.remove", json!({}), Want::InvalidParams);
    h.fail(
        "track.remove",
        json!({"track": 301, "keep_clips": true}),
        Want::InvalidParams,
    );
}

#[test]
fn m1_cmd_001_track_set_state_refusals_leave_bytes_unchanged() {
    let mut h = H::new();
    h.fail(
        "track.set_state",
        json!({"track": 999, "muted": true}),
        Want::Refused,
    );
    h.fail(
        "track.set_state",
        json!({"track": 401, "muted": true}),
        Want::Refused,
    );
    h.fail(
        "track.set_state",
        json!({"muted": true}),
        Want::InvalidParams,
    );
    h.fail(
        "track.set_state",
        json!({"track": 301, "name": "x"}),
        Want::InvalidParams,
    );
    h.fail("track.set_state", json!({"track": 301}), Want::AnyError);
    h.fail(
        "track.set_state",
        json!({"track": 301, "muted": "yes"}),
        Want::AnyError,
    );
}

#[test]
fn m1_cmd_001_history_undo_redo_refusals_leave_bytes_unchanged() {
    let mut h = H::new();
    h.fail("history.undo", json!({}), Want::Refused);
    h.fail("history.redo", json!({}), Want::Refused);
    h.fail("history.undo", json!({"steps": 2}), Want::InvalidParams);
    h.ok("sequence.create", json!({"name": "x"}));
    h.fail("history.redo", json!({}), Want::Refused);
    h.fail("history.redo", json!({"x": 1}), Want::InvalidParams);
}

#[test]
fn m1_cmd_001_unknown_command_leaves_bytes_unchanged() {
    let mut h = H::new();
    let id = h.fail("clip.teleport", json!({}), Want::UnknownCommand);
    assert_eq!(id, "clip.teleport");
    h.fail("", json!({}), Want::UnknownCommand);
    h.fail(
        "Track.Add",
        json!({"sequence": 201, "kind": "video"}),
        Want::UnknownCommand,
    );
}

// ---------------------------------------------------------------------------
// M1-CMD-001: long deterministic random sequence
// ---------------------------------------------------------------------------

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn coin(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
    fn pick<T: Copy>(&mut self, xs: &[T]) -> T {
        xs[self.below(xs.len())]
    }
}

const NAMES: &[&str] = &[
    "",
    "Cut",
    "Ünï «ü» 🎬",
    "quote \" and \\",
    "tab\tnew\nline",
    "\u{1b}[0m",
];
const RATES: &[&str] = &[
    "24000/1001",
    "25",
    "30000/1001",
    "50",
    "60000/1001",
    "24",
    "0",
    "-24",
];
const SIZES: &[i64] = &[1, 2, 640, 1280, 1920, 3840, 0];

/// One random call: (command, params). About a fifth are expected to be refused.
fn random_call(rng: &mut Rng, d: &Value) -> (String, Value) {
    let p = &d["project"];
    let media: Vec<u64> = p["media"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["id"].as_u64().unwrap())
        .collect();
    let seqs: Vec<(u64, usize)> = p["sequences"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            (
                s["id"].as_u64().unwrap(),
                s["tracks"].as_array().unwrap().len(),
            )
        })
        .collect();
    let tracks: Vec<u64> = p["sequences"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| {
            s["tracks"]
                .as_array()
                .unwrap()
                .iter()
                .map(|t| t["id"].as_u64().unwrap())
        })
        .collect();
    let any_id = |rng: &mut Rng, xs: &[u64]| -> u64 {
        if xs.is_empty() || rng.coin(8) {
            rng.pick(&[999_999u64, 201, 301, 101, 401])
        } else {
            rng.pick(xs)
        }
    };
    let paths: Vec<&str> = PROBES
        .iter()
        .map(|(p, _)| *p)
        .chain(["/media/unknown.mov"])
        .collect();
    let mut obj = serde_json::Map::new();
    let id = match rng.below(14) {
        0 => {
            for k in [
                "name",
                "frame_rate",
                "width",
                "height",
                "sample_rate",
                "working_color_space",
                "output_color_space",
            ] {
                if rng.coin(35) {
                    let v = match k {
                        "name" | "working_color_space" | "output_color_space" => {
                            json!(rng.pick(NAMES))
                        }
                        "frame_rate" => json!(rng.pick(RATES)),
                        "sample_rate" => json!(rng.pick(&[48000i64, 44100, 96000, 0])),
                        _ => json!(rng.pick(SIZES)),
                    };
                    obj.insert(k.into(), v);
                }
            }
            if obj.is_empty() {
                obj.insert("name".into(), json!(rng.pick(NAMES)));
            }
            "project.set_settings"
        }
        1 | 2 => {
            obj.insert("path".into(), json!(rng.pick(&paths)));
            "media.import"
        }
        3 => {
            obj.insert("media".into(), json!(any_id(rng, &media)));
            obj.insert("path".into(), json!(rng.pick(&paths)));
            "media.relink"
        }
        4 => {
            obj.insert("media".into(), json!(any_id(rng, &media)));
            let cs = if rng.coin(30) {
                Value::Null
            } else {
                json!(rng.pick(NAMES))
            };
            obj.insert("color_space".into(), cs);
            "media.set_color_space"
        }
        5 => {
            obj.insert("media".into(), json!(any_id(rng, &media)));
            "media.remove"
        }
        6 => {
            obj.insert("name".into(), json!(rng.pick(NAMES)));
            if rng.coin(40) {
                obj.insert("frame_rate".into(), json!(rng.pick(RATES)));
            }
            if rng.coin(40) {
                obj.insert("width".into(), json!(rng.pick(SIZES)));
            }
            if rng.coin(40) {
                obj.insert("height".into(), json!(rng.pick(SIZES)));
            }
            "sequence.create"
        }
        7 => {
            let ids: Vec<u64> = seqs.iter().map(|s| s.0).collect();
            obj.insert("sequence".into(), json!(any_id(rng, &ids)));
            match rng.below(4) {
                0 => obj.insert("name".into(), json!(rng.pick(NAMES))),
                1 => obj.insert("frame_rate".into(), json!(rng.pick(RATES))),
                2 => obj.insert("width".into(), json!(rng.pick(SIZES))),
                _ => obj.insert("height".into(), json!(rng.pick(SIZES))),
            };
            "sequence.set_settings"
        }
        8 | 9 => {
            let (sid, n) = if seqs.is_empty() || rng.coin(5) {
                (999_999, 0)
            } else {
                seqs[rng.below(seqs.len())]
            };
            obj.insert("sequence".into(), json!(sid));
            obj.insert("kind".into(), json!(rng.pick(&["video", "audio"])));
            if rng.coin(30) {
                obj.insert("name".into(), json!(rng.pick(NAMES)));
            }
            if rng.coin(50) {
                obj.insert("index".into(), json!(rng.below(n + 2)));
            }
            "track.add"
        }
        10 => {
            obj.insert("track".into(), json!(any_id(rng, &tracks)));
            "track.remove"
        }
        11 => {
            obj.insert("track".into(), json!(any_id(rng, &tracks)));
            for k in ["muted", "solo", "locked"] {
                if rng.coin(50) {
                    obj.insert(k.into(), json!(rng.coin(50)));
                }
            }
            if obj.len() == 1 {
                obj.insert("locked".into(), json!(rng.coin(30)));
            }
            "track.set_state"
        }
        12 => "history.undo",
        _ => "history.redo",
    };
    (id.to_string(), Value::Object(obj))
}

/// Runs the random sequence, checking after every step: success -> the full
/// M1-CMD-001/011/013 check; failure -> bytes unchanged; undo/redo -> allowed
/// exactly when there is something to undo/redo. Returns the harness.
fn random_run(seed: u64, steps: usize) -> (H, usize, usize) {
    let mut rng = Rng(seed);
    let mut h = H::new();
    let (mut ok, mut refused) = (0, 0);
    for step in 0..steps {
        let d = parse(&h.text());
        if rng.coin(6) {
            // a small batch of random non-history steps
            let mut steps_v = Vec::new();
            while steps_v.len() < 2 + rng.below(2) {
                let (id, p) = random_call(&mut rng, &d);
                if !id.starts_with("history.") {
                    steps_v.push((id, p));
                }
            }
            let b0 = h.text();
            let pos0 = h.position();
            match h
                .bus
                .batch(&mut h.p, "random batch", steps_v.clone(), Author::Ai)
            {
                Ok(o) => {
                    ok += 1;
                    h.accepted.extend(steps_v.iter().cloned());
                    h.after_success(
                        &format!("step {step}: batch {steps_v:?}"),
                        "random batch",
                        "ai",
                        &b0,
                        pos0,
                        out(&o),
                    );
                }
                Err(e) => {
                    refused += 1;
                    assert!(
                        e.step < steps_v.len(),
                        "step {step}: BatchError.step {} out of range",
                        e.step
                    );
                    assert!(
                        h.text() == b0,
                        "step {step}: failed batch changed the project"
                    );
                }
            }
            continue;
        }
        let (id, params) = random_call(&mut rng, &d);
        if id == "history.undo" || id == "history.redo" {
            let can = if id == "history.undo" {
                h.position() > 0
            } else {
                h.position() < h.entries()
            };
            let b0 = h.text();
            let (pos0, n0) = (h.position(), h.entries());
            match h.raw(&id, json!({}), Author::User) {
                Ok(_) => {
                    assert!(can, "step {step}: {id} succeeded with nothing to do");
                    let dp: isize = if id == "history.undo" { -1 } else { 1 };
                    assert_eq!(
                        h.position() as isize,
                        pos0 as isize + dp,
                        "step {step}: {id} position"
                    );
                    assert_eq!(h.entries(), n0, "step {step}: {id} added an entry");
                }
                Err(e) => {
                    assert!(
                        !can,
                        "step {step}: {id} refused with something to do: {}",
                        describe(&e)
                    );
                    assert!(
                        matches!(e, CommandError::Refused { .. }),
                        "step {step}: {id}: {}",
                        describe(&e)
                    );
                    assert!(
                        h.text() == b0,
                        "step {step}: refused {id} changed the project"
                    );
                }
            }
            continue;
        }
        let b0 = h.text();
        let pos0 = h.position();
        match h.raw(&id, params.clone(), Author::Script) {
            Ok(o) => {
                ok += 1;
                h.accepted.push((id.clone(), params.clone()));
                h.after_success(
                    &format!("step {step}: {id} {params}"),
                    &id,
                    "script",
                    &b0,
                    pos0,
                    o,
                );
            }
            Err(e) => {
                refused += 1;
                // generated calls are well-formed; values such as width 0 may be
                // refused or, if a schema bounds them, invalid (owner question)
                assert!(
                    matches!(
                        e,
                        CommandError::Refused { .. } | CommandError::InvalidParams { .. }
                    ),
                    "step {step}: {id} {params}: got {}",
                    describe(&e)
                );
                assert!(
                    h.text() == b0,
                    "step {step}: refused {id} {params} changed the project"
                );
            }
        }
    }
    (h, ok, refused)
}

#[test]
fn m1_cmd_001_random_sequence_keeps_invariant() {
    let (h, ok, refused) = random_run(0x2026_1213_C0DE_0001, 300);
    assert!(
        ok >= 80 && refused >= 20,
        "too few successes ({ok}) or refusals ({refused}) to be meaningful"
    );
    walk_history_after_reopen(h.p, "random run");
}

// ---------------------------------------------------------------------------
// M1-CMD-002: history survives save and reopen
// ---------------------------------------------------------------------------

fn reopen(p: &Project) -> Project {
    let t = match p.to_json() {
        Ok(t) => t,
        Err(_) => panic!("to_json failed"),
    };
    match Project::from_json(&t) {
        Ok(q) => q,
        Err(_) => panic!("a saved project with history does not load"),
    }
}

fn save(p: &Project) -> String {
    match p.to_json() {
        Ok(t) => t,
        Err(_) => panic!("to_json failed"),
    }
}

/// Undo to the start and redo to the end on `p` and on `from_json(to_json(p))`,
/// comparing the two documents after every step.
fn walk_history_after_reopen(p: Project, what: &str) {
    let mut bus_a = Bus::new(Box::new(TestProbe));
    let mut bus_b = Bus::new(Box::new(TestProbe));
    let mut a = p;
    let mut b = reopen(&a);
    assert!(save(&b) == save(&a), "{what}: reopen changed the bytes");
    let start = a.history.position;
    let n = a.history.entries.len();
    assert!(n > 0, "{what}: no history to walk");
    // to the oldest state
    for k in (0..start).rev() {
        let ra = bus_a.call(&mut a, "history.undo", json!({}), Author::User);
        let rb = bus_b.call(&mut b, "history.undo", json!({}), Author::User);
        assert!(
            ra.is_ok() && rb.is_ok(),
            "{what}: undo to position {k} failed"
        );
        assert!(
            save(&a) == save(&b),
            "{what}: after undo to {k} the reopened project differs"
        );
        assert_eq!(a.history.position, k);
    }
    assert!(
        bus_b
            .call(&mut b, "history.undo", json!({}), Author::User)
            .is_err(),
        "{what}: undo past the start"
    );
    // to the newest state
    for k in 1..=n {
        let ra = bus_a.call(&mut a, "history.redo", json!({}), Author::User);
        let rb = bus_b.call(&mut b, "history.redo", json!({}), Author::User);
        assert!(
            ra.is_ok() && rb.is_ok(),
            "{what}: redo to position {k} failed"
        );
        assert!(
            save(&a) == save(&b),
            "{what}: after redo to {k} the reopened project differs"
        );
        // and a reopen in the middle of the walk keeps working
        if k == n / 2 {
            b = reopen(&b);
        }
    }
    assert!(
        bus_a
            .call(&mut a, "history.redo", json!({}), Author::User)
            .is_err(),
        "{what}: redo past the end"
    );
    // every state reached by replaying the saved forward patches from the
    // oldest state, and back with the backward patches (format page, RFC 6902)
    let saved = parse(&save(&a));
    let entries = saved["history"]["entries"].as_array().unwrap().clone();
    let mut states = Vec::new();
    {
        let mut c = reopen(&a);
        let mut bus = Bus::new(Box::new(TestProbe));
        for _ in 0..n {
            assert!(
                bus.call(&mut c, "history.undo", json!({}), Author::User)
                    .is_ok()
            );
        }
        states.push(doc(&save(&c)));
        for _ in 0..n {
            assert!(
                bus.call(&mut c, "history.redo", json!({}), Author::User)
                    .is_ok()
            );
            states.push(doc(&save(&c)));
        }
    }
    for (k, e) in entries.iter().enumerate() {
        let mut s = states[k].clone();
        apply_patch(&mut s, &e["forward"])
            .unwrap_or_else(|err| panic!("{what}: entry {k} forward: {err}"));
        assert!(
            s == states[k + 1],
            "{what}: entry {k} forward patch does not give state {}",
            k + 1
        );
        let mut s = states[k + 1].clone();
        apply_patch(&mut s, &e["backward"])
            .unwrap_or_else(|err| panic!("{what}: entry {k} backward: {err}"));
        assert!(
            s == states[k],
            "{what}: entry {k} backward patch does not give state {k}"
        );
    }
}

fn scripted_history() -> H {
    let mut h = H::new();
    h.ok_as(
        "media.import",
        json!({"path": "/media/new.mov"}),
        Author::User,
    );
    h.ok_as("sequence.create", json!({"name": "Ünï 🎬"}), Author::Ai);
    h.ok_as(
        "track.add",
        json!({"sequence": 202, "kind": "video", "index": 0}),
        Author::Script,
    );
    h.ok("track.remove", json!({"track": 301}));
    h.ok(
        "media.set_color_space",
        json!({"media": 101, "color_space": "Rec.709"}),
    );
    h.ok(
        "project.set_settings",
        json!({"name": "x\n\"y\"", "width": 1280}),
    );
    let n = h.next_id();
    let steps = vec![
        ("sequence.create".to_string(), json!({"name": "Batch"})),
        (
            "track.add".to_string(),
            json!({"sequence": n, "kind": "audio"}),
        ),
    ];
    let b0 = h.text();
    let pos0 = h.position();
    let o = h
        .bus
        .batch(&mut h.p, "Batch «b»", steps, Author::Ai)
        .unwrap_or_else(|e| panic!("batch: step {} {}", e.step, describe(&e.error)));
    h.after_success("batch", "Batch «b»", "ai", &b0, pos0, out(&o));
    h.ok("media.remove", json!({"media": 103}));
    h.ok(
        "track.set_state",
        json!({"track": 303, "locked": false, "solo": true}),
    );
    h.ok(
        "sequence.set_settings",
        json!({"sequence": 201, "frame_rate": "25"}),
    );
    h.ok(
        "media.relink",
        json!({"media": 102, "path": "/media/long.mov"}),
    );
    // leave two entries undone, so the file holds redo entries too
    h.undo();
    h.undo();
    h
}

#[test]
fn m1_cmd_002_undo_redo_through_every_entry_after_reopen() {
    let h = scripted_history();
    assert_eq!((h.position(), h.entries()), (9, 11));
    walk_history_after_reopen(h.p, "scripted history");
}

/// The saved history follows the format page's "History" section.
#[test]
fn m1_cmd_002_history_in_the_file_follows_the_format() {
    // no entries: no `history` key, bytes as before
    let h0 = H::new();
    assert!(
        !h0.text().contains("\"history\""),
        "a project without history must save without a history key"
    );

    let h = scripted_history();
    let t = h.text();
    let v = parse(&t);
    assert!(v.get("history").is_some());
    // key order in the canonical text: history last, after project
    let (ip, ih) = (
        t.find("\n  \"project\": ").unwrap(),
        t.find("\n  \"history\": ").unwrap(),
    );
    assert!(ip < ih, "history must follow project");
    let hist = &v["history"];
    let hk: BTreeSet<&str> = hist
        .as_object()
        .unwrap()
        .keys()
        .map(|s| s.as_str())
        .collect();
    assert_eq!(hk, BTreeSet::from(["position", "entries"]), "history keys");
    let tail = &t[ih..];
    assert!(
        tail.find("\"position\"").unwrap() < tail.find("\"entries\"").unwrap(),
        "position must come before entries"
    );
    assert_eq!(hist["position"], json!(9));
    let entries = hist["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 11);
    let labels: Vec<&str> = entries
        .iter()
        .map(|e| e["label"].as_str().unwrap())
        .collect();
    assert_eq!(
        labels,
        [
            "media.import",
            "sequence.create",
            "track.add",
            "track.remove",
            "media.set_color_space",
            "project.set_settings",
            "Batch «b»",
            "media.remove",
            "track.set_state",
            "sequence.set_settings",
            "media.relink"
        ]
    );
    let authors: Vec<&str> = entries
        .iter()
        .map(|e| e["author"].as_str().unwrap())
        .collect();
    assert_eq!(&authors[..3], ["user", "ai", "script"]);
    assert_eq!(authors[6], "ai");
    for (k, e) in entries.iter().enumerate() {
        let ek: BTreeSet<&str> = e.as_object().unwrap().keys().map(|s| s.as_str()).collect();
        assert_eq!(
            ek,
            BTreeSet::from(["label", "author", "forward", "backward"]),
            "entry {k} keys"
        );
        for op in e["forward"]
            .as_array()
            .unwrap()
            .iter()
            .chain(e["backward"].as_array().unwrap())
        {
            let kind = op["op"].as_str().unwrap();
            assert!(
                ["add", "remove", "replace"].contains(&kind),
                "entry {k}: op {kind}"
            );
            let path = op["path"].as_str().unwrap();
            assert!(
                path.starts_with("/project"),
                "entry {k}: path {path} outside /project"
            );
            assert_eq!(
                op.get("value").is_some(),
                kind != "remove",
                "entry {k}: value presence for {kind}"
            );
        }
    }
    // the in-memory history matches the file
    assert_eq!(h.p.history.position, 9);
    for (k, e) in h.p.history.entries.iter().enumerate() {
        assert_eq!(e.label, labels[k]);
        assert_eq!(author_name(&e.author), authors[k]);
    }
}

// ---------------------------------------------------------------------------
// M1-CMD-010: command list and parameter schemas
// ---------------------------------------------------------------------------

const COMMANDS: &[&str] = &[
    "history.redo",
    "history.undo",
    "media.import",
    "media.relink",
    "media.remove",
    "media.set_color_space",
    "project.set_settings",
    "sequence.create",
    "sequence.set_settings",
    "track.add",
    "track.remove",
    "track.set_state",
];

/// Required parameters per the command table (`history.*` take none;
/// `*.set_settings`/`set_state` have only "at least one" of their fields).
const REQUIRED: &[(&str, &[&str])] = &[
    ("media.import", &["path"]),
    ("media.relink", &["media", "path"]),
    ("media.set_color_space", &["media", "color_space"]),
    ("media.remove", &["media"]),
    ("sequence.create", &["name"]),
    ("sequence.set_settings", &["sequence"]),
    ("track.add", &["sequence", "kind"]),
    ("track.remove", &["track"]),
    ("track.set_state", &["track"]),
];

#[test]
fn m1_cmd_010_commands_lists_exactly_the_batch() {
    let bus = Bus::new(Box::new(TestProbe));
    let infos = bus.commands();
    let ids: Vec<&str> = infos.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(
        ids, COMMANDS,
        "commands() must list exactly the batch, sorted by id"
    );
    for c in &infos {
        assert!(
            !c.description.trim().is_empty(),
            "{}: empty description",
            c.id
        );
        assert!(
            c.params_schema.is_object(),
            "{}: params_schema is not a JSON object",
            c.id
        );
    }
}

#[test]
fn m1_cmd_010_missing_required_or_unknown_params_are_invalid_params() {
    let mut h = H::new();
    let valid: Vec<(&str, Value)> = vec![
        ("media.import", json!({"path": "/media/new.mov"})),
        (
            "media.relink",
            json!({"media": 103, "path": "/media/long.mov"}),
        ),
        (
            "media.set_color_space",
            json!({"media": 103, "color_space": null}),
        ),
        ("media.remove", json!({"media": 103})),
        ("sequence.create", json!({"name": "x"})),
        (
            "sequence.set_settings",
            json!({"sequence": 202, "name": "x"}),
        ),
        ("track.add", json!({"sequence": 202, "kind": "video"})),
        ("track.remove", json!({"track": 302})),
        ("track.set_state", json!({"track": 302, "muted": true})),
        ("project.set_settings", json!({"name": "x"})),
    ];
    for (id, params) in &valid {
        for (_, req) in REQUIRED.iter().filter(|(c, _)| c == id) {
            for k in *req {
                let mut p = params.clone();
                p.as_object_mut().unwrap().remove(*k);
                h.fail(id, p, Want::InvalidParams);
            }
        }
        let mut p = params.clone();
        p["unknown_parameter"] = json!(1);
        h.fail(id, p, Want::InvalidParams);
    }
    h.fail(
        "history.undo",
        json!({"unknown_parameter": 1}),
        Want::InvalidParams,
    );
    h.fail(
        "history.redo",
        json!({"unknown_parameter": 1}),
        Want::InvalidParams,
    );
}

fn find_uv() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("UV") {
        return Some(PathBuf::from(p));
    }
    for dir in std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect::<Vec<_>>())
        .unwrap_or_default()
    {
        for name in ["uv", "uv.exe"] {
            let c = dir.join(name);
            if c.is_file() {
                return Some(c);
            }
        }
    }
    let brew = PathBuf::from("/opt/homebrew/bin/uv");
    brew.is_file().then_some(brew)
}

/// Writes every schema, every call the bus accepted in the scripted tests and
/// a 300-step random run, and calls with a missing required or an unknown
/// parameter, then checks them with Python `jsonschema` (Draft 2020-12).
#[test]
fn m1_cmd_010_params_schemas_checked_by_python_jsonschema() {
    let bus = Bus::new(Box::new(TestProbe));
    let schemas: serde_json::Map<String, Value> = bus
        .commands()
        .into_iter()
        .map(|c| (c.id.clone(), c.params_schema.clone()))
        .collect();

    let mut accepted = scripted_history().accepted;
    accepted.extend(random_run(0x2026_1213_C0DE_0001, 300).0.accepted);
    accepted.push(("history.undo".into(), json!({})));
    accepted.push(("history.redo".into(), json!({})));
    let mut invalid = Vec::new();
    for id in COMMANDS {
        let sample = accepted
            .iter()
            .find(|(c, _)| c == id)
            .map(|(_, p)| p.clone())
            .unwrap_or_else(|| json!({}));
        let mut p = sample.clone();
        p["unknown_parameter"] = json!(1);
        invalid.push(json!({"id": id, "params": p, "why": "unknown parameter"}));
        for (_, req) in REQUIRED.iter().filter(|(c, _)| c == id) {
            for k in *req {
                let mut p = sample.clone();
                p.as_object_mut().unwrap().remove(*k);
                invalid.push(json!({"id": id, "params": p, "why": format!("missing {k}")}));
            }
        }
    }
    let valid: Vec<Value> = accepted
        .iter()
        .map(|(id, p)| json!({"id": id, "params": p}))
        .collect();
    let data = json!({"schemas": schemas, "valid": valid, "invalid": invalid});
    let file = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("m1_cmd_010_schemas.json");
    std::fs::write(&file, serde_json::to_string_pretty(&data).unwrap()).expect("write schema file");

    let script = vectors_dir().join("check_m1_cmd_schemas.py");
    let uv = find_uv().unwrap_or_else(|| {
        panic!(
            "M1-CMD-010 needs `uv` (set UV=/path/to/uv or put it on PATH) to run: uv run --with jsonschema python3 {} {}",
            script.display(),
            file.display()
        )
    });
    let output = std::process::Command::new(&uv)
        .args(["run", "--no-project", "--with", "jsonschema", "python3"])
        .arg(&script)
        .arg(&file)
        .output()
        .expect("run uv");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "jsonschema check failed (input {}):\n{stdout}\n{stderr}",
        file.display()
    );
    assert!(
        stdout.contains(" 0 failures"),
        "unexpected checker output:\n{stdout}"
    );
}

// ---------------------------------------------------------------------------
// M1-CMD-011: history entries
// ---------------------------------------------------------------------------

#[test]
fn m1_cmd_011_each_call_adds_one_labelled_entry() {
    let mut h = H::new();
    assert_eq!((h.position(), h.entries()), (0, 0));
    let calls = [
        ("sequence.create", json!({"name": "a"}), Author::User),
        (
            "track.add",
            json!({"sequence": 202, "kind": "audio"}),
            Author::Script,
        ),
        (
            "media.set_color_space",
            json!({"media": 102, "color_space": "Rec.709"}),
            Author::Ai,
        ),
        (
            "project.set_settings",
            json!({"sample_rate": 44100}),
            Author::User,
        ),
    ];
    for (k, (id, params, author)) in calls.into_iter().enumerate() {
        let a = author_name(&author);
        h.raw(id, params, author)
            .unwrap_or_else(|e| panic!("{id}: {}", describe(&e)));
        assert_eq!((h.position(), h.entries()), (k + 1, k + 1));
        let e = &h.p.history.entries[k];
        assert_eq!((e.label.as_str(), author_name(&e.author)), (id, a));
    }
}

#[test]
fn m1_cmd_011_new_call_after_undo_drops_redo_entries() {
    let mut h = H::new();
    h.ok("sequence.create", json!({"name": "1"}));
    h.ok("sequence.create", json!({"name": "2"}));
    h.ok("sequence.create", json!({"name": "3"}));
    h.undo();
    h.undo();
    assert_eq!((h.position(), h.entries()), (1, 3));
    h.ok("track.add", json!({"sequence": 202, "kind": "video"}));
    assert_eq!((h.position(), h.entries()), (2, 2));
    let labels: Vec<&str> =
        h.p.history
            .entries
            .iter()
            .map(|e| e.label.as_str())
            .collect();
    assert_eq!(labels, ["sequence.create", "track.add"]);
    h.fail("history.redo", json!({}), Want::Refused);
    let names: Vec<Value> = parse(&h.text())["project"]["sequences"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].clone())
        .collect();
    assert_eq!(names, [json!("Edit"), json!("Empty"), json!("1")]);
}

#[test]
fn m1_cmd_011_undo_redo_add_no_entry_and_are_refused_at_the_ends() {
    let mut h = H::new();
    h.fail("history.undo", json!({}), Want::Refused);
    h.fail("history.redo", json!({}), Want::Refused);
    h.ok("sequence.create", json!({"name": "1"}));
    h.ok("sequence.create", json!({"name": "2"}));
    for (cmd, pos) in [
        ("history.undo", 1),
        ("history.undo", 0),
        ("history.redo", 1),
        ("history.redo", 2),
    ] {
        h.raw(cmd, json!({}), Author::User)
            .unwrap_or_else(|e| panic!("{cmd}: {}", describe(&e)));
        assert_eq!((h.position(), h.entries()), (pos, 2), "{cmd}");
    }
    h.fail("history.redo", json!({}), Want::Refused);
    h.undo();
    h.undo();
    h.fail("history.undo", json!({}), Want::Refused);
    assert_eq!((h.position(), h.entries()), (0, 2));
}

// ---------------------------------------------------------------------------
// M1-CMD-012: batches
// ---------------------------------------------------------------------------

fn steps(v: &[(&str, Value)]) -> Vec<(String, Value)> {
    v.iter().map(|(a, b)| (a.to_string(), b.clone())).collect()
}

fn run_batch_ok(h: &mut H, label: &str, s: Vec<(String, Value)>) -> Done {
    let b0 = h.text();
    let pos0 = h.position();
    let res = h.bus.batch(&mut h.p, label, s.clone(), Author::User);
    let o = match res {
        Ok(o) => out(&o),
        Err(e) => panic!(
            "batch {label}: step {} failed: {}",
            e.step,
            describe(&e.error)
        ),
    };
    h.accepted.extend(s);
    h.after_success(&format!("batch {label}"), label, "user", &b0, pos0, o)
}

#[test]
fn m1_cmd_012_batch_is_one_entry_undone_and_redone_as_one() {
    let mut h = H::new();
    let done = run_batch_ok(
        &mut h,
        "Tidy up",
        steps(&[
            ("media.remove", json!({"media": 103})),
            ("track.set_state", json!({"track": 303, "locked": false})),
            ("track.remove", json!({"track": 303})),
            ("project.set_settings", json!({"name": "Tidy"})),
        ]),
    );
    assert_eq!(h.entries(), 1);
    assert_eq!(
        done.out,
        Out {
            removed: vec![103, 303, 404],
            project_changed: true,
            ..Out::default()
        }
    );
}

#[test]
fn m1_cmd_012_batch_steps_use_objects_created_earlier() {
    let mut h = H::new();
    // IDs are handed out from next_id in order (format page), so the batch
    // can name the objects its earlier steps create.
    let n = h.next_id();
    let done = run_batch_ok(
        &mut h,
        "Assemble «ü»",
        steps(&[
            ("media.import", json!({"path": "/media/new.mov"})),
            ("sequence.create", json!({"name": "Assembly"})),
            ("track.add", json!({"sequence": n + 1, "kind": "video"})),
            (
                "track.add",
                json!({"sequence": n + 1, "kind": "audio", "index": 0}),
            ),
            (
                "media.set_color_space",
                json!({"media": n, "color_space": "Rec.709"}),
            ),
            ("track.set_state", json!({"track": n + 2, "muted": true})),
            (
                "sequence.set_settings",
                json!({"sequence": n + 1, "width": 1280}),
            ),
        ]),
    );
    assert_eq!(done.out.created, vec![n, n + 1, n + 2, n + 3]);
    let s = done.after["project"]["sequences"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    assert_eq!(s["id"], json!(n + 1));
    assert_eq!(s["width"], json!(1280));
    let names: Vec<&str> = s["tracks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["A1", "V1"]);
    assert_eq!(s["tracks"][1]["muted"], json!(true));
    let m = done.after["project"]["media"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    assert_eq!(
        (m["id"].clone(), m["color_space"].clone()),
        (json!(n), json!("Rec.709"))
    );
    // a removal of an object created in the same batch
    let n = h.next_id();
    run_batch_ok(
        &mut h,
        "make and drop",
        steps(&[
            ("sequence.create", json!({"name": "tmp"})),
            ("track.add", json!({"sequence": n, "kind": "video"})),
            ("track.remove", json!({"track": n + 1})),
        ]),
    );
}

fn batch_fail(h: &mut H, s: Vec<(String, Value)>, want_step: usize, want: Want) {
    let b0 = h.text();
    let res = h.bus.batch(&mut h.p, "failing", s.clone(), Author::User);
    match res {
        Ok(_) => panic!("batch {s:?} succeeded; expected step {want_step} to fail"),
        Err(e) => {
            assert_eq!(
                e.step,
                want_step,
                "BatchError.step for {s:?}: {}",
                describe(&e.error)
            );
            let ok = matches!(
                (&e.error, want),
                (CommandError::Refused { .. }, Want::Refused | Want::AnyError)
                    | (
                        CommandError::InvalidParams { .. },
                        Want::InvalidParams | Want::AnyError
                    )
                    | (
                        CommandError::UnknownCommand { .. },
                        Want::UnknownCommand | Want::AnyError
                    )
            );
            assert!(
                ok,
                "batch {s:?}: expected {want:?}, got {}",
                describe(&e.error)
            );
        }
    }
    let b1 = h.text();
    assert!(
        b1 == b0,
        "a failed batch changed the project (next_id and history included): {}",
        first_difference(&b1, &b0)
    );
}

#[test]
fn m1_cmd_012_failing_step_leaves_project_unchanged() {
    let mut h = H::new();
    h.ok("sequence.create", json!({"name": "before"})); // some history first
    let n = h.next_id();
    let ok_steps = [
        ("media.import", json!({"path": "/media/new.mov"})),
        ("sequence.create", json!({"name": "S"})),
        ("track.add", json!({"sequence": n + 1, "kind": "video"})),
    ];
    // a refused step in the middle
    let mut s = steps(&ok_steps);
    s.insert(2, ("track.remove".into(), json!({"track": 303})));
    batch_fail(&mut h, s, 2, Want::Refused);
    // refused at the end, after objects were created
    let mut s = steps(&ok_steps);
    s.push((
        "track.add".into(),
        json!({"sequence": n + 1, "kind": "video", "index": 5}),
    ));
    batch_fail(&mut h, s, 3, Want::Refused);
    // a failed probe, invalid params, an unknown command
    batch_fail(
        &mut h,
        steps(&[
            ("sequence.create", json!({"name": "S"})),
            ("media.import", json!({"path": "/media/broken.mov"})),
        ]),
        1,
        Want::Refused,
    );
    batch_fail(
        &mut h,
        steps(&[("media.import", json!({}))]),
        0,
        Want::InvalidParams,
    );
    batch_fail(
        &mut h,
        steps(&[
            ("sequence.create", json!({"name": "S"})),
            ("sequence.create", json!({"name": "T"})),
            ("clip.teleport", json!({})),
        ]),
        2,
        Want::UnknownCommand,
    );
    // a step using an object a previous step removed
    batch_fail(
        &mut h,
        steps(&[
            ("track.remove", json!({"track": 301})),
            ("track.set_state", json!({"track": 301, "muted": true})),
        ]),
        1,
        Want::Refused,
    );
    // history unchanged and the next call still works
    assert_eq!((h.position(), h.entries()), (1, 1));
    h.ok("sequence.create", json!({"name": "after"}));
}

#[test]
fn m1_cmd_012_undo_and_redo_are_refused_inside_a_batch() {
    let mut h = H::new();
    h.ok("sequence.create", json!({"name": "x"}));
    h.undo();
    // there is something to undo and to redo, but not inside a batch
    batch_fail(
        &mut h,
        steps(&[
            ("sequence.create", json!({"name": "y"})),
            ("history.undo", json!({})),
        ]),
        1,
        Want::Refused,
    );
    batch_fail(
        &mut h,
        steps(&[("history.redo", json!({}))]),
        0,
        Want::Refused,
    );
    h.redo();
    batch_fail(
        &mut h,
        steps(&[("history.undo", json!({}))]),
        0,
        Want::Refused,
    );
}

// ---------------------------------------------------------------------------
// M1-CMD-013: outcomes
// ---------------------------------------------------------------------------

#[test]
fn m1_cmd_013_outcomes_and_undo_reverse_for_every_command() {
    let mut h = H::new();
    // each h.ok checks the outcome against the definitions, the undo outcome
    // against its reverse and the redo outcome against the original
    let cases: Vec<(&str, Value, Out)> = vec![
        (
            "project.set_settings",
            json!({"width": 1280}),
            Out {
                project_changed: true,
                ..Out::default()
            },
        ),
        (
            "media.relink",
            json!({"media": 103, "path": "/media/long.mov"}),
            Out {
                changed: vec![103],
                ..Out::default()
            },
        ),
        (
            "media.set_color_space",
            json!({"media": 103, "color_space": "x"}),
            Out {
                changed: vec![103],
                ..Out::default()
            },
        ),
        (
            "media.remove",
            json!({"media": 103}),
            Out {
                removed: vec![103],
                ..Out::default()
            },
        ),
        (
            "sequence.set_settings",
            json!({"sequence": 201, "name": "n"}),
            Out {
                changed: vec![201],
                ..Out::default()
            },
        ),
        (
            "track.set_state",
            json!({"track": 302, "solo": true}),
            Out {
                changed: vec![302],
                ..Out::default()
            },
        ),
        (
            "track.remove",
            json!({"track": 301}),
            Out {
                removed: vec![301, 401, 402, 501, 502, 601],
                ..Out::default()
            },
        ),
    ];
    for (id, params, want) in cases {
        let done = h.ok(id, params.clone());
        assert_eq!(done.out, want, "{id} {params}");
    }
    for (id, params) in [
        ("media.import", json!({"path": "/media/new.mov"})),
        ("sequence.create", json!({"name": "s"})),
        ("track.add", json!({"sequence": 201, "kind": "video"})),
    ] {
        let done = h.ok(id, params.clone());
        assert_eq!(done.out.created.len(), 1, "{id}");
        assert!(
            done.out.changed.is_empty() && done.out.removed.is_empty() && !done.out.project_changed,
            "{id}"
        );
    }
    // explicit: undo of a creation reports the ID as removed
    let o = h.undo();
    assert_eq!(o.removed.len(), 1);
    assert!(o.created.is_empty());
}

// ---------------------------------------------------------------------------
// M1-CMD-014: undo never makes an ID available again
// ---------------------------------------------------------------------------

#[test]
fn m1_cmd_014_undo_never_reuses_an_id() {
    let mut h = H::new();
    let mut seen = ids_in(&doc(&h.text()));
    let mut last = 0u64;
    for (id, params) in [
        ("sequence.create", json!({"name": "a"})),
        ("media.import", json!({"path": "/media/new.mov"})),
        ("track.add", json!({"sequence": 202, "kind": "video"})),
    ] {
        for _ in 0..3 {
            let next_before = h.next_id();
            let created = h
                .raw(id, params.clone(), Author::User)
                .unwrap_or_else(|e| panic!("{}", describe(&e)))
                .created;
            let new = created[0];
            assert!(
                new > last && !seen.contains(&new),
                "{id}: ID {new} reused (last {last})"
            );
            assert!(new >= next_before);
            seen.insert(new);
            last = new;
            h.undo();
            assert!(
                h.next_id() > new,
                "undo rolled next_id back to {}",
                h.next_id()
            );
        }
    }
    // after reopening too
    let mut q = reopen(&h.p);
    let mut bus = Bus::new(Box::new(TestProbe));
    let o = bus
        .call(
            &mut q,
            "sequence.create",
            json!({"name": "z"}),
            Author::User,
        )
        .unwrap_or_else(|e| panic!("{}", describe(&e)));
    assert!(o.created[0].0 > last);
}

// ---------------------------------------------------------------------------
// M1-CMD-015: missing ID or wrong kind
// ---------------------------------------------------------------------------

#[test]
fn m1_cmd_015_missing_or_wrong_kind_id_is_refused_with_the_id() {
    let mut h = H::new();
    // (command, param name, other params, ids of the wrong kind)
    let cases: Vec<(&str, &str, Value, Vec<u64>)> = vec![
        (
            "media.relink",
            "media",
            json!({"path": "/media/long.mov"}),
            vec![201, 301, 401, 501, 601],
        ),
        (
            "media.set_color_space",
            "media",
            json!({"color_space": null}),
            vec![202, 302, 403, 502],
        ),
        ("media.remove", "media", json!({}), vec![201, 303, 404, 601]),
        (
            "sequence.set_settings",
            "sequence",
            json!({"name": "x"}),
            vec![101, 301, 401, 501, 601],
        ),
        (
            "track.add",
            "sequence",
            json!({"kind": "video"}),
            vec![101, 301, 402, 502, 601],
        ),
        (
            "track.remove",
            "track",
            json!({}),
            vec![101, 201, 401, 501, 601],
        ),
        (
            "track.set_state",
            "track",
            json!({"muted": true}),
            vec![102, 202, 403, 502, 601],
        ),
    ];
    for (cmd, key, rest, wrong) in cases {
        for id in wrong.into_iter().chain([999u64, 700, 7_000_000]) {
            let mut p = rest.clone();
            p[key] = json!(id);
            let r = h.fail(cmd, p.clone(), Want::Refused);
            assert!(
                mentions_id(&r, id),
                "{cmd} {p}: reason {r:?} does not contain {id}"
            );
        }
    }
}
