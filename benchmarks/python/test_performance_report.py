"""Check the two published views against a small run with unequal loop lengths."""

import unittest
from xml.etree import ElementTree

from generate_performance_doc import render
from generate_readme_chart import CATEGORY, build_svg
from performance_metrics import category_ratio, microseconds


def measurement(name, count, python_ms, js_ms):
    return {
        "category": CATEGORY,
        "name": name,
        "data_size": "tiny",
        "iterations": count,
        "jsonatapy_ms": python_ms,
        "js_ms": js_ms,
    }


class PerformanceReportTests(unittest.TestCase):
    def test_tables_and_chart_use_per_call_times_and_geometric_mean(self):
        rows = [measurement("A", 100, 1, 2), measurement("B", 500, 5, 40)]
        report = render({"results": rows})
        self.assertIn("| Realistic Workload | 4.0x |", report)
        self.assertIn("| B | tiny | 500 | 10.000 | - | - | 80.000 |", report)
        for theme in ("dark", "light"):
            chart = ElementTree.fromstring(build_svg(rows, {}, theme, category_ratio(rows)))
            labels = list(chart.itertext())
            self.assertIn("4.0\u00d7 JS / Python", labels)
            self.assertEqual(labels.count("10.00"), 2)
            self.assertIn("80.00", labels)

    def test_missing_pairs_do_not_hide_timings_or_bias_the_summary(self):
        rows = [measurement("A", 100, 1, None), measurement("B", 100, None, 2)]
        self.assertIsNone(category_ratio(rows))
        self.assertIn("| A | tiny | 100 | 10.000 |", render({"results": rows}))
        self.assertEqual(category_ratio([*rows, measurement("C", 10, 2, 1)]), 0.5)

    def test_non_positive_or_missing_iterations_return_none(self):
        for row in (
            {"jsonatapy_ms": 1.0, "iterations": 0},
            {"jsonatapy_ms": 1.0, "iterations": -5},
            {"jsonatapy_ms": 1.0},
        ):
            self.assertIsNone(microseconds(row, "jsonatapy_ms"))


if __name__ == "__main__":
    unittest.main()
