{ lib, pkgs, ... }:
{
  bootvineCheck.unitHolds.sample-database = "stop";
  systemd.services.session-terminal-holder.serviceConfig.ExecStart =
    "${lib.getExe pkgs.python3} ${./hold_session_terminal.py} 2 2";
}
