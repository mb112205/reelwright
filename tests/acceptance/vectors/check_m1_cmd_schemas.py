#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Independent check of the command parameter schemas (M1-CMD-010).

Input: a JSON file written by m1_cmd_010_params_schemas_checked_by_python_jsonschema
in tests/acceptance/tests/m1_commands.rs:

  {"schemas": {"<command id>": <params_schema>, ...},
   "valid":   [{"id": ..., "params": {...}}, ...],   # calls the bus accepted
   "invalid": [{"id": ..., "params": {...}, "why": "..."}, ...]}

Checks with the `jsonschema` package (Draft 2020-12, as the requirement states):
every schema is a valid JSON Schema, accepts every valid call and rejects every
invalid one. Prints one line per failure and a summary; exits 1 on failure.

Run: uv run --with jsonschema python3 tests/acceptance/vectors/check_m1_cmd_schemas.py <file>
"""

import json
import sys
from importlib.metadata import version

import jsonschema
from jsonschema import Draft202012Validator


def main(path):
    with open(path, encoding="utf-8") as f:
        data = json.load(f)
    failures = []
    validators = {}
    for cid, schema in data["schemas"].items():
        try:
            Draft202012Validator.check_schema(schema)
        except jsonschema.exceptions.SchemaError as e:
            failures.append(f"{cid}: params_schema is not a valid 2020-12 schema: {e.message}")
            continue
        validators[cid] = Draft202012Validator(schema)
    for call in data["valid"]:
        v = validators.get(call["id"])
        if v is None:
            continue
        errs = sorted(e.message for e in v.iter_errors(call["params"]))
        if errs:
            failures.append(f"{call['id']}: schema rejects valid call {json.dumps(call['params'], ensure_ascii=False)}: {errs[0]}")
    for call in data["invalid"]:
        v = validators.get(call["id"])
        if v is None:
            continue
        if v.is_valid(call["params"]):
            failures.append(f"{call['id']}: schema accepts invalid call ({call['why']}) {json.dumps(call['params'], ensure_ascii=False)}")
    for line in failures:
        print(line)
    print(f"jsonschema {version('jsonschema')}: "
          f"{len(data['schemas'])} schemas, {len(data['valid'])} valid calls, "
          f"{len(data['invalid'])} invalid calls, {len(failures)} failures")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
