#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROTO_ROOT="${1:-${SCRIPT_DIR}/../protos}"
OUT_DIR="${SCRIPT_DIR}/src/enactr/proto"

rm -rf "${OUT_DIR}"
mkdir -p "${OUT_DIR}"

protoc \
  -I "${PROTO_ROOT}" \
  --python_out="${OUT_DIR}" \
  --pyi_out="${OUT_DIR}" \
  "${PROTO_ROOT}/enactr/v1/common.proto" \
  "${PROTO_ROOT}/enactr/v1/flow.proto" \
  "${PROTO_ROOT}/enactr/v1/run.proto" \
  "${PROTO_ROOT}/enactr/v1/metadata.proto" \
  "${PROTO_ROOT}/enactr/v1/secret.proto" \
  "${PROTO_ROOT}/enactr/v1/variable.proto" \
  "${PROTO_ROOT}/enactr/runtime/v1/action_context.proto"

touch \
  "${OUT_DIR}/__init__.py" \
  "${OUT_DIR}/enactr/__init__.py" \
  "${OUT_DIR}/enactr/v1/__init__.py" \
  "${OUT_DIR}/enactr/runtime/__init__.py" \
  "${OUT_DIR}/enactr/runtime/v1/__init__.py"

python3 - "${OUT_DIR}" <<'PY'
import pathlib
import re
import sys

root = pathlib.Path(sys.argv[1])
pattern = re.compile(r"^from enactr\.(v1|runtime\.v1) import ", re.MULTILINE)
for path in sorted(root.rglob("*_pb2.py*")):
    text = path.read_text(encoding="utf-8")
    updated = pattern.sub(r"from enactr.proto.enactr.\1 import ", text)
    if updated != text:
        path.write_text(updated, encoding="utf-8")
PY

echo "Generated Python protobuf bindings into ${OUT_DIR}"
