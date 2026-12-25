#!/bin/sh
# Opens the window in demo mode on a virtual display and checks that it is still there after
# a while: `timeout` answers 124 when it had to close it.
xvfb-run -a timeout 12 "$1" --demo
code=$?
[ "$code" -eq 124 ] || { echo "The window closed by itself (exit code $code)"; exit 1; }
