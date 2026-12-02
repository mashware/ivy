"""Check real producer values against actual receiver output; never synthesize snapshots."""
import json


def strings(value):
    if isinstance(value, str): yield value
    elif isinstance(value, list):
        for item in value: yield from strings(item)
    elif isinstance(value, dict):
        for key, item in value.items():
            if key not in ("spend", "cost", "usage", "tokens"): yield from strings(item)


def clipping_result(real_snapshot, receiver_document):
    values = [value for value in strings([real_snapshot.get("todo"), real_snapshot.get("pendingQuestion")]) if len(value.encode(errors="replace")) > 2048 or len(value) > 512]
    if not values:
        return {"verified": False, "reason": "Real native producer did not expose a task/question value exceeding the adapter line cap; complementary projection/endpoint tests required"}
    texts = [row if isinstance(row, str) else row.get("text", "") for row in receiver_document.get("lines", [])]
    assert all(len(text.encode()) <= 2048 for text in texts), texts
    assert any(any(word in text.casefold() for word in ("clipped", "truncated", "shortened")) for text in texts), "Real receiver omitted a clipping notice"
    assert not any(value in json.dumps(receiver_document, ensure_ascii=False) for value in values), "Unclipped source value leaked through receiver"
    return {"verified": True, "real_source_max_utf8_bytes": max(len(value.encode(errors="replace")) for value in values), "receiver_notice": True}
