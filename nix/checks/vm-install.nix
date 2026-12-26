{
  lib,
  pkgs,
  nixpkgs,
  module,
}:

pkgs.testers.nixosTest {
  name = "nve-vm-install";

  nodes.machine =
    { config, pkgs, ... }:
    {
      imports = [ module ];
      system.stateVersion = "25.11";
      programs.nix-visual-editor.enable = true;
      environment.systemPackages = [ pkgs.xvfb-run ];
      virtualisation.memorySize = 2048;
      virtualisation.cores = 1;
    };

  testScript = ''
    machine.wait_for_unit("multi-user.target")
    machine.succeed("command -v nix-visual-editor")
    machine.succeed("mkdir -p /tmp/nve-repo")
    machine.succeed("echo '{ outputs = _: { }; }' > /tmp/nve-repo/flake.nix")
    machine.succeed("mkdir -p /tmp/nve-home /tmp/nve-runtime /tmp/nve-cache")
    machine.succeed("chmod 700 /tmp/nve-runtime")
    machine.succeed("HOME=/tmp/nve-home XDG_RUNTIME_DIR=/tmp/nve-runtime XDG_CACHE_HOME=/tmp/nve-cache xvfb-run -a nix-visual-editor --smoke /tmp/nve-repo")
  '';
}
