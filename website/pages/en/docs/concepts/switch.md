---
title: Switch on and off
description: Use enable only after review and disable to restore the original.
---

# Switch on and off

```sh
python-anything enable python/text-py
python-anything map .
python-anything log .
python-anything disable python/text-py
```

This changes the original source, so review the [gate](/docs/concepts/gate) and
[shadow](/docs/concepts/shadow) first. To verify rollback, compare the source with
the copy from before the switch. A marked Python workspace stores its history in
`python/` and can still read earlier files under `rust/`.

## Native bridge reference

<!-- include: docs/how-it-works.md#switch-a-port-on-and-off -->

## One build cache

<!-- include: docs/how-it-works.md#one-build-cache -->
