---
title: What is python-anything
description: Port TypeScript and JavaScript to Python one unit at a time and check it against recorded behavior.
---

# What is python-anything

<p class="lead">Keep the original as a reference while you rewrite one TypeScript or JavaScript unit in Python. Test both implementations before changing what callers run.</p>

The CLI generates the wrapper and typed Python stubs. You or your coding agent write
the implementation. `record` saves the original's values, exceptions and effects.
`diff` runs the Python worker on the same inputs and shows where it disagrees.

## What a green check means

A clean replay covers **the inputs you recorded**. It is not a proof for untested inputs or
a speed measurement. The [gate](/docs/concepts/gate) adds fresh inputs, tests, strict
types and generated-file checks. Inspect any accepted differences and any exports kept
in the original. A failure in the worker is not a matching application exception.

## Is Python running yet?

Not by default. Inspect the [shadow module](/docs/concepts/shadow) first. When you are
ready, `enable` changes the source to use the port. `disable` reverses that switch.
The [guided loop](/docs/concepts/go) can switch a verified unit on automatically.
For review without switching, use the [individual steps](/docs/concepts/the-loop).

::: warning Run it on a copy
Recording and replay run real code. Isolate files, services and databases, and remove
production credentials from the environment before starting.
:::

Start with a [small example](/docs/introduction/quick-start) or [set up an agent](/docs/introduction/agents).
This fork also retains the upstream native Rust bridges. Other source languages, whole-app
lifts and the older benchmarks in this documentation refer to those native targets,
not to Python worker support or Python performance.
