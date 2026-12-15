#
# Copyright (C) 2023, Inria
# GRAPHDECO research group, https://team.inria.fr/graphdeco
# All rights reserved.
#
# This software is free for non-commercial, research and evaluation use 
# under the terms of the LICENSE.md file.
#
# For inquiries contact  george.drettakis@inria.fr
#

import torch
from torch import nn
import numpy as np
from utils.graphics_utils import getWorld2View2, getProjectionMatrix
from utils.general_utils import PILtoTorch
import cv2

class Camera(nn.Module):
    def __init__(self, resolution, colmap_id, R, T, FoVx, FoVy, depth_params, image, invdepthmap,
                 image_name, uid,
                 trans=np.array([0.0, 0.0, 0.0]), scale=1.0, data_device = "cuda",
                 train_test_exp = False, is_test_dataset = False, is_test_view = False
                 ):
        super(Camera, self).__init__()

        self.uid = uid
        self.colmap_id = colmap_id
        self.R = R
        self.T = T
        self.FoVx = FoVx
        self.FoVy = FoVy
        self.image_name = image_name

        try:
            self.data_device = torch.device(data_device)
        except Exception as e:
            print(e)
            print(f"[Warning] Custom device {data_device} failed, fallback to default cuda device" )
            self.data_device = torch.device("cuda")

        resized_image_rgb = PILtoTorch(image, resolution)
        gt_image = resized_image_rgb[:3, ...].clamp(0.0, 1.0)
        if resized_image_rgb.shape[0] == 4:
            alpha = resized_image_rgb[3:4, ...].clone()
        else:
            alpha = torch.ones_like(resized_image_rgb[0:1, ...])

        if train_test_exp and is_test_view:
            if is_test_dataset:
                alpha[..., :alpha.shape[-1] // 2] = 0
            else:
                alpha[..., alpha.shape[-1] // 2:] = 0

        # gsp: images kept in host RAM are stored as uint8 (the source PNGs are 8-bit, so this is
        # lossless) and turned into float on access: 4x less RAM with data_device=cpu.
        self._u8 = self.data_device.type == "cpu"
        if self._u8:
            self._image = (gt_image * 255.0 + 0.5).to(torch.uint8)
            self._alpha = (alpha * 255.0 + 0.5).to(torch.uint8)
        else:
            self._image = gt_image.to(self.data_device)
            self._alpha = alpha.to(self.data_device)
        self.image_width = self._image.shape[2]
        self.image_height = self._image.shape[1]

        # gsp: the depth map is kept as read (uint16, at the file's size, often lower than the image)
        # and scaled / resized (nearest) on access; pixels without depth (0, e.g. sparse LiDAR) are
        # left out of the depth loss via depth_mask. Upstream kept a full-size float map per image
        # and a mask of ones.
        self._depth_raw = None
        self.depth_reliable = False
        if invdepthmap is not None:
            raw, self._depth_unit = invdepthmap
            self._depth_raw = raw[..., 0] if raw.ndim != 2 else raw
            self._depth_scale, self._depth_offset = 1.0, 0.0
            self.depth_reliable = True
            if depth_params is not None:
                if depth_params["scale"] < 0.2 * depth_params["med_scale"] or depth_params["scale"] > 5 * depth_params["med_scale"]:
                    self.depth_reliable = False
                if depth_params["scale"] > 0:
                    self._depth_scale, self._depth_offset = depth_params["scale"], depth_params["offset"]

        self.zfar = 100.0
        self.znear = 0.01

        self.trans = trans
        self.scale = scale

        self.world_view_transform = torch.tensor(getWorld2View2(R, T, trans, scale)).transpose(0, 1).cuda()
        self.projection_matrix = getProjectionMatrix(znear=self.znear, zfar=self.zfar, fovX=self.FoVx, fovY=self.FoVy).transpose(0,1).cuda()
        self.full_proj_transform = (self.world_view_transform.unsqueeze(0).bmm(self.projection_matrix.unsqueeze(0))).squeeze(0)
        self.camera_center = self.world_view_transform.inverse()[3, :3]
        
    @property
    def original_image(self):
        return self._image.float() / 255.0 if self._u8 else self._image

    @property
    def alpha_mask(self):
        return self._alpha.float() / 255.0 if self._u8 else self._alpha

    def _depth_raw_resized(self):
        d = torch.from_numpy(self._depth_raw.astype(np.float32)).cuda()[None, None]
        return torch.nn.functional.interpolate(d, size=(self.image_height, self.image_width), mode="nearest")[0]

    @property
    def invdepthmap(self):
        if self._depth_raw is None:
            return None
        d = self._depth_raw_resized()
        return torch.where(d > 0, d * self._depth_unit * self._depth_scale + self._depth_offset, torch.zeros_like(d)).clamp_min(0)

    @property
    def depth_mask(self):
        if self._depth_raw is None:
            return None
        return (self._depth_raw_resized() > 0).float() * float(self.depth_reliable)

class MiniCam:
    def __init__(self, width, height, fovy, fovx, znear, zfar, world_view_transform, full_proj_transform):
        self.image_width = width
        self.image_height = height    
        self.FoVy = fovy
        self.FoVx = fovx
        self.znear = znear
        self.zfar = zfar
        self.world_view_transform = world_view_transform
        self.full_proj_transform = full_proj_transform
        view_inv = torch.inverse(self.world_view_transform)
        self.camera_center = view_inv[3][:3]

