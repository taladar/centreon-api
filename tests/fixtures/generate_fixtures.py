#!/usr/bin/env python3
"""Generate canned JSON response fixtures from the Centreon OpenAPI spec.

The Centreon web REST API is described by an OpenAPI document at
``centreon/doc/API/centreon-api.yaml`` in the github.com/centreon/centreon
repository, with many path items and schemas split out into file-relative
``$ref`` YAML files next to it. This script resolves the 200-response schema
of every endpoint implemented by this crate and synthesizes an example JSON
response body from the ``example`` values in the spec, falling back to enum
first values and type defaults where the spec provides no example.

The generated fixtures are committed; ``cargo test`` deserializes them
through the real response types without any network access. Re-run this
script to regenerate them against a newer spec version:

    python3 tests/fixtures/generate_fixtures.py --branch dev-24.10.x

Spec files are downloaded on demand from raw.githubusercontent.com into a
local cache directory (``--spec-cache``, default ``/tmp/centreon-api-spec``)
so repeated runs are offline.
"""

import argparse
import json
import pathlib
import sys
import urllib.request

import yaml

RAW_BASE = (
    "https://raw.githubusercontent.com/centreon/centreon/{branch}/centreon/doc/API"
)

#: fixture name -> (path in the spec, method, HTTP status of the response)
TARGETS = {
    "login": ("/login", "post", "200"),
    "logout": ("/logout", "get", "200"),
    "platform_versions": ("/platform/versions", "get", "200"),
    "monitoring_resources": ("/monitoring/resources", "get", "200"),
    "monitoring_acknowledgements": ("/monitoring/acknowledgements", "get", "200"),
    "monitoring_downtimes": ("/monitoring/downtimes", "get", "200"),
    "configuration_hosts": ("/configuration/hosts", "get", "200"),
    "configuration_host_groups": ("/configuration/hosts/groups", "get", "200"),
    "configuration_service_groups": ("/configuration/services/groups", "get", "200"),
    "configuration_services": ("/configuration/services", "get", "200"),
}


#: fixture name -> list of (JSON pointer, replacement value)
#:
#: A few example values in the spec are illustrative placeholders that are
#: not valid values of the field's enumeration (e.g. ``"service|host"``
#: showing both possible values at once); they are replaced by one of the
#: real values here.
OVERRIDES = {
    "monitoring_resources": [
        ("/result/0/type", "service"),
        ("/result/0/short_type", "s"),
        ("/result/0/parent/type", "host"),
        ("/result/0/parent/short_type", "h"),
    ],
}


def apply_overrides(fixture_name: str, example):
    """Apply the OVERRIDES entries for a fixture to the synthesized example."""
    for pointer, value in OVERRIDES.get(fixture_name, []):
        parts = pointer.strip("/").split("/")
        node = example
        for part in parts[:-1]:
            node = node[int(part)] if isinstance(node, list) else node[part]
        last = parts[-1]
        if isinstance(node, list):
            node[int(last)] = value
        else:
            node[last] = value
    return example


class SpecLoader:
    """Loads (and caches) YAML documents of the spec tree, downloading on demand."""

    def __init__(self, cache_dir: pathlib.Path, branch: str):
        self.cache_dir = cache_dir
        self.branch = branch
        self.docs: dict[str, dict] = {}

    def load(self, rel_path: str) -> dict:
        """Load a spec document by path relative to the spec root."""
        rel_path = str(pathlib.PurePosixPath(rel_path))
        if rel_path in self.docs:
            return self.docs[rel_path]
        local = self.cache_dir / rel_path
        if not local.exists():
            url = f"{RAW_BASE.format(branch=self.branch)}/{rel_path}"
            print(f"downloading {url}", file=sys.stderr)
            local.parent.mkdir(parents=True, exist_ok=True)
            with urllib.request.urlopen(url) as response:
                local.write_bytes(response.read())
        doc = yaml.safe_load(local.read_text())
        self.docs[rel_path] = doc
        return doc


def resolve_pointer(doc: dict, pointer: str):
    """Resolve a JSON pointer like ``/components/schemas/Meta`` in a document."""
    node = doc
    for part in pointer.lstrip("#").strip("/").split("/"):
        part = part.replace("~1", "/").replace("~0", "~")
        node = node[part]
    return node


def resolve_ref(loader: SpecLoader, ref: str, doc_path: str):
    """Resolve a ``$ref`` to (node, path of the document that defines it)."""
    if ref.startswith("#"):
        return resolve_pointer(loader.load(doc_path), ref), doc_path
    file_part, _, pointer = ref.partition("#")
    base_dir = pathlib.PurePosixPath(doc_path).parent
    target = str(base_dir / file_part)
    # normalize ../ components without touching the filesystem
    parts: list[str] = []
    for part in target.split("/"):
        if part == "..":
            parts.pop()
        elif part not in ("", "."):
            parts.append(part)
    target = "/".join(parts)
    node = loader.load(target)
    if pointer:
        node = resolve_pointer(node, pointer)
    return node, target


def merge_examples(base, extra):
    """Merge two synthesized examples, used for ``allOf`` composition."""
    if isinstance(base, dict) and isinstance(extra, dict):
        merged = dict(base)
        for key, value in extra.items():
            merged[key] = (
                merge_examples(merged.get(key), value) if key in merged else value
            )
        return merged
    return extra if extra is not None else base


def synthesize(loader: SpecLoader, schema, doc_path: str, seen: frozenset):
    """Build an example JSON value for a schema from its ``example`` values."""
    if not isinstance(schema, dict):
        return None
    if "$ref" in schema:
        ref = schema["$ref"]
        key = f"{doc_path}::{ref}"
        if key in seen:
            return None
        target, target_path = resolve_ref(loader, ref, doc_path)
        return synthesize(loader, target, target_path, seen | {key})
    if "example" in schema:
        return schema["example"]
    if "allOf" in schema:
        merged = None
        for part in schema["allOf"]:
            merged = merge_examples(merged, synthesize(loader, part, doc_path, seen))
        return merged
    for combinator in ("oneOf", "anyOf"):
        if combinator in schema:
            return synthesize(loader, schema[combinator][0], doc_path, seen)
    if "enum" in schema:
        return schema["enum"][0]
    schema_type = schema.get("type")
    if schema_type == "object" or "properties" in schema:
        return {
            name: synthesize(loader, prop, doc_path, seen)
            for name, prop in schema.get("properties", {}).items()
        }
    if schema_type == "array":
        item = synthesize(loader, schema.get("items", {}), doc_path, seen)
        return [item] if item is not None else []
    if schema_type == "string":
        if schema.get("format") == "date-time":
            return "2023-01-06T12:00:00+01:00"
        return schema.get("default", "string")
    if schema_type == "integer":
        return schema.get("default", 0)
    if schema_type == "number":
        return schema.get("default", 0.0)
    if schema_type == "boolean":
        return schema.get("default", False)
    if schema.get("nullable"):
        return None
    return None


def response_schema(loader: SpecLoader, spec_path: str, method: str, status: str):
    """Look up the response schema of an endpoint, following path-item refs."""
    root = "centreon-api.yaml"
    path_item = loader.load(root)["paths"][spec_path]
    doc_path = root
    if "$ref" in path_item:
        path_item, doc_path = resolve_ref(loader, path_item["$ref"], root)
    operation = path_item[method]
    response = operation["responses"][status]
    if "$ref" in response:
        response, doc_path = resolve_ref(loader, response["$ref"], doc_path)
    return response["content"]["application/json"]["schema"], doc_path


def main() -> int:
    """Generate all fixture files next to this script."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--branch",
        default="dev-24.10.x",
        help="branch of github.com/centreon/centreon to take the spec from",
    )
    parser.add_argument(
        "--spec-cache",
        type=pathlib.Path,
        default=pathlib.Path("/tmp/centreon-api-spec"),
        help="directory the spec files are downloaded into and cached",
    )
    args = parser.parse_args()
    loader = SpecLoader(args.spec_cache / args.branch, args.branch)
    out_dir = pathlib.Path(__file__).parent
    for fixture_name, (spec_path, method, status) in TARGETS.items():
        schema, doc_path = response_schema(loader, spec_path, method, status)
        example = apply_overrides(
            fixture_name, synthesize(loader, schema, doc_path, frozenset())
        )
        out_file = out_dir / f"{fixture_name}.json"
        out_file.write_text(json.dumps(example, indent=2, ensure_ascii=False) + "\n")
        print(f"wrote {out_file}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())
