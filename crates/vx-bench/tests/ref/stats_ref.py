"""Independent reference values for vx-bench statistics, using only exact integer / rational
arithmetic (order statistics, binomial CDF) and 50-digit `decimal` arithmetic (Clopper-Pearson)
from the Python standard library: no scipy, no float special functions.

Prints one JSON object on stdout. Used by tests/stats_reference.rs (optional cross-check; the test
is skipped when python3 is absent) and to generate the constants hard-coded in src/stats.rs tests.

Definitions (must match src/stats.rs):
- order_stat_ci(n, q): 1-based ranks (l, u); l = largest rank with P(B <= l-1) <= alpha/2,
  u = smallest rank with P(B <= u-1) >= 1-alpha/2, B ~ Binomial(n, q); null if outside 1..n.
- clopper_pearson(x, n): lower solves P(B >= x | p) = alpha/2 (0 if x = 0), upper solves
  P(B <= x | p) = alpha/2 (1 if x = n). Solved by 120-step bisection; binomial tails are summed
  from exact integer binomial coefficients in 50-digit decimal log space.
- cp_upper_one_sided(x, n): solves P(B <= x | p) = 1 - confidence.
"""
import json
import math
from fractions import Fraction
from math import comb
from decimal import Decimal, getcontext

getcontext().prec = 50


def order_stat_ci(n, a, b):
    """q = a/b exactly. Exact integer arithmetic on scaled pmf terms T_i = C(n,i) a^i (b-a)^(n-i);
    P(B <= k) = sum_{i<=k} T_i / b^n."""
    total = b ** n
    mean = n * a / b
    sd = math.sqrt(n * (a / b) * (1 - a / b))
    lo_w = max(0, int(mean - 14 * sd) - 2)
    hi_w = min(n, int(mean + 14 * sd) + 2)
    if lo_w > 0 and hi_w < n:
        # Neither tail is inside the window: extend the window to 0 so that the lower sum is exact.
        lo_w = 0
    # terms in the window
    t = comb(n, lo_w) * a ** lo_w * (b - a) ** (n - lo_w)
    terms = {}
    for i in range(lo_w, hi_w + 1):
        terms[i] = t
        if i < n:
            num = t * (n - i) * a
            den = (i + 1) * (b - a)
            assert num % den == 0
            t = num // den
    # Exact CDF inside the window: use whichever tail is fully inside the window.
    if lo_w == 0:
        def cdf_num(k):
            return sum(terms[i] for i in range(0, k + 1))
    else:
        assert hi_w == n, (n, a, b, lo_w, hi_w)
        def cdf_num(k):
            return total - sum(terms[i] for i in range(k + 1, n + 1))
    # condition helpers: cdf(k) <= 1/40  <=>  40*num <= total
    def le_half(k):
        return 40 * cdf_num(k) <= total
    def ge_upper(k):
        return 40 * cdf_num(k) >= 39 * total
    # P(B <= 0) = (b-a)^n / b^n ; P(B <= n-1) = 1 - a^n/b^n
    if not (40 * (b - a) ** n <= total):
        return None
    if not (40 * (total - a ** n) >= 39 * total):
        return None
    k = max(lo_w, 0)
    if not le_half(k):
        # lower boundary must be inside window
        assert lo_w == 0
        return None
    while k + 1 <= n and le_half(k + 1):
        k += 1
    l = k + 1
    k2 = max(lo_w, 0)
    while not ge_upper(k2):
        k2 += 1
    u = k2 + 1
    assert lo_w < l and u <= hi_w + 1
    if u > n:
        return None
    return [l, u]


def _ln_comb(n, k):
    return Decimal(comb(n, k)).ln()


def tail_ge(x, n, p):
    """P(B >= x) for a Decimal p in (0, 1), summing exact-binomial-coefficient terms in log space
    with 50 significant digits (whichever tail has fewer terms)."""
    if x <= 0:
        return Decimal(1)
    if x > n:
        return Decimal(0)
    lp = p.ln()
    lq = (1 - p).ln()

    def term(k):
        return (_ln_comb(n, k) + k * lp + (n - k) * lq).exp()

    if n - x + 1 <= x:
        return sum((term(k) for k in range(x, n + 1)), Decimal(0))
    return 1 - sum((term(k) for k in range(0, x)), Decimal(0))


def bisect_increasing(f, target, iters=120):
    lo, hi = Decimal(0), Decimal(1)
    for _ in range(iters):
        mid = (lo + hi) / 2
        if f(mid) < target:
            lo = mid
        else:
            hi = mid
    return (lo + hi) / 2


D_HALF = Decimal(1) / Decimal(40)


def clopper_pearson(x, n):
    lo = Decimal(0) if x == 0 else bisect_increasing(lambda p: tail_ge(x, n, p), D_HALF)
    hi = Decimal(1) if x == n else bisect_increasing(lambda p: tail_ge(x + 1, n, p), 1 - D_HALF)
    return [float(lo), float(hi)]


def cp_upper(x, n, conf=Decimal("0.95")):
    if x >= n:
        return 1.0
    return float(bisect_increasing(lambda p: tail_ge(x + 1, n, p), conf))


def binom_cdf(k, n, a, b):
    s = sum(comb(n, i) * a ** i * (b - a) ** (n - i) for i in range(0, k + 1))
    return float(Fraction(s, b ** n))


def min_n(a, b):
    # smallest n with (1-q)^n <= 1/40 and q^n <= 1/40, exact.
    n = 1
    while not (40 * (b - a) ** n <= b ** n and 40 * a ** n <= b ** n):
        n += 1
    return n


out = {
    "order_stat_ci": [],
    "clopper_pearson": [],
    "cp_upper": [],
    "binom_cdf": [],
    "min_n": [],
}
for n, a, b in [(30, 1, 2), (100, 1, 2), (1000, 1, 2), (50, 9, 10), (1000, 99, 100), (3687, 999, 1000),
                (3688, 999, 1000), (18000, 999, 1000), (36000, 999, 1000), (500, 1, 10), (2000, 99, 100)]:
    out["order_stat_ci"].append({"n": n, "q_num": a, "q_den": b, "ranks": order_stat_ci(n, a, b)})
for x, n in [(0, 10), (10, 10), (1, 10), (5, 10), (5, 20), (1, 100), (50, 100), (3, 1000), (0, 3600), (12, 18000)]:
    out["clopper_pearson"].append({"x": x, "n": n, "ci": clopper_pearson(x, n)})
for x, n in [(0, 3000), (0, 108000), (2, 1000), (15, 3600)]:
    out["cp_upper"].append({"x": x, "n": n, "upper": cp_upper(x, n)})
for k, n, a, b in [(3, 10, 1, 2), (9, 30, 1, 2), (10, 30, 1, 2), (95, 100, 99, 100), (0, 50, 1, 20), (40, 200, 1, 4)]:
    out["binom_cdf"].append({"k": k, "n": n, "p_num": a, "p_den": b, "cdf": binom_cdf(k, n, a, b)})
for a, b in [(1, 2), (9, 10), (99, 100), (999, 1000)]:
    out["min_n"].append({"q_num": a, "q_den": b, "n": min_n(a, b)})
print(json.dumps(out))
