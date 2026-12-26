// The voice effects for games. What they do to the sound is in voicefx.rs; whether one is on is the shell's to
// say (voice.rs), never a setting: after a start they are off.

export type VoiceEffect = "robot" | "walkieTalkie" | "plushToy" | "cartoon" | "giant" | "megaphone";

/** Line art like the device icons: a 16 x 16 grid, drawn with the stroke. */
export const VOICE_EFFECTS: { key: VoiceEffect; name: string; about: string; d: string }[] = [
  { key: "robot", name: "Robot", about: "Metallic, flat", d: "M8 1.5v2M3.5 3.5h9v7h-9zM5.75 6.5h.01M10.25 6.5h.01M6 8.7h4M5 13.5h6M1.8 6v2.5M14.2 6v2.5" },
  { key: "walkieTalkie", name: "Walkie-talkie", about: "Crackle and a beep", d: "M5 5.5h6v9H5zM10 5.5v-4M6.8 8h2.4M6.8 10h2.4M8 12.4h.01" },
  { key: "plushToy", name: "Plush toy", about: "Tiny and squeaky", d: "M8 4.2a4.6 4.6 0 1 0 0 9.2 4.6 4.6 0 0 0 0-9.2zM4.6 5.7a2 2 0 1 1 1.6-2.6M11.4 5.7a2 2 0 1 0-1.6-2.6M6.3 8h.01M9.7 8h.01M7 10.6q1 .8 2 0" },
  { key: "cartoon", name: "Cartoon", about: "High and wobbly", d: "M2 3h12v8H8l-3 3v-3H2zM5.5 6v1M10.5 6v1M5.8 8.6q2.2 1.2 4.4 0" },
  { key: "giant", name: "Giant", about: "Deep and heavy", d: "M8 1.8a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM3 14V9.5a3 3 0 0 1 3-3h4a3 3 0 0 1 3 3V14M6 10v4M10 10v4" },
  { key: "megaphone", name: "Megaphone", about: "Loud and harsh", d: "M2 6.5v3l2.5.5 7 3.5v-11l-7 3.5zM5 10.3l.8 3.2h1.8l-.8-2.4M13.5 6.5v3" },
];

export const voiceEffect = (key: VoiceEffect) => VOICE_EFFECTS.find((e) => e.key === key)!;

/** An app by its executable's file name in lower case: a path changes with every update of Discord. */
export interface VoiceApp { exe: string; name: string }

export interface VoiceState {
  on: VoiceEffect | null;
  /** Why it is off although the user wanted it. `was_on`: until the app came; false: the app was there first. `by` null: Windows didn't say who is listening. */
  stopped: { effect: VoiceEffect; was_on: boolean; by: { name: string; exe: string | null } | null } | null;
}

export const NO_EFFECT: VoiceState = { on: null, stopped: null };

/** "C:\\Games\\CS2.exe" is "cs2.exe". */
export const exeOf = (path: string) => path.slice(path.lastIndexOf("\\") + 1).toLowerCase();

/** The open apps that could be allowed, each executable once. */
export function allowable(open: { name: string; path: string }[], allowed: VoiceApp[]): VoiceApp[] {
  const known = new Set(allowed.map((a) => a.exe));
  return open.flatMap(({ name, path }) => {
    const exe = exeOf(path);
    if (!exe || known.has(exe)) return [];
    known.add(exe);
    return [{ exe, name }];
  });
}
