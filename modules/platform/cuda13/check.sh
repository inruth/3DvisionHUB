#!/usr/bin/env bash
# Sanity check of the CUDA 13 platform: toolkit, driver, and the torch build of each runtime.
set -u
echo "CUDA_HOME=$CUDA_HOME  TORCH_CUDA_ARCH_LIST=${TORCH_CUDA_ARCH_LIST:-unset}"
nvcc --version | tail -1 || echo "nvcc missing"
nvidia-smi --query-gpu=name,memory.total,driver_version --format=csv,noheader || echo "nvidia-smi missing"
for py in "$LOOM_PY_GS" "$LOOM_PY_GRUT"; do
  [[ -x "$py" ]] || { echo "missing runtime: $py"; continue; }
  "$py" -c 'import torch,sys; print(sys.executable, "torch", torch.__version__, "cuda", torch.version.cuda, "ok" if torch.cuda.is_available() else "NO GPU")'
done
