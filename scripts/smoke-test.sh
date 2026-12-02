#!/bin/sh
# Runs a built Ultrafetch binary and checks what it prints, so that a system
# counts as tested only once the program has really run on it.
#
#   sh scripts/smoke-test.sh path/to/ultrafetch [line names expected]
#
# Example: sh scripts/smoke-test.sh target/release/ultrafetch OS Kernel CPU
# With no line names, it expects OS, Kernel, Uptime, CPU and Memory, which
# every supported system reports. Plain POSIX sh: it runs as it is in Git
# Bash on Windows, on macOS, the BSDs, and in Android's shell (with TMPDIR
# set to a writable folder such as /data/local/tmp).

bin=$1
if [ -z "$bin" ] || [ ! -x "$bin" ]; then
    echo "usage: sh $0 path/to/ultrafetch [line names expected]" >&2
    exit 2
fi
shift
[ $# -eq 0 ] && set -- OS Kernel Uptime CPU Memory

failed=0
pass() { echo "ok    $1"; }
fail() { echo "FAIL  $1"; failed=$((failed + 1)); }

# The run is isolated from any configuration file of the machine.
tmp=$(mktemp -d "${TMPDIR:-/tmp}/ultrafetch-smoke.XXXXXX") || exit 2
trap 'rm -rf "$tmp"' EXIT INT TERM
XDG_CONFIG_HOME=$tmp
APPDATA=$tmp
export XDG_CONFIG_HOME APPDATA

echo "== Full output"
"$bin" --plain --no-config
code=$?
echo
if [ $code -eq 0 ]; then pass "runs without options"; else fail "runs without options (exit $code)"; fi

out=$("$bin" --plain --no-logo --no-config)
for key in "$@"; do
    if printf '%s\n' "$out" | grep -q "^$key: ."; then
        pass "line $key"
    else
        fail "line $key missing"
    fi
done

case $("$bin" --version) in
    ultrafetch-cli\ v[0-9]*) pass "--version" ;;
    *) fail "--version" ;;
esac

json=$("$bin" --json --no-config)
case $json in
    "{"*'"modules": ['*'"key": "OS"'*"}") pass "--json" ;;
    *) fail "--json" ;;
esac

# A selection keeps only what was named: the title, its rule and one line.
sel=$("$bin" -s OS --plain --no-logo --no-config)
if [ "$(printf '%s\n' "$sel" | wc -l | tr -d ' ')" -eq 3 ] && printf '%s\n' "$sel" | grep -q '^OS: '; then
    pass "--structure OS"
else
    fail "--structure OS"
fi

"$bin" --no-such-option >/dev/null 2>&1
code=$?
if [ $code -eq 2 ]; then pass "unknown option refused"; else fail "unknown option refused (exit $code)"; fi

for shell in bash zsh fish powershell; do
    if "$bin" --completions "$shell" | grep -q -- structure; then
        pass "--completions $shell"
    else
        fail "--completions $shell"
    fi
done

if "$bin" --gen-config --config "$tmp/config.toml" >/dev/null && [ -s "$tmp/config.toml" ]; then
    printf 'structure = ["Kernel"]\ncolor = "never"\n' >"$tmp/config.toml"
    cfg=$("$bin" --no-logo --config "$tmp/config.toml")
    if printf '%s\n' "$cfg" | grep -q '^Kernel: ' && ! printf '%s\n' "$cfg" | grep -q '^OS: '; then
        pass "configuration file"
    else
        fail "configuration file not applied"
    fi
else
    fail "--gen-config"
fi

echo
if [ $failed -eq 0 ]; then
    echo "All checks passed."
else
    echo "$failed check(s) failed."
    exit 1
fi
