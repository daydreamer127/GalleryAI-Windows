"""Regenerate the seamless, ranked blue-noise tile used by GPUI (NumPy only)."""
from pathlib import Path

import numpy as np

N = 128
rng = np.random.default_rng(142)
axis = np.minimum(np.arange(N), N - np.arange(N))
kernel = np.exp(-(axis[:, None] ** 2 + axis ** 2) / (2 * 1.5**2))
occupied = np.zeros((N, N), dtype=bool)
density = np.zeros_like(kernel)
rank = np.empty((N, N), dtype=np.uint8)


def set_pixel(i, on):
    occupied.flat[i] = on
    delta = np.roll(kernel, divmod(int(i), N), (0, 1))
    density[:] += delta if on else -delta


def cluster():
    return np.where(occupied, density, -np.inf).argmax()


def void():
    return np.where(occupied, np.inf, density).argmin()


# Relax a half-filled pattern on the torus, then rank both halves.
half = N*N//2
for i in rng.choice(N*N, half, replace=False):
    set_pixel(i, True)
while True:
    i = cluster()
    set_pixel(i, False)
    j = void()
    set_pixel(j, True)
    if i == j:
        break
seed, field = occupied.copy(), density.copy()
for k in range(half-1, -1, -1):
    i = cluster()
    rank.flat[i] = k * 256 // N**2
    set_pixel(i, False)
occupied[:], density[:] = seed, field
for k in range(half, N*N):
    i = void()
    rank.flat[i] = k * 256 // N**2
    set_pixel(i, True)
(Path(__file__).resolve().parents[1] / "native/data/satin.gray").write_bytes(rank.tobytes())
