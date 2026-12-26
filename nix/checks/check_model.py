import json
import os
import sys


def load(root, name):
    with open(os.path.join(root, name), encoding="utf-8") as handle:
        return json.load(handle)


def node_map(model):
    return {node["id"]: node for node in model["nodes"]}


def fields(model, path):
    return [
        node
        for node in model["nodes"]
        if node["class"] == "field_row" and node["attr_path"] == path
    ]


def containers(model, path, kind=None):
    return [
        node
        for node in model["nodes"]
        if node["class"] == "container"
        and node["attr_path"] == path
        and (kind is None or node["kind"] == kind)
    ]


def child(model, node, predicate):
    by_id = node_map(model)
    return [by_id[child_id] for child_id in node.get("children", []) if child_id in by_id and predicate(by_id[child_id])]


def descriptor(node):
    return node.get("descriptor", {})


def assert_flake(model):
    assert model["file"] == "flake.nix", model["file"]
    assert not model.get("diagnostics"), model.get("diagnostics")
    assert model.get("schema_version"), "schema_version missing"
    by_id = node_map(model)
    root = by_id[model["root"]]
    assert root["class"] == "container", root
    assert root["kind"] == "literal_attrset", root["kind"]
    assert root["is_leaf"] is False, root
    assert root["attr_path"] == []

    description = fields(model, ["description"])
    assert len(description) == 1, description
    assert descriptor(description[0]).get("value_kind") == "string"
    assert descriptor(description[0]).get("schema_source") == "part1"

    inputs = containers(model, ["inputs"], "literal_attrset")
    assert len(inputs) == 1, "inputs literal container missing"
    assert inputs[0]["is_leaf"] is False
    nixpkgs = containers(model, ["inputs", "nixpkgs"], "virtual_container")
    assert len(nixpkgs) == 1, "inputs.nixpkgs virtual container missing"
    assert nixpkgs[0]["is_leaf"] is True
    url = fields(model, ["inputs", "nixpkgs", "url"])
    assert len(url) == 1, "inputs.nixpkgs.url field missing"
    assert descriptor(url[0]).get("source_form") == "quoted_string"
    assert descriptor(url[0]).get("value_kind") in {"flakeRef", "string"}

    outputs = fields(model, ["outputs"])
    assert len(outputs) == 1, "outputs field missing"
    functions = child(model, outputs[0], lambda node: node["class"] == "expression" and node["kind"] == "function")
    assert len(functions) == 1, "outputs function missing"
    function = functions[0]
    assert function["params"] == ["self", "nixpkgs"], function.get("params")
    bodies = child(
        model,
        function,
        lambda node: node["class"] == "container"
        and node["attr_path"] == ["outputs"]
        and node["kind"] == "literal_attrset",
    )
    assert len(bodies) == 1, "outputs body container missing"
    body = bodies[0]
    assert body["is_leaf"] is False

    packages = containers(model, ["outputs", "packages"], "virtual_container")
    assert len(packages) == 1, "outputs.packages virtual container missing"
    packages_linux = containers(model, ["outputs", "packages", "x86_64-linux"], "literal_attrset")
    assert len(packages_linux) == 1, "outputs.packages.x86_64-linux literal container missing"
    assert packages_linux[0]["is_leaf"] is True
    assert fields(model, ["outputs", "packages", "x86_64-linux", "default"])
    assert fields(model, ["outputs", "packages", "x86_64-linux", "nix-visual-editor"])

    apps_linux = containers(model, ["outputs", "apps", "x86_64-linux"], "virtual_container")
    assert len(apps_linux) == 1, "outputs.apps.x86_64-linux missing"
    assert apps_linux[0]["is_leaf"] is False
    app_default = containers(
        model,
        ["outputs", "apps", "x86_64-linux", "default"],
        "literal_attrset",
    )
    assert len(app_default) == 1, "apps default literal container missing"
    assert app_default[0]["is_leaf"] is True
    assert fields(model, ["outputs", "apps", "x86_64-linux", "default", "type"])
    assert fields(model, ["outputs", "apps", "x86_64-linux", "default", "program"])
    app_type = fields(model, ["outputs", "apps", "x86_64-linux", "default", "type"])[0]
    assert descriptor(app_type).get("selection_policy") == "closed_enum"
    choices = {choice["value"] for choice in descriptor(app_type).get("choices", [])}
    assert "app" in choices, choices

    dev_linux = containers(model, ["outputs", "devShells", "x86_64-linux"], "virtual_container")
    assert len(dev_linux) == 1, "outputs.devShells.x86_64-linux missing"
    assert dev_linux[0]["is_leaf"] is True
    assert fields(model, ["outputs", "devShells", "x86_64-linux", "default"])

    checks_linux = containers(model, ["outputs", "checks", "x86_64-linux"], "virtual_container")
    assert len(checks_linux) == 1, "outputs.checks.x86_64-linux missing"
    assert checks_linux[0]["is_leaf"] is True
    for name in ["default", "package", "catalog", "model", "moduleEval", "uiSmoke", "vmInstall"]:
        assert fields(model, ["outputs", "checks", "x86_64-linux", name]), f"missing check {name}"

    modules = containers(model, ["outputs", "nixosModules"], "virtual_container")
    assert len(modules) == 1, "outputs.nixosModules missing"
    assert modules[0]["is_leaf"] is True
    module_default = fields(model, ["outputs", "nixosModules", "default"])
    assert len(module_default) == 1
    imports = child(model, module_default[0], lambda node: node["class"] == "expression" and node["kind"] == "import")
    assert len(imports) == 1, "nixosModules.default import expression missing"

    assert not any("legacyPackages" in node.get("attr_path", []) for node in model["nodes"])
    assert "flake_input:nixpkgs" in root.get("tags", []), root.get("tags")
    links = [link for link in model.get("links", []) if link.get("kind") == "projects-to" and link.get("view") == "file_overview"]
    assert links, "import projection link missing"
    assert len({link["id"] for link in links}) == len(links), "duplicate projection link ids"


def assert_module(model):
    assert model["file"] == "nix/module.nix", model["file"]
    assert not model.get("diagnostics"), model.get("diagnostics")
    by_id = node_map(model)
    root = by_id[model["root"]]
    assert root["class"] == "expression", root
    assert root["kind"] == "function", root["kind"]
    for name in ["config", "lib", "pkgs"]:
        assert name in root.get("params", []), (name, root.get("params"))

    options = containers(model, ["options"], "literal_attrset")
    assert len(options) == 1, "options literal container missing"
    assert options[0]["is_leaf"] is False
    programs = containers(model, ["options", "programs"], "virtual_container")
    assert len(programs) == 1, "options.programs virtual container missing"
    nve_options = containers(model, ["options", "programs", "nix-visual-editor"], "literal_attrset")
    assert len(nve_options) == 1, "options.programs.nix-visual-editor literal container missing"
    assert nve_options[0]["is_leaf"] is True
    enable = fields(model, ["options", "programs", "nix-visual-editor", "enable"])
    assert len(enable) == 1, "enable option missing"
    package = fields(model, ["options", "programs", "nix-visual-editor", "package"])
    assert len(package) == 1, "package option missing"
    calls = child(model, package[0], lambda node: node["class"] == "expression" and node["kind"] == "call")
    assert len(calls) == 1, "mkOption call missing"
    assert calls[0].get("callee") == "lib.mkOption", calls[0].get("callee")
    arg0 = containers(
        model,
        ["options", "programs", "nix-visual-editor", "package", "arg0"],
        "literal_attrset",
    )
    assert len(arg0) == 1, "mkOption arg0 container missing"
    assert arg0[0]["is_leaf"] is True
    for name in ["type", "default", "description"]:
        assert fields(
            model,
            ["options", "programs", "nix-visual-editor", "package", "arg0", name],
        ), f"mkOption arg0.{name} missing"
    type_field = fields(
        model,
        ["options", "programs", "nix-visual-editor", "package", "arg0", "type"],
    )[0]
    assert descriptor(type_field).get("schema_source") == "part1"

    config = fields(model, ["config"])
    assert len(config) == 1, "config field missing"
    config_calls = child(model, config[0], lambda node: node["class"] == "expression" and node["kind"] == "call")
    assert len(config_calls) == 1, "config mkIf call missing"
    assert config_calls[0].get("callee") == "lib.mkIf", config_calls[0].get("callee")
    arg1 = containers(model, ["config", "arg1"], "literal_attrset")
    assert len(arg1) == 1, "mkIf arg1 container missing"
    assert arg1[0]["is_leaf"] is False
    system_packages = fields(model, ["config", "arg1", "environment", "systemPackages"])
    assert len(system_packages) == 1, "systemPackages field missing"
    lists = child(
        model,
        system_packages[0],
        lambda node: node["class"] == "expression" and node["kind"] == "list",
    )
    assert len(lists) == 1, "systemPackages list expression missing"


def assert_package(model):
    assert model["file"] == "package.nix", model["file"]
    assert not model.get("diagnostics"), model.get("diagnostics")
    root = node_map(model)[model["root"]]
    assert root["class"] == "expression" and root["kind"] == "function", root
    assert containers(model, ["arg0", "meta"], "literal_attrset"), "meta literal container missing"
    for path in [
        ["arg0", "meta", "description"],
        ["arg0", "meta", "license"],
        ["arg0", "meta", "mainProgram"],
        ["arg0", "nativeBuildInputs"],
        ["arg0", "buildInputs"],
        ["arg0", "checkPhase"],
    ]:
        assert fields(model, path), f"package field {path} missing"


def assert_dev_shell(model):
    assert model["file"] == "nix/dev-shell.nix", model["file"]
    assert not model.get("diagnostics"), model.get("diagnostics")
    root = node_map(model)[model["root"]]
    assert root["class"] == "expression" and root["kind"] == "function", root
    for path in [
        ["arg0", "nativeBuildInputs"],
        ["arg0", "buildInputs"],
        ["arg0", "packages"],
        ["arg0", "RUST_SRC_PATH"],
    ]:
        assert fields(model, path), f"dev shell field {path} missing"


def assert_overview(overview):
    assert overview["root"] == "flake.nix", overview["root"]
    by_id = {node["id"]: node for node in overview["nodes"]}
    assert by_id["flake.nix"]["kind"] == "flake"
    assert by_id["flake.lock"]["kind"] == "lock_file"
    assert by_id["nix/module.nix"]["kind"] == "file"
    assert by_id["package.nix"]["kind"] == "file"
    assert by_id["nix/dev-shell.nix"]["kind"] == "file"
    edges = overview["edges"]
    assert any(
        edge["source"] == "flake.nix"
        and edge["target"] == "nix/module.nix"
        and edge["kind"] == "import"
        and not edge["unresolved"]
        for edge in edges
    ), "import edge flake.nix -> nix/module.nix missing"
    for target in ["package.nix", "nix/dev-shell.nix"]:
        assert any(
            edge["source"] == "flake.nix" and edge["target"] == target and not edge["unresolved"]
            for edge in edges
        ), f"path reference to {target} missing"
    assert any(
        edge["source"] == "flake.lock" and edge["target"] == "lock:nixpkgs" and edge["kind"] == "lock_resolution"
        for edge in edges
    ), "lock resolution edge missing"
    assert any(
        edge["source"] == "flake.nix" and edge["target"] == "lock:nixpkgs" and edge["kind"] == "flake_input"
        for edge in edges
    ), "flake input edge missing"
    assert not any(node["kind"] == "flake_output" for node in overview["nodes"])
    ids = [edge["id"] for edge in edges]
    assert len(ids) == len(set(ids)), "duplicate overview edge ids"


def assert_lock(lock):
    assert lock["version"] == 7, lock.get("version")
    assert lock["root"] == "root", lock.get("root")
    nodes = {node["id"]: node for node in lock["nodes"]}
    assert "lock:root" in nodes
    assert "lock:nixpkgs" in nodes
    assert nodes["lock:nixpkgs"]["kind"] == "lock_node"
    assert nodes["lock:nixpkgs"]["freshness"] in {"current", "source_changed", "unknown", "incomplete"}
    assert nodes["lock:nixpkgs"]["original"]["owner"] == "NixOS"
    assert nodes["lock:nixpkgs"]["locked"]["owner"] == "NixOS"
    assert any(
        edge["source"] == "lock:root" and edge["target"] == "lock:nixpkgs" and edge["kind"] == "lock_input"
        for edge in lock["edges"]
    )
    assert lock["freshness"]["state"] == "current", lock["freshness"]
    assert not lock.get("diagnostics"), lock.get("diagnostics")


def main():
    root = sys.argv[1] if len(sys.argv) > 1 else "."
    assert_flake(load(root, "flake.json"))
    assert_module(load(root, "module.json"))
    assert_package(load(root, "package.json"))
    assert_dev_shell(load(root, "dev-shell.json"))
    assert_overview(load(root, "overview.json"))
    assert_lock(load(root, "lock.json"))
    print("model checks ok")


if __name__ == "__main__":
    main()
