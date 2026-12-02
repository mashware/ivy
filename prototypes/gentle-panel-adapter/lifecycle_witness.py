"""Receiver-only lifecycle predicates; no publisher, process signal or state inference."""
def line_texts(document):
    return {row if isinstance(row, str) else row.get("text", "") for row in document.get("lines", [])}


def changed_lifecycle(before, after, accepted_words):
    assert after.get("attention") != "done", after
    new_lines = line_texts(after) - line_texts(before)
    return any(any(word in text.casefold() for word in accepted_words) for text in new_lines)
