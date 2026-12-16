"""Tiny PIL line-plot helper (no matplotlib here)."""
import numpy as np
from PIL import Image, ImageDraw, ImageFont

FONT = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"


def panels(path, t, series, title="", width=1600, ph=150, xticks=60, vlines=(), shade=()):
    """series: list of (label, y, ylo, yhi, color) or (label, [(y, color), ...], ylo, yhi)."""
    try:
        font = ImageFont.truetype(FONT, 12)
    except OSError:
        font = ImageFont.load_default()
    left, right, top = 70, 10, 24
    H = top + ph * len(series) + 20
    im = Image.new("RGB", (width, H), "white")
    d = ImageDraw.Draw(im)
    d.text((left, 4), title, fill="black", font=font)
    t0, t1 = float(t[0]), float(t[-1])
    W = width - left - right
    xs = lambda tt: left + (np.asarray(tt) - t0) / (t1 - t0) * W  # noqa: E731
    for i, s in enumerate(series):
        y0 = top + i * ph
        label, ys, lo, hi = s[0], s[1], s[2], s[3]
        if not isinstance(ys, list):
            ys = [(ys, s[4] if len(s) > 4 else "black")]
        for (a, b, col) in shade:
            d.rectangle([xs(a), y0 + 2, xs(b), y0 + ph - 6], fill=col)
        d.rectangle([left, y0 + 2, left + W, y0 + ph - 6], outline="gray")
        d.text((4, y0 + 4), label, fill="black", font=font)
        d.text((4, y0 + 20), "%g" % hi, fill="gray", font=font)
        d.text((4, y0 + ph - 22), "%g" % lo, fill="gray", font=font)
        for tt in range(int(np.ceil(t0 / xticks) * xticks), int(t1) + 1, xticks):
            x = xs(tt)
            d.line([x, y0 + 2, x, y0 + ph - 6], fill=(225, 225, 225))
        for v in vlines:
            d.line([xs(v), y0 + 2, xs(v), y0 + ph - 6], fill=(255, 0, 0))
        for (y, col) in ys:
            yy = np.clip((np.asarray(y, dtype=float) - lo) / (hi - lo), 0, 1)
            py = y0 + ph - 6 - yy * (ph - 8)
            px = xs(t)
            if len(px) <= W // 2:  # sparse series: polyline through the points
                pts = [(float(a), float(b)) for a, b in zip(px, py) if np.isfinite(b)]
                if len(pts) > 1:
                    d.line(pts, fill=col, width=1)
                continue
            # decimate to pixel columns: min/max envelope
            col_i = np.clip(((px - left)).astype(int), 0, W - 1)
            mn = np.full(W, np.nan)
            mx = np.full(W, np.nan)
            order = np.argsort(col_i, kind="stable")
            ci = col_i[order]
            pv = py[order]
            bounds = np.searchsorted(ci, np.arange(W + 1))
            for c in range(W):
                a, b = bounds[c], bounds[c + 1]
                if b > a:
                    mn[c] = np.nanmin(pv[a:b])
                    mx[c] = np.nanmax(pv[a:b])
            prev = None
            for c in range(W):
                if np.isnan(mn[c]):
                    prev = None
                    continue
                d.line([left + c, mn[c], left + c, mx[c]], fill=col)
                if prev is not None:
                    d.line([left + c - 1, prev, left + c, (mn[c] + mx[c]) / 2], fill=col)
                prev = (mn[c] + mx[c]) / 2
    yb = top + ph * len(series)
    for tt in range(int(np.ceil(t0 / xticks) * xticks), int(t1) + 1, xticks):
        d.text((xs(tt) - 10, yb), "%ds" % tt, fill="black", font=font)
    im.save(path)
