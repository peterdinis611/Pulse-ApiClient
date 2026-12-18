import json
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from pulse.grpc_util import decode_frames, describe, encode_frame, parse_trailers, status_name
from pulse.history_analytics import format_markdown, summarize_history


def entry(method: str, url: str, status: int | None, elapsed_ms: float = 100) -> dict:
    payload = {
        "id": f"{method}-{url}-{elapsed_ms}",
        "request": {"method": method, "url": url},
    }
    if status is not None:
        payload["response"] = {"status": status, "elapsedMs": elapsed_ms}
    return payload


class HistoryAnalyticsTests(unittest.TestCase):
    def test_empty(self) -> None:
        summary = summarize_history([entry("GET", "https://a.test/x", None)])
        self.assertEqual(summary["timed"], 0)
        self.assertEqual(summary["failRate"], 0.0)

    def test_stats(self) -> None:
        summary = summarize_history(
            [
                entry("GET", "https://a.test/users?page=1", 200, 100),
                entry("GET", "https://a.test/users?page=2", 500, 300),
                entry("POST", "https://a.test/orders", 201, 50),
                entry("GET", "https://a.test/users", 404, 500),
            ]
        )
        self.assertEqual(summary["timed"], 4)
        self.assertEqual(summary["failures"], 2)
        self.assertEqual(summary["failRate"], 0.5)
        self.assertEqual(summary["slowest"][0]["key"], "GET a.test/users")
        self.assertIn("History", format_markdown(
            [
                entry("GET", "https://a.test/users", 200, 100),
                entry("GET", "https://a.test/users", 500, 300),
            ]
        ))


class GrpcUtilTests(unittest.TestCase):
    def test_describe(self) -> None:
        info = describe("grpc://localhost:50051/helloworld.Greeter/SayHello")
        self.assertEqual(info["service"], "helloworld.Greeter")
        self.assertEqual(info["method"], "SayHello")
        self.assertFalse(info["tls"])

    def test_trailers_and_status(self) -> None:
        trailers = parse_trailers("grpc-status: 5\ngrpc-message: missing\n")
        self.assertEqual(trailers["status"], 5)
        self.assertEqual(trailers["statusName"], "NOT_FOUND")
        self.assertEqual(status_name(0), "OK")

    def test_frames_round_trip(self) -> None:
        frame = encode_frame(b"hello")
        frames = decode_frames(frame)
        self.assertEqual(len(frames), 1)
        self.assertEqual(frames[0]["message"], b"hello")


class CliHistoryGrpcTests(unittest.TestCase):
    def test_cli_history_and_grpc(self) -> None:
        import io
        from contextlib import redirect_stdout

        import pulse_cli

        history_path = Path(__file__).resolve().parents[1] / "examples" / ".out" / "history-sample.json"
        history_path.parent.mkdir(parents=True, exist_ok=True)
        history_path.write_text(
            json.dumps(
                [
                    entry("GET", "https://a.test/users", 200, 120),
                    entry("GET", "https://a.test/users", 500, 400),
                ]
            )
        )
        buf = io.StringIO()
        with redirect_stdout(buf):
            code = pulse_cli.main(["history", str(history_path)])
        self.assertEqual(code, 0)
        payload = json.loads(buf.getvalue())
        self.assertEqual(payload["timed"], 2)

        buf = io.StringIO()
        with redirect_stdout(buf):
            code = pulse_cli.main(["grpc", "describe", "grpcs://api.example.com/pkg.Svc/Do"])
        self.assertEqual(code, 0)
        info = json.loads(buf.getvalue())
        self.assertTrue(info["tls"])
        self.assertEqual(info["method"], "Do")


if __name__ == "__main__":
    unittest.main()
