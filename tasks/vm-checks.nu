#!/usr/bin/env nu

const SYSTEM_CHECKS = ".#checks.x86_64-linux"
const CHECK_GROUPS = [quick desktop power distributions all]
const PARALLEL_VMS = 3
const CHECK_TIMEOUT_SECONDS = 2400
const TIMEOUT_MARKERS = ["timed out after" "timeout reached; test terminating"]

def listed-flow-checks []: nothing -> table<check: string, flow: string, machine: string, group: string, description: string> {
  ^nix eval --json .#lib.vmFlowChecks | from json
}

def distribution-checks []: list<string> -> table<check: string, flow: string, machine: string, group: string, description: string> {
  let flow_check_names = $in
  ^nix eval --json $SYSTEM_CHECKS --apply builtins.attrNames
  | from json
  | where ($it starts-with "vm-") and ($it not-in $flow_check_names)
  | each {|check_name|
    {
      check: $check_name
      flow: "boot a distribution image"
      machine: ($check_name | str replace "vm-" "")
      group: "distributions"
      description: "the static bootvine binary in a distribution image"
    }
  }
}

def known-vm-checks []: nothing -> table<check: string, flow: string, machine: string, group: string, description: string> {
  let flow_checks = listed-flow-checks
  $flow_checks | append ($flow_checks | get check | distribution-checks)
}

def --wrapped run-nix-build [log_path: path, ...arguments: string]: nothing -> int {
  hide-env --ignore-errors LD_LIBRARY_PATH
  try {
    ^nix build --no-link --print-build-logs ...$arguments o+e> $log_path
    0
  } catch {|build_failure|
    $build_failure.exit_code
  }
}

def check-outcome [log_path: path]: string -> string {
  let check_name = $in
  let check_output = ^nix eval --raw $"($SYSTEM_CHECKS).($check_name).outPath" | str trim
  if (^nix path-info $check_output | complete).exit_code == 0 {
    return "passed"
  }
  let check_words = $check_name | str replace "vm-" ""
  let timed_out = open --raw $log_path
  | decode utf-8
  | lines
  | any {|log_line|
    ($log_line | str contains $check_words) and ($TIMEOUT_MARKERS | any {|marker| $log_line | str contains $marker })
  }
  if $timed_out { "timed out" } else { "failed" }
}

def "main list" []: nothing -> table<check: string, flow: string, machine: string, group: string, description: string> {
  known-vm-checks
}

def "main run" [group: string]: nothing -> nothing {
  if $group not-in $CHECK_GROUPS {
    error make { msg: $"unknown group ($group), expected one of ($CHECK_GROUPS | str join ', ')" }
  }
  let chosen_checks = known-vm-checks | where group == $group or $group == "all" | get check
  let log_path = mktemp --tmpdir "vm-checks-XXXXXX.log"
  print $"Building ($chosen_checks | length) checks, log in ($log_path)"
  let build_exit_code = (
    run-nix-build $log_path --keep-going --max-jobs $"($PARALLEL_VMS)" --timeout $"($CHECK_TIMEOUT_SECONDS)"
    ...($chosen_checks | each {|check_name| $"($SYSTEM_CHECKS).($check_name)" })
  )
  $chosen_checks | each {|check_name|
    print $"($check_name): ($check_name | check-outcome $log_path)"
  } | ignore
  exit $build_exit_code
}

def "main compare" [release: string, check: string]: nothing -> nothing {
  let repository = $"git+file://(pwd)"
  let check_name = $check | str replace "vm-" ""
  let release_check = $"
    let
      current = builtins.getFlake \"($repository)\";
      release = builtins.getFlake \"($repository)?ref=refs/tags/($release)\";
      pkgs = current.inputs.nixpkgs.legacyPackages.x86_64-linux;
      checks = import \(current + \"/vm-tests/nixos\"\) {
        inherit \(pkgs\) lib;
        bootvineModule = release.nixosModules.bootvine;
      };
    in
    \(checks.checksFor {
      inherit pkgs;
      scriptedDemos = current.packages.x86_64-linux.scripted-demos;
    }\).($check_name)
  "
  let log_path = mktemp --tmpdir "vm-compare-XXXXXX.log"
  print $"Running ($check) with bootvine ($release), log in ($log_path)"
  let build_exit_code = run-nix-build $log_path --impure --timeout $"($CHECK_TIMEOUT_SECONDS)" --expr $release_check
  print $"($check) with bootvine ($release): (if $build_exit_code == 0 { 'passed' } else { 'failed' })"
  exit $build_exit_code
}

def main []: nothing -> nothing {
  help main
}
