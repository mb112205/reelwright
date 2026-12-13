# Project file format, schema version 1

A Reelwright project is one UTF-8 JSON file (extension `.rwproj`). It is plain, inspectable data: every object has a stable ID, every time is an exact rational, and the same document always saves to the same bytes.

This page is the contract for `reelwright-core-model` save and load (requirements M1-MODEL-*). Later schema versions add fields through migrations; see "Versions" below.

## Canonical encoding

Saving always writes the canonical encoding. It is byte-for-byte what Python 3 produces with

```python
json.dumps(doc, indent=2, ensure_ascii=False) + "\n"
```

when `doc` is built from dicts whose keys are inserted in the order this page lists them, with these value rules:

| Value | Encoding |
| --- | --- |
| integer (IDs, sizes, counts) | JSON integer |
| real number | the shortest decimal that reads back to the same 64-bit float, as Python's `repr(float)` writes it: `1.0`, `0.1`, `1e-07`, `1e+16`, `-0.0`. Non-finite values cannot be saved. |
| rational (times, durations, rates) | string `"num/den"` in lowest terms with a positive denominator, or `"num"` when the denominator is 1: `"24000/1001"`, `"0"`, `"-3/2"` |
| text | JSON string; only `"`, `\` and control characters below U+0020 are escaped, the way Python's `json` escapes them (`\n`, `\t`, `\u001b`); all other characters are written as UTF-8 |
| absent optional value | `null` |

Key order is the order listed below. The one exception is a node's `params` object, whose keys are sorted by Unicode code point.

## Top level

| Key | Value |
| --- | --- |
| `format` | the string `"reelwright-project"` |
| `schema_version` | integer, `1` for this page |
| `next_id` | integer greater than every ID in the file; the next ID to hand out |
| `project` | the project object |

**IDs** are positive integers, unique across the whole file, whatever kind of object they name. An ID is never reused, even after its object is deleted; `next_id` only grows.

## Objects

**project**: `name` (text), `settings`, `media` (list of media, in the order added), `sequences` (list of sequences, in the order added).

**settings**: `frame_rate` (rational > 0), `width`, `height` (integers > 0), `sample_rate` (integer > 0), `working_color_space`, `output_color_space` (text: OpenColorIO color space names; not checked against a config by the model).

**media**: `id`, `name` (text), `path` (text), `duration` (rational > 0, seconds), `frame_rate` (rational > 0), `color_space` (text, or `null` to detect it from the file).

**sequence**: `id`, `name`, `frame_rate` (rational > 0), `width`, `height` (integers > 0), `tracks` (list, top track last for video).

**track**: `id`, `kind` (`"video"` or `"audio"`), `name`, `muted`, `solo`, `locked` (booleans), `clips` (list sorted by `start`), `transitions` (list sorted by the `start` of their `from_clip`).

**clip**: `id`, `media` (ID of a media object), `start` (rational ≥ 0: where the clip begins in the sequence, seconds), `source_in` (rational ≥ 0: where it begins in the media), `duration` (rational > 0), `gain_db` (a float parameter), `graph`.

A clip must fit in its media: `source_in + duration ≤ media.duration`. Clips on one track must not overlap: each clip starts at or after the end (`start + duration`) of the clip before it.

**transition**: `id`, `kind` (`"dissolve"`), `from_clip`, `to_clip` (IDs of two clips on the same track, where `to_clip` starts exactly at the end of `from_clip`), `duration` (rational > 0, centred on the cut; at most the shorter of the two clips' durations). At most one transition per cut.

**graph**: `nodes` (list, in the order added), `connections` (list sorted by `to`, then `input`), `output` (ID of the node whose result is the clip's image, or `null` for the clip's source unchanged).

**node**: `id`, `kind` (text, a node type and version such as `"core.primaries@1"`), `enabled` (boolean), `params` (object: parameter name → parameter, keys sorted).

**connection**: `from` (node ID), `to` (node ID), `input` (integer ≥ 0, the input slot of `to`). Both nodes are in the same graph; one connection per (`to`, `input`); the connections form no cycle.

**parameter**: one of

| Type | Object |
| --- | --- |
| float, constant | `{"type": "float", "value": <real>}` |
| float, animated | `{"type": "float", "curve": {"default": <real>, "keys": [<key>, ...]}}` |
| integer | `{"type": "int", "value": <integer>}` |
| boolean | `{"type": "bool", "value": <boolean>}` |
| text | `{"type": "text", "value": <text>}` |

**key**: `time` (rational, seconds from the clip's start; may be negative or past the end), `value` (real), `interpolation` (`"linear"`, `"hold"` or `"bezier"`), and for `"bezier"` only, `handles`: `[out_x, out_y, in_x, in_y]` (reals; `out_x` and `in_x` in [0, 1]). Keys are sorted by `time` with no two at the same time. Interpolation follows M1-TIME-014 and M1-TIME-015.

## Loading

Loading accepts exactly the documents this page describes, and rejects everything else with an error that names the JSON path of the problem (such as `project.sequences[0].tracks[1].clips[2].duration`):

- invalid JSON, a missing or unknown key, or a value of the wrong type;
- a rational that is not in lowest terms, has a zero or negative denominator, or does not fit in 64-bit integers;
- any rule above that is broken: duplicate IDs, an ID ≥ `next_id`, a reference to a missing object, overlapping or unsorted clips, a clip past its media's end, a bad transition, a connection cycle, unsorted keys, a Bézier `out_x`/`in_x` outside [0, 1].

## Versions

`schema_version` above the newest version the build knows is refused with a "newer version" error, never read partially. A lower version is upgraded step by step through migrations (version n to n + 1) before it is checked. Version 1 is the first, so no migrations exist yet; versions below 1 are refused.

## Details (proposed, awaiting the owner's confirmation)

These settle points the sections above leave open. They describe what the M1 loader does today.

| Topic | Behaviour |
| --- | --- |
| Path for a rule between two values | the later value: the second of two duplicate IDs; the ID, not `next_id`; the later clip's `start`; the transition's `to_clip`; the second connection to an input; a connection on the cycle |
| Path for a missing key | the key's own path, such as `project.settings.width` |
| Parameter names in paths | written as they are after a dot, unquoted (`params.my gain`); a name containing a dot is ambiguous in a path |
| Rationals | only the canonical text: `"3"` not `"3/1"`, and no `+`, leading zeros, `-0` or spaces |
| Reals | any JSON number is read, including `1` and `1E5`; it is saved in the canonical form, so such a file does not save back byte for byte |
| Layout of loaded files | whitespace, key order and the final newline are free; only saving is canonical. A key repeated in one object is not defined yet |
| Order of `params` keys | not checked on load; always sorted on save |
| Animated float with no keys | refused (`keys` must have at least one key; a constant is written as `value`) |
| Reference to an ID of the wrong kind | refused as a reference to a missing object |
| Which version error wins | `format` is checked first, then `schema_version`, then everything else; a negative or non-integer `schema_version` is `Invalid` at `schema_version` |
| Text | any Unicode text, including the empty string; a lone surrogate escape such as `"\ud800"` is invalid JSON |
| IDs and `next_id` | unsigned 64-bit integers |
| Transition placement | no rule beyond `duration` ≤ the shorter clip |
