import React from "react";
import ReactDOM from "react-dom/client";
import "./styles.css";
import App from "./App";
import Quick from "./Quick";
import { VoiceTag } from "./VoiceEffects";
import { githubAutoEq, mockAgent, mockCheck, mockHeadset, mockApps, mockEngine, mockHotkeys, mockInfo, mockLog, mockMic, mockQuick, mockSetup, mockStartup, mockTray, mockVoice, mockWindow, tauriAgent, tauriCheck, tauriHeadset, tauriApps, tauriEngine, tauriHotkeys, tauriInfo, tauriLog, tauriMic, tauriQuick, tauriSetup, tauriStartup, tauriTray, tauriVoice, tauriWindow } from "./api";
import { localSettings } from "./store";

const inTauri = "__TAURI_INTERNALS__" in window;
const root = ReactDOM.createRoot(document.getElementById("root") as HTMLElement);
const quick = location.search.match(/flyout|widget/)?.[0];

const tag = new URLSearchParams(location.search).has("tag");

// The quick controls' windows and the voice effect's tag load this page too. They must not mount App: it would be a second controller of the engine.
if (tag) {
  root.render(
    <React.StrictMode>
      <VoiceTag api={inTauri ? await tauriVoice() : mockVoice()} />
    </React.StrictMode>,
  );
} else if (quick) {
  root.render(
    <React.StrictMode>
      <Quick api={inTauri ? await tauriQuick() : mockQuick()} widget={quick === "widget"} />
    </React.StrictMode>,
  );
} else {
  const [engine, win, log, startup, setup, info, hotkeys, apps, agent, headset, mic, tray, check, voice] = inTauri
    ? await Promise.all([tauriEngine(), tauriWindow(), tauriLog(), tauriStartup(), tauriSetup(), tauriInfo(), tauriHotkeys(), tauriApps(), tauriAgent(), tauriHeadset(), tauriMic(), tauriTray(), tauriCheck(), tauriVoice()])
    : [mockEngine(), mockWindow(), mockLog(), mockStartup(), mockSetup(), mockInfo(), mockHotkeys(), mockApps(), mockAgent(), mockHeadset(), mockMic(), mockTray(), mockCheck(), mockVoice()];

  root.render(
    <React.StrictMode>
      <App engine={engine} win={win} log={log} startup={startup} setup={setup} info={info} hotkeys={hotkeys} apps={apps} agent={agent} headset={headset} mic={mic} tray={tray} check={check} voice={voice} autoStart={!(inTauri && import.meta.env.DEV)} autoEq={githubAutoEq()} settings={localSettings()} />
    </React.StrictMode>,
  );
}
