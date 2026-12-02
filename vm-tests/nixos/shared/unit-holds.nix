{ config, lib, ... }:
let
  unitsHeldAt =
    point: lib.attrNames (lib.filterAttrs (_: heldAt: heldAt == point) config.bootvineCheck.unitHolds);

  untilReleased =
    unit: lib.mkForce "/bin/sh -c 'until [ -e /run/release-${unit} ]; do sleep 0.1; done'";

  heldStart = unit: { serviceConfig.ExecStart = untilReleased unit; };
  heldStop = unit: { serviceConfig.ExecStop = untilReleased unit; };
in
{
  options.bootvineCheck.unitHolds = lib.mkOption {
    type = lib.types.attrsOf (
      lib.types.enum [
        "initrd-start"
        "start"
        "stop"
      ]
    );
    default = { };
    example = {
      sample-database = "stop";
    };
    description = ''
      Units that wait at this point until the check releases them with
      `release_unit`. The check's shell outlives a held stop.
    '';
  };

  config = {
    boot.initrd.systemd.services = lib.genAttrs (unitsHeldAt "initrd-start") heldStart;
    systemd.services = lib.mkMerge [
      (lib.genAttrs (unitsHeldAt "start") heldStart)
      (lib.genAttrs (unitsHeldAt "stop") heldStop)
      { backdoor.before = map (unit: "${unit}.service") (unitsHeldAt "stop"); }
    ];
  };
}
