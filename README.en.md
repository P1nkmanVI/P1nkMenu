<p align="center"><img src="images/p1nkmenu/Dueto.png" width="100%" alt="P1nkMenu Dueto · PikmanVI"></p>

<p align="center"><a href="README.md"><b>Português (BR)</b></a>　·　<a href="README.en.md">English</a>　·　<a href="README.zh-CN.md">简体中文</a></p>

# P1nkMenu · Single-player trainer for Windows

<p align="center"><b>14</b> categories　 · 　<b>45</b> submenus　 · 　<b>362</b> options in the full project</p>

P1nkMenu opens on **Player**. Pick a category on the left and adjust options on the right. Switching categories remembers your last position while the menu is open.

> [!IMPORTANT]
> **Complete version.** The source here builds the same core as the one in **Releases**, with every module on. To play, download the release zip and run `Instalar.ps1`.

## Explore Dueto

![P1nkMenu · Dueto](images/p1nkmenu/menu-en.png)

Tap and release **L1 / R1** or **LB / RB** to switch categories. A pink dot indicates an active feature. Switches show state, arrows run actions and chevrons open pages.

Search for **car** by typing directly or using the on-screen controller keyboard. Contextual actions appear when a valid target is available, such as a nearby vehicle.

![P1nkMenu · Display and languages](images/p1nkmenu/extras-en.png)

## All 14 categories

| # | Category | What you can find |
| --- | --- | --- |
| 01 | **Player** | Manage health, armor, stamina and focus. Open **Movement** for flight settings. **Heal** appears when you are hurt. |
| 02 | **Powers** | Pair Super jump with Explosive landing. Try Hulk mode, super strength, shockwaves, a force field or walking on water. |
| 03 | **Troll & Chaos** | Trigger an alien invasion or meteor shower. Set the event radius under **Range & limits**. Start with one effect at a time. |
| 04 | **Weapons** | Organize loadouts, inventory and ammunition. **Special effects** is also available from Powers. |
| 05 | **Vehicles** | Spawn a vehicle, then change its appearance and tuning separately. **My vehicles** groups garage options. |
| 06 | **Character** | Switch protagonists, try other models and animals, or adjust clothing, body, dances and emotes. Read wardrobe warnings first. |
| 07 | **People** | Find nearby NPCs, manage bodyguards and choose models, quantities and actions for saved characters. |
| 08 | **World** | Set weather and time, freeze the clock or adjust traffic. Interiors, maps, props and markers share this section. |
| 09 | **Police** | Manage wanted and suspicion levels. Clearing an existing level and locking future changes are separate actions. |
| 10 | **Teleport** | Travel to a waypoint, mission objective, coordinates or saved position. Return to your last position from this page. |
| 11 | **Progress** | Review money, stats, training, consumables, relationship and protagonist profiles. Back up your save before persistent changes. |
| 12 | **Story** | Find mission, checkpoint and cutscene options. Intro controls depend on the launcher. |
| 13 | **Camera** | Try free camera, field of view and first person. Hide the HUD for a picture and restore indicators afterwards. |
| 14 | **Menu** | Choose language, screen corner, scale, opacity and controls. **All values** collects numeric settings across categories. |

## Default controls

| Action | Keyboard | Xbox | PlayStation |
| --- | --- | --- | --- |
| Open or close | F8 | RB + ← | R1 + ← |
| Move | ↑ ↓ | ↑ ↓ | ↑ ↓ |
| Select | → / Enter | A | ✕ |
| Back | ← / Backspace | B | ◯ |
| Switch category | Sidebar | LB / RB | L1 / R1 |

In controller search, use **X / □** to delete, **Y / △** for space and the shoulder buttons to change results. On a keyboard, **Enter** runs the result and **Esc** cancels.

## Display and languages

The **424 × 562 px** panel at 1080p scales with screen height. Prompts follow your last input. Languages include Brazilian Portuguese, English, Spanish, French, Italian, Russian, Turkish, Ukrainian and Simplified or Traditional Chinese.

## Development

In the folder containing Cargo.toml, use stable Rust with 2024 edition support and a Windows x64 toolchain.

~~~powershell
cargo test --release --locked
cargo build --release --locked
~~~

**core** contains the UI and features, **loader** the loader, and **translations** the language files. `core/data/1.0.2.1` holds the complete technical values (public.tsv and private.tsv). The name catalogs (vehicles, people, objects) ship in the `dados` folder of the release zip, not in this repository.

## Before testing

Single player only. Back up your save before changing garage, wardrobe, missions or progress. When reporting an issue, include the version, input device and menu path. Redact personal information from logs.

## Author and license

**P1nkMenu · PikmanVI**  
**worldsmith by worldsmithh** and the worldsmith contributors · Original banner and logo art by **Cavs**.  
Translations · GCSC666, sysrootix, KingAlcatraz. Research tools · [openrage](https://github.com/ragetools/openrage) (MIT), community index and native databases.  
[GPL-3.0-or-later](LICENSE) · [NOTICE.md](NOTICE.md) · [GitHub](https://github.com/P1nkmanVI/P1nkMenu)
