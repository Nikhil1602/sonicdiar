# SonicDiar (Node.js)

Meeting audio capture for Node.js and Electron: microphone and system audio on Windows, macOS
and Linux, with echo cancellation, voice activity detection, live transcription in 15
languages and speaker labels. Prebuilt for win32-x64, linux-x64, darwin-arm64 and darwin-x64.

```js
const sd = require('sonicdiar');

await sd.fetchModels('models', 'core');                 // once (13-84 MB)
await sd.fetchModels('models', 'asr', 'auto');           // the Whisper model for this PC (260-570 MB)

const session = new sd.Session({ transcription: {} });
for await (const event of session.events({ seconds: 30 })) {
  if (event.type === 'final') console.log(event.source, event.speaker, event.text);
}
console.log(session.summary);
```

The package with `vulkan` in its name (Windows and Linux) runs Whisper on a graphics card where there
is one that is fast enough, and on the processor everywhere else.

Waiting for events and stopping run off the JavaScript thread (Promises). See the repository's
`docs/sdk.md` for the configuration, every event and the platform notes.
