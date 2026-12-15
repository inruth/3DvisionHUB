#!/usr/bin/env bash
# video -> image_set (images/frame_NNNNN.jpg + frames.csv)
set -euo pipefail
source "$GSP_ROOT/lib/gsp.sh"
command -v ffmpeg >/dev/null || { echo "ffmpeg not found" >&2; exit 1; }
FPS="$GSP_P_FPS"; N="$GSP_P_SHARP_PICK"; OUT="$GSP_OUT"
mkdir -p "$OUT/images"
gsp_stage extract frames
if [[ "$N" == "1" ]]; then
  ffmpeg -loglevel error -i "$GSP_IN_VIDEO" -vf "fps=${FPS}" -q:v 1 "$OUT/images/frame_%05d.jpg"
else
  CAND="$OUT/_candidates"; rm -rf "$CAND"; mkdir -p "$CAND"
  ffmpeg -loglevel error -i "$GSP_IN_VIDEO" -vf "fps=$(awk -v f="$FPS" -v n="$N" 'BEGIN{print f*n}')" -q:v 1 "$CAND/c_%06d.jpg"
  gsp_stage sharpest pick
  "$GSP_PY_GS" "$GSP_MODULE_DIR/sharp_pick.py" "$CAND" "$OUT/images" "$N"
  rm -rf "$CAND"
fi
# frames.csv: name, time in seconds from the start of the video
"$GSP_PY_GS" - "$OUT" "$FPS" <<'PY'
import os, sys
out, fps = sys.argv[1], float(sys.argv[2])
names = sorted(os.listdir(os.path.join(out, 'images')))
with open(os.path.join(out, 'frames.csv'), 'w') as f:
    f.write('name,timestamp\n')
    f.writelines(f'{n},{i / fps:.4f}\n' for i, n in enumerate(names))
print(f'{len(names)} frames')
PY
