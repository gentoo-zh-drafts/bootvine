def boot_held(kernel_parameters):
    os.environ["QEMU_KERNEL_PARAMS"] = kernel_parameters
    machine.start()
    wait_for_held_boot()


def header_line():
    return bootvine_screen_text().splitlines()[0]


with subtest("without a system profile the generation is left out"):
    boot_held("")
    assert "generation" not in header_line(), header_line()
    base_system = machine.succeed("readlink -f /run/current-system").strip()
    specialisation_system = machine.succeed(
        "readlink -f /run/current-system/specialisation/performance"
    ).strip()
    machine.succeed(
        "mkdir -p /nix/var/nix/profiles",
        f"ln -s {base_system} /nix/var/nix/profiles/system-1-link",
    )
    release_held_boot()
    machine.shutdown()

with subtest("the base system shows its generation alone"):
    boot_held("")
    wait_for_screen("generation 1")
    assert "(performance)" not in header_line(), header_line()
    release_held_boot()
    machine.shutdown()

with subtest("a booted specialisation shows next to its generation"):
    boot_held(f"init={specialisation_system}/init")
    assert machine.succeed("cat /etc/booted-specialisation") == "performance"
    wait_for_screen("generation 1 (performance)")
    release_held_boot()
    print(machine.succeed("bootvine health"))
