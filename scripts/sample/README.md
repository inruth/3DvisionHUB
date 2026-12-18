# How the sample dataset was made

`scripts/get-sample.sh` downloads `sample-tree-v1.tar.gz` from this repository's releases. It was
made from the [Single Tree Photogrammetry Dataset](https://github.com/Matt1Up/tree-photogrammetry-dataset)
by Matthew Guertin (2020, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)) like this:

1. Download the dataset's `colmap/images.txt`, `poses/suspect_cameras.txt` (as `suspect.txt`) and
   the 160 photos that `build_tree_sample.py` chooses (all from the main session, `The_Tree-*`;
   the smaller sessions were shot separately and COLMAP placed them a few metres off, which
   showed the scene twice). Run on an empty `<src>/images` it prints the names to download.
   Then resize them:
   `python build_tree_sample.py <src> <build>`
2. Solve camera poses again with this repository's COLMAP module. The dataset's own COLMAP
   export did not line up with its photos (projected points came out about 60 % of the size of
   the tree in the photos), so its poses are only used to choose the photos:
   `bin/loom run sfm.colmap --in images=<build> --out <sfm> --set fov_deg=68.8`
   (all 160 photos registered, mean reprojection error 0.54 px).
3. Package `<sfm>/dataset/images` and `<sfm>/dataset/sparse/0` as `sample-tree/`, with
   `README.txt` (credit and changes), as `sample-tree-v1.tar.gz`.
