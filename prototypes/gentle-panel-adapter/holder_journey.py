"""Independent generic-holder check; this module has no Gentle publisher or grant API."""
import json
import time


def assert_unchanged(before, after):
    assert before == after, {"before": before, "after": after}


def run_holder_journey(*, launch, root, reader, read, release, owner_start, typed,
                       rows, wait_for, input_position, nonce, screenshot):
    holder = reader(launch)
    foreign = {"v": 1, "phase": "Independent fixture owner", "lines": [{"text": "FOREIGN_HOLDER_" + nonce}]}
    result = holder.call("panel_set", {"source": "ivy328-independent-foreign-owner", "document": foreign})
    assert not result.get("error") and not result.get("result", {}).get("isError"), result
    before = read(holder, "foreign-before-release")
    assert "FOREIGN_HOLDER_" + nonce in json.dumps(before), before
    release(launch)
    owner = owner_start()
    assert owner["panelId"] == launch["panelId"] and owner["panelDir"] == launch["panelDir"], (launch, owner)
    typed(owner, "/ivy328-receipt " + nonce, input_position)
    wait_for(lambda: any(row.get("text") == nonce for row in rows(owner, "input")), "TUI exact receiver while holder refuses integration")
    # Hold across two production heartbeat intervals; equality is an actual receiver check.
    observations = []
    for _ in range(3):
        after = read(holder, "foreign-after-Gentle-launch")
        assert_unchanged(before, after)
        observations.append(after)
        time.sleep(5.1)
    screenshot("foreign-holder-and-live-TUI")
    (root / "holder-refusal.json").write_text(json.dumps({"foreign_document": before, "after_launch": observations, "owner": owner, "input_nonce": nonce, "scope": "GUI installed-addon launch under an independent generic holder; receiver unchanged and native input alive; named refusal/attempt outcome requires complementary actual-endpoint witness"}, indent=2))
    holder.close()
    observer = reader(launch)
    time.sleep(5.1)
    assert_unchanged(before, read(observer, "foreign-after-holder-release-no-retry"))
    return {"foreign_receiver_unchanged": True, "native_input_received": True, "automatic_retry_not_observed_seconds": 5.1, "named_refusal_requires_endpoint_witness": True}
