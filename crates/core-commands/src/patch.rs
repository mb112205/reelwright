//! JSON Patch (RFC 6902) between two documents, matching list items by object ID, and the
//! structured delta (created, changed, removed objects) between them.

use std::collections::{BTreeSet, HashMap, HashSet};

use reelwright_core_model::project::{Id, PatchKind, PatchOp};
use serde_json::{Map, Value};

/// Top-level keys that patches never touch: undo must not roll back `next_id`.
const UNPATCHED: [&str; 2] = ["next_id", "history"];

fn escape(token: &str) -> String {
    token.replace('~', "~0").replace('/', "~1")
}

fn op(kind: PatchKind, path: String, value: Option<&Value>) -> PatchOp {
    PatchOp {
        op: kind,
        path,
        value: value.cloned(),
    }
}

/// The operations that turn `before` into `after`.
pub(crate) fn diff(before: &Value, after: &Value) -> Vec<PatchOp> {
    let mut ops = Vec::new();
    match (before, after) {
        (Value::Object(a), Value::Object(b)) => diff_object("", a, b, &mut ops, true),
        _ => ops.push(op(PatchKind::Replace, String::new(), Some(after))),
    }
    ops
}

fn diff_value(path: &str, a: &Value, b: &Value, ops: &mut Vec<PatchOp>) {
    if a == b {
        return;
    }
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => diff_object(path, x, y, ops, false),
        (Value::Array(x), Value::Array(y)) => diff_array(path, x, y, ops),
        _ => ops.push(op(PatchKind::Replace, path.to_owned(), Some(b))),
    }
}

fn diff_object(
    path: &str,
    a: &Map<String, Value>,
    b: &Map<String, Value>,
    ops: &mut Vec<PatchOp>,
    top: bool,
) {
    let skip = |k: &str| top && UNPATCHED.contains(&k);
    for (k, v) in a {
        if skip(k) {
            continue;
        }
        let p = format!("{path}/{}", escape(k));
        match b.get(k) {
            None => ops.push(op(PatchKind::Remove, p, None)),
            Some(w) => diff_value(&p, v, w, ops),
        }
    }
    for (k, w) in b {
        if !skip(k) && !a.contains_key(k) {
            ops.push(op(PatchKind::Add, format!("{path}/{}", escape(k)), Some(w)));
        }
    }
}

fn id_of(v: &Value) -> Option<u64> {
    v.as_object()?.get("id")?.as_u64()
}

fn diff_array(path: &str, a: &[Value], b: &[Value], ops: &mut Vec<PatchOp>) {
    let ids_a: Option<Vec<u64>> = a.iter().map(id_of).collect();
    let ids_b: Option<Vec<u64>> = b.iter().map(id_of).collect();
    if let (Some(ia), Some(ib)) = (ids_a, ids_b) {
        let in_a: HashSet<u64> = ia.iter().copied().collect();
        let in_b: HashSet<u64> = ib.iter().copied().collect();
        let common_a: Vec<u64> = ia.iter().copied().filter(|i| in_b.contains(i)).collect();
        let common_b: Vec<u64> = ib.iter().copied().filter(|i| in_a.contains(i)).collect();
        if common_a == common_b {
            // Remove from the end so earlier indices stay valid; then the list holds the common
            // objects in order, and walking `b` inserts new ones at their final index.
            for i in (0..a.len()).rev() {
                if !in_b.contains(&ia[i]) {
                    ops.push(op(PatchKind::Remove, format!("{path}/{i}"), None));
                }
            }
            let by_id: HashMap<u64, &Value> = ia.iter().copied().zip(a).collect();
            for (j, v) in b.iter().enumerate() {
                let p = format!("{path}/{j}");
                match by_id.get(&ib[j]) {
                    Some(old) => diff_value(&p, old, v, ops),
                    None => ops.push(op(PatchKind::Add, p, Some(v))),
                }
            }
            return;
        }
    } else if a.len() == b.len() {
        for (i, (x, y)) in a.iter().zip(b).enumerate() {
            diff_value(&format!("{path}/{i}"), x, y, ops);
        }
        return;
    }
    ops.push(op(
        PatchKind::Replace,
        path.to_owned(),
        Some(&Value::Array(b.to_vec())),
    ));
}

/// Apply `ops` in order. On error the value may be partly changed: apply to a copy.
pub(crate) fn apply(doc: &mut Value, ops: &[PatchOp]) -> Result<(), String> {
    for (n, o) in ops.iter().enumerate() {
        apply_one(doc, o).map_err(|e| format!("operation {n} at {}: {e}", o.path))?;
    }
    Ok(())
}

fn apply_one(doc: &mut Value, o: &PatchOp) -> Result<(), String> {
    let mut tokens: Vec<String> = o
        .path
        .split('/')
        .skip(1)
        .map(|t| t.replace("~1", "/").replace("~0", "~"))
        .collect();
    let Some(last) = tokens.pop() else {
        return Err("cannot patch the whole document".into());
    };
    let mut parent = &mut *doc;
    for t in &tokens {
        parent = match parent {
            Value::Object(m) => m.get_mut(t).ok_or("path not found")?,
            Value::Array(items) => {
                let i: usize = t.parse().map_err(|_| "bad list index")?;
                items.get_mut(i).ok_or("list index out of range")?
            }
            _ => return Err("path goes through a value that is not an object or list".into()),
        };
    }
    let value = || o.value.clone().ok_or("missing value");
    match (parent, o.op) {
        (Value::Object(m), PatchKind::Add) => {
            m.insert(last, value()?);
        }
        (Value::Object(m), PatchKind::Remove) => {
            m.remove(&last).ok_or("key not found")?;
        }
        (Value::Object(m), PatchKind::Replace) => {
            *m.get_mut(&last).ok_or("key not found")? = value()?;
        }
        (Value::Array(items), kind) => {
            let i: usize = last.parse().map_err(|_| "bad list index")?;
            match kind {
                PatchKind::Add if i <= items.len() => items.insert(i, value()?),
                PatchKind::Remove if i < items.len() => {
                    items.remove(i);
                }
                PatchKind::Replace if i < items.len() => items[i] = value()?,
                _ => return Err("list index out of range".into()),
            }
        }
        _ => return Err("parent is not an object or list".into()),
    }
    Ok(())
}

/// What a change did, by object ID.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Outcome {
    /// Objects that exist after but not before, sorted.
    pub created: Vec<Id>,
    /// Objects that exist before and after whose own fields changed, sorted. A parent whose list of
    /// child objects changed is not listed for that.
    pub changed: Vec<Id>,
    /// Objects that exist before but not after, sorted.
    pub removed: Vec<Id>,
    /// The project's `name` or `settings` changed.
    pub project_changed: bool,
}

pub(crate) fn outcome(before: &Value, after: &Value) -> Outcome {
    let (mut a, mut b) = (HashMap::new(), HashMap::new());
    collect_objects(before, &mut a);
    collect_objects(after, &mut b);
    let ids = |m: &HashMap<u64, Value>| m.keys().copied().collect::<BTreeSet<u64>>();
    let (ka, kb) = (ids(&a), ids(&b));
    let project_part = |v: &Value, key: &str| v.get("project").and_then(|p| p.get(key)).cloned();
    Outcome {
        created: kb.difference(&ka).map(|&i| Id(i)).collect(),
        removed: ka.difference(&kb).map(|&i| Id(i)).collect(),
        changed: ka
            .intersection(&kb)
            .filter(|i| a[i] != b[i])
            .map(|&i| Id(i))
            .collect(),
        project_changed: project_part(before, "name") != project_part(after, "name")
            || project_part(before, "settings") != project_part(after, "settings"),
    }
}

/// Every object with an integer `id`, mapped to its own fields (nested ID objects left out).
fn collect_objects(v: &Value, out: &mut HashMap<u64, Value>) {
    match v {
        Value::Object(m) => {
            if let Some(id) = id_of(v) {
                out.insert(id, own_fields(v));
            }
            m.values().for_each(|c| collect_objects(c, out));
        }
        Value::Array(items) => items.iter().for_each(|c| collect_objects(c, out)),
        _ => {}
    }
}

fn own_fields(v: &Value) -> Value {
    match v {
        Value::Object(m) => {
            Value::Object(m.iter().map(|(k, c)| (k.clone(), own_fields(c))).collect())
        }
        Value::Array(items) => Value::Array(
            items
                .iter()
                .filter(|c| id_of(c).is_none())
                .map(own_fields)
                .collect(),
        ),
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn round_trip(a: Value, b: Value) -> usize {
        let fwd = diff(&a, &b);
        let back = diff(&b, &a);
        let mut x = a.clone();
        apply(&mut x, &fwd).unwrap();
        assert_eq!(x, b);
        apply(&mut x, &back).unwrap();
        assert_eq!(x, a);
        fwd.len()
    }

    #[test]
    fn id_lists_patch_by_object() {
        let a = json!({"l": [{"id": 1, "v": 1}, {"id": 2, "v": 2}, {"id": 3, "v": 3}]});
        let b = json!({"l": [{"id": 4, "v": 4}, {"id": 1, "v": 9}, {"id": 3, "v": 3}, {"id": 5}]});
        // remove 2, change 1, add 4 and 5: four operations, no whole-list replace.
        assert_eq!(round_trip(a, b), 4);
    }

    #[test]
    fn reorder_and_other_lists_still_round_trip() {
        round_trip(
            json!({"l": [{"id": 1}, {"id": 2}]}),
            json!({"l": [{"id": 2}, {"id": 1}]}),
        );
        round_trip(json!({"l": [1, 2, 3]}), json!({"l": [1, 5]}));
        round_trip(
            json!({"a/b~c": 1, "x": {"y": null}}),
            json!({"x": {"y": [1]}, "n": "z"}),
        );
    }

    #[test]
    fn next_id_and_history_are_never_patched() {
        let ops = diff(
            &json!({"next_id": 3, "p": 1}),
            &json!({"next_id": 9, "p": 2, "history": {}}),
        );
        assert_eq!(ops.len(), 1);
        assert_eq!(ops[0].path, "/p");
    }
}
