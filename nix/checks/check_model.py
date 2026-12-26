import json
import sys


def main() -> None:
    with open(sys.argv[1], encoding="utf-8") as handle:
        model = json.load(handle)
    assert model["file"] == "flake.nix", model["file"]
    assert not model["diagnostics"], model["diagnostics"]
    nodes = {node["id"]: node for node in model["nodes"]}
    root = nodes[model["root"]]
    assert root["class"] == "container"
    assert root["kind"] == "literal_attrset"
    assert root["is_leaf"] is False

    def fields(path):
        return [
            node
            for node in model["nodes"]
            if node["class"] == "field_row" and node["attr_path"] == path
        ]

    assert fields(["description"])
    assert fields(["outputs"])
    assert fields(["inputs", "nixpkgs", "url"])
    nixpkgs = [
        node
        for node in model["nodes"]
        if node["class"] == "container"
        and node["kind"] == "virtual_container"
        and node["attr_path"] == ["inputs", "nixpkgs"]
    ]
    assert nixpkgs and nixpkgs[0]["is_leaf"] is True

    outputs = fields(["outputs"])[0]
    function = nodes[outputs["children"][0]]
    assert function["kind"] == "function"
    assert function["params"] == ["self", "nixpkgs"], function["params"]

    packages = [
        node
        for node in model["nodes"]
        if node["class"] == "container"
        and node["attr_path"] == ["outputs", "packages", "x86_64-linux"]
    ]
    assert packages and packages[0]["is_leaf"] is True
    assert fields(["outputs", "packages", "x86_64-linux", "default"])
    assert fields(["outputs", "packages", "x86_64-linux", "nix-visual-editor"])

    apps_default = [
        node
        for node in model["nodes"]
        if node["class"] == "container"
        and node["attr_path"] == ["outputs", "apps", "x86_64-linux", "default"]
    ]
    assert apps_default and apps_default[0]["kind"] == "literal_attrset"
    assert apps_default[0]["is_leaf"] is True

    modules = fields(["outputs", "nixosModules", "default"])[0]
    import_node = nodes[modules["children"][0]]
    assert import_node["kind"] == "import"

    assert not any("legacyPackages" in node["attr_path"] for node in model["nodes"])
    print("model check ok: %d nodes" % len(model["nodes"]))


if __name__ == "__main__":
    main()
