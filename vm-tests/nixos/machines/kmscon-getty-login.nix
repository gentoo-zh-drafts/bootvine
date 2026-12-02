{ lib, ... }:
{
  imports = [ ./kmscon-greetd-login.nix ];

  services.greetd.enable = lib.mkForce false;
}
