---
title: "C# (preview)"
description: "C# preview-ல இருக்கு. analyze .csproj projects-ஐ படிக்கும், units-ஐ P/Invoke வழியா bridge பண்ணலாம், மேலும் C# CLI அல்லது ASP.NET server-ஐ record பண்ணி, replay பண்ணி, Rust front door-க்கு பின்னாடி வைக்கலாம்."
---

# C# (preview)

| | |
| --- | --- |
| Unit | `public static` methods கொண்ட ஒரு folder |
| Bridge | ஒரு C ABI மேல P/Invoke (JSON dispatcher) |
| Record மற்றும் replay செய்றது | generate செய்யப்பட்ட C# driver (`dotnet` on `PATH`) |
| இப்போதைக்கு | units (`bridge`, `record`, `diff`, `gate`) மற்றும் முழு apps: CLIs மற்றும் ASP.NET servers (`dotnet <app>.dll`)-க்காக `app record`, `app replay` மற்றும் front door |
| நிலை | Verified (Google.Protobuf `CodedOutputStream.ComputeSize.cs`, 2,941/2,941) · Preview: units-ஐ P/Invoke வழியா bridge பண்ணலாம், முழு apps-உம் support செய்யப்படுது; `shadow` மற்றும் `--batch` இல்ல |

`analyze` `.csproj` projects மற்றும் அதுங்களோட NuGet packages-ஐ (crates-க்கு map பண்ணப்பட்டது) படிக்கும், `using` directives-ஐ folders-க்கு resolve பண்ணும், மேலும் C# வித்தியாசமா செய்யுற விஷயங்களை flag பண்ணும்: `decimal`, `dynamic`, LINQ-ஓட deferred queries, `Task`, `lock`, reflection.

ஒரு unit-ஐ bridge பண்ணுங்க, அல்லது build பண்ணப்பட்ட ஒரு முழு app-ஐ record பண்ணுங்க:

```sh
python-anything bridge . <unit>
python-anything app record . -- dotnet out/app.dll
python-anything app record . --http -- dotnet out/app.dll --urls http://127.0.0.1:{port}
python-anything app replay .
python-anything app front-door .
```

C# units P/Invoke வழியா bridge ஆகும் (`records` மற்றும் POCOs, defaults, nullable, lists, dictionaries மற்றும் nested `+` exception types உட்பட). வரம்புகள்: `shadow` மற்றும் `--batch` C#-க்குக் கிடைக்காது, மேலும் generic, `ref`/`out`/`in`, `params`, overloaded மற்றும் `async` methods C#-லயே இருக்கும்.

CI .NET-ஐ install பண்ணாது, அதனால C# tests அது உள்ள machine-ல மட்டும் தான் run ஆகும். Kotlin Gradle fixtures மற்றும் Android JNI-ல tested நிலைல இருக்கு, மேலும் Swift SwiftPM top-level function units-க்கு (`analyze`, `bridge`, `record`, `build`, `diff`, `gate`) macOS arm64-ல tested நிலைல இருக்கு ([Status](/docs/project/status) பாருங்க).
