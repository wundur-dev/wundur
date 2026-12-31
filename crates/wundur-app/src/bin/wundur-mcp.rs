//! `wundur-mcp <socket> <token>`: the tool server (MCP, over stdin and stdout) an agent is
//! started with while Wundur drives its session. Its tools reach the other sessions in the
//! window: `list_sessions`, `send_message` and `ask_for_review`, the cards it shows the person
//! (`ask_to_choose`, `present_card`), and the tools the person made
//! from command-line programs in Settings (asked of the window when the agent lists them). It knows only what the tools are called and what
//! they take; each call goes to the window over its local socket as one line,
//! `{"token": ..., "event": "mcp", "payload": {"tool": ..., "arguments": ...}}`, and the
//! window's answer, `{"text": ..., "error": bool}`, is the call's result. With the window gone
//! a call says so.
//!
//! MCP over stdio is JSON-RPC 2.0, one message per line.

// The list of tools is one `json!`, longer than the usual limit.
#![recursion_limit = "256"]

use std::io::{BufRead, BufReader, Write};

use interprocess::local_socket::traits::Stream as _;
use interprocess::local_socket::{GenericFilePath, Stream, ToFsName};
use serde_json::{Value, json};
use wundur_core::shipped_skills;

/// The protocol version answered when the agent asks for one this does not know.
const PROTOCOL: &str = "2025-06-18";

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (Some(socket), Some(token)) = (args.get(1), args.get(2)) else {
        eprintln!("usage: wundur-mcp <socket> <token>");
        return;
    };
    let stdin = std::io::stdin();
    let out = std::sync::Arc::new(std::sync::Mutex::new(std::io::stdout()));
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let Ok(msg) = serde_json::from_str::<Value>(&line) else { continue };
        // Notifications (no id) need no answer.
        let Some(id) = msg.get("id").cloned() else { continue };
        let method = msg.get("method").and_then(Value::as_str).unwrap_or_default();
        let params = msg.get("params").cloned().unwrap_or(Value::Null);
        let reply = match method {
            "initialize" => {
                let version = params.get("protocolVersion").and_then(Value::as_str).unwrap_or(PROTOCOL);
                Ok(json!({
                    "protocolVersion": version,
                    "capabilities": { "tools": {} },
                    "serverInfo": { "name": "wundur", "version": env!("CARGO_PKG_VERSION") },
                    "instructions": INSTRUCTIONS,
                }))
            }
            "ping" => Ok(json!({})),
            "tools/list" => {
                // Wundur's own, then the person's (from the window; none when it is not there).
                let mut all = tools().as_array().cloned().unwrap_or_default();
                all.push(shipped_skills::tool());
                let theirs = ask(socket, token, &json!({ "list": true }));
                let theirs = theirs.and_then(|v| v.get("tools").and_then(Value::as_array).cloned()).unwrap_or_default();
                remember_limits(&theirs);
                all.extend(theirs);
                Ok(json!({ "tools": all }))
            }
            "tools/call" => {
                // Each call on its own thread, answered when it ends: one call waiting (on an
                // Allow card, a model job, the person's choice) never holds up the others.
                let tool = params.get("name").and_then(Value::as_str).unwrap_or_default().to_string();
                let arguments = params.get("arguments").cloned().unwrap_or(json!({}));
                let (socket, token, out) = (socket.clone(), token.clone(), out.clone());
                std::thread::spawn(move || {
                    let result = call(&socket, &token, &tool, &arguments);
                    write(&out, &json!({ "jsonrpc": "2.0", "id": id, "result": result }));
                });
                continue;
            }
            _ => Err(json!({ "code": -32601, "message": format!("unknown method {method}") })),
        };
        let answer = match reply {
            Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
            Err(error) => json!({ "jsonrpc": "2.0", "id": id, "error": error }),
        };
        if !write(&out, &answer) {
            break;
        }
    }
}

/// One message to the agent, a whole line at a time (calls answer from several threads).
fn write(out: &std::sync::Mutex<std::io::Stdout>, msg: &Value) -> bool {
    let mut out = out.lock().unwrap_or_else(|e| e.into_inner());
    writeln!(out, "{msg}").and_then(|_| out.flush()).is_ok()
}

/// The longest a call waits for the window before giving up with a clear error: longer than
/// any tool's own limit (an Allow card is withdrawn after 10 minutes, a model job stops after
/// 10), so it only fires when something went wrong.
const CALL_LIMIT: std::time::Duration = std::time::Duration::from_secs(25 * 60);
/// What a tool of the person's may add on top of its own timeout: the Allow card's 10
/// minutes and some slack.
const ASK_AND_SLACK: u64 = 15 * 60;

/// The person's tools' own timeouts (from the window's tool list), by name.
static LIMITS: std::sync::Mutex<Option<std::collections::HashMap<String, u64>>> = std::sync::Mutex::new(None);

fn remember_limits(tools: &[Value]) {
    let mut limits = LIMITS.lock().unwrap_or_else(|e| e.into_inner());
    let map = limits.get_or_insert_with(Default::default);
    for t in tools {
        if let (Some(name), Some(secs)) = (t["name"].as_str(), t["_meta"]["wundur/timeoutSecs"].as_u64()) {
            map.insert(name.to_string(), secs);
        }
    }
}

/// How long to wait for `tool`: [`CALL_LIMIT`], or longer for a tool whose own timeout is.
fn limit_for(tool: &str) -> std::time::Duration {
    let own = LIMITS.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|m| m.get(tool).copied());
    CALL_LIMIT.max(std::time::Duration::from_secs(own.unwrap_or(0).saturating_add(ASK_AND_SLACK)))
}

/// What every agent is told about these tools at the start of its session (Claude Code keeps
/// a server's instructions in context even while its tools wait to be searched for, and cuts
/// them past 4,096 characters): the behaviour wanted most first.
const INSTRUCTIONS: &str = "Wundur Studio is the app this session runs in: a window that shows your replies as Markdown and can do more with them than a terminal can.\n\
- Commands for the person to run themselves: put them in a code block with run after the language on its opening fence (```sh run), one command per line, in order. Wundur shows a Run button on it that types them into a terminal in this folder; nothing runs until they press it, and they can copy the commands instead. Leave run off code you only show, and off commands you run yourself. Chain lines that depend on each other with &&.\n\
- A file path in backticks (`src/main.rs:12`) becomes a link that opens the file, at that line.\n\
Its tools:\n\
- read_skill: instructions that come with Wundur for whole jobs; when one fits, read it before you start. character-builder: before making or changing any human with the character_ tools. character-from-picture: one that looks like a picture, theirs or one you propose. game-craft: any work on a game; keeps the person's story theirs from session to session.\n\
- add_tasks: whenever the person has to do something themselves (sign up or sign in somewhere, accept an agreement, add a secret or a DNS record, test on a device, decide something), hand it to them as task cards with add_tasks instead of listing the steps in your reply. One card per step, in order, with the command to run and the page to open when there is one. Never put secret values in a card. The cards are numbered within their list: mention one by list and number (\"step 2 of API service chores\"), not by its id. See what is still open with list_tasks, and tick a step off with complete_task once you have checked it is done.\n\
- notify: tell the person when long work finishes, needs their decision, or went wrong (one notice per thing, not progress updates).\n\
- ask_for_review: ask another agent for a read-only second opinion on work in this folder.\n\
- list_sessions, send_message: reach the person's other open sessions (other agents, other folders); the person sees every message and may have to allow it.\n\
- look_at_model: look at 3D models (GLB/glTF) yourself, from fixed angles, several side by side, with their facts and warnings; check every model you make or change with it. show_model: open one in the person's model viewer.\n\
- voxel_new, voxel_edit, voxel_script, voxel_view, voxel_export: build a game asset from voxels with shape ops or a short script (props, kits, weapons, towers), look at it as you go, and write it as a low-poly GLB.\n\
- character_new, character_edit, character_match, character_view, character_look, character_motion, character_options, character_export, show_character: build a realistic human with sliders, hair and clothes, live in a tab the person watches and can also change, and write it as a rigged GLB.\n\
- pack_sprites: cut the sprites out of a sheet (one you made, with a plain or transparent background) and pack them into a game-ready sheet with its JSON; it opens for the person. show_sprite_sheet: open an existing sheet.\n\
- The person's tool packs (make_image, edit_image, model_from_*, rig_model, music, sound_effect, voice_line and others) make game assets and more: search for them when a task needs one.\n\
- ask_to_choose: when the person should pick between pictures or models you made (variants, an edit and its original), or confirm one, show them with this rather than describing them or asking in text. Ask when it is a matter of their taste or you are unsure; skip it when they said to just go ahead.\n\
- present_card: show the person one of Wundur's cards (3D asset, image, sound effect, and others their account offers), filled in from what you know, when they should make or approve the thing themselves. They press its button, which is where it is spent; what they make comes back to you as a message.";

/// The tools, as MCP describes them.
fn tools() -> Value {
    json!([
        {
            "name": "list_sessions",
            "description": "List the other sessions open in Wundur: each one's name, its agent and its folder. Use a name from here with send_message.",
            "inputSchema": { "type": "object", "properties": {} },
        },
        {
            "name": "send_message",
            "description": "Send a message to another session open in Wundur, by its name (see list_sessions). Its agent gets it as a new turn, marked as coming from this session (not from the person); it can answer with send_message to this session. Use it to hand work over (\"the release is out: update the download page\") or to ask for something. The person sees every message and may have to allow it first.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "to": { "type": "string", "description": "The other session's name, as list_sessions gives it." },
                    "message": { "type": "string", "description": "What to say: complete on its own, since the other agent has not seen this conversation." },
                },
                "required": ["to", "message"],
            },
        },
        {
            "name": "notify",
            // Loaded from the start of the session (not waiting to be searched for): wanted
            // whenever the person has steps of their own.
            "_meta": { "anthropic/alwaysLoad": true },
            "description": "Tell the person something in Wundur's inbox: the one place they see notices from all their sessions at once. Use it when something deserves their attention while they may be looking elsewhere: a long task is done, a decision waits on them, or something went wrong that they should know about. One notice per thing worth their attention, not progress updates; it doesn't wait for an answer. Clicking it opens this session.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "title": { "type": "string", "description": "A short headline, under about 60 characters: \"Release 0.2.4 is built\", \"Pick a database for the save system\"." },
                    "message": { "type": "string", "description": "Optional detail, a sentence or two." },
                    "kind": { "type": "string", "enum": ["info", "done", "needs_you", "problem"], "description": "What it is about: done (finished), needs_you (a decision or input waits on the person), problem (something went wrong), or info." },
                    "choices": { "type": "array", "items": { "type": "string" }, "description": "For needs_you: up to six short answers to offer as buttons (\"Cloudflare Pages\", \"The VPS\"); the person can also write their own. Their answer comes to this session as their next message." },
                },
                "required": ["title"],
            },
        },
        {
            "name": "add_tasks",
            // Loaded from the start of the session (not waiting to be searched for): wanted
            // whenever the person has steps of their own.
            "_meta": { "anthropic/alwaysLoad": true },
            "description": "Use this instead of listing steps the person must take in your reply. Gives the person a checklist of things THEY need to do, shown in Wundur Studio as cards they tick off (outside the chat, kept until done): steps you cannot take yourself, such as signing in somewhere, accepting an agreement, adding a DNS record, setting a secret, testing on their device, or deciding something. Use it instead of listing such steps in your reply. One task per step, in the order to do them; put a command they should run in `command` (shown with a copy button) and a page in `link`. Not for your own plan or steps you will do yourself. Never put secret values in a task. The person sees the cards numbered 1, 2, 3 within the list; when you mention one, call it by that number, not by its id.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "title": { "type": "string", "description": "What the list is for, short: \"API service chores\", \"Before the 0.3 release\"." },
                    "tasks": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "title": { "type": "string", "description": "The step, as an instruction: \"Accept Apple's developer agreement\"." },
                                "detail": { "type": "string", "description": "Optional: a sentence or two on how, or why it matters." },
                                "command": { "type": "string", "description": "Optional: a command to run for it." },
                                "link": { "type": "string", "description": "Optional: a page to open for it." },
                            },
                            "required": ["title"],
                        },
                    },
                },
                "required": ["title", "tasks"],
            },
        },
        {
            "name": "complete_task",
            // Loaded from the start of the session (not waiting to be searched for): wanted
            // whenever the person has steps of their own.
            "_meta": { "anthropic/alwaysLoad": true },
            "description": "Tick off one of the person's tasks (from add_tasks) once you have checked it is done (for example, the DNS record now resolves). Pass done: false to put one back.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "integer", "description": "The task's id, as add_tasks or list_tasks gave it." },
                    "done": { "type": "boolean", "description": "Done (the default) or not." },
                },
                "required": ["id"],
            },
        },
        {
            "name": "list_tasks",
            // Loaded from the start of the session (not waiting to be searched for): wanted
            // whenever the person has steps of their own.
            "_meta": { "anthropic/alwaysLoad": true },
            "description": "The person's task lists for this folder: each task's step number (as the person sees it), its id (for complete_task) and whether it is done.",
            "inputSchema": { "type": "object", "properties": {} },
        },
        {
            "name": "look_at_model",
            "description": "Look at 3D models yourself: draws GLB or glTF models to one picture and returns it, with each model's facts. A row per model, a column per fixed camera angle (default front, left side, back, three-quarter), the same camera and studio light for every model, so differences come from the models and not the framing. Use it to check a model you made or changed (model_from_*, rig_model, edits), to compare variants side by side, or to look closely at hands, feet or a face with focus. The facts list triangles, vertices, size, every texture's size and format, the skeleton, animations and shapes; warnings flag textures that failed to load (they show magenta), WebP textures not marked as such, fully metallic materials that look black in most engines, and extensions it can't read. glTF models face +Z; if a model's front column shows its side, say which way it faces (facing, or 'path @+x'). Free and quick (well under a second a model). The picture is saved in the project's .wundur/looks/ (ignored by git).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "models": { "type": "string", "description": "The models: one path (in the project, absolute, or ~/...), or several separated by commas (a row each, in this order). Add ' @+x' (or @-x, @-z) after a path when that model faces another way than +Z." },
                    "views": { "type": "string", "description": "Camera angles, comma-separated, from: front, back, left, right, three-quarter, back-three-quarter, top, bottom. Default: front, left, back, three-quarter." },
                    "facing": { "type": "string", "enum": ["+z", "-z", "+x", "-x"], "description": "Which way the models face (default +z, glTF's convention); each is turned so 'front' shows its front." },
                    "animation": { "type": "string", "description": "Pose them in an animation (part of its name, e.g. run); default their rest pose." },
                    "time": { "type": "string", "description": "When in the animation: seconds (0.4) or a share of it (50%). Default its start." },
                    "shapes": { "type": "string", "description": "Its shapes (morph targets, blend shapes) to switch on, comma-separated, each with how far (1 when left out): Smile 0.6, viseme_aa. Default none; the facts list their names. With focus head, to check a face." },
                    "focus": { "type": "string", "description": "A close-up: a joint name or part of one (head, hand, foot_l), a region of the model's box (front top, bottom, left front bottom), or x,y,z fractions of its box (0.5,0.1,0.9). If nothing matches, the facts list its joints." },
                    "zoom": { "type": "number", "description": "How much closer a close-up is (default 3)." },
                    "same_scale": { "type": "boolean", "description": "Keep the models' sizes relative to each other (one camera distance for all) instead of each filling its picture." },
                    "labels": { "type": "string", "description": "Names for the rows, comma-separated in the models' order (default: the file names)." },
                    "size": { "type": "integer", "description": "Pixels per view (default: what fits one readable picture, up to 512)." },
                    "name": { "type": "string", "description": "File name for the picture, without extension." },
                },
                "required": ["models"],
            },
        },
        {
            "name": "show_model",
            "description": "Show a 3D model (GLB or glTF) to the person: opens it in Wundur's model viewer, a tab beside the chat where they can turn and zoom it, play its animations and see it on a floor. Use after making or changing a model so the person sees it; use look_at_model to look at it yourself.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "model": { "type": "string", "description": "The model: a path in the project, absolute, or ~/..." },
                    "animation": { "type": "string", "description": "An animation to play as it opens (part of its name, e.g. walk)." },
                },
                "required": ["model"],
            },
        },
        {
            "name": "character_new",
            "description": "Make a human for a game, realistic or drawn like a comic: a .character.json in the project, opened in the person's character tab, where they watch it change as you work and can move the sliders themselves. Free and local. The body is an adult's, a woman's as it starts, with a standard Mixamo-named skeleton. For a man set masculine to 1 and give him his own hair (base_crop, base_side_part, short01 to short04, or base_undercut); beard and the beard_ sliders paint stubble up to a short beard in the hair's colour, chest_hair and limb_hair the rest; sliders shape body, face, heritage, skin and style (painted, painted_clothes, ink, outline, bold: 0.6, 0.6, 0.6, 0.3, 0.6 looks like a comic; the paint_ sliders at about 0.7 with painted at 1 paint the face by hand, as in an animated film; stylized, 0 to 1, gives it the proportions of a stylized game or film, larger head and eyes, smaller nose, tapered jaw, and the toon_ sliders each of those alone), and hair, brows, lashes and clothes come from a wardrobe. base_crop, base_side_part, base_bob and base_waves are light hair (2,000 to 3,000 triangles; the waves have bones that swing) with shape sliders of their own, the cut_ ones: length, volume, parting, fringe, lift, fade, wave, ends, uneven, locks, strands. See character_options for every slider and item, then go on with character_edit. character_export writes it as a rigged GLB. Read_skill character-builder before the first one: how to get a good one quickly, and what goes wrong; character-from-picture as well to match a picture. Answers with the facts and pictures.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "The character's name (\"Ada\" makes ada.character.json in the project; \"characters/Ada\" in a folder), or a .character.json path." },
                    "type": { "description": "Start from a type: \"Human\", \"Elf\", \"Orc\", \"Demon\", \"Undead\", or one saved beside the character (troll.type.json). { \"name\": \"Orc\", \"much\": 0.3 } is a human with a hint of orc. It only sets sliders, which settings can then change, and another takes its place cleanly; null for none. It leaves sex, age, hair and clothes." },
                    "person": { "type": "string", "enum": ["Nora", "Amara", "Mei", "Lucia", "Ingrid", "Priya", "Daniel", "Kofi", "Kenji", "Omar", "Walter", "Jonas"], "description": "A ready-made person to start from, whole: face, body, skin, hair and clothes. The quickest way to somebody who looks real: take the nearest (character_options says who each is), then change what should differ with haircut, settings and wear, which go on top. It replaces who was there, but keeps the style they are drawn in." },
                    "haircut": { "type": "string", "enum": ["Crop", "Textured crop", "Fade", "Buzz cut", "Curly fade", "Short curls", "Afro", "Side part", "Slicked back", "Long on top", "Undercut", "Bob", "Bob with a fringe", "Curly bob", "Long", "Long waves", "Long curls"], "description": "A ready-made haircut, in the colour the hair has. Settings and wear go on top." },
                    "body": { "type": "string", "enum": ["Slim", "Average", "Athletic", "Strong", "Curvy", "Broad", "Full", "Heavy"], "description": "A ready-made body, a woman's or a man's by masculine: the quickest way to a build that looks right. It sets only the sliders of the build; settings go on top. Face, skin, age and height stay. A new character has Average." },
                    "style": { "type": "string", "description": "How they are drawn: Realistic, Painted, Comic, Noir, Animated film, Saturday cartoon, or a look saved beside the character. Sets every style slider; settings go on top." },
                    "settings": { "type": "object", "description": "Sliders by id, like { \"age\": 40, \"waist\": -0.3 }; those left out have their usual value." },
                    "wear": { "type": "object", "description": "What goes in each slot (eyes, brows, lashes, hair, under_top, under_bottom, top, bottom, outer, whole, shoes, hat, mask, eyewear): an item's id, an object, or null for nothing. Start with Wundur's own clothes, cut to fit any body: top { id: \"base_top\", color: \"#rrggbb\", fit, length, sleeve, neck: \"crew\" | \"scoop\" | \"v\" | \"high\", collar, cuff, tucked, front: \"plain\" | \"zip\" | \"buttons\" } and bottom { id: \"base_bottom\", color, fit, length, rise, leg, cuff }; collar, cuff (sleeves' cuffs, legs turned up) and tucked (into the bottom) are true or false, every number from -1 to 1 (fit: -1 tight, 0 regular, 1 baggy). A skirt goes in bottom too: { id: \"base_skirt\", color, fit, length: -1 mini, 0 the knee, 1 the ankle, rise, leg: -1 a pencil skirt to 1 a full one, pleats: -1 none to 1 deep, dip: -1 longer in front to 1 longer behind, slit: -1 none to 1 up to the hip }, and a dress in whole: { id: \"base_dress\" } with all of those and sleeve, neck, waist (-1 straight to 1 drawn in), collar, cuff and front. Over them outer { id: \"base_jacket\" | \"base_overshirt\" | \"base_hoodie\", color, fit, length, sleeve, open, collar (the hoodie: hood), cuff, front }, usually open. All also take material (cotton, denim, knit, leather, canvas, shell, felt, straw), pattern (solid, stripes, pinstripes, plaid, camo, two-tone) with pattern_color and pattern_scale (-1 to 1), worn (0 new to 1 worn out), stain (0 to 1) with stain_color, ragged hems and holes (0 to 1), folds (-1 smooth to 1 deeply folded: loose clothes need them to hang as cloth does), seams and texture (0 to 1), and pockets (true or false; bottom also cargo: pockets on the thighs). Newly put on they sit, hang and fold as people wear them (fit -0.2 to -0.4, drape, folds 0, flow 1: folds run down instead of piling up), with seams 1, texture 0.4 and pockets (a top none); a character saved without them has none until given. shine is -1 dull to 1 shining. Boots: { id: \"base_boots\", color, sole, length, toe, laces: true or false }. The other items take { id, color, fit: { loose, length, raise } }. whole takes the place of top and bottom. Under them, usually nothing (a plain cover is drawn only where the body would be bare): under_top { id: \"base_under_top\", color, size: -1 small to 1 full, length, sleeve: -1 straps to 1 the wrist } and under_bottom { id: \"base_under_bottom\", color, size: -1 briefs, 0.1 trunks, 1 to the ankle, rise, cuff: a waistband in another shade }. A man wears trunks, and his chest is bare unless he has a top or an under_top. On the head, over any hair, which goes under a hat or round a strap by itself: hat { id: \"base_cap\" | \"base_beanie\" | \"base_fedora\" | \"base_cowboy\" | \"base_bucket\" | \"base_beret\" | \"base_top_hat\", color, trim: the colour of its band or peak, rise, tilt, lean, turn (1: back to front), crown, brim, curl }; mask { id: \"base_mask\" | \"base_cup_mask\" | \"base_bandana\", color, trim, rise: 0 over the nose, -0.5 the nose out, -1 under the chin or round the neck, hang: true from one ear }; eyewear { id: \"base_glasses\" | \"base_sunglasses\" | \"base_goggles\" | \"base_eyepatch\", color, trim: the lenses' colour, tint: -1 clear to 1 dark, round, size, thick, metal, rise: 1 pushed up on the head or the hat }. Those take material, pattern and stains too (felt and straw are materials), and art: a tattoo at \"hat front\", \"mask front\" or \"eyepatch\". character_options with what: hat, mask or eyewear has the rest." },
                    "tattoos": { "type": "array", "items": { "type": "object" }, "description": "Tattoos, wounds and scars, like [{ \"design\": \"lotus\", \"place\": \"nape\", \"size\": 0.08 }, { \"text\": \"Forever\", \"lettering\": \"script\", \"place\": \"left inner forearm\", \"turn\": 90 }, { \"image\": \"art/crow.png\", \"place\": \"upper back\", \"size\": 0.2 }]. Each is a design, text, image (a drawing on white or see-through) or a wound (cut, gash, stitches, scratches, scrape, hole, bite, burn, sores, bruise; also depth, blood, sore, vary, and age heals it to a scar), at a place, with size (metres), turn (degrees), right and up (metres from the place), bend, strength, age, color and flip. character_options with what: tattoos lists them all." },
                    "replace": { "type": "boolean", "description": "Start again a character that is already there." },
                    "show": { "type": "boolean", "description": "Open it in the person's tab (default true)." },
                    "views": { "type": "string", "description": "Pictures to answer with, as in character_view; none for no picture." },
                    "light": { "type": "string", "description": "The light in the pictures, as in character_view." },
                },
                "required": ["name"],
            },
        },
        {
            "name": "character_edit",
            "description": "Change a character. The change shows at once in the person's tab (opened if it isn't), is saved along with whatever they had moved, and is one step they can undo. Give only what changes. If any of it can't be done, nothing is. The answer says what changed, what the person changed since you last looked (keep it unless asked otherwise), what the body held back, the credits a game must give, and shows pictures, so there is no need for character_view after it. Work in small steps: shape the body, then the face, then hair and clothes, and look each time.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "character": { "type": "string", "description": "The .character.json path." },
                    "type": { "description": "Start from a type: \"Human\", \"Elf\", \"Orc\", \"Demon\", \"Undead\", or one saved beside the character (troll.type.json). { \"name\": \"Orc\", \"much\": 0.3 } is a human with a hint of orc. It only sets sliders, which settings can then change, and another takes its place cleanly; null for none. It leaves sex, age, hair and clothes." },
                    "person": { "type": "string", "enum": ["Nora", "Amara", "Mei", "Lucia", "Ingrid", "Priya", "Daniel", "Kofi", "Kenji", "Omar", "Walter", "Jonas"], "description": "A ready-made person to start from, whole: face, body, skin, hair and clothes. The quickest way to somebody who looks real: take the nearest (character_options says who each is), then change what should differ with haircut, settings and wear, which go on top. It replaces who was there, but keeps the style they are drawn in." },
                    "haircut": { "type": "string", "enum": ["Crop", "Textured crop", "Fade", "Buzz cut", "Curly fade", "Short curls", "Afro", "Side part", "Slicked back", "Long on top", "Undercut", "Bob", "Bob with a fringe", "Curly bob", "Long", "Long waves", "Long curls"], "description": "A ready-made haircut, in the colour the hair has. Settings and wear go on top." },
                    "body": { "type": "string", "enum": ["Slim", "Average", "Athletic", "Strong", "Curvy", "Broad", "Full", "Heavy"], "description": "A ready-made body, a woman's or a man's by masculine: the quickest way to a build that looks right. It sets only the sliders of the build; settings go on top. Face, skin, age and height stay. A new character has Average." },
                    "style": { "type": "string", "description": "How they are drawn: Realistic, Painted, Comic, Noir, Animated film, Saturday cartoon, or a look saved beside the character. Sets every style slider; settings go on top." },
                    "another": { "type": "integer", "description": "Become someone else of the same type, sex, style and clothes, with another face, build, age, hair and colouring: a number, the same number always the same person. For a crowd, one file each." },
                    "settings": { "type": "object", "description": "Sliders to set, by id, like { \"jaw\": 0.4, \"freckles\": 0.6 }: the new value, not how much to add. null: back to usual." },
                    "shape": { "type": "object", "description": "The face shaped by hand, on top of the sliders: { \"chin\": [0, 1.5, 0] }, how far a handle goes [out, up, forward] in millimetres (both sides alike; null: back). Skin follows smoothly, the other handles stay. For what no slider reaches; character_options lists the handles." },
                    "creases": { "description": "Single wrinkles, by name: { \"forehead_2\": { \"depth\": 0.5, \"width\": -0.3, \"length\": 0.2, \"up\": -3, \"out\": 2, \"turn\": 5, \"bend\": 0.3, \"side\": 0 }, \"crow_1\": null }: on top of the sliders for all of a group (like forehead_lines_depth), 0 is as it would be, depth -1 takes it away, up and out are millimetres; own_1 to own_6 are extra lines to put anywhere. null: all as they would be.", "type": ["object", "null"] },
                    "wear": { "type": "object", "description": "Slots to change: an item's id, an object, or null for nothing; give only what changes. Wundur's own clothes fit any body: top { id: \"base_top\", color, fit, length, sleeve, neck: \"crew\" | \"scoop\" | \"v\" | \"high\", collar, cuff, tucked, front: \"plain\" | \"zip\" | \"buttons\" }, bottom { id: \"base_bottom\", color, fit, length, rise, leg, cuff }; collar, cuff (sleeves' cuffs, legs turned up) and tucked (into the bottom) are true or false, every number from -1 to 1 (fit: -1 tight, 0 regular, 1 baggy; null: as usual). A skirt goes in bottom too: { id: \"base_skirt\", color, fit, length: -1 mini, 0 the knee, 1 the ankle, rise, leg: -1 a pencil skirt to 1 a full one, pleats: -1 none to 1 deep, dip: -1 longer in front to 1 longer behind, slit: -1 none to 1 up to the hip }, and a dress in whole: { id: \"base_dress\" } with all of those and sleeve, neck, waist (-1 straight to 1 drawn in), collar, cuff and front. Over them outer { id: \"base_jacket\" | \"base_overshirt\" | \"base_hoodie\", color, fit, length, sleeve, open, collar (the hoodie: hood), cuff, front }, usually open. All also take material (cotton, denim, knit, leather, canvas, shell, felt, straw), pattern (solid, stripes, pinstripes, plaid, camo, two-tone) with pattern_color and pattern_scale (-1 to 1), worn (0 new to 1 worn out), stain (0 to 1) with stain_color, ragged hems and holes (0 to 1), folds (-1 smooth to 1 deeply folded: loose clothes need them to hang as cloth does), seams and texture (0 to 1), and pockets (true or false; bottom also cargo: pockets on the thighs). Newly put on they sit, hang and fold as people wear them (fit -0.2 to -0.4, drape, folds 0, flow 1: folds run down instead of piling up), with seams 1, texture 0.4 and pockets (a top none); a character saved without them has none until given. shine is -1 dull to 1 shining. Boots: { id: \"base_boots\", color, sole, length, toe, laces: true or false }. Under the clothes, usually nothing: under_top { id: \"base_under_top\", color, size: -1 small to 1 full, length, sleeve: -1 straps to 1 the wrist }, under_bottom { id: \"base_under_bottom\", color, size, rise, cuff: a waistband in another shade }. On the head, over any hair, which goes under a hat or round a strap by itself: hat { id: \"base_cap\" | \"base_beanie\" | \"base_fedora\" | \"base_cowboy\" | \"base_bucket\" | \"base_beret\" | \"base_top_hat\", color, trim: the colour of its band or peak, rise, tilt, lean, turn (1: back to front), crown, brim, curl }; mask { id: \"base_mask\" | \"base_cup_mask\" | \"base_bandana\", color, trim, rise: 0 over the nose, -0.5 the nose out, -1 under the chin or round the neck, hang: true from one ear }; eyewear { id: \"base_glasses\" | \"base_sunglasses\" | \"base_goggles\" | \"base_eyepatch\", color, trim: the lenses' colour, tint: -1 clear to 1 dark, round, size, thick, metal, rise: 1 pushed up on the head or the hat }. Those take material, pattern and stains too (felt and straw are materials), and art: a tattoo at \"hat front\", \"mask front\" or \"eyepatch\". character_options with what: hat, mask or eyewear has the rest. Other items: { id, color, fit }, with { color } to recolour what is there (\"original\": the colours it was made in), { fit: { loose: -1 tight to 1 loose, length: -1 short (cut off, like a cropped shirt) to 1 long, raise: -1 lower to 1 higher } } for how one sits." },
                    "tattoos": { "description": "Tattoos, wounds and scars: a list replaces them all (null: none); an object changes some by number: { \"1\": { \"size\": 0.12, \"up\": 0.02 }, \"2\": null, \"new\": { \"design\": \"snake\", \"place\": \"left outer forearm\", \"size\": 0.22 } }. Each is a design, text (with lettering), image (a drawing on white or see-through) or a wound (cut, gash, stitches, scratches, scrape, hole, bite, burn, sores, bruise; also depth, blood, sore, vary, and age heals it to a scar), at a place, with size (metres), turn (degrees), right and up (metres from the place, over the skin), bend, strength, age, color and flip. character_options with what: tattoos lists them all; look with views \"tattoo 1\"." },
                    "animations": { "type": "string", "description": "A GLB with animations of your own (a skeleton with Mixamo's bone names, or Unreal's), besides those that come with Wundur." },
                    "motion": { "type": "object", "description": "What hands do in animations, by animation: { \"Sitting\": { \"touch\": { \"left hand\": \"left thigh\" }, \"move\": { \"right hand\": [0, 0.02, 0] } } }. touch: left or right thigh or lower leg, hips, belly, chest or head (add \" when near\" to touch it only while the animation brings the hand there), nothing, or automatic. move: [out from the body, up, forward] in metres on a body 1.7 m tall, through the whole animation. null for an animation: automatic again. Hands are kept out of the body and feet on the floor without any of this; see character_motion for what is left." },
                    "faces": { "type": ["object", "null"], "description": "Whole faces of their own, and their own way to have one that everybody has: { \"Sly\": { \"like\": \"Smirk\", \"browDown\": 0.4 }, \"Angry\": { \"jawOpen\": 0.15 } }. Each says how far parts of the face go (0 to 1, up to 1.5 for a cartoon's; ARKit's names, both sides unless Left or Right is said); like starts it from another face, and parts not given stay as they are; talking: true makes that face's version to speak with, { \"Laugh talking\": { \"like\": \"Laugh\", \"talking\": true } }: brows and eyes the same, and the mouth left to the sounds, as lips held apart can't close for p, b and m. null for a face: gone, or as everybody has it again; null for all: none of their own. An export has each as one shape by its name. Look at it with face in the same call. character_options with what: faces lists the parts and what every face is made of. Somebody on Google's model has other faces and parts, { \"Sly\": { \"like\": \"Doubtful\", \"Brows down\": 0.4 } }, from -1 (the other way) to 1.5 and without talking: name them as character there to have those listed." },
                    "reset": { "type": "boolean", "description": "Start from the usual sliders, hair, clothes, motion and faces, without tattoos, then apply the rest." },
                    "undo": { "type": "boolean", "description": "Take back your last change instead. Refused if the person has changed something since." },
                    "show": { "type": "boolean", "description": "Open it in the person's tab if it isn't (default true)." },
                    "views": { "type": "string", "description": "Pictures to answer with, as in character_view: pick what the change shows in (\"face, face left\" for a nose). none for no picture." },
                    "face": { "type": "string", "description": "A face to put on them in the pictures, as in character_view: \"Sly\", \"Angry 0.7\"." },
                    "light": { "type": "string", "description": "The light in the pictures, as in character_view." },
                },
                "required": ["character"],
            },
        },
        {
            "name": "character_match",
            "description": "Match a character's face to a picture of one, seen straight from the front: finds the pupils, eye corners, lids, brows, nose, lips and jaw in it (on this machine; on a Mac), works out the face's and the brows' sliders that put the same places there, and shapes by hand a little what no slider reaches. Then it is a change like character_edit's: shown at once, saved, one step to undo. Answers with every mark in the picture's pixels, a table of what was measured in the picture and on the face, and pictures. LOOK at the picture yourself and check the marks: a drawn face is often marked a little wrong, and the ears and the outline of the head above them aren't found at all. Put them right with marks and call it again; it fits from scratch each time. It says nothing about depth (check the face from the side and set nose_forward, chin_forward, forehead_forward yourself), hair, or colours. Not for making a private person's likeness without their say.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "character": { "type": "string", "description": "The .character.json path." },
                    "picture": { "type": "string", "description": "A picture (PNG or JPEG) with one face, straight from the front. Default: the one it was last matched to." },
                    "marks": { "type": "object", "description": "Marks to put right, by name, like { \"chin\": [382, 707], \"left face_jaw\": [473, 664] }: [x, y] in the picture's pixels from its top left; null takes one off. Left and right are the character's own: their left is on the picture's right. The names are in the answer." },
                    "find": { "type": "boolean", "description": "Look for the face again (default: only when nothing is marked yet)." },
                    "by_hand": { "type": "number", "description": "How far the shape by hand may go for what the sliders leave, in millimetres (default 6; 0: sliders alone)." },
                    "show": { "type": "boolean", "description": "Open it in the person's tab if it isn't (default true)." },
                    "views": { "type": "string", "description": "Pictures to answer with, as in character_view (default face front, face three-quarter, face left). none for no picture." },
                    "light": { "type": "string", "description": "The light in the pictures, as in character_view." },
                },
                "required": ["character"],
            },
        },
        {
            "name": "character_view",
            "description": "Look at a character as it stands now, with what the person moved and hasn't saved: pictures from the angles you name, and its facts (height, triangles, sliders, what is worn, credits). With an animation it is drawn in the middle of it, which shows a joint that bends badly or cloth that goes through. Animations are fitted to this body and its clothes: hands kept out of it, feet on the floor.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "character": { "type": "string", "description": "The .character.json path." },
                    "views": { "type": "string", "description": "Up to 8, comma-separated: front, left, right, back, three-quarter, back-three-quarter, top; a part alone or with one of those: face, upper, legs, hand, feet (\"face left\", \"legs back\"); \"tattoo 2\": their second tattoo up close; panel: exactly what the person's tab shows. Default: front, three-quarter, back, face." },
                    "animation": { "type": "string", "description": "Pose it from this animation (its name or part of it): Idle, Walk, Jog, Crouch, Sitting, Reach up and others come with Wundur (character_options lists them)." },
                    "time": { "type": "number", "description": "Seconds into the animation (default a quarter of the way)." },
                    "eyes_shut": { "type": "number", "description": "Look at the blink: 0 open (default) to 1 shut. Only in the picture; an export has it as the shape Blink." },
                    "face": { "type": "string", "description": "A face to put on them in the pictures: a whole one (Smile, Grin, Laugh, Smirk, Wink, Surprised, Shocked, Afraid, Worried, Sad, Crying, Hurt, Angry, Furious, Shouting, Disgusted, Doubtful, Determined, Tired, or one of their own), or parts of one, with how far from 0 to 1 after it if not all the way, and commas between several: \"Angry\", \"Smile 0.6, browOuterUpLeft 0.5\". Only in the picture; an export has each as a shape. character_options with what: faces lists all. Somebody on Google's model has other faces, one at a time (\"Glaring 0.5\"): name them as character there to have those listed." },
                    "mouth": { "type": "string", "description": "Look at the mouth speaking: an export's shape for a sound (PP for p b m, FF, TH, DD, kk, CH, SS, nn, RR, aa, E, I, O, U, or jawOpen), with how far from 0 to 1 after it if not all the way, and commas between several: \"aa\", \"jawOpen 0.4, O 0.5\". Only in the picture." },
                    "fit": { "type": "boolean", "description": "Fit the animation to the body (default true); false shows it as it came, to compare." },
                    "light": { "type": "string", "description": "The light in the pictures: neutral (default: colours as they were chosen), studio, portrait (one warm lamp in the dark, for faces), daylight, overcast, sunset, lamplight or night." },
                    "size": { "type": "integer", "description": "Pixels tall per picture (256 to 1024, default 640)." },
                },
                "required": ["character"],
            },
        },
        {
            "name": "character_motion",
            "description": "How animations fit this character's body: each is worked out again for its shape and clothes, so hands stay out of the body, rest where they are meant to (on the thighs when sitting) and feet stand on the floor. Lists the moments still wrong, or where a hand had to be moved a long way, with their times, and what each hand does. Look at a moment with character_view, and change it with character_edit's motion. A moment moved far may well look right: look before changing it.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "character": { "type": "string", "description": "The .character.json path." },
                    "animation": { "type": "string", "description": "Only this animation (its name or part of it), with how it was before and after. Default: all." },
                },
                "required": ["character"],
            },
        },
        {
            "name": "character_look",
            "description": "One art style for a whole cast. A look is a file beside the characters (noir.look.json) with the sliders of style alone: painting, ink, outline, stylized shapes, light in the eyes; never what makes someone who they are. Save how one character is drawn (from), change it (settings), give it to characters (to); any of these in one call, in that order. One open in the person's tab changes there, as a step they can undo. Look at some of them with character_view afterwards: a look tuned on one face can be too much on another.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "look": { "type": "string", "description": "Its name (noir: beside the characters) or path (art/noir.look.json). With nothing else: what it sets." },
                    "from": { "type": "string", "description": "The .character.json whose style to save as this look, in place of what the look was." },
                    "settings": { "type": "object", "description": "Change sliders of the look, like { \"outline\": 0.4, \"paint_lips\": null }. null: not in the look, left to each character." },
                    "to": { "type": "array", "items": { "type": "string" }, "description": "The .character.json files to give it to, or [\"all\"]: every character in the look's folder. Tell the person who first, when the cast is theirs." },
                    "undo": { "type": "boolean", "description": "Give everyone back how they were drawn before a look was last given (nothing else that changed since is lost). Until Wundur is restarted." },
                },
            },
        },
        {
            "name": "character_export",
            "description": "Write a character as a GLB for a game engine: one skeleton (always named Skeleton) with Mixamo's bone names (mixamorig:Hips...) resting in a T-pose, as tools that carry animations over expect, a skinned mesh each for body, eyes, brows, lashes, hair, top, bottom, shoes and mouth (teeth and tongue), plain materials (colour, normal, roughness and occlusion pictures; no shader of its own), shapes of the face for the game to move (blend shapes, all at 0 at rest: Blink, 0 open to 1 shut; whole faces such as Smile, Angry and Crying, and those of their own; for speech jawOpen, for a mouth that follows how loud a voice is, and the 14 visemes lip-sync tools know, viseme_PP to viseme_U, adding up to about 1; each mesh of the face has them all in the same order, so set the same weights on every one), bones to turn the eyes (mixamorig:LeftEye and RightEye), and the animations you name, each fitted to this body and what it wears as the live view shows it (hands kept out of the body and clothes, feet on the floor, with what character_motion decided), unless fit is false. A drawn style's paint and ink are in the pictures; its outline is not in the file, as a game's toon shader draws its own. Credits a game must give go in a .credits.txt beside it, and its settings inside it. Exporting again writes over the last export. Answers with the facts and pictures of the file read back. GLB only so far; in Unity it needs the glTFast package and comes in as a Generic rig, not Humanoid (converted to FBX, in Blender for one, it can be Humanoid; convert its animations at 60 frames a second, so none change length).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "character": { "type": "string", "description": "The .character.json path." },
                    "path": { "type": "string", "description": "Where to write the .glb (default: beside the character, by its name)." },
                    "triangles": { "type": "integer", "description": "At most about this many triangles (default: all, around 60,000 to 70,000). 15,000 to 25,000 still looks right close up; under 10,000 is for the distance, and skin may come through cloth." },
                    "texture": { "type": "integer", "description": "The largest picture's width (256 to 4096, default 2048); the skin's are twice as wide as this, face and body side by side." },
                    "animations": { "type": "string", "description": "Animations to put in it: none (default), all, or names with commas between them (character_options lists them)." },
                    "fit": { "type": "boolean", "description": "Fit the animations to the body (default true); false writes them as they came." },
                    "speech": { "type": "boolean", "description": "Put the teeth, the tongue and the shapes for speech in it (default true). false for someone never seen talking up close: a mesh and some megabytes fewer, and an open mouth shows no teeth." },
                    "faces": { "type": "string", "description": "Whole faces to put in it, each as one shape: all (default: everybody's, 19 or on Google's model 8, and those of their own), none, or names with commas between them. Fewer make a smaller file." },
                    "capture": { "type": "boolean", "description": "Also put in the 52 shapes of face capture, by ARKit's names (default false), for a game or an animator that plays a performance recorded with a phone or a webcam, or puts faces together itself. Some megabytes more. Not for somebody on Google's model." },
                    "helpers": { "type": "boolean", "description": "Put the bones in it that keep shoulders, elbows, wrists, hips, knees and ankles full as they bend (Helper_*; default true, if the character's natural_joints is on). The animations in the file move them. Any other doesn't, nor does Unity's Humanoid, and joints would then bend worse: in Unity use unity_script, elsewhere say false when the game plays animations that aren't in the file." },
                    "unity_script": { "type": "boolean", "description": "Also write WundurJoints.cs, a component for Unity that moves those bones in any animation (Mixamo's, Humanoid, IK): into Assets/Wundur of the Unity project the file goes in, else beside the file. Add it to the character, on the object with its Animator. Needs natural_joints on." },
                    "views": { "type": "string", "description": "Pictures to answer with, as in character_view (default front, back, face); none for no picture." },
                    "light": { "type": "string", "description": "The light in the pictures, as in character_view." },
                    "replace": { "type": "boolean", "description": "Write over a file that isn't an exported character." },
                },
                "required": ["character"],
            },
        },
        {
            "name": "character_options",
            "description": "What a character can be made of: every slider with its range, and every item to wear by slot, with which must be credited in a game that uses them.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "what": { "type": "string", "description": "all (default), types (and styles), sliders, wear, faces (the whole faces, and the parts they are made of), tattoos, one slot (hair, top, shoes...), or animations (each one's length and its speed over the ground, to move a character by in a game)." },
                    "character": { "type": "string", "description": "For animations and faces: the .character.json path, for its own clips, speeds and faces." },
                },
            },
        },
        {
            "name": "show_character",
            "description": "Bring a character's tab forward for the person and turn it to what you are talking about: a close-up, an angle, an animation, a face. They can turn it themselves afterwards.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "character": { "type": "string", "description": "The .character.json path." },
                    "view": { "type": "string", "description": "What to look at: one view, as in character_view (\"face\", \"back\", \"legs left\")." },
                    "animation": { "type": "string", "description": "Play this animation (its name or part of it); none to stand still." },
                    "time": { "type": "number", "description": "Stop at this many seconds into it instead of playing." },
                    "face": { "type": "string", "description": "Put this face on them, as in character_view; rest for their own again." },
                    "fit": { "type": "boolean", "description": "Whether their tab fits animations to the body; false shows them as they came." },
                    "light": { "type": "string", "description": "The light in their tab: neutral, studio, portrait (one warm lamp in the dark, for faces), daylight, overcast, sunset, lamplight or night." },
                },
                "required": ["character"],
            },
        },
        {
            "name": "voxel_new",
            "description": "Start a voxel model: a box of voxels (default 1/16 m each) saved as <name>.vox.json in the project, for game assets voxels suit (props, crates, barrels, weapons, building pieces, towers, trees, stylised scenery; not organic characters or anything thinner than about two voxels). Build it with voxel_edit, look at it with voxel_view, write the GLB with voxel_export. Coordinates are whole voxels from the box's lowest corner: x right, y up, z towards the front (the GLB's +Z front). Size the box to the asset with a little room; it can be resized later. Free and local.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "The asset's name, e.g. \"Wooden crate\"." },
                    "path": { "type": "string", "description": "Where to save it: a .vox.json path in the project, or a folder (the asset folder the game uses). Default: <name>.vox.json in the project folder." },
                    "voxel_size": { "type": "number", "description": "Metres per voxel (default 0.0625, 1/16 m; 0.125 or 0.25 for chunkier assets). Keep one size across a kit." },
                    "size": { "type": "array", "items": { "type": "integer" }, "description": "The box in voxels [x, y, z], each up to 256 (default [32, 32, 32])." },
                    "palette": { "type": "array", "items": { "type": "object" }, "description": "Starting colours: [{ name, color: \"#rrggbb\", kind?: solid|emissive|glass, strength?, roughness? }]. Glass takes #rrggbbaa for its see-through amount." },
                    "replace": { "type": "boolean", "description": "Start over when the file already exists." },
                },
                "required": ["name"],
            },
        },
        {
            "name": "voxel_edit",
            "description": "Change a voxel model with a list of ops, run in order as one step (if any op fails, nothing changes). For anything detailed or repeated (many windows, levels of one design), voxel_script is far cheaper. Op: { op: add|subtract|paint, shape, color (palette name, number, or a hex colour, added to the palette), part?, hollow? (wall thickness in voxels), mirror? (\"x\", \"z\", \"xz\": also done mirrored across the box's middle) } plus the shape's own fields, all in voxels: box { from, to } (corners inclusive); sphere { center, radius }; ellipsoid { center, radii: [x,y,z] }; cylinder { base, height, radius, radius_top?, axis?: x|y|z (default y) }; cone { base, height, radius, radius_top? (default 0) }; torus { center, radius, tube, axis? }; lathe { base, axis?, profile: [[radius, height], ...] } (a profile spun round the axis: vases, posts, barrels, domes); extrude { axis, polygon: [[a, b], ...], from, to } (polygon axes: for y they're x and z, for z x and y, for x z and y); line { from, to, radius? } (beams, pipes, ropes); voxels { at: [[x,y,z], ...] }; all (the whole box: paint without from, or subtract with where, means all). paint recolours filled voxels only. Colour: color, or colors: [...] (a seeded pick each voxel), or noise: { colors, scale } (patches about scale voxels across); paint also takes lighten / darken: 0..1 or tint: { color, amount } (a shade of each voxel's own colour, added to the palette as stone-d20 and reused); seed? for picks and chance. where narrows any of these to voxels that match all of: color (a name or list), exposed (top, bottom, side, front, back, +x..-z, any, or a list: open faces with nothing of any part beyond), buried: true|false, x / y / z: n or [from, to], under: n (an open side with something within n voxels above: under ledges and eaves), chance: 0..1, pattern: { courses, block?, stagger? } (mortar lines: every courses-th row, and every block-th voxel along a face). E.g. { op: 'paint', where: { color: 'stone', exposed: 'top' }, lighten: 0.15 } shades a whole model in one op. Other ops: copy { from, to, at, turn? (quarter turns about y), part?, to_part? }; move { by, part? }; replace { from: colour, color, part? }; clear { part? }; part { name, parent?, pivot? } (a separately moving piece: a lid, a door, a turret; ops then take part: name); point { name, at, part? } (a named spot like muzzle or door_hinge, exported as an empty node; at: null removes it). Also resize: { size, shift? } and undo: true (the last step back). Answers with the model's summary: palette, each part's voxel count and extent. Look at the result with voxel_view. Keep it cheap: in the GLB colour is free and shape costs faces, so sculpt the silhouette and paint the detail (planks, bricks, panel lines, bracing); diagonal staircases and open lattices cost the most.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "model": { "type": "string", "description": "The .vox.json path." },
                    "ops": { "type": "array", "items": { "type": "object" }, "description": "The ops, in order (up to 500)." },
                    "resize": { "type": "object", "description": "{ size: [x, y, z], shift?: [x, y, z] }: a new box; shift moves every voxel first (to make room below or behind)." },
                    "undo": { "type": "boolean", "description": "Undo the last change instead (each voxel_edit or voxel_palette call is one step)." },
                },
                "required": ["model"],
            },
        },
        {
            "name": "voxel_script",
            "description": "Build or change a voxel model with a short JavaScript program instead of a long op list: loops, variables, functions and maths in one call, far cheaper than voxel_edit for anything detailed or repeated. Sandboxed (no files or network, 20 s). Shapes apply at once, coordinates in voxels as in voxel_edit (x right, y up, z front; boxes inclusive): box(color, from, to, o?), sphere(color, center, radius, o?), ellipsoid(color, center, radii, o?), cylinder(color, base, height, radius, o?) and cone (o: radius_top, axis 'x'|'y'|'z'), torus(color, center, radius, tube, o?), lathe(color, base, profile, o?), extrude(color, axis, polygon, from, to, o?), line(color, from, to, radius?, o?), voxel(color, x, y, z); o takes part, hollow, mirror ('x', 'xz'...), where. add/subtract/paint(shape, fields) and cut(shape, fields) take voxel_edit's fields; op({...}) runs any voxel_edit op (copy, move, replace, clear). colour(name, '#rrggbb', { kind, strength, roughness }?) defines a colour; part(name, pivot, parent?); point(name, at, part?); get(x, y, z, part?) reads a voxel's palette number (0 empty); exposed(x, y, z, part?) its open faces as FACES bits (FACES.top, .bottom, .px, .nx, .pz, .nz, .sides, .any; 0 when empty or buried); setMany(color, [[x,y,z], ...], o?) and paintMany(...) write many voxels as one call; shade(rules) runs a colour pass over the whole model, one paint per rule in order, e.g. shade([{ where: { color: 'stone', exposed: 'top' }, lighten: 0.15 }, { where: { color: 'stone', y: [0, 3] }, darken: 0.3 }]) (a recoloured voxel no longer matches a later where.color: first match wins). Prefer where-rules to walking voxels with get: one call instead of one per voxel (a run allows 200,000 calls; reads are free). log(...) prints to the answer; rand(), randInt(lo, hi), pick(list) are seeded (params.seed). Globals: W, H, D (the box), VOXEL (metres), params, and each param by name. With script_file the script is saved there and becomes the model's source: the model is rebuilt from empty each run, and rebuild: true with other params makes a variant (levels, sizes) without resending the script. Without script_file it runs on the model as it stands (a colour pass, a fix). The first part is named body; ops without part go to it. Points may sit outside the box (a muzzle tip, an attach point). Errors name the script line and change nothing. Sculpt the silhouette, paint the detail: colour is free in the GLB, shape costs faces.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "model": { "type": "string", "description": "The .vox.json path; made if it doesn't exist (give size)." },
                    "script": { "type": "string", "description": "The JavaScript." },
                    "script_file": { "type": "string", "description": "A .js path in the project: the script is saved there (with script) or read from it (without), and the model remembers it with its params." },
                    "params": { "type": "object", "description": "Values the script reads as globals (and params.name), e.g. { \"W\": 80, \"levels\": 3 }. Merged over the params the model was built with." },
                    "rebuild": { "type": "boolean", "description": "Run the script the model was built from again (with params changed by this call)." },
                    "fresh": { "type": "boolean", "description": "Start from an empty model (default: yes with a script file, no for an inline script on an existing model). The palette is kept either way." },
                    "size": { "type": "array", "items": { "type": "integer" }, "description": "For a new or fresh model: the box [x, y, z] in voxels (each up to 256)." },
                    "voxel_size": { "type": "number", "description": "For a new or fresh model: metres per voxel (default 0.0625)." },
                    "name": { "type": "string", "description": "For a new model: its name." },
                },
                "required": ["model"],
            },
        },
        {
            "name": "voxel_palette",
            "description": "See or change a voxel model's palette: set adds or changes colours by name ({ name, color, kind?: solid|emissive|glass, strength?, roughness? }); from_image takes the main colours of a picture (concept art from make_image, say) so a model or a whole kit keeps to its colours. With neither, it answers with the model's summary.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "model": { "type": "string", "description": "The .vox.json path." },
                    "set": { "type": "array", "items": { "type": "object" }, "description": "Colours to add or change, by name." },
                    "from_image": { "type": "string", "description": "A picture to take colours from (its plain background is skipped)." },
                    "count": { "type": "integer", "description": "How many colours to take from the picture (2 to 32, default 12)." },
                    "prefix": { "type": "string", "description": "Name for the picture's colours, numbered (default c: c1, c2...)." },
                },
                "required": ["model"],
            },
        },
        {
            "name": "voxel_view",
            "description": "Look at a voxel model as it stands: draws it from fixed angles (like look_at_model, default front, left side, back, three-quarter) and gives its summary. Use it after each few edits to check proportions, symmetry and gaps before going on. Free and quick.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "model": { "type": "string", "description": "The .vox.json path." },
                    "views": { "type": "string", "description": "Camera angles, comma-separated: front, back, left, right, three-quarter, back-three-quarter, top, bottom." },
                    "focus": { "type": "string", "description": "A close-up on a region of the box (front top, bottom, left front bottom) or x,y,z fractions of it." },
                    "zoom": { "type": "number", "description": "How much closer a close-up is (default 3)." },
                    "size": { "type": "integer", "description": "Pixels per view." },
                },
                "required": ["model"],
            },
        },
        {
            "name": "voxel_export",
            "description": "Write a voxel model as a GLB for a game: block sheets by default, where each flat surface is one large quad with its voxels' colours in a texture (nearest filtering), so a painted crate is 12 triangles; one node per part at its pivot, points as empty nodes, front +Z, 1 unit = 1 m, standing on y = 0. mode palette instead merges only same-coloured faces onto a one-row palette texture (more triangles, a tiny texture). Where a big quad meets smaller ones, extra triangles close the seam (the answer says how many); seams: open leaves them out, exactly 2 triangles a quad, at the risk of hairline cracks there, worst close up. Check the result with look_at_model, and show_model it to the person.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "model": { "type": "string", "description": "The .vox.json path." },
                    "out": { "type": "string", "description": "The GLB path (default: beside the model, <name>.glb)." },
                    "mode": { "type": "string", "enum": ["sheets", "palette"], "description": "sheets (default) or palette." },
                    "texel": { "type": "integer", "description": "sheets: texture pixels per voxel side (1 to 8, default 1)." },
                    "seams": { "type": "string", "enum": ["closed", "open"], "description": "closed (default): no cracks where quads of different sizes meet; open: 2 triangles a quad, cracks possible there." },
                },
                "required": ["model"],
            },
        },
        {
            "name": "pack_sprites",
            "description": "Cut the separate sprites out of one or more pictures (a sheet an image tool made, with a plain or transparent background) and pack them into one sprite sheet: a PNG and a JSON beside it in TexturePacker's JSON hash layout (Phaser, PixiJS and the Godot and Unity importers read it), with one animation through the frames in order. Two ways to pack: frames (default: every sprite in a cell of one size, bottoms on one baseline, so an animation doesn't jump; for a walk cycle, an attack) and atlas (each trimmed and packed tight; for props, icons, tiles). Sprites are found as shapes on the background, close shapes joined, specks dropped, in reading order; give grid when the sheet is a regular grid (each sprite then keeps its place in its cell). The result includes a picture of the sources with each sprite's box and number: look at it to check the cut. A background that isn't flat (a gradient, noise, a fake checkerboard) won't cut well: remove it first (edit_image). Free and local (well under a second). Opens the sheet for the person unless show is false.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "images": { "type": "string", "description": "The pictures: one path (in the project, absolute, or ~/...), or several separated by commas; their sprites are packed together in this order." },
                    "mode": { "type": "string", "enum": ["frames", "atlas"], "description": "frames (default): one cell size, aligned, for animation. atlas: trimmed and tight, for unrelated sprites." },
                    "grid": { "type": "string", "description": "Cut by a regular grid instead of finding shapes: columns x rows, like 4x2." },
                    "split": { "type": "boolean", "description": "false: use each picture whole as one sprite (separate frame files to pack together). Default true." },
                    "anchor": { "type": "string", "enum": ["bottom", "center"], "description": "frames: where each sprite sits in its cell (default bottom: feet on one baseline)." },
                    "columns": { "type": "integer", "description": "frames: how many columns (default: the squarest sheet)." },
                    "padding": { "type": "integer", "description": "Clear pixels around each sprite (default 2), so neighbours don't bleed in when drawn scaled." },
                    "names": { "type": "string", "description": "Names for the sprites, comma-separated in order (default: name_00, name_01...)." },
                    "name": { "type": "string", "description": "The base name for sprites and the animation (default: from the first picture's file name)." },
                    "out": { "type": "string", "description": "Where to write the sheet's PNG (the JSON goes beside it). Default: beside the first picture, as <name>-packed.png." },
                    "merge": { "type": "integer", "description": "Shapes this many pixels apart or closer are one sprite (default: from the picture's size, about 8 for 1024). Raise it when one sprite comes out as several boxes; lower it when two sprites share a box." },
                    "tolerance": { "type": "integer", "description": "How far from the background colour a pixel must be to be part of a sprite, 0-255 (default 32)." },
                    "min_pixels": { "type": "integer", "description": "Shapes smaller than this many pixels are dropped as specks (default: from the picture's size)." },
                    "power_of_two": { "type": "boolean", "description": "atlas: round the sheet's sides up to powers of two (some older engines need it)." },
                    "max_size": { "type": "integer", "description": "The largest side allowed (default 4096)." },
                    "show": { "type": "boolean", "description": "Open the sheet in the person's sprite sheet view (default true)." },
                },
                "required": ["images"],
            },
        },
        {
            "name": "show_sprite_sheet",
            "description": "Show a sprite sheet to the person: opens it in Wundur's sprite sheet view, a tab beside the chat with each frame boxed and the frames playing in order as an animation. Takes the sheet's JSON (TexturePacker's layout, which pack_sprites writes) or its PNG with the JSON beside it.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "sheet": { "type": "string", "description": "The sheet: its JSON or PNG, a path in the project, absolute, or ~/..." },
                },
                "required": ["sheet"],
            },
        },
        {
            "name": "ask_to_choose",
            "description": "Show the person pictures or 3D models you made, in the chat, and ask them to choose: which variant, whether one will do, or the edit or the original. You pick what to show and how (show); Wundur lays them out and gives the person that way's buttons and a note box, so the answer always has the same shape: {\"picked\": [paths], \"note\": \"...\"} (picked is empty when they reject). Use it whenever the choice is a matter of the person's taste (a style, a character's look, an icon) or you are unsure which is right, instead of describing the options in text. Don't use it when they told you to go ahead without asking. Free: nothing is made or spent. By default the call waits for their answer (a few minutes at most); if they haven't answered by then, or with wait: false, it returns at once and their answer comes to this session as a new message.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "question": { "type": "string", "description": "What they are choosing, short: \"Which coin fits the HUD?\", \"Is this the knight you had in mind?\"." },
                    "files": { "type": "array", "items": { "type": "string" }, "description": "The pictures (PNG, JPEG, WebP, GIF) or models (GLB, glTF) to show, paths in the project, in the order to show them. For before_after: the original first, then the edit." },
                    "show": { "type": "string", "enum": ["one", "compare", "grid", "before_after"], "description": "How to show them. one: a single file, large, to Confirm or Reject. compare: 2 or 3 side by side at the same size, to pick one. grid: 2 to 12 small, to pick one or more. before_after: an original and its edit, to keep one. Default: one for a single file, compare for 2 or 3, grid for more." },
                    "wait": { "type": "boolean", "description": "Wait for the answer (default true). false: show it and carry on; the answer comes as a new message." },
                },
                "required": ["question", "files"],
            },
        },
        {
            "name": "present_card",
            "description": "Show the person one of Wundur's cards in the chat, filled in from what you know: the cards they could open themselves from the Create menu. Built in: asset-3d (a 3D game asset, made from views the person approves; fill kind, name, description), image (fill prompt, quality: low|medium|high, size: 1024x1024|1536x1024|1024x1536, transparent), sound-effect (fill prompt, seconds, loop); their Wundur account may offer more (a wrong name lists them, with what each can be filled with). Use it when the person should make or approve the thing themselves, or asked to. They change what they like and press the card's button: anything spent is spent by their click, from their account. What they make (the files, in the project) comes back to this session as a new message, so finish your turn or carry on; don't present the same card again. Needs them signed in to Wundur. You can't design cards: only these, filled in.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "card": { "type": "string", "description": "Which card: asset-3d, image, sound-effect, or another the account offers." },
                    "fill": { "type": "object", "description": "Values to fill in, by name (only the ones the card has), e.g. {\"prompt\": \"a gold coin icon, pixel art\", \"transparent\": true}." },
                    "question": { "type": "string", "description": "Optional: shown above the card, e.g. \"Here's the knight from your description: change anything, then make it.\"" },
                },
                "required": ["card"],
            },
        },
        {
            "name": "ask_for_review",
            "description": "Ask another agent for a second opinion on work in this folder: Wundur opens a new, read-only session of that agent here (it can read and run read-only commands, not change files), gives it your request, and its review comes back to this session as a message. The person allows it first. Don't wait for it: finish your turn; the review arrives as a new message.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "agent": { "type": "string", "description": "Which agent reviews: \"Claude Code\" or \"Cursor\". Left out: a different agent from this one, when there is one." },
                    "request": { "type": "string", "description": "What to review and what to look for, complete on its own (the reviewer has not seen this conversation): the files or the change, the concerns, what kind of answer you want." },
                },
                "required": ["request"],
            },
        },
    ])
}

/// One message to the window, its answer (`None` when it is not there).
fn ask(socket: &str, token: &str, payload: &Value) -> Option<Value> {
    let mut stream = Stream::connect(socket.to_fs_name::<GenericFilePath>().ok()?).ok()?;
    let line = json!({ "token": token, "event": "mcp", "payload": payload });
    stream.write_all(format!("{line}\n").as_bytes()).ok()?;
    let mut answer = String::new();
    BufReader::new(stream).read_line(&mut answer).ok()?;
    serde_json::from_str(answer.trim()).ok()
}

/// One tool call, answered by the window (`{"text", "error", "images": [{"data", "mimeType"}]}`),
/// as MCP's result.
fn call(socket: &str, token: &str, tool: &str, arguments: &Value) -> Value {
    // The skills that come with Wundur are in this program: the window isn't asked.
    if tool == shipped_skills::TOOL {
        let (text, wrong) = match shipped_skills::read(arguments) {
            Ok(text) => (text.to_string(), false),
            Err(e) => (e, true),
        };
        return json!({ "content": [{ "type": "text", "text": text }], "isError": wrong });
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let (s, t, payload) = (socket.to_string(), token.to_string(), json!({ "tool": tool, "arguments": arguments }));
    std::thread::spawn(move || {
        let _ = tx.send(ask(&s, &t, &payload));
    });
    let limit = limit_for(tool);
    let answered = match rx.recv_timeout(limit) {
        Ok(a) => a,
        Err(_) => {
            let text = format!("Wundur didn't answer {tool} within {} minutes. Something went wrong on Wundur's side; the call was given up (check whether it made anything before trying again).", limit.as_secs() / 60);
            return json!({ "content": [{ "type": "text", "text": text }], "isError": true });
        }
    };
    match answered {
        Some(v) => {
            let text = v.get("text").and_then(Value::as_str).unwrap_or_default().to_string();
            let mut content = vec![json!({ "type": "text", "text": text })];
            for image in v.get("images").and_then(Value::as_array).cloned().unwrap_or_default() {
                content.push(json!({ "type": "image", "data": image["data"], "mimeType": image["mimeType"] }));
            }
            json!({ "content": content, "isError": v.get("error").and_then(Value::as_bool).unwrap_or(false) })
        }
        None => json!({ "content": [{ "type": "text", "text": "Wundur is not answering (its window may have closed)." }], "isError": true }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Agents cut longer instructions off.
    #[test]
    fn the_instructions_fit() {
        assert!(INSTRUCTIONS.chars().count() <= 4096, "{}", INSTRUCTIONS.chars().count());
    }

    /// What a shipped skill names in backticks is there: a tool (Wundur's or the game-assets
    /// pack's) or something one takes, a slider, a slot or an item. A renamed tool fails here.
    #[test]
    fn the_skills_name_only_what_exists() {
        let pack: Value = serde_json::from_str(include_str!("../../../../packs/game-assets/pack.json")).unwrap();
        let mut known: std::collections::HashSet<String> = wundur_human::SLIDERS.iter().map(|s| s.id.to_string()).collect();
        known.extend(wundur_human::SLOTS.iter().map(|s| s.0.to_string()));
        known.extend(wundur_human::wear::items().iter().map(|i| i.id.clone()));
        // Said of a wardrobe item, inside `wear`.
        // And of a tattoo or a wound.
        known.extend(wundur_human::wound::KINDS.iter().map(|k| k.0.to_string()));
        known.extend(["design", "text", "lettering", "image", "wound", "place", "color"].map(String::from));
        known.extend(wundur_human::tattoo::NUMBERS.iter().map(|n| n.id.to_string()));
        known.extend(["fit", "material", "pattern", "pattern_color", "trim", "stain_color", "front", "neck"].map(String::from));
        // Every wrinkle, and what one can be told.
        known.extend((0..wundur_human::creases::LINES).map(wundur_human::creases::id));
        known.extend(wundur_human::creases::WHATS.iter().map(|w| w.id.to_string()));
        // The sounds of speech, as a file has them.
        known.extend(wundur_human::mouth::SOUNDS.iter().map(|s| s.0.to_string()));
        // What each thing Wundur cuts can be set to, and has or hasn't.
        let cut: Vec<&str> = wundur_human::wear::items().iter().filter(|i| i.is_cut()).map(|i| i.id.as_str()).collect();
        known.extend(cut.iter().flat_map(|id| wundur_human::Cut::controls(id).iter().chain(wundur_human::Cut::switches(id))).map(|s| s.0.to_string()));
        known.extend(wundur_human::Finish::NUMBERS.iter().map(|n| n.0.to_string()));
        known.insert("null".into());
        for t in tools().as_array().unwrap().iter().chain(pack["tools"].as_array().unwrap()).chain([&shipped_skills::tool()]) {
            known.insert(t["name"].as_str().unwrap().into());
            known.extend(t["inputSchema"]["properties"].as_object().into_iter().flat_map(|p| p.keys().cloned()));
        }
        for s in shipped_skills::all() {
            for (file, text) in s.files {
                for word in text.split('`').skip(1).step_by(2) {
                    let is_name = word.starts_with(|c: char| c.is_ascii_lowercase()) && !word.ends_with("__") && word.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
                    // `cut_` is every slider that begins so.
                    let is_there = known.contains(word) || word.ends_with('_') && known.iter().any(|k| k.starts_with(word));
                    assert!(!is_name || is_there, "{}/{file}: there is no `{word}`", s.name);
                }
            }
        }
    }

    /// What an agent isn't offered here it can't ask for.
    #[test]
    fn every_person_haircut_body_and_face_is_offered() {
        let tools = tools();
        for tool in ["character_new", "character_edit"] {
            let of = &tools.as_array().unwrap().iter().find(|t| t["name"] == tool).unwrap()["inputSchema"]["properties"];
            assert_eq!(of["person"]["enum"], json!(wundur_human::people::PEOPLE.map(|p| p.name)), "{tool}");
            assert_eq!(of["haircut"]["enum"], json!(wundur_human::people::HAIRCUTS.map(|h| h.name)), "{tool}");
            assert_eq!(of["body"]["enum"], json!(wundur_human::bodies::FIGURES.map(|b| b.name)), "{tool}");
        }
        let view = &tools.as_array().unwrap().iter().find(|t| t["name"] == "character_view").unwrap()["inputSchema"]["properties"];
        let faces = view["face"]["description"].as_str().unwrap();
        assert!(wundur_human::moods::MOODS.iter().all(|m| faces.contains(m.0)), "{faces}");
    }

    #[test]
    fn a_skill_is_read_without_the_window() {
        let got = call("/nowhere.sock", "", shipped_skills::TOOL, &json!({ "skill": "character-from-picture" }));
        assert_eq!(got["isError"], false);
        assert!(got["content"][0]["text"].as_str().unwrap().contains("character_options"));
        assert_eq!(call("/nowhere.sock", "", shipped_skills::TOOL, &json!({ "skill": "x" }))["isError"], true);
    }

    #[test]
    fn a_long_tool_of_the_persons_gets_longer_than_the_default() {
        remember_limits(&[json!({ "name": "render_film", "_meta": { "wundur/timeoutSecs": 3600 } }), json!({ "name": "quick", "_meta": { "wundur/timeoutSecs": 5 } })]);
        assert_eq!(limit_for("render_film"), std::time::Duration::from_secs(3600 + ASK_AND_SLACK));
        assert_eq!(limit_for("quick"), CALL_LIMIT);
        assert_eq!(limit_for("look_at_model"), CALL_LIMIT);
    }
}
