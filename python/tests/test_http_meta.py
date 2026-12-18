import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from pulse.http_meta import (
    content_type_mime,
    is_failed_status,
    is_json_content_type,
    is_safe_method,
    parse_rate_limit_headers,
    parse_retry_after,
    status_bucket,
)


class HttpMetaTests(unittest.TestCase):
    def test_status_and_content_type(self) -> None:
        self.assertEqual(status_bucket(201), "2xx")
        self.assertEqual(status_bucket(404), "4xx")
        self.assertTrue(is_failed_status(500))
        self.assertFalse(is_failed_status(204))
        self.assertEqual(content_type_mime("application/json; charset=utf-8"), "application/json")
        self.assertTrue(is_json_content_type("application/vnd.api+json"))
        self.assertTrue(is_safe_method("GET"))
        self.assertFalse(is_safe_method("DELETE"))

    def test_rate_limit(self) -> None:
        info = parse_rate_limit_headers(
            [
                ("X-RateLimit-Limit", "60"),
                ("X-RateLimit-Remaining", "12"),
                ("Retry-After", "30"),
            ]
        )
        self.assertEqual(info["limit"], 60)
        self.assertEqual(info["remaining"], 12)
        self.assertEqual(info["retryAfterSecs"], 30)
        self.assertEqual(parse_retry_after("15"), {"kind": "delay", "secs": 15})


if __name__ == "__main__":
    unittest.main()
