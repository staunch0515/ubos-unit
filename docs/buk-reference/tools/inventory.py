#!/usr/bin/env python3
"""Inventory of the keywords a Buk source may use (DEC-147).

Reads the source of Forge and of the kernel and writes

  docs/buk-reference/tools/keywords.json           every keyword, by group
  docs/buk-reference/appendix-b-keyword-index.md   keyword -> chapter

Both files are generated: edit this script or `supplement.json`, then run it again.

  python3 docs/buk-reference/tools/inventory.py          write both files
  python3 docs/buk-reference/tools/inventory.py --check  fail when a file is not current

How a keyword is found. The sources of a Buk are loaded as untyped JSON, so there are no
serde structs to read. Each group below names a Rust file and one mechanical rule:

  const        the string literals of a constant list (`const NAME: &[&str] = &[...]`)
  pairs        the first string of every tuple of a constant list
  gets         the member names a function reads from one variable: `v.get("k")`,
               `s(v, "k")`, `v["k"]`, `present(v, "k")`, `members(v, "k")`, ...
  regex        the first group of a regular expression inside a function
  arms         the string patterns of the `match` arms of a function
  list_with    the string list of a function that contains a given element
  genesis      the field names of a genesis class of `ubos-model`
  isa          names of the instruction catalogue and the error registry (`isa.json`)

A rule that finds nothing is an error: when the code moves, the inventory fails instead
of silently shrinking. What no rule can find is listed in `supplement.json` with the
reason; the script adds those keywords and marks them `"origin": "supplement"`.

Standard library only.
"""
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, "..", "..", ".."))
OUT = os.path.join(HERE, "keywords.json")
SUPPLEMENT = os.path.join(HERE, "supplement.json")
INDEX = os.path.normpath(os.path.join(HERE, "..", "appendix-b-keyword-index.md"))

MODEL = "crates/ubos-model/src/lib.rs"
LENS = "crates/ubos-model/src/lens.rs"
VALUES = "crates/ubos-types/src/values.rs"
FLOW = "crates/ubos-flow/src/lib.rs"
AUTHZ = "crates/ubos-authz/src/lib.rs"
RULES_PARSE = "crates/ubos-rules/src/parse.rs"
RULES_REG = "crates/ubos-rules/src/registry.rs"
EXPR_CHECK = "crates/ubos-expr/src/check.rs"
EXPR_AST = "crates/ubos-expr/src/ast.rs"
EXPR_LEXER = "crates/ubos-expr/src/lexer.rs"
WORKFLOWS = "crates/ubos-dvm/src/workflows.rs"
SCHEDULES = "crates/ubos-dvm/src/schedules.rs"
BUK = "crates/ubos-dvm/src/buk.rs"
PROGRAM = "crates/ubos-runtime/src/program.rs"
ISA = "crates/ubos-runtime/src/isa.json"
PROJECT = "crates/ubos-forge/src/project.rs"
PACK = "crates/ubos-forge/src/pack.rs"
TEST = "crates/ubos-forge/src/test.rs"
RUNNER = "crates/ubos-dvm/src/vectors.rs"
NODE_UI = "crates/ubos-node/src/ui.rs"

_cache = {}


class Missing(Exception):
    pass


def text(path):
    if path not in _cache:
        with open(os.path.join(ROOT, path), encoding="utf-8") as f:
            _cache[path] = f.read()
    return _cache[path]


def strings(s):
    return re.findall(r'"((?:[^"\\]|\\.)*)"', s)


def strip_comments(s):
    return re.sub(r"(?m)^\s*//.*$", "", s)


def const(path, name):
    """String literals of `const NAME: ... = &[ ... ];` (or `[...]`)."""
    m = re.search(r"\bconst %s\s*:[^=]*=\s*&?\[(.*?)\];" % re.escape(name), text(path), re.S)
    if not m:
        raise Missing("%s: const %s" % (path, name))
    return strings(strip_comments(m.group(1)))


def pairs(path, name):
    """First string of every tuple of a constant list of tuples."""
    m = re.search(r"\bconst %s\s*:[^=]*=\s*&?\[(.*?)\];" % re.escape(name), text(path), re.S)
    if not m:
        raise Missing("%s: const %s" % (path, name))
    return re.findall(r'\(\s*"([^"]+)"', strip_comments(m.group(1)))


def body(path, fn):
    """The text of a function, from `fn NAME` to its closing brace."""
    src = text(path)
    m = re.search(r"\bfn %s\b[^{;]*\{" % re.escape(fn), src)
    if not m:
        raise Missing("%s: fn %s" % (path, fn))
    depth, i = 1, m.end()
    while depth and i < len(src):
        c = src[i]
        if c == "{":
            depth += 1
        elif c == "}":
            depth -= 1
        i += 1
    return strip_comments(src[m.end():i])


def gets(path, fn, var):
    """Member names a function reads from the variable `var` (a regular expression)."""
    b = body(path, fn) if fn else strip_comments(text(path))
    v = r"&?(?:%s)" % var
    pats = [
        r"\b%s\s*\.get\(\s*\"([A-Za-z_$]+)\"\s*\)" % v,
        r"\b(?:s|present|members|text|text_of|succ|empty)\(\s*%s,\s*\"([A-Za-z_$]+)\"" % v,
        r"\b%s\[\"([A-Za-z_$]+)\"\]" % v,
    ]
    out = []
    for p in pats:
        out += re.findall(p, b)
    if not out:
        raise Missing("%s: fn %s reads nothing from %s" % (path, fn, var))
    return out


def regex(path, fn, pattern):
    b = body(path, fn) if fn else strip_comments(text(path))
    out = []
    for m in re.finditer(pattern, b, re.S):
        out.append(m.group(1))
    if not out:
        raise Missing("%s: fn %s has no %s" % (path, fn, pattern))
    return out


def arms(path, fn):
    """String patterns of the match arms of a function: `"a" | "b" =>`."""
    out = []
    for m in re.finditer(r'((?:"[A-Za-z0-9_.]+"\s*\|\s*)*"[A-Za-z0-9_.]+")\s*(?:if [^=]*)?=>', body(path, fn)):
        out += strings(m.group(1))
    if not out:
        raise Missing("%s: fn %s has no match arms" % (path, fn))
    return out


def list_with(path, fn, element, longest=True):
    """The string list `[ "a", "b", ... ]` of a function that contains `element`."""
    found = []
    for m in re.finditer(r"\[((?:\s*\"[A-Za-z_$]+\"\s*,?)+)\s*\]", body(path, fn)):
        items = strings(m.group(1))
        if element in items and len(items) > 1:
            found.append(items)
    if not found:
        raise Missing("%s: fn %s has no list with %s" % (path, fn, element))
    found.sort(key=len, reverse=longest)
    return found[0]


def genesis(cls):
    """Field names of a genesis class: the `g("Class", ...)` call of `fn genesis`."""
    b = body(MODEL, "genesis")
    names = {"Lens": "lens::LENS_CLASS", "BukInstallation": "BUK_INSTALLATION"}
    head = names.get(cls, '"%s"' % cls)
    m = re.search(r"\bg\(\s*%s\s*," % re.escape(head), b)
    if not m:
        raise Missing("%s: genesis class %s" % (MODEL, cls))
    depth, i = 1, m.end()
    while depth and i < len(b):
        if b[i] == "(":
            depth += 1
        elif b[i] == ")":
            depth -= 1
        i += 1
    call = b[m.end():i]
    out = re.findall(r'\b(?:field|enum_field|ext_json|list_field)\(\s*"([a-z_]+)"', call)
    if not out:
        raise Missing("%s: genesis class %s has no fields" % (MODEL, cls))
    return out


def genesis_enum(cls, field):
    """Allowed values of an enum field of a genesis class."""
    b = body(MODEL, "genesis")
    names = {"Lens": "lens::LENS_CLASS", "BukInstallation": "BUK_INSTALLATION"}
    m = re.search(r"\bg\(\s*%s\s*," % re.escape(names.get(cls, '"%s"' % cls)), b)
    if not m:
        raise Missing("%s: genesis class %s" % (MODEL, cls))
    e = re.search(r'enum_field\(\s*"%s",\s*&\[(.*?)\]' % re.escape(field), b[m.end():], re.S)
    if not e:
        raise Missing("%s: %s.%s" % (MODEL, cls, field))
    return strings(e.group(1))


def isa(member):
    v = json.loads(text(ISA))
    if member == "instructions":
        return [i["name"] for i in v["instructions"]]
    if member == "families":
        out = []
        for i in v["instructions"]:
            f = i["name"].split(".")[0]
            if f not in out:
                out.append(f)
        return out
    if member == "args":
        # the argument names of the implemented instructions
        done = const(PROGRAM, "IMPLEMENTED")
        out = []
        for i in v["instructions"]:
            if i["name"] in done:
                out += [p["name"] for p in i["params"]]
        return out
    if member == "errors":
        return sorted(v["catchable"])
    if member == "profiles":
        return sorted(v["profile_limits"])
    if member == "limits":
        return sorted(next(iter(v["profile_limits"].values())))
    raise Missing("isa.json: %s" % member)


def between(path, start, end, pattern):
    """First group of `pattern` between two markers of a file."""
    src = text(path)
    a = src.find(start)
    b = src.find(end, a + 1) if a >= 0 else -1
    if a < 0 or b < 0:
        raise Missing("%s: %r … %r" % (path, start, end))
    out = re.findall(pattern, strip_comments(src[a:b]))
    if not out:
        raise Missing("%s: nothing between %r and %r" % (path, start, end))
    return out


# ---- the groups ----------------------------------------------------------------------
#
# (id, file kind, title, chapter, source file, how, extractor)

CH = {
    "01": "01-forge-toml.md",
    "02": "02-model.md",
    "03": "03-lifecycles.md",
    "04": "04-access.md",
    "05": "05-approvals-and-workflows.md",
    "06": "06-logic.md",
    "07": "07-seed.md",
    "08": "08-tests.md",
    "09": "09-upgrades.md",
    "11": "11-errors.md",
}

GROUPS = [
    # -- forge.toml ---------------------------------------------------------------
    ("forge.tables", "forge.toml", "Tables of forge.toml", "01", PROJECT,
     "the tables `Project::load` reads from the TOML document",
     lambda: regex(PROJECT, "load", r'\bt\.get\("([a-z]+)"\)')),
    ("forge.project", "forge.toml", "Members of [project]", "01", PROJECT,
     "the calls `get(\"…\", default)` of `Project::load`",
     lambda: regex(PROJECT, "load", r'\bget\("([a-z_]+)",')),
    ("forge.buk", "forge.toml", "Members of [buk] (the manifest)", "01", BUK,
     "the constant `MANIFEST`", lambda: const(BUK, "MANIFEST")),
    ("forge.buk.dependency", "forge.toml", "Members of an entry of [[buk.dependencies]]", "01", BUK,
     "the `contains_key` tests of `check_manifest`",
     lambda: regex(BUK, "check_manifest", r'contains_key\("([a-z_]+)"\)')),
    ("forge.buk.configuration", "forge.toml", "Members of an entry of [[buk.configuration]]", "01", BUK,
     "the member list of `check_manifest` that contains `constraints`",
     lambda: list_with(BUK, "check_manifest", "constraints")),
    ("forge.folders", "forge.toml", "Source folders of a project", "01", PROJECT,
     "the constant `FOLDERS`", lambda: const(PROJECT, "FOLDERS")),
    ("forge.file-keys", "forge.toml", "Top-level keys of the source files", "01", PROJECT,
     "the list keys `Project::load` gives `load_folder`, the keys read next to them in `model/`, "
     "and `objects` of `pack.rs` for `sheets/` and `views/`",
     lambda: regex(PROJECT, "load", r'load_folder\(root, "[a-z]+", "([a-z_]+)"')
     + regex(PROJECT, "load_folder", r'\("([a-z_]+)", &mut out\.')
     + regex(PACK, "folder_objects", r'v\["([a-z]+)"\]')),

    # -- model --------------------------------------------------------------------
    ("model.class", "model", "Members of a class declaration", "02", MODEL,
     "the constants `CLASS_REQUIRED` and `TRAIT_REQUIRED` and every member the registry reads "
     "from a declaration `d` (`d.get`, `s(d, …)`, `members(d, …)`); `classification_default` "
     "is read by `ubos-authz`",
     lambda: const(MODEL, "CLASS_REQUIRED") + const(MODEL, "TRAIT_REQUIRED")
     + gets(MODEL, None, "d") + regex(AUTHZ, None, r's\(d, "(classification_default)"\)')),
    ("model.class.kind", "model", "Values of `kind`", "02", MODEL,
     "the constant `KINDS`", lambda: const(MODEL, "KINDS")),
    ("model.class.valid_time", "model", "Values of `valid_time`", "02", MODEL,
     "supplement", None),
    ("model.class.write_policy", "model", "Values of `write_policy`", "02", RULES_REG,
     "the match arm `\"write_policy\" => Some(&[…])` of `ordered`",
     lambda: regex(RULES_REG, None, r'"write_policy" => Some\(&\[(.*?)\]\)')[0:1] and
     strings(regex(RULES_REG, None, r'"write_policy" => Some\(&\[(.*?)\]\)')[0])),
    ("model.overlay", "model", "Values of `overlay_policy`", "02", MODEL,
     "the constant `OVERLAY`", lambda: const(MODEL, "OVERLAY")),
    ("model.field", "model", "Members of a field or parameter declaration", "02", MODEL,
     "the constants `FIELD_REQUIRED` and `REFINABLE` and the members `check_field` reads",
     lambda: const(MODEL, "FIELD_REQUIRED") + const(MODEL, "REFINABLE")
     + gets(MODEL, "check_field", "f")),
    ("model.type", "model", "Value types", "02", VALUES,
     "the constant `TYPES`", lambda: const(VALUES, "TYPES")),
    ("model.constraint", "model", "Constraints of a field", "02", VALUES,
     "the members `validate_value`, `money_value`, `bounds` and `rounding` read from the "
     "constraints `c`, the bounds of the constants `MIN_KEYS` and `MAX_KEYS`, and "
     "`target_class`, read by `ubos-dvm/src/relations.rs`",
     lambda: gets(VALUES, "validate_value", "c") + gets(VALUES, "money_value", "c")
     + gets(VALUES, "bounds", "c") + gets(VALUES, "rounding", "c")
     + const(MODEL, "MIN_KEYS") + const(MODEL, "MAX_KEYS")
     + regex("crates/ubos-dvm/src/relations.rs", None, r's\(c, "(target_class)"\)')[:1]),
    ("model.classification", "model", "Classification levels", "02", VALUES,
     "the constant `LEVELS`", lambda: const(VALUES, "LEVELS")),
    ("model.lookup", "model", "Values of `lookup`", "02", MODEL,
     "the pattern `Some(\"none\" | \"equality\")` of `check_field`",
     lambda: strings(regex(MODEL, "check_field", r'l\.as_str\(\), Some\(([^)]*)\)')[0])),
    ("model.relationship", "model", "Members of `relationship`", "02", MODEL,
     "the members `check_relationship` reads", lambda: gets(MODEL, "check_relationship", "rel")),
    ("model.relationship.value", "model", "Values of the members of `relationship`", "02", MODEL,
     "the string patterns of `check_relationship`",
     lambda: [x for x in strings(" ".join(regex(MODEL, "check_relationship", r'(?:Some\(|\),\s*)((?:"[a-z_]+"\s*\|\s*)+"[a-z_]+")')))]),
    ("model.validation", "model", "Members of a validation", "02", MODEL,
     "the members `check_validations` reads and `message` of the kernel property `validations`",
     lambda: gets(MODEL, "check_validations", "v")
     + between(RULES_REG, '"validations",', '"invariants",', r'"(message)":')),
    ("model.severity", "model", "Severities of a validation", "02", MODEL,
     "the constant `SEVERITIES`", lambda: const(MODEL, "SEVERITIES")),
    ("model.port", "model", "Members of a port declaration", "02", MODEL,
     "the constant `PORT_MEMBERS`", lambda: const(MODEL, "PORT_MEMBERS")),
    ("model.port.kind", "model", "Values of the `kind` of a port", "02", MODEL,
     "the pattern `matches!(kind, …)` of `check_port`",
     lambda: strings(regex(MODEL, "check_port", r"matches!\(kind, ([^)]*)\)")[0])),
    ("model.port.ui", "model", "Members of the `ui` annotation of a port", "02", NODE_UI,
     "`u.get(…)` of `check_port` (kernel) and `hints[…]`, `decl[\"ui\"][…]` of the Server's "
     "user-interface service",
     lambda: gets(MODEL, "check_port", "u")
     + regex(NODE_UI, None, r'hints\["([a-z_]+)"\]')
     + regex(NODE_UI, None, r'decl\["ui"\]\["([a-z_]+)"\]')),
    ("model.port.ui.result", "model", "Members of `ui.result` and of its fields", "02", NODE_UI,
     "`hints[\"result\"][…]`, the members read from a result field `d` and those `param_field` copies",
     lambda: regex(NODE_UI, None, r'hints\["result"\]\["([a-z_]+)"\]')
     + regex(NODE_UI, "port", r's\(d, "([a-z_]+)"\)')
     + gets(NODE_UI, "param_field", "decl")),
    ("model.port.ui.approval", "model", "Members of `ui.approval`", "02", NODE_UI,
     "`hint.get(…)` and the list `[\"reject\", \"withdraw\"]` of `instead`",
     lambda: gets(NODE_UI, "instead", "hint") + list_with(NODE_UI, "instead", "reject")),
    ("model.port.ui.value", "model", "Values the `ui` annotation understands", "02", NODE_UI,
     "the widget names of `hinted` and the word of `ui.defaults` for a date",
     lambda: regex(NODE_UI, "hinted", r'\("[a-z]+", "([a-z_]+)"\) =>')
     + regex(NODE_UI, "port", r'Some\("date"\), Some\("([a-z]+)"\)')),
    ("model.ledger", "model", "Members of `ledger`", "02", MODEL,
     "supplement", None),
    ("model.projection", "model", "Members of an entry of `projections`", "02", MODEL,
     "the members `projections_of` reads and the names it passes on",
     lambda: gets(MODEL, "projections_of", "p")
     + regex(MODEL, "projections_of", r'names\(p, "([a-z_]+)"')
     + regex(MODEL, "projections_of", r'\["(sync)", "(?:async)"\]')
     + regex(MODEL, "projections_of", r'\["(?:sync)", "(async)"\]')),

    # -- the expression language (L1) -----------------------------------------------
    ("expr.root", "expression", "Roots of an expression", "02", EXPR_AST,
     "the constant `ROOTS`", lambda: const(EXPR_AST, "ROOTS")),
    ("expr.keyword", "expression", "Keywords of the expression language", "02", EXPR_LEXER,
     "the constant `KEYWORDS`", lambda: const(EXPR_LEXER, "KEYWORDS")),
    ("expr.function", "expression", "Functions of the expression language", "02", EXPR_CHECK,
     "the match arms of `call_type` and the constant `COLL_FN` (functions that take a lambda)",
     lambda: arms(EXPR_CHECK, "call_type") + const(EXPR_AST, "COLL_FN")),
    ("expr.ctx", "expression", "Members of `ctx`", "06", EXPR_CHECK,
     "the pairs of `ctx_type`",
     lambda: regex(EXPR_CHECK, "ctx_type", r'\("([a-z_]+)", "[a-z<>]+"\)')),

    # -- lifecycles -----------------------------------------------------------------
    ("lifecycle.body", "lifecycle", "Members of a Lifecycle body", "03", MODEL,
     "the fields of the genesis class `Lifecycle`", lambda: genesis("Lifecycle")),
    ("lifecycle.transition", "lifecycle", "Members of a transition", "03", FLOW,
     "the members `check_lifecycle` reads from a transition `t`",
     lambda: gets(FLOW, "check_lifecycle", "t")),
    ("lifecycle.guard", "lifecycle", "Members of a guard of a transition", "03", FLOW,
     "the members `check_lifecycle` reads from a guard `g`",
     lambda: gets(FLOW, "check_lifecycle", "g")),
    ("lifecycle.effect", "lifecycle", "Effects of a state", "03", FLOW,
     "the keys `entry` and `exit` of `check_lifecycle` and the constant `EFFECT_KINDS`",
     lambda: regex(FLOW, "check_lifecycle", r'k != "([a-z]+)"') + const(FLOW, "EFFECT_KINDS")),
    ("lifecycle.field_rule", "lifecycle", "Field rules of a state", "03", FLOW,
     "the constant `FIELD_RULES`", lambda: const(FLOW, "FIELD_RULES")),

    # -- access ---------------------------------------------------------------------
    ("access.policy", "access", "Members of a Policy body", "04", MODEL,
     "the fields of the genesis class `Policy`", lambda: genesis("Policy")),
    ("access.entity", "access", "Entity types of the policy model", "04", AUTHZ,
     "every `UBOS::Name` in `ubos-authz`",
     lambda: ["UBOS::" + x for x in regex(AUTHZ, None, r'"UBOS::([A-Za-z]+)')]),
    ("access.action", "access", "Actions of the kernel", "04", AUTHZ,
     "the constant `ACTIONS`", lambda: const(AUTHZ, "ACTIONS")),
    ("access.permission", "access", "Named permissions of the kernel's operations", "04", AUTHZ,
     "the constant `PERMISSIONS`", lambda: const(AUTHZ, "PERMISSIONS")),
    ("access.context", "access", "Keys of the decision context", "04", AUTHZ,
     "the constant `CONTEXT`", lambda: pairs(AUTHZ, "CONTEXT")),
    ("access.attribute", "access", "Attributes every resource has", "04", AUTHZ,
     "the `attrs.insert(\"…\")` calls of `ubos-authz`",
     lambda: regex(AUTHZ, None, r'attrs\.insert\("([a-z_]+)"\.into\(\)')),

    # -- governance sheets ------------------------------------------------------------
    ("sheet.body", "sheet", "Members of a GovernanceSheet body", "05", MODEL,
     "the fields of the genesis class `GovernanceSheet`", lambda: genesis("GovernanceSheet")),
    ("sheet.layer", "sheet", "Layers of a sheet", "05", RULES_REG,
     "the constant `LAYERS`", lambda: const(RULES_REG, "LAYERS")),
    ("sheet.syntax", "sheet", "Tokens of the sheet grammar", "05", RULES_PARSE,
     "the qualifiers `peek(\":name(\")` of `selector`, `!locked` and `decide(` of `sheet`",
     lambda: regex(RULES_PARSE, "selector", r'peek\("(:[a-z]+\()"\)')
     + regex(RULES_PARSE, "sheet", r'peek\("(!locked|decide\()"\)')),
    ("sheet.ctx", "sheet", "Context keys of a `:ctx(…)` qualifier", "05", RULES_PARSE,
     "the constant `CTX_KEYS`", lambda: const(RULES_PARSE, "CTX_KEYS")),
    ("sheet.property", "sheet", "Kernel properties", "05", RULES_REG,
     "the first string of every entry of `kernel_properties`",
     lambda: regex(RULES_REG, "kernel_properties", r'\(\s*"([a-z_]+)",\s*"[a-z]+",\s*"[a-z_]+",')),
    ("sheet.approvals", "sheet", "Members of the property `approvals`", "05", RULES_REG,
     "the members of the composite schema of `approvals` in `kernel_properties`",
     lambda: between(RULES_REG, '"approvals",', '"maker_checker",', r'(?m)^\s*"([a-z_]+)":\s')),
    ("sheet.approvals.order", "sheet", "Values of `approvals.order`", "05", RULES_REG,
     "the enumeration of `order` in `kernel_properties`",
     lambda: strings(between(RULES_REG, '"approvals",', '"maker_checker",', r'"order": enumeration\(&\[(.*?)\]\)')[0])),
    ("sheet.invariant", "sheet", "Members of an entry of `invariants`", "05", RULES_REG,
     "the members of the composite schema of `invariants` in `kernel_properties`",
     lambda: between(RULES_REG, '"invariants",', '"decisions",',
                     r'(?m)(?:^\s*|, )"([a-z_]+)": (?:req_text|text|severity\(\)|\{"type": "list")')),

    # -- workflows --------------------------------------------------------------------
    ("workflow.body", "workflow", "Members of a WorkflowDefinition body", "05", MODEL,
     "the fields of the genesis class `WorkflowDefinition`", lambda: genesis("WorkflowDefinition")),
    ("workflow.variable", "workflow", "Members of a variable", "05", WORKFLOWS,
     "`v[\"…\"]` of `check_definition` and `v.get(\"default\")` of `variables_of`",
     lambda: gets(WORKFLOWS, "check_definition", "v")
     + regex(WORKFLOWS, None, r'v\.get\("(default)"\)')[:1]),
    ("workflow.step.type", "workflow", "Step types", "05", WORKFLOWS,
     "the constant `STEP_TYPES`", lambda: const(WORKFLOWS, "STEP_TYPES")),
    ("workflow.step", "workflow", "Members of a step", "05", WORKFLOWS,
     "the members `check_definition` reads from a step `st` or a case `c`, the list "
     "`[\"inputs\", \"outputs\"]`, and `task`, read when the step runs",
     lambda: gets(WORKFLOWS, "check_definition", "st|c")
     + list_with(WORKFLOWS, "check_definition", "outputs")
     + regex(WORKFLOWS, None, r'st\.get\("(task)"\)')[:1]),
    ("workflow.outcome", "workflow", "Outcomes of an `end` step", "05", WORKFLOWS,
     "the constant `OUTCOMES`", lambda: const(WORKFLOWS, "OUTCOMES")),

    # -- schedules --------------------------------------------------------------------
    ("schedule.body", "schedule", "Members of a Schedule body", "05", SCHEDULES,
     "the constant `MEMBERS`", lambda: const(SCHEDULES, "MEMBERS")),
    ("schedule.rule", "schedule", "Members of `rule` and `window`", "05", SCHEDULES,
     "the slice patterns of `check_schedule` (`[\"cron\"]`, `[\"at\", \"calendar\"]`) and the "
     "keys of a window",
     lambda: strings(" ".join(regex(SCHEDULES, "check_schedule", r'\n\s*\[((?:"[a-z]+",?\s*)+)\] =>')))
     + regex(SCHEDULES, "check_schedule", r'k != "([a-z]+)"')),
    ("schedule.misfire", "schedule", "Values of `misfire`", "05", SCHEDULES,
     "the constant `MISFIRE`", lambda: const(SCHEDULES, "MISFIRE")),
    ("schedule.target", "schedule", "Kinds and members of `target`", "05", SCHEDULES,
     "the match arms and member lists of `target_members`, `kind` and the `{expr}` form",
     lambda: ["kind"] + arms(SCHEDULES, "target_members")
     + strings(" ".join(regex(SCHEDULES, "target_members", r'=> \(&\[(.*?)\]')))
     + regex(SCHEDULES, "exprs", r'contains_key\("([a-z]+)"\)')),

    # -- seed and object files ----------------------------------------------------------
    ("seed.change", "seed", "Members of a seed change", "07", PACK,
     "the members `items` of `pack.rs` reads from a seed change `c` and copies into the item",
     lambda: gets(PACK, "items", "c") + list_with(PACK, "items", "object_id")),
    ("seed.op", "seed", "Values of `op`", "07", PACK,
     "the pattern `Some(\"create\")` of `items`",
     lambda: regex(PACK, "items", r'\(Some\("([a-z]+)"\), Some\(slug\)\)')),
    ("seed.valid", "seed", "Members of `valid`", "07", BUK,
     "the member list `only(v, &[\"from\", \"to\"])` of `item_check`",
     lambda: strings(regex(BUK, "item_check", r'only\(v, &\[(.*?)\]\)')[0])),
    ("seed.branch_kind", "seed", "Branch kinds a seed may name", "07", BUK,
     "the constant `BRANCH_KINDS`", lambda: const(BUK, "BRANCH_KINDS")),
    ("object.item", "seed", "Members of an object of `sheets/` or `views/`", "07", BUK,
     "the member list of an `object` item in `item_check`",
     lambda: list_with(BUK, "item_check", "body", longest=False)),

    # -- tests ----------------------------------------------------------------------
    ("test.kind", "test", "Kinds of a test", "08", TEST,
     "the match arms on the kind in `run` and the constant `SCENARIO_KIND` of `pack.rs`",
     lambda: regex(TEST, "run", r'\n\s*((?:"[a-z]+"\s*\|\s*)*"[a-z]+") => \{')[0:0]
     + strings(" ".join(regex(TEST, "run", r'\n\s*((?:"[a-z]+"\s*\|\s*)*"[a-z]+") => \{')))
     + regex(PACK, None, r'pub const SCENARIO_KIND: &str = "([a-z]+)"')),
    ("test.member", "test", "Members of a test", "08", TEST,
     "the members `run` and `execution` read from a test `t` and those `scenario` of `pack.rs` ships",
     lambda: gets(TEST, "run", "t") + gets(TEST, "execution", "t")
     + list_with(PACK, "scenario", "configuration")),
    ("test.fixture", "test", "Values of `fixture`", "08", TEST,
     "the comparison `Some(\"installed\")` of `run`",
     lambda: regex(TEST, "run", r'"fixture"\)\.and_then\(Value::as_str\) == Some\("([a-z]+)"\)')),
    ("test.buk.step", "test", "Members of a step of a test of kind buk", "08", BUK,
     "the member lists of `scenario_check`",
     lambda: list_with(BUK, "scenario_check", "expect")
     + strings(" ".join(regex(BUK, "scenario_check", r'=> &\[(.*?)\]')))),
    ("test.buk.do", "test", "Values of `do`", "08", BUK,
     "the patterns of `kind_ok` in `scenario_check`",
     lambda: strings(" ".join(regex(BUK, "scenario_check", r'Some\(((?:"[a-z]+"\s*\|?\s*)+)\) =>')))),
    ("test.buk.ref", "test", "References between steps", "08", "crates/ubos-dvm/src/packages.rs",
     "the key `$step` of `step_refs`",
     lambda: regex("crates/ubos-dvm/src/packages.rs", "step_refs", r'o\.get\("(\$step)"\)')),
    ("test.scenario.step", "test", "Members of a step of a test of kind scenario", "08", TEST,
     "the members `run` and `step_principal` read from a step",
     lambda: gets(TEST, "run", "step") + gets(TEST, "step_principal", "step")),
    ("test.scenario.expect", "test", "Members of `expect` of a scenario step", "08", TEST,
     "the members `expectation` reads, and the key `$ref` of `resolve`",
     lambda: gets(TEST, "expectation", "exp")
     + regex(RUNNER, "resolve", r'contains_key\("(\$ref)"\)')),
    ("test.scenario.match", "test", "Values of `match`", "08", TEST,
     "the match arm of `expectation` and its default",
     lambda: regex(TEST, "expectation", r'unwrap_or\("([a-z]+)"\)')
     + regex(TEST, "expectation", r'\n\s*"([a-z]+)" => subset')),
    ("test.unit.expect", "test", "Members of `expect` of a unit or port test", "08", TEST,
     "the members `run` reads from `expect`", lambda: gets(TEST, "run", "expect")),
    ("test.property.param", "test", "Members of a generated parameter of a property test", "08", TEST,
     "the members `gen_value` reads from `spec`", lambda: gets(TEST, "gen_value", "spec")),

    # -- logic (chapter 06) -------------------------------------------------------------
    ("logic.asset", "logic", "Members of a logic asset", "06", MODEL,
     "the fields of the genesis class `Logic`", lambda: genesis("Logic")),
    ("logic.tier", "logic", "Values of `tier`", "06", MODEL,
     "the enumeration of `Logic.tier`", lambda: genesis_enum("Logic", "tier")),
    ("logic.profile", "logic", "Values of `profile`", "06", MODEL,
     "the enumeration of `Logic.profile`", lambda: genesis_enum("Logic", "profile")),
    ("logic.state", "logic", "Values of `state`", "06", MODEL,
     "the enumeration of `Logic.state`", lambda: genesis_enum("Logic", "state")),
    ("logic.source", "logic", "Members of `source` and of a function", "06", PROGRAM,
     "supplement", None),
    ("logic.statement", "logic", "Statements", "06", PROGRAM,
     "the constant `STATEMENTS`", lambda: const(PROGRAM, "STATEMENTS")),
    ("logic.statement.member", "logic", "Members of a statement", "06", PROGRAM,
     "the members the interpreter reads from a statement `st`, the blocks `body(\"…\")` and "
     "the branches `then` and `else`",
     lambda: gets(PROGRAM, None, "st") + regex(PROGRAM, None, r'\bbody\("([a-z]+)"\)')
     + regex(PROGRAM, None, r'\{ "(then)" \}') + regex(PROGRAM, None, r'else \{ "(else)" \}')),
    ("logic.capability", "logic", "Capabilities (instruction families)", "06", ISA,
     "the families of the instruction catalogue `isa.json`", lambda: isa("families")),
    ("logic.instruction", "logic", "Instructions the kernel implements", "06", PROGRAM,
     "the constant `IMPLEMENTED`", lambda: const(PROGRAM, "IMPLEMENTED")),
    ("logic.instruction.arg", "logic", "Arguments of the implemented instructions", "06", ISA,
     "the parameter names of the implemented instructions in `isa.json`", lambda: isa("args")),
    ("logic.instruction.catalogue", "logic", "Instructions of the catalogue that are not implemented", "06", ISA,
     "the instructions of `isa.json` that the constant `IMPLEMENTED` does not list",
     lambda: [n for n in isa("instructions") if n not in const(PROGRAM, "IMPLEMENTED")]),
    ("logic.system", "logic", "System instructions", "06", PROGRAM,
     "the constant `SYSTEM`", lambda: pairs(PROGRAM, "SYSTEM")),
    ("logic.limit", "logic", "Limits of a profile", "06", ISA,
     "the members of `profile_limits` in `isa.json`", lambda: isa("limits")),

    # -- upgrades (chapter 09) ------------------------------------------------------------
    ("lens.body", "lens", "Members of a lens", "09", MODEL,
     "the fields of the genesis class `Lens`", lambda: genesis("Lens")),
    ("lens.op", "lens", "Operations of a lens", "09", LENS,
     "the match arms of `parameters`", lambda: arms(LENS, "parameters")),
    ("lens.op.member", "lens", "Parameters of the operations of a lens", "09", LENS,
     "the parameter lists of `parameters`, and `op`",
     lambda: ["op"] + strings(" ".join(regex(LENS, "parameters", r'=> &\[(.*?)\]')))),
    ("lens.change", "lens", "Classes of a schema change", "09", LENS,
     "the constant `ORDER`", lambda: const(LENS, "ORDER")),

    # -- errors (chapter 11) --------------------------------------------------------------
    ("error.code", "error", "Error codes of the registry", "11", ISA,
     "the keys of `catchable` in `isa.json` (STD-ERR-002)", lambda: isa("errors")),
]


def uniq(items):
    out = []
    for x in items:
        if x not in out:
            out.append(x)
    return out


def build():
    with open(SUPPLEMENT, encoding="utf-8") as f:
        supplement = json.load(f)
    extra = {e["group"]: e for e in supplement["groups"]}
    drop = {e["group"]: e for e in supplement.get("exclude", [])}
    errors, groups = [], []
    for gid, kind, title, ch, source, how, fn in GROUPS:
        found = []
        if fn is not None:
            try:
                found = uniq(fn())
            except Missing as e:
                errors.append("%s: %s" % (gid, e))
            except (IndexError, KeyError) as e:
                errors.append("%s: the rule finds nothing (%s)" % (gid, e))
            if not found and not any(x.startswith(gid + ":") for x in errors):
                errors.append("%s: the rule finds nothing" % gid)
        out = []
        ex = drop.get(gid, {})
        for k in found:
            if k in ex.get("keywords", []):
                continue
            out.append({"keyword": k, "origin": "code"})
        sup = extra.pop(gid, None)
        if sup:
            for k in sup["keywords"]:
                if k not in [o["keyword"] for o in out]:
                    out.append({"keyword": k, "origin": "supplement"})
        elif fn is None:
            errors.append("%s: no rule and no supplement" % gid)
        g = {"id": gid, "file_kind": kind, "title": title, "chapter": CH[ch],
             "source": source, "how": how if fn is not None else "hand-maintained (supplement.json)",
             "keywords": out}
        if sup:
            g["supplement_reason"] = sup["reason"]
        if ex:
            g["excluded"] = ex["keywords"]
            g["excluded_reason"] = ex["reason"]
        groups.append(g)
    for gid in extra:
        errors.append("supplement.json names the unknown group %s" % gid)
    for gid in drop:
        if gid not in [g[0] for g in GROUPS]:
            errors.append("supplement.json excludes from the unknown group %s" % gid)
    doc = {
        "generated": "Generated by docs/buk-reference/tools/inventory.py from the source of Forge "
                     "and the kernel. Do not edit: change the script or supplement.json and run it again.",
        "counts": {},
        "groups": groups,
    }
    for g in groups:
        doc["counts"][g["file_kind"]] = doc["counts"].get(g["file_kind"], 0) + len(g["keywords"])
    doc["counts"]["total"] = sum(len(g["keywords"]) for g in groups)
    return doc, errors


def anchor(gid):
    return "kw-" + gid.replace(".", "-")


def index(doc):
    lines = [
        "# Appendix B — Keyword index",
        "",
        "<!-- Generated by docs/buk-reference/tools/inventory.py from tools/keywords.json. Do not edit. -->",
        "",
        "Every keyword Forge and the kernel accept in the sources of a Buk, with the chapter",
        "that explains it. The list is extracted from the source code (`tools/inventory.py`);",
        "`tools/check_reference.py` fails when a keyword of this list is not explained in its",
        "chapter. A keyword that appears in several places (`name`, `type`, …) is listed once",
        "per place.",
        "",
        "| File kind | Keywords |",
        "|---|---|",
    ]
    order = []
    for g in doc["groups"]:
        if g["file_kind"] not in order:
            order.append(g["file_kind"])
    for k in order:
        lines.append("| %s | %d |" % (k, doc["counts"][k]))
    lines.append("| **total** | **%d** |" % doc["counts"]["total"])
    lines.append("")
    lines.append("## By place")
    lines.append("")
    for g in doc["groups"]:
        lines.append("### %s" % g["title"])
        lines.append("")
        lines.append("Chapter: [%s](%s#%s) · source: `%s` · found by: %s" % (
            g["chapter"], g["chapter"], anchor(g["id"]), g["source"], g["how"]))
        lines.append("")
        lines.append(" · ".join("`%s`" % k["keyword"] for k in g["keywords"]))
        lines.append("")
    lines.append("## Alphabetical")
    lines.append("")
    lines.append("| Keyword | Where | Chapter |")
    lines.append("|---|---|---|")
    rows = []
    for g in doc["groups"]:
        for k in g["keywords"]:
            rows.append((k["keyword"].lower().lstrip(":!$"), k["keyword"], g["title"], g["chapter"], g["id"]))
    for _, kw, title, ch, gid in sorted(rows):
        lines.append("| `%s` | %s | [%s](%s#%s) |" % (kw, title, ch, ch, anchor(gid)))
    lines.append("")
    return "\n".join(lines)


def main():
    doc, errors = build()
    for e in errors:
        print("inventory: error: %s" % e)
    if errors:
        print("inventory: errors: %d" % len(errors))
        return 1
    js = json.dumps(doc, indent=1, ensure_ascii=False) + "\n"
    md = index(doc)
    if "--check" in sys.argv[1:]:
        stale = []
        for path, want in ((OUT, js), (INDEX, md)):
            try:
                with open(path, encoding="utf-8") as f:
                    have = f.read()
            except OSError:
                have = None
            if have != want:
                stale.append(os.path.relpath(path, ROOT))
        for p in stale:
            print("inventory: error: %s is not current; run docs/buk-reference/tools/inventory.py" % p)
        print("inventory: %d keywords in %d groups, errors: %d" % (
            doc["counts"]["total"], len(doc["groups"]), len(stale)))
        return 1 if stale else 0
    for path, want in ((OUT, js), (INDEX, md)):
        with open(path, "w", encoding="utf-8") as f:
            f.write(want)
    print("inventory: %d keywords in %d groups written" % (doc["counts"]["total"], len(doc["groups"])))
    return 0


if __name__ == "__main__":
    sys.exit(main())
