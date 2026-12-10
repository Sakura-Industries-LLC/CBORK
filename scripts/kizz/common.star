def command(*args, **options):
    env.inherit("PATH", "HOME", "TMPDIR", "XDG_CACHE_HOME", "XDG_CONFIG_HOME")
    run(args, expect = [0], stream = True, **options)


def python(*args):
    command("python3", args, ignore = ["re:/__pycache__(/|$)"])
