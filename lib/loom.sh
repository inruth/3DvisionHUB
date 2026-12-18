# Helpers for bash entry scripts to report to the runner: source "$LOOM_ROOT/lib/loom.sh"
# (docs/MODULES.md, "Reporting to the runner").
loom_stage()    { echo "@loom stage $*"; }
loom_progress() { echo "@loom progress $1 $2${3:+ $3}"; }   # done total [label]
loom_metric()   { echo "@loom metric $1 $2"; }               # key value
