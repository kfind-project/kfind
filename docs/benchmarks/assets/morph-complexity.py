"""Rust 형태 모듈의 함수별 제어 흐름과 어휘·규칙 의존성을 JSONL로 기록한다."""

import argparse
import json
import re
from collections import Counter, defaultdict
from pathlib import Path

import tree_sitter_rust
from tree_sitter import Language, Parser


BRANCHES = {"if_expression", "match_expression", "for_expression", "while_expression", "loop_expression"}
RULE = re.compile(r'"((?:ending|particle|contraction|derivation|predicate|nominal)\.[\w.-]+)"')


def walk(node, depth=0):
    yield node, depth
    for child in node.named_children:
        if child.type != "function_item":
            yield from walk(child, depth + (node.type in BRANCHES))


def functions(node):
    if node.type == "function_item":
        yield node
    for child in node.named_children:
        yield from functions(child)


def measure(path, function):
    body = function.child_by_field_name("body")
    name = function.child_by_field_name("name").text.decode()
    counts = Counter()
    depth = 0
    calls = Counter()
    probes = Counter()
    returns = []
    rules = set()
    for node, level in walk(body):
        kind = node.type
        counts[kind] += 1
        depth = max(depth, level)
        if kind == "return_expression":
            returns.append(node.start_point.row + 1)
        elif kind == "match_block":
            counts["nonempty_match"] += any(child.type == "match_arm" for child in node.named_children)
        elif kind == "binary_expression":
            operator = node.child_by_field_name("operator").text
            counts["short_circuit"] += operator in (b"&&", b"||")
        elif kind == "let_declaration" and node.child_by_field_name("alternative"):
            counts["let_else"] += 1
        elif kind == "match_pattern" and node.child_by_field_name("condition"):
            counts["guard"] += 1
        elif kind == "call_expression":
            target = node.child_by_field_name("function")
            if target.type == "field_expression":
                target = target.child_by_field_name("field")
            if target.type in ("field_identifier", "identifier", "scoped_identifier"):
                callee = target.text.decode().split("::")[-1]
                calls[callee] += 1
                if callee.startswith(("has_", "supports_", "verify_", "check_")):
                    probes[node.text.decode()] += 1
        elif kind in ("string_literal", "char_literal"):
            value = node.text.decode()
            rule = RULE.fullmatch(value)
            if rule:
                rules.add(rule.group(1))
            if rule or re.search("[가-힣]", value):
                parent = node.parent
                while parent and parent.type not in ("block", "function_item"):
                    if parent.type in ("match_pattern", "if_expression", "binary_expression",
                                       "while_expression", "macro_invocation"):
                        counts["rule_test" if rule else "surface_test"] += 1
                        break
                    parent = parent.parent
    complexity = 1 + sum(counts[key] for key in (
        "if_expression", "for_expression", "while_expression", "short_circuit", "let_else",
        "try_expression", "guard", "match_arm",
    )) - counts["nonempty_match"]
    return {
        "file": str(path), "line": function.start_point.row + 1, "function": name,
        "complexity": complexity, "depth": depth, "return": counts["return_expression"],
        "try": counts["try_expression"], "rule_tests": counts["rule_test"],
        "surface_tests": counts["surface_test"], "rule_ids": sorted(rules),
        "calls": calls, "return_lines": returns, "match_arms": counts["match_arm"],
        "repeated_probes": {call: n for call, n in probes.items() if n > 1},
    }


def summarize(group, rows):
    return {
        "group": group, "functions": len(rows), "files": len({row["file"] for row in rows}),
        "peak_depth": max(row["depth"] for row in rows),
        "dependencies": len({(row["file"], target) for row in rows
                             for target in row["external_calls"].values()}),
        "repeated_probes": sum(len(row["repeated_probes"]) for row in rows),
        **{key: sum(row[key] for row in rows) for key in
           ("complexity", "return", "try", "rule_tests", "surface_tests", "match_arms")},
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--by", choices=("function", "module", "crate", "rule"), default="function")
    args = parser.parse_args()
    root = args.root
    rust = Parser(Language(tree_sitter_rust.language()))
    rows = []
    owners = defaultdict(set)
    for crate in ("kfind-query", "kfind-morph", "kfind-matcher"):
        for path in sorted((root / "crates" / crate / "src").rglob("*.rs")):
            # tree-sitter-rust 0.24 cannot parse cfg attributes on destructured fields.
            # Keep every conditional branch and its original line numbers.
            source = re.sub(rb'(?m)^\s*#\[cfg\(.*\)\]\s*$', lambda m: b"\n" * m[0].count(b"\n"), path.read_bytes())
            tree = rust.parse(source)
            if tree.root_node.has_error:
                raise ValueError(f"{path}: Rust syntax error")
            for function in functions(tree.root_node):
                row = measure(path.relative_to(root), function)
                rows.append(row)
                owners[row["function"]].add(row["file"])
    if not rows:
        raise ValueError(f"{root}: no morphology functions")
    groups = defaultdict(list)
    for row in rows:
        row["external_calls"] = {
            name: next(iter(owners[name]))
            for name in row["calls"]
            if len(owners[name]) == 1 and row["file"] not in owners[name]
        }
        if args.by == "function":
            print(json.dumps(row, ensure_ascii=False))
        elif args.by == "rule":
            for rule in row["rule_ids"]:
                groups[rule].append(row)
        elif args.by == "module":
            groups[row["file"]].append(row)
        else:
            groups[Path(row["file"]).parts[1]].append(row)
    if args.by != "function":
        print(json.dumps(summarize("all", rows)))
        for group in sorted(groups):
            print(json.dumps(summarize(group, groups[group]), ensure_ascii=False))


if __name__ == "__main__":
    main()
