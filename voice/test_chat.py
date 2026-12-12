import json
import os
import threading
import unittest
from unittest.mock import Mock, patch
import chat


def event(delta):
    return b"data: " + json.dumps({"choices":[{"delta":delta}]}).encode()


class ChatTests(unittest.TestCase):
    def setUp(self):
        self.cancel = threading.Event()
        self.events = []
        self.command = {"text":"Hello", "history":[["question", "answer"]]}
        self.conn = Mock()
        self.play = Mock()

    def report(self, *args):
        self.events.append(args)

    def run_mock(self, lines):
        with patch.dict(os.environ, {"DEEPSEEK_API_KEY":"fixture"}), patch.object(chat,"post",return_value=(self.conn,lines)) as call:
            chat.ask(self.command,self.cancel,self.report,lambda text:(text,2),self.play)
            self.conn.close.assert_called_once()
            return call.call_args.args[-1]

    def test_stream_and_no_actions(self):
        self.command["aloud"]=True
        payload=self.run_mock([event({"content":"First. "}),event({"content":"Second.","tool_calls":[{}]}),b"data: [DONE]"])
        self.assertNotIn("tools",payload)
        self.assertEqual(payload["messages"][-2]["content"],"answer")
        self.assertEqual([c.args[0] for c in self.play.call_args_list],["First.","Second."])
        self.assertEqual(self.events[-1][0],"done")

    def test_custom_thinking_route_includes_preferred_name(self):
        self.command.update(name="Alex Rivera", web=True)
        env = {
            "COMPANION_THINKING_ENDPOINT": "https://models.example/v1/chat/completions",
            "COMPANION_THINKING_MODEL": "reply-model",
            "COMPANION_THINKING_API_KEY": "thinking-fixture",
            "DEEPSEEK_API_KEY": "legacy-fixture",
        }
        with patch.dict(os.environ, env, clear=True), patch.object(
            chat, "post", return_value=(self.conn, [event({"content": "Hi Alex."}), b"data: [DONE]"])
        ) as post:
            chat.ask(self.command, self.cancel, self.report, None, None)
        host, path, key, payload = post.call_args.args
        self.assertEqual((host, path, key), ("models.example", "/v1/chat/completions", "thinking-fixture"))
        self.assertEqual(payload["model"], "reply-model")
        self.assertIn('"Alex Rivera"', payload["messages"][0]["content"])
        self.assertNotIn("tools", payload)
        self.assertNotIn("thinking", payload)

    def test_custom_thinking_does_not_use_legacy_key(self):
        env = {"COMPANION_THINKING_ENDPOINT": "https://models.example/v1/chat/completions",
               "DEEPSEEK_API_KEY": "legacy-fixture"}
        with patch.dict(os.environ, env, clear=True), patch.object(chat, "post") as post:
            chat.ask(self.command, self.cancel, self.report, None, None)
        post.assert_not_called()
        self.assertEqual(self.events[-1][0], "error")

    def test_custom_local_decision_model(self):
        response = Mock()
        response.read.return_value = b'{"choices":[{"message":{"content":"delighted"}}]}'
        env = {"COMPANION_DECISION_ENDPOINT": "http://127.0.0.1:11434/v1/chat/completions",
               "COMPANION_DECISION_MODEL": "expression-model",
               "TYPESAFE_API_KEY": "legacy-fixture"}
        with patch.dict(os.environ, env, clear=True), patch.object(
            chat, "post", return_value=(self.conn, response)
        ) as post:
            chat.mood("Thanks", self.cancel, self.report)
        host, path, key, payload = post.call_args.args
        self.assertEqual((host, path, key), ("127.0.0.1:11434", "/v1/chat/completions", None))
        self.assertEqual(payload["model"], "expression-model")
        self.assertFalse(payload["stream"])
        self.assertTrue(post.call_args.kwargs["local_http"])
        self.assertEqual(self.events, [("mood", "delighted")])

    def test_search_scope_and_sources(self):
        self.command["web"]=True
        sources=[{"url_citation":{"url":url}} for url in ("https://example.org","file:///untrusted")]
        payload=self.run_mock([event({"annotations":sources,"content":"Answer"}),b"data: [DONE]"])
        self.assertEqual(payload["tools"],[{"type":"deepseek_web_search"}])
        self.assertEqual(json.loads(self.events[1][1])["url"],"https://example.org")
        self.assertEqual(sum(e[0]=="source" for e in self.events),1)

    def test_unicode_citation_and_missing_ranges(self):
        self.command["web"]=True
        citation = {"url":"https://example.org/p","title":"Observation","start_index":2,"end_index":6}
        self.run_mock([event({"content":chr(0x1f310)+" Blue sky"}), event({"annotations":[
            {"url_citation":citation},{"url_citation":dict(citation,end_index=200)}]}), b"data: [DONE]"])
        sources = [json.loads(v) for k,v in self.events if k=="source"]
        self.assertEqual([s["quote"] for s in sources],["Blue",""])
        self.assertEqual(sources[0]["title"],"Observation")

    def test_disconnect(self):
        self.run_mock([event({"content":"Partial"})])
        self.assertEqual(self.events[-1][0],"error")

    def test_interrupt(self):
        def lines():
            yield event({"content":"Partial"})
            self.cancel.set()
            yield event({"content":"Late"})
        self.run_mock(lines())
        self.assertEqual(self.events,[("answer","Partial")])

    def test_missing_keys(self):
        with patch.dict(os.environ,{},clear=True),patch.object(chat,"post") as post:
            chat.ask(self.command,self.cancel,self.report,None,None)
            chat.mood("text",self.cancel,self.report)
            post.assert_not_called()
            self.assertEqual([e[0] for e in self.events],["error","notice"])

    def test_mood(self):
        response=Mock()
        response.read.return_value=b'{"answers":{"positive":{"noul":0.91}}}'
        with patch.dict(os.environ,{"TYPESAFE_API_KEY":"fixture"}),patch.object(chat,"post",return_value=(self.conn,response)):
            chat.mood("Thanks",self.cancel,self.report)
        self.assertEqual(self.events,[("mood","delighted")])


if __name__=="__main__":
    unittest.main()
