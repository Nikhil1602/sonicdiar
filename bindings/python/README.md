# SonicDiar (Python)

Meeting audio capture: microphone and system audio on Windows, macOS and Linux, with echo
cancellation, voice activity detection, live transcription in 15 languages and speaker labels.

```python
import sonicdiar as sd

sd.fetch_models("models", "core")      # once: voice detection + ONNX Runtime (13-84 MB)
sd.fetch_models("models", only="auto")  # the Whisper model for this PC (260-570 MB)

config = {"transcription": {}}
with sd.Session(config) as session:
    for event in session.events(seconds=30):
        if event["type"] == "final":
            print(event["source"], event["speaker"], event["text"])
print(session.summary)
```

The wheel with `vulkan` in its name (Windows and Linux) runs Whisper on a graphics card where there
is one that is fast enough, and on the processor everywhere else.

See the repository's `docs/sdk.md` for the configuration, every event and the platform notes.
