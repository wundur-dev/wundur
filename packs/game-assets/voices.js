// list_voices: the voices voice_line can use: the account's, then ElevenLabs' lasting ones.

// The old default voices, which end on 31 December 2026, and what ElevenLabs suggests instead:
// https://elevenlabs.io/docs/help-center/product/voices/my-voices/what-are-default-voices
const REPLACED = [
  ["CwhRBWXzGAHq8TQ4Fs17", "gOupLcAkjEnguROwi4oS", "Darian - Warm Grounded Storyteller"],
  ["EXAVITQu4vr4xnSDxMaL", "OZ0L6eISlOejga3XjDFt", "Talia - Warm Soft Guide"],
  ["FGY2WhTYpPnrIDTdsKH5", "WQP7cQUF5aAS6Axh5yaa", "Elara - Crisp Pro Narrator"],
  ["IKne3meq5aSn9XLyUdCD", "jSuBIjxMKhqIfb0wCK1F", "Baxter - Dry Calm Aussie"],
  ["JBFqnCBsd6RMkjVDRZzb", "6WwXjDDEMyNmFG95zycZ", "Eldrin - Crisp British Baritone"],
  ["N2lVS1w4EtoT3dr4eOWO", "fs2OqxduwXgp9foh2xjK", "Callum - Husky Trickster"],
  ["SAz9YHcvj6GT2YYXdXww", "dvbL7qkNGZY1IqPGZAjM", "Elowen - Upbeat Modern Narrator"],
  ["SOYHLrjzK2X1ezoPC6cr", "10NkTYmU7tSz3Kkl3Lex", "Kaelen - Amateur Warrior"],
  ["TX3LPaxmHKxFdv7VOQHJ", "ktkP7Nsj67dw2zcplQYt", "Lawrence - Bright and Informative"],
  ["Xb7hH8MSUJpSbSDYk0k2", "BFd5oBc2DDna33pSi4Gf", "Alicia - Polished Global Anchor"],
  ["XrExE9yKIg1WjnnlVkGX", "QtY3JBOUKEB5xzrRfOKc", "Maisie - Friendly Casual Neighbor"],
  ["bIHbv24MWmeRgasZH58o", "7QN34D2r3hCNwbOYIeK0", "Warren - Effortless and Cool"],
  ["cgSgspJ2msm6clMCkdW9", "g7LVvkPWALzPxOQbF6OE", "Jade - Upbeat and Natural"],
  ["cjVigY5qzO86Huf0OWal", "l7kNoIfnJKPg7779LI2t", "Eddie - Natural and Helpful"],
  ["iP95p4xoKVk53GoZ742B", "AaOhDHYJ1XLZk74lXhdE", "Caleb - Trusted Guide"],
  ["nPczCjzI2devNBz1zQrb", "8dEUmyPMdDdK91vboYih", "Sawyer - Midnight Storyteller"],
  ["onwK4e9ZLuTAKqWW03F9", "fnYMz3F5gMEDGMWcH1ex", "Finley - Articulate Anchor"],
  ["pFZP5JQG7iQjIQuC4Bku", "22N9cF8z0o7y23njdyaY", "Florence - Atmospheric Storyteller"],
  ["pqHfZKP75CvOlQylNhV4", "FrS6cKLB1wg4WYgPa9GW", "Wyatt - Seasoned Mentor"],
];

export default async function (args, kx) {
  const key = kx.secret("ELEVENLABS_API_KEY");
  if (!key) return kx.fail("No ElevenLabs key: add it in Settings > Tools > Packs.");
  // Listing is v2 of the API (v1's is deprecated); speaking is still v1.
  const api = (kx.setting("elevenlabs_url") || "https://api.elevenlabs.io/v1").replace(/\/v1\/?$/, "/v2");
  const voices = new Map();
  let next = "";
  for (let page = 0; page < 20; page++) {
    const res = kx.fetch(`${api}/voices?page_size=100${next && `&next_page_token=${encodeURIComponent(next)}`}`, { headers: { "xi-api-key": key } });
    if (!res.ok) return kx.fail(`ElevenLabs said ${res.status}: ${res.text()}`);
    const got = res.json();
    for (const v of got.voices || []) voices.set(v.voice_id, v);
    next = (got.has_more && got.next_page_token) || "";
    if (!next) break;
  }
  const replaced = new Map(REPLACED.map(([old, id, name]) => [old, `${name}, ${id}`]));
  const own = [], ending = [];
  for (const v of voices.values()) {
    const labels = Object.values(v.labels || {}).join(", ");
    const line = `${v.voice_id}  ${v.name}${labels ? ` (${labels})` : ""}`;
    if (v.category === "premade" || replaced.has(v.voice_id)) {
      ending.push(line + (replaced.has(v.voice_id) ? ` -> ${replaced.get(v.voice_id)}` : ""));
    } else own.push(line);
  }
  const lasting = REPLACED.filter(([, id]) => !voices.has(id)).map(([, id, name]) => `${id}  ${name}`);
  const parts = [];
  if (own.length) parts.push(`On this account:\n${own.join("\n")}`);
  if (lasting.length) parts.push(`ElevenLabs' lasting voices (from its Voice Library; may need a paid plan):\n${lasting.join("\n")}`);
  if (ending.length) parts.push(`Old default voices, ending 31 December 2026 (-> what ElevenLabs suggests instead):\n${ending.join("\n")}`);
  return { text: parts.join("\n\n") };
}
