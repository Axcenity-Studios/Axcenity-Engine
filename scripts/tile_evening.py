"""Evens out a repeating texture's once-a-copy features, for the bake scripts
of the built-in materials (assets/surfaces, assets/roads/textures,
assets/trees/textures).

Tiled, a photo's one striking patch, vein cluster or dark stone comes back
in every copy and reads as a grid from across a room or a street. These
functions even such features out in all of a set's maps alike (colour,
normal, occlusion, height), so the grid doesn't come back in a low sun
either, and keep the photo's finer detail and its contrast. They work on
float arrays (0 to 1, the map as stored) and wrap round, as the map tiles.
The ground textures' own copy is in assets/terrain/textures/bake.py.

A bake script imports it with

    sys.path.insert(0, str(Path(__file__).resolve().parents[N] / "scripts"))
    import tile_evening
"""

import numpy as np

LUMA = np.array([0.2126, 0.7152, 0.0722], dtype=np.float32)


def blurred(values: np.ndarray, sigma: float) -> np.ndarray:
    """`values` (one channel) blurred `sigma` texels wide."""
    f = np.fft.fftfreq(values.shape[0])
    g = np.fft.fftfreq(values.shape[1])
    kernel = np.exp(-2.0 * (np.pi * sigma) ** 2 * (f[:, None] ** 2 + g[None, :] ** 2))
    return np.real(np.fft.ifft2(np.fft.fft2(values) * kernel))


def evened(values: np.ndarray, sigma: float, keep: float, power: float, spread=None):
    """`values` (one channel) with its light and dark broader than `sigma`
    texels kept to `keep` round its mean, and its finer detail's contrast
    drawn toward the map's average by `power` (0 to 1; `spread`, the
    detail's own spread round each texel, or one to follow). Gives it and
    the spread."""
    local = blurred(values, sigma)
    detail = values - local
    if spread is None:
        spread = np.sqrt(np.maximum(blurred(detail * detail, sigma), 1e-8))
    gain = (spread.mean() / spread) ** power
    return values.mean() + (local - values.mean()) * keep + detail * gain, spread


def to_linear(srgb: np.ndarray) -> np.ndarray:
    return np.where(srgb <= 0.04045, srgb / 12.92, ((srgb + 0.055) / 1.055) ** 2.4)


def to_srgb(linear: np.ndarray) -> np.ndarray:
    linear = np.clip(linear, 0.0, 1.0)
    return np.where(linear <= 0.0031308, linear * 12.92, 1.055 * linear ** (1 / 2.4) - 0.055)


def even_color(color: np.ndarray, sigma: float, keep: float, power: float, darkest: float = 0.0) -> np.ndarray:
    """An sRGB colour map (grey, or RGB) evened in linear light, every
    channel following its brightness's detail, so tints don't shift. The
    `darkest` share of its texels (a bark's deep cracks) keep their own
    colour, eased into the evened rest over as many again."""
    linear = to_linear(color)
    lum = linear if linear.ndim == 2 else linear @ LUMA
    _, spread = evened(lum, sigma, 1.0, 0.0)
    if linear.ndim == 2:
        out, _ = evened(linear, sigma, keep, power, spread)
    else:
        out = np.stack([evened(linear[..., c], sigma, keep, power, spread)[0] for c in range(3)], -1)
    if darkest > 0.0:
        low, high = np.quantile(lum, [darkest, 2.0 * darkest])
        own = np.clip((high - lum) / max(high - low, 1e-6), 0.0, 1.0)
        own = own if linear.ndim == 2 else own[..., None]
        out = out + (linear - out) * own
    return to_srgb(np.clip(out, 0.0, 1.0))


def even_normal(normal: np.ndarray, sigma: float, keep: float, power: float) -> np.ndarray:
    """An OpenGL normal map (0 to 1) with its broad tilt kept to `keep`
    and its slopes drawn toward the map's average steepness by `power`,
    then levelled (no lean as a whole) and renormalised."""
    n = normal * 2.0 - 1.0
    for channel in range(2):
        n[..., channel], _ = evened(n[..., channel], sigma, keep, 0.0)
    steepness = np.sqrt(np.maximum(blurred(n[..., 0] ** 2 + n[..., 1] ** 2, sigma), 1e-8))
    n[..., :2] *= ((steepness.mean() / steepness) ** power)[..., None]
    n[..., :2] -= n[..., :2].reshape(-1, 2).mean(0)
    n /= np.maximum(np.linalg.norm(n, axis=-1, keepdims=True), 1e-4)
    return (n + 1.0) / 2.0


def even_channel(values: np.ndarray, sigma: float, keep: float, power: float) -> np.ndarray:
    """An occlusion or height channel (0 to 1) evened the same way."""
    out, _ = evened(values, sigma, keep, power)
    return np.clip(out, 0.0, 1.0)


def patched(values: np.ndarray, patches) -> np.ndarray:
    """`values` with each patch ((centre x, y), (half width, half height),
    (where from, as an offset), in texels) blended in from its offset, its
    edge feathered."""
    size_y, size_x = values.shape[:2]
    y, x = np.mgrid[0:size_y, 0:size_x].astype(np.float32)
    out = values.copy()
    for (cx, cy), (rx, ry), (dx, dy) in patches:
        ox = (x - cx + size_x / 2) % size_x - size_x / 2
        oy = (y - cy + size_y / 2) % size_y - size_y / 2
        reach = np.clip(1.0 - (ox / rx) ** 2 - (oy / ry) ** 2, 0.0, 1.0)
        weight = reach * reach * (3.0 - 2.0 * reach)
        if out.ndim == 3:
            weight = weight[..., None]
        moved = np.roll(out, (-dy, -dx), axis=(0, 1))
        out = out + (moved - out) * weight
    return out


def regions_evened(values: np.ndarray, labels: np.ndarray, keep: float) -> np.ndarray:
    """`values` (one channel, or several) with each region's average
    (`labels`, an integer per texel: a board, a stone) drawn to `keep` of
    its distance from the map's average: no one board or stone stands out
    in every copy, and the joints and each one's own grain stay."""
    flat = labels.ravel()
    count = np.bincount(flat).astype(np.float64)
    channels = values[..., None] if values.ndim == 2 else values
    out = channels.copy()
    for c in range(channels.shape[-1]):
        v = channels[..., c]
        means = np.bincount(flat, weights=v.ravel()) / np.maximum(count, 1)
        shift = (means - v.mean()) * (keep - 1.0)
        out[..., c] = v + shift[labels]
    return out[..., 0] if values.ndim == 2 else out
