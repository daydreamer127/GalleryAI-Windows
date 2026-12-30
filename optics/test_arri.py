# SPDX-License-Identifier: LicenseRef-PerryLink-GPLNC-1.0
"""Compare the new renderer to the retained Android SDR reference samples."""
from pathlib import Path
import sys
import numpy as np
from anycam.core.dcp import DcpProfile
from anycam.engines import arri

assets = Path(sys.argv[1])
root = assets/"film/arri"
profile = DcpProfile(assets/"dcp/xiaomi14u_wide.dcp")
rows = (Path(__file__).resolve().parents[1]/"film/tests/arri_sdr.tsv").read_text().splitlines()
wb = np.fromstring(rows[0].split("=")[1], sep=",")
scale = float(rows[1].split("=")[1])
groups = {}
for line in rows[3:]:
    look, *values = line.split()
    groups.setdefault(look, []).append(list(map(float, values)))
worst = 0.
for key, values in groups.items():
    samples = np.asarray(values, dtype="f")
    output, _ = arri.render(samples[None,:,:3].copy(), profile, wb[1]/wb, scale,
                            look=None if key == "standard" else root/f"look_{key}.bin",
                            display="sdr", root=root, out_space="srgb", device="cpu")
    error = np.abs(output[0]-samples[:,3:]).max()
    assert np.isfinite(error)
    worst = max(worst, float(error))
print("ARRI SDR",len(rows)-3,"samples, max error", worst)
assert len(groups)==6 and all(len(v)==214 for v in groups.values()) and worst<=0.003
