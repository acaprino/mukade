"""Local checks for the benchmark itself. No inference or API access."""
import json
import unittest

from mcp_vision import Trial


def request(parts, role="user", collection="messages"):
    return json.dumps({collection: [{"role": role, "content": parts}]}).encode()


class DeliveryTests(unittest.TestCase):
    def setUp(self):
        self.trial = Trial("A")
        self.trial.call({})
        self.data = self.trial.pending.decode()
        self.uri = "data:image/png;base64," + self.data
        self.part = {"type": "image_url", "image_url": {"url": self.uri}}
        self.reply = {"ok": True, "text": self.trial.expected}

    def test_chat(self):
        self.trial.observe(request([self.part]))
        self.assertTrue(self.trial.grade(self.reply))

    def test_responses(self):
        self.trial.protocol = "openai-responses"
        self.trial.observe(request([{"type": "input_image", "image_url": self.uri}], collection="input"))
        self.assertTrue(self.trial.grade(self.reply))

    def test_messages(self):
        self.trial.protocol = "anthropic"
        source = {"type": "base64", "media_type": "image/png", "data": self.data}
        self.trial.observe(request([{"type": "image", "source": source}]))
        self.assertTrue(self.trial.grade(self.reply))

    def test_text_or_incorrect_parts_never_count_as_delivery(self):
        text = {"type": "text", "text": self.data}
        for raw in (request(self.data), request([text]), request([self.part, text]),
                    request([self.part, self.part]), request([self.part], "assistant"),
                    request([{"type": "image_url", "image_url": self.uri}]),
                    request([{"type": "image_url", "image_url": {"url": self.uri + "x"}}]),
                    request([{"type": "input_image", "image_url": self.uri}])):
            trial = Trial("A")
            trial.pending = self.trial.pending
            trial.observe(raw)
            self.assertEqual((trial.delivered, trial.missing), (0, 1))

    def test_stale_copy(self):
        self.trial.observe(request([self.part]))
        self.trial.observe(request([self.part]))
        self.assertEqual(self.trial.replayed, 1)
        self.assertFalse(self.trial.grade(self.reply))

    def test_truncation(self):
        self.trial.observe(request([self.part]))
        self.assertFalse(self.trial.grade(dict(self.reply, truncated=True)))

    def test_failed_process(self):
        self.trial.observe(request([self.part]))
        self.assertFalse(self.trial.grade(self.reply, 4))


if __name__ == "__main__":
    unittest.main()
