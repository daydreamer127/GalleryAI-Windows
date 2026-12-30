# SPDX-License-Identifier: LicenseRef-PerryLink-GPLNC-1.0
"""P3-D65 display processing for GalleryAI's ARRI modes."""
import numpy as np
import torch
import torch.nn.functional as F


def p3_master(pq, hdr, dev):
    """ST 2084 P3-D65 to Display P3 SDR + optional log10 RGB gains.

    Preserve scene ratios below the shoulder. Above 0.55 diffuse white
    the luminance curve approaches white with continuous first derivative.
    Limit out-of-gamut chroma along the constant-luminance neutral axis.
    """
    from anycam.engines.arri import pq_eotf_t, PQ_PEAK_NITS, DIFFUSE_WHITE_NITS
    from anycam.core.output import srgb_oetf_t
    from anycam.core.color import P3_TO_XYZ
    weights = torch.as_tensor(P3_TO_XYZ[1], dtype=torch.float32, device=dev)
    h, w = pq.shape[:2]
    base = np.empty_like(pq, dtype=np.float32)
    gains = np.empty((h//2,w//2,3), dtype=np.float32) if hdr else None
    for start in range(0,h,128):
        block = torch.as_tensor(pq[start:start+128], dtype=torch.float32, device=dev)
        high = pq_eotf_t(block).clamp(0, PQ_PEAK_NITS) / DIFFUSE_WHITE_NITS
        y = (high * weights).sum(dim=-1, keepdim=True)
        over = (y - 0.55).clamp_min(0)
        # Rational shoulder with an endpoint at 1.0 for the 2000 nit neutral.
        extent = PQ_PEAK_NITS / DIFFUSE_WHITE_NITS - 0.55
        mapped = y.clamp_max(0.55) + over / (1 + over * (1 / 0.45 - 1 / extent))
        rgb = high * (mapped / y.clamp_min(1e-12))
        chroma = rgb - mapped
        radius = chroma.amax(dim=-1, keepdim=True)
        room = (1 - mapped).clamp_min(1e-7)
        ratio = radius / room
        excess = (ratio - 0.92).clamp_min(0)
        scale = torch.where(ratio > 0.92,
                            (0.92 + excess / (1 + excess / 0.08)) / ratio.clamp_min(1e-7), 1.)
        low = (mapped + chroma * scale).clamp(0,1)
        base[start:start+len(block)] = srgb_oetf_t(low).cpu().numpy()
        if hdr and len(block) >= 2:
            def pool(v):
                return F.avg_pool2d(v.permute(2,0,1)[None],2)[0].permute(1,2,0)
            gain = (pool(high) / pool(low).clamp_min(1e-8)).clamp(1,10).log10()
            gains[start//2:start//2+len(gain)] = gain.cpu().numpy()
    return base, gains
