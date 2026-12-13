{ lib, pkgs, ... }:
{
  systemd.services.session-terminal-holder = {
    description = "Session holding its terminal like a graphical session";
    serviceConfig.ExecStart = "${lib.getExe pkgs.python3} ${./hold_session_terminal.py} 2 2";
  };
}
