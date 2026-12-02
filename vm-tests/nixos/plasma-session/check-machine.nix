{ config, pkgs, ... }:
let
  slowSessionExit = pkgs.writeShellScript "slow-session-exit" ''
    trap 'sleep 4; exit' TERM HUP
    while true; do sleep 1; done
  '';
  sessionWithSlowExit = pkgs.writeShellScript "wayland-session-with-slow-exit" ''
    ${slowSessionExit} &
    exec ${config.services.displayManager.sddm.package}/share/sddm/scripts/wayland-session "$@"
  '';
in
{
  services.displayManager.sddm.settings.Wayland.SessionCommand = toString sessionWithSlowExit;
  virtualisation = {
    memorySize = 4096;
    cores = 4;
  };
  bootvineCheck.unitHolds.sample-database = "stop";
}
