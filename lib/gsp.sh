# Helpers for bash entry scripts to report to the runner: source "$GSP_ROOT/lib/gsp.sh"
# (docs/MODULES.md, "Reporting to the runner").
gsp_stage()    { echo "@gsp stage $*"; }
gsp_progress() { echo "@gsp progress $1 $2${3:+ $3}"; }   # done total [label]
gsp_metric()   { echo "@gsp metric $1 $2"; }               # key value
