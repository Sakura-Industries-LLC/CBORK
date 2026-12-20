load("stdlib.star", "python_run")

def command(*args, expect = [0], stream = True, **options):
    env.inherit("PATH", "HOME", "TMPDIR", "XDG_CACHE_HOME", "XDG_CONFIG_HOME")
    return run(args, expect = expect, stream = stream, **options)

def python(script, *args, **options):
    env.inherit("PATH", "HOME", "TMPDIR")
    return python_run(script, args, **options)
