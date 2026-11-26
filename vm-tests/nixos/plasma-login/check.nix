{ machine, pkgs }:
{
  name = "bootvine-plasma-login";

  nodes.machine = {
    imports = [ machine ];
    virtualisation = {
      memorySize = 4096;
      cores = 4;
    };
  };

  testScript = builtins.readFile ../shared/console.py + builtins.readFile ./check.py;
}
