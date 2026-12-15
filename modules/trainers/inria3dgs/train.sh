#!/usr/bin/env bash
# colmap_dataset (+ init point cloud) -> Inria 3DGS model + splat.ply
set -euo pipefail
source "$GSP_ROOT/lib/gsp.sh"
GS="$GSP_VENDOR/gaussian-splatting"
WORK="$GSP_OUT/work"; MODEL="$GSP_OUT/model"
gsp_stage prepare
R="$("$GSP_PY_GS" "$GSP_MODULE_DIR/prepare.py" "$WORK")"      # prints the -r value
ARGS=(-s "$WORK" -m "$MODEL" -r "$R" --data_device "$GSP_P_DATA_DEVICE" --sh_degree "$GSP_P_SH_DEGREE"
      --iterations "$GSP_P_ITERATIONS" --save_iterations "$GSP_P_ITERATIONS"
      --densify_until_iter "$GSP_P_DENSIFY_UNTIL_ITER" --densification_interval "$GSP_P_DENSIFICATION_INTERVAL"
      --densify_grad_threshold "$GSP_P_DENSIFY_GRAD_THRESHOLD" --disable_viewer)
[[ "$GSP_P_EXPOSURE" == 1 ]] && ARGS+=(--train_test_exp)          # per-image 3x4 colour transform
if [[ -L "$WORK/depths" ]]; then                                  # prepare linked dataset depths/
  ARGS+=(-d depths --depth_l1_weight_init "$GSP_P_DEPTH_WEIGHT"
         --depth_l1_weight_final "$(python3 -c "print($GSP_P_DEPTH_WEIGHT / 100)")")
elif python3 -c "import sys; sys.exit(not float('$GSP_P_DEPTH_WEIGHT') > 0)"; then
  echo "depth_weight $GSP_P_DEPTH_WEIGHT but the dataset has no depths/ (enable the depth step); no depth loss"
fi
if python3 -c "import sys; sys.exit(not float('$GSP_P_FREESPACE_WEIGHT') > 0)"; then   # LiDAR free space
  PTS="${GSP_IN_INIT:-$GSP_IN_DATASET/sparse/0/points3D.ply}"
  if [[ -d "$GSP_IN_DATASET/depths" && -f "$PTS" ]]; then
    gsp_stage freespace
    "$GSP_PY_GS" "$GSP_ROOT/lib/gsp_freespace.py" "$GSP_IN_DATASET" "$PTS" "$WORK/freespace.pt" \
      "$GSP_P_FREESPACE_VOXEL" "$GSP_P_FREESPACE_MARGIN" "$GSP_P_FREESPACE_MIN_HITS"
    ARGS+=(--freespace_grid "$WORK/freespace.pt" --freespace_weight "$GSP_P_FREESPACE_WEIGHT")
  else
    echo "freespace_weight $GSP_P_FREESPACE_WEIGHT but the dataset has no depths/ (enable the depth step) or no points; no free-space loss"
  fi
fi
if [[ -n "$GSP_P_START_CHECKPOINT" ]]; then
  ARGS+=(--start_checkpoint "$GSP_P_START_CHECKPOINT")         # retry: continue, keep older checkpoints
else
  rm -f "$MODEL"/chkpnt*.pth
fi
if (( GSP_P_CHECKPOINT_EVERY > 0 )); then
  ARGS+=(--checkpoint_iterations $(seq "$GSP_P_CHECKPOINT_EVERY" "$GSP_P_CHECKPOINT_EVERY" $((GSP_P_ITERATIONS - 1))))
fi
# shellcheck disable=SC2206
[[ -n "$GSP_P_EXTRA_ARGS" ]] && ARGS+=($GSP_P_EXTRA_ARGS)
mkdir -p "$MODEL" && echo "{\"max_width\": $GSP_P_MAX_WIDTH}" > "$MODEL/gsp_train.json"   # render uses the trained width
echo "train.py ${ARGS[*]}"
gsp_stage train
# big image buffers via mmap, so decoded PNGs are returned to the OS when freed (glibc would keep them)
export MALLOC_MMAP_THRESHOLD_=1048576
"$GSP_PY_GS" "$GS/train.py" "${ARGS[@]}"
cp "$MODEL/point_cloud/iteration_${GSP_P_ITERATIONS}/point_cloud.ply" "$GSP_OUT/splat.ply"
rm -f "$MODEL"/chkpnt*.pth                                      # only needed to resume a failed run
ls -lh "$GSP_OUT/splat.ply"
