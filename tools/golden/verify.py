#!/usr/bin/env python3
"""golden data 校验总入口（04-verification.md §3 / §7 的 "python tools/golden/verify.py"）。

职责（只读，不生成任何数据）：
  1. 校验 tests/golden/manifest.json 与磁盘上的文件哈希一致；
  2. 校验 manifest 记录的输入源文件哈希（源被改动而未重生成 golden 时会失败）；
  3. 校验每个 JSON 满足规范化要求（04 §3.3）：键按字典序、无时间戳/路径/主机名；
  4. 校验体积阈值（04 §3.4：单个 golden ≤ 2 MB）。

退出码：0 通过；1 校验失败；2 使用错误。
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
GOLDEN_DIR = REPO_ROOT / "tests" / "golden"
MANIFEST = GOLDEN_DIR / "manifest.json"
MAX_GOLDEN_BYTES = 2 * 1024 * 1024

# 禁止出现在 golden 里的环境相关字段（04 §3.3）。
FORBIDDEN_KEYS = ("timestamp", "date", "hostname", "host", "user", "machine", "cwd")


def fnv1a64(data: bytes) -> str:
    h = 0xCBF29CE484222325
    for b in data:
        h ^= b
        h = (h * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return f"{h:016x}"


def fail(msg: str) -> None:
    print(f"FAIL: {msg}", file=sys.stderr)


def check_json_canonical(path: Path) -> list[str]:
    errors: list[str] = []
    text = path.read_text(encoding="utf-8")
    try:
        data = json.loads(text)
    except json.JSONDecodeError as exc:
        return [f"{path.relative_to(REPO_ROOT)}: 非法 JSON: {exc}"]

    def walk(node, prefix: str) -> None:
        if isinstance(node, dict):
            keys = list(node.keys())
            if keys != sorted(keys):
                errors.append(f"{path.relative_to(REPO_ROOT)}{prefix}: 键未按字典序排列 {keys}")
            for k in keys:
                if k.lower() in FORBIDDEN_KEYS:
                    errors.append(f"{path.relative_to(REPO_ROOT)}{prefix}: 含环境相关键 {k!r}")
                walk(node[k], f"{prefix}.{k}")
        elif isinstance(node, list):
            for i, item in enumerate(node):
                walk(item, f"{prefix}[{i}]")

    walk(data, "")
    return errors


def main() -> int:
    if not MANIFEST.is_file():
        fail(f"缺少 {MANIFEST.relative_to(REPO_ROOT)}（先运行 golden 生成器，见 tests/golden/README.md）")
        return 1

    manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
    errors: list[str] = []

    generator = manifest.get("generator")
    if not generator:
        errors.append("manifest 缺少 generator 字段")

    for entry in manifest.get("files", []):
        rel = entry["path"]
        path = GOLDEN_DIR / rel
        if not path.is_file():
            errors.append(f"manifest 指向的文件不存在: {rel}")
            continue
        data = path.read_bytes()
        if len(data) > MAX_GOLDEN_BYTES:
            errors.append(f"{rel}: 超过体积阈值 {MAX_GOLDEN_BYTES} 字节")
        actual = fnv1a64(data)
        if actual != entry["fnv1a64"]:
            errors.append(f"{rel}: 哈希不匹配（manifest {entry['fnv1a64']} / 实际 {actual}）")
        if path.suffix == ".json":
            errors.extend(check_json_canonical(path))

    for entry in manifest.get("inputs", []):
        rel = entry["path"]
        path = REPO_ROOT / rel
        if not path.is_file():
            errors.append(f"manifest 记录的输入源文件不存在: {rel}")
            continue
        actual = fnv1a64(path.read_bytes())
        if actual != entry["fnv1a64"]:
            errors.append(f"{rel}: 源文件哈希已变化（golden 过期，需重新生成并在独立 PR 说明）")

    if errors:
        for e in errors:
            fail(e)
        return 1

    print(
        f"OK: golden 校验通过（files={len(manifest.get('files', []))}, "
        f"inputs={len(manifest.get('inputs', []))}, generator={generator}）"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
