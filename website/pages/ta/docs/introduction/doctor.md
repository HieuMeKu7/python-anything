---
title: "Doctor"
description: "python-anything doctor மொழி runtimes, agent setup மற்றும் MCP server-ஐ check பண்ணி, ஒவ்வொரு பிரச்சனையையும் சரிபண்ணும் command-ஐக் காட்டும்."
---

# Doctor

```sh
python-anything doctor
python-anything doctor --json
```

`doctor` மொழி runtimes, agent setup மற்றும் MCP server-ஐ check பண்ணி, ஒவ்வொரு பிரச்சனையையும் சரிபண்ணும் command-ஐ print பண்ணும். தேவையான ஏதாவது ஒண்ணு இல்லன்னா exit code 1 கூட வெளியேறும்.

ஒரு runtime, agent setup இல்ல MCP server இல்லாததால இல்ல outdated-ஆ இருக்கிறதால ஒரு step fail ஆகும்போது இதை run பண்ணுங்க. Workflow skill-உம் agents கிட்ட இதையே தான் செய்யச் சொல்லுது.

## ஒவ்வொரு மொழிக்கும் என்ன தேவை

`record`, `diff` மற்றும் `bench` original code-ஐ அதோட சொந்த runtime-ல run பண்ணும்: TS-க்கு Node 22.6+ (இது `.ts` sources-ஐ நேரடியா run பண்ணும்), Python மற்றும் C (ctypes)-க்கு Python 3.9+, Go 1.22+, Ruby 3+, JDK 17+ (`javac` மற்றும் `java`), `kotlinc` (Kotlin), PHP 8+ (`ext-ffi`), .NET SDK (`dotnet`, C#), PowerShell 7.4+ (`pwsh`), Swift 5.9+ (`swiftc`). Node-ல `profile` பண்ண `NODE_OPTIONS`-ல `--cpu-prof`-ஐ அனுமதிக்கிற Node 24+ தேவை. C-க்கு ஒரு C compiler-உம் தேவை. wasm bridges-க்கு `rustup target add wasm32-unknown-unknown` மற்றும் அதுக்குப் பொருந்தற `wasm-bindgen-cli` தேவை; சரியான version-ஐ `build` சொல்லும்.

## Contributors-க்கு

`cargo run -- doctor` உங்க கிட்ட எந்த runtimes இருக்கு, அவற்றோட versions, மற்றும் ஒவ்வொண்ணையும் install இல்ல update பண்ற command-ஐ list பண்ணும். [Contributing](/docs/project/contributing) பாருங்க.
