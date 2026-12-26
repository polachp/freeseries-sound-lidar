import { useEffect, useId, useRef, useState } from "react";
import type { VoiceApi } from "./api";
import { NO_EFFECT, VOICE_EFFECTS, voiceEffect } from "./voice";
import type { VoiceApp, VoiceEffect, VoiceState } from "./voice";

export function VoiceIcon(p: { effect: VoiceEffect }) {
  return (
    <svg className="device-icon" viewBox="0 0 16 16" aria-hidden="true">
      <path d={voiceEffect(p.effect).d} />
    </svg>
  );
}

/** The effect as the shell says it is, from now on. */
export function useVoice(api: VoiceApi): VoiceState {
  const [state, setState] = useState(NO_EFFECT);
  useEffect(() => {
    const stop = api.subscribe(setState);
    return () => void stop.then((unsubscribe) => unsubscribe());
  }, [api]);
  return state;
}

/** Above every page while an effect is on. */
export function VoiceBanner(p: { effect: VoiceEffect; onOff(): void }) {
  return (
    <div className="voice-banner" role="status">
      <VoiceIcon effect={p.effect} />
      <span>
        <b>Voice effect on: {voiceEffect(p.effect).name}</b>
        <small>Everyone who hears your mic hears it. For games only.</small>
      </span>
      <button className="voice-off" onClick={p.onOff}>
        Turn off
      </button>
    </div>
  );
}

/** What `stopped` says to the person. */
const why = ({ was_on, by }: NonNullable<VoiceState["stopped"]>) =>
  !by ? "Windows didn't say who uses your mic, so the effect is off." : was_on ? `Turned off: ${by.name} opened your mic.` : `Not turned on: ${by.name} is using your mic.`;

/** The Mic page's card. The dropdown only selects; the switch is what others hear. */
export function VoiceEffectCard(p: {
  effect: VoiceEffect;
  apps: VoiceApp[];
  state: VoiceState;
  /** The mic runs: without it nobody hears an effect that is on. */
  playing: boolean;
  onEffect(effect: VoiceEffect): void;
  onApps(apps: VoiceApp[]): void;
  onSwitch(on: boolean): void;
  /** Open apps that aren't allowed yet. */
  allowable(): Promise<VoiceApp[]>;
}) {
  const { on, stopped } = p.state;
  const id = useId();
  const [open, setOpen] = useState(false);
  const [found, setFound] = useState<VoiceApp[] | null>(null); // the list being changed: open apps to add
  const box = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const shut = (refocus = true) => {
    setOpen(false);
    if (refocus) trigger.current?.focus();
  };
  useEffect(() => {
    if (!open) return;
    box.current!.querySelector<HTMLElement>("[aria-selected=true]")!.focus();
    const outside = (e: PointerEvent) => box.current?.contains(e.target as Node) || trigger.current?.contains(e.target as Node) || shut(false);
    document.addEventListener("pointerdown", outside);
    return () => document.removeEventListener("pointerdown", outside);
  }, [open]);
  const key = (e: React.KeyboardEvent) => {
    const rows = [...box.current!.querySelectorAll<HTMLElement>("[role=option]")];
    const at = rows.indexOf(document.activeElement as HTMLElement);
    const to = { ArrowDown: Math.min(at + 1, rows.length - 1), ArrowUp: Math.max(at - 1, 0), Home: 0, End: rows.length - 1 }[e.key];
    if (e.key === "Escape") shut();
    else if (to !== undefined) rows[to].focus();
    else return;
    e.preventDefault();
  };
  const change = (apps: VoiceApp[]) => {
    p.onApps(apps);
    if (found) setFound(found.filter((f) => !apps.some((a) => a.exe === f.exe)));
  };
  const exe = stopped?.by?.exe;

  return (
    <section className="effect voice-effect" aria-label="Voice effect">
      <div className="effect-head">
        <label htmlFor={id}>
          <b>Voice effect</b>
        </label>
        <label htmlFor={id} className="effect-state">
          <small>{!on ? "Off. You sound like yourself" : p.playing ? `Everyone hears you as ${voiceEffect(on).name}` : "Works while the mic is on"}</small>
        </label>
        <div className="voice-pick">
          <button
            ref={trigger}
            className={`button voice-trigger${on ? " is-on" : ""}`}
            aria-label={`Effect: ${voiceEffect(p.effect).name}`}
            aria-haspopup="listbox"
            aria-expanded={open}
            onClick={() => setOpen(!open)}
          >
            <VoiceIcon effect={p.effect} />
            {voiceEffect(p.effect).name}
            <svg className="chevron" viewBox="0 0 12 12" aria-hidden="true"><path d="M2.5 4.5 6 8l3.5-3.5" /></svg>
          </button>
          {open && (
            <div ref={box} className="popover" role="listbox" aria-label="Voice effects" onKeyDown={key} onBlur={(e) => e.relatedTarget && !e.currentTarget.contains(e.relatedTarget) && e.relatedTarget !== trigger.current && shut(false)}>
              {VOICE_EFFECTS.map((e) => (
                <button
                  key={e.key}
                  role="option"
                  aria-selected={e.key === p.effect}
                  className={`preset-row${e.key === p.effect ? " is-current" : ""}`}
                  onClick={() => {
                    p.onEffect(e.key);
                    shut();
                  }}
                >
                  <VoiceIcon effect={e.key} />
                  <span className="row-title">{e.name}</span>
                  <span className="row-detail">{e.about}</span>
                </button>
              ))}
            </div>
          )}
        </div>
        <input id={id} type="checkbox" role="switch" className="switch" checked={!!on} onChange={(e) => p.onSwitch(e.target.checked)} />
      </div>
      {stopped && (
        <p className="notice" role="status">
          {why(stopped)}
          {exe && !p.apps.some((a) => a.exe === exe) && (
            <button className="link" onClick={() => (change([...p.apps, { exe, name: stopped.by!.name }]), p.onSwitch(false))}>
              Allow {stopped.by!.name}
            </button>
          )}
        </p>
      )}
      <div className="effect-setup">
        <span>
          {p.apps.length ? <>Allowed: <b>{p.apps.map((a) => a.name).join(", ")}</b>. Any other app that opens your mic turns the effect off.</> : "No app is allowed yet. Any app that opens your mic turns the effect off."}
        </span>
        <button className="button" aria-expanded={!!found} onClick={() => (found ? setFound(null) : p.allowable().then(setFound, () => setFound([])))}>
          {found ? "Done" : "Change"}
        </button>
      </div>
      {found && (
        <ul className="voice-apps" aria-label="Apps that may hear an effect">
          {p.apps.map((a) => (
            <li key={a.exe}>
              <span className="row-title">{a.name}</span>
              <small>{a.exe}</small>
              <button className="link" aria-label={`Remove ${a.name}`} onClick={() => change(p.apps.filter((other) => other !== a))}>
                Remove
              </button>
            </li>
          ))}
          {found.map((a) => (
            <li key={a.exe} className="is-open">
              <span className="row-title">{a.name}</span>
              <small>{a.exe}</small>
              <button className="link" aria-label={`Allow ${a.name}`} onClick={() => change([...p.apps, a])}>
                Allow
              </button>
            </li>
          ))}
          <li className="hint">Open a game to see it here. Leave out what you use for work: a call in an allowed app hears the effect.</li>
        </ul>
      )}
    </section>
  );
}

/** The tag over the other windows, a window of its own (voice.rs). It can be dragged. */
export function VoiceTag(p: { api: VoiceApi }) {
  const { on, stopped } = useVoice(p.api);
  if (!on && !stopped) return null;
  return on ? (
    <div className="voice-tag" data-tauri-drag-region="deep">
      <VoiceIcon effect={on} />
      <b>{voiceEffect(on).name} voice on</b>
      <button className="voice-off" onClick={() => void p.api.set(null)}>
        Turn off
      </button>
    </div>
  ) : (
    <div className="voice-tag is-off" data-tauri-drag-region="deep">
      <span>
        <b>Voice effect turned off</b>
        <small>{stopped!.by ? `${stopped!.by.name} opened your mic` : "Windows didn't say who uses your mic"}</small>
      </span>
    </div>
  );
}
