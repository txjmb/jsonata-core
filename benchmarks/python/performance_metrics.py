"""Reporting conventions shared by the release tables and README chart."""

from statistics import geometric_mean


def microseconds(row, field):
    """Recorded timings are totals in milliseconds for this row's iteration count."""
    total = row.get(field)
    iterations = row.get("iterations")
    if total is None or not iterations or iterations <= 0:
        return None
    return total * 1000 / iterations


def js_ratio(row):
    """Return reference time divided by jsonatapy time, or None for missing pairs."""
    js, py = row.get("js_ms"), row.get("jsonatapy_ms")
    if js and js > 0 and py and py > 0:
        return js / py
    return None


def category_ratio(rows):
    ratios = [ratio for row in rows if (ratio := js_ratio(row)) is not None]
    return geometric_mean(ratios) if ratios else None
