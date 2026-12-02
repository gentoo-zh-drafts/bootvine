{ lib, ... }:
{
  imports = [ ./greetd-login.nix ];

  services.greetd.enable = lib.mkForce false;
}
