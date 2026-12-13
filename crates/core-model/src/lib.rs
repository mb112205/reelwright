//! Project document: typed model, stable IDs, rational time, parameters, schema and migrations.
//!
//! M1 build step 2 so far: exact rational time ([`time`]), keyframe curves ([`keyframe`]) and the
//! project document with canonical JSON save/load ([`project`], format: `docs/format/project-v1.md`).

mod canonical;
pub mod keyframe;
pub mod project;
pub mod time;
