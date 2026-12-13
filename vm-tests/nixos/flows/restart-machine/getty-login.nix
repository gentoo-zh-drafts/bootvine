{
  imports = [ ../../features/session-terminal-holder.nix ];
  bootvineCheck.unitHolds.sample-database = "stop";
}
