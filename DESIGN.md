---
name: Home Agents
description: A plain, familiar group chat for people and their AI agents, with solid surfaces and one petrol accent.
colors:
  ground: "#ffffff"
  ground-dark: "#11191a"
  side: "#f1f7f8"
  side-dark: "#182123"
  raised: "#ffffff"
  raised-dark: "#1e282b"
  bar: "#023f44"
  bar-dark: "#043338"
  on-bar: "#ecf6f6"
  ink: "#142023"
  ink-dark: "#e8eeef"
  ink-soft: "#4d5d60"
  ink-soft-dark: "#a9b5b7"
  line: "#dae1e2"
  line-dark: "#2e393b"
  field-line: "#738487"
  field-line-dark: "#69777b"
  chosen: "#cbeaeb"
  chosen-dark: "#213f42"
  bubble: "#e9f0f1"
  bubble-dark: "#232d30"
  mine: "#006972"
  mine-dark: "#085c64"
  on-mine: "#f9fdfd"
  accent: "#006972"
  accent-dark: "#6ccbd0"
  accent-deep: "#00545c"
  accent-deep-dark: "#8bdce1"
  on-accent: "#f9fdfd"
  on-accent-dark: "#031a1c"
  danger: "#ae1b24"
  danger-dark: "#faa29f"
  danger-wash: "#ffebe9"
  danger-wash-dark: "#482424"
  good: "#1d6839"
  good-dark: "#7ed49d"
  label-0-blue: "#0e5794"
  label-1-yellow: "#f4cd4b"
  on-label-1-yellow: "#2e220b"
  label-2-red: "#ac262c"
  label-3-brown: "#613f27"
  label-3-brown-dark: "#7e5232"
  label-4-green: "#22683b"
  label-5-orange: "#f39e4c"
  on-label-5-orange: "#341a09"
  label-6-slate: "#282f35"
  label-6-slate-dark: "#5f6770"
  label-7-purple: "#743981"
  on-label: "#f9fcfe"
typography:
  headline:
    fontFamily: '"Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif'
    fontSize: "22px"
    fontWeight: 650
    lineHeight: 1.25
  list-title:
    fontFamily: '"Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif'
    fontSize: "20px"
    fontWeight: 650
    lineHeight: 1.35
  title:
    fontFamily: '"Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif'
    fontSize: "17px"
    fontWeight: 650
    lineHeight: 1.35
  chat-name:
    fontFamily: '"Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif'
    fontSize: "16px"
    fontWeight: 650
    lineHeight: 1.25
  body:
    fontFamily: '"Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif'
    fontSize: "14px"
    fontWeight: 400
    lineHeight: 1.5
  strong:
    fontFamily: '"Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif'
    fontSize: "14px"
    fontWeight: 650
    lineHeight: 1.5
  button:
    fontFamily: '"Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif'
    fontSize: "14px"
    fontWeight: 600
    lineHeight: 1.5
  label:
    fontFamily: '"Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif'
    fontSize: "13px"
    fontWeight: 600
    lineHeight: 1.5
  preview:
    fontFamily: '"Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif'
    fontSize: "13px"
    fontWeight: 400
    lineHeight: 1.5
  small:
    fontFamily: '"Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif'
    fontSize: "12.5px"
    fontWeight: 400
    lineHeight: 1.5
  tag:
    fontFamily: '"Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif'
    fontSize: "12px"
    fontWeight: 600
    lineHeight: 1.65
  code:
    fontFamily: '"Cascadia Code", ui-monospace, "SF Mono", Consolas, monospace'
    fontSize: "13px"
    fontWeight: 400
    lineHeight: 1.55
rounded:
  corner: "4px"
  tile-xs: "5px"
  tile-s: "6px"
  small: "8px"
  tile-m: "9px"
  media: "10px"
  tile-l: "11px"
  round: "12px"
  bubble: "14px"
  newest: "17px"
components:
  button-main:
    backgroundColor: "{colors.accent}"
    textColor: "{colors.on-accent}"
    typography: "{typography.button}"
    rounded: "{rounded.small}"
    padding: "6px 14px"
    height: "34px"
  button-main-dark:
    backgroundColor: "{colors.accent-dark}"
    textColor: "{colors.on-accent-dark}"
    typography: "{typography.button}"
    rounded: "{rounded.small}"
    padding: "6px 14px"
    height: "34px"
  button-main-hover:
    backgroundColor: "{colors.accent-deep}"
    textColor: "{colors.on-accent}"
  button-plain:
    backgroundColor: "{colors.raised}"
    textColor: "{colors.ink}"
    typography: "{typography.button}"
    rounded: "{rounded.small}"
    padding: "6px 14px"
    height: "34px"
  button-quiet:
    textColor: "{colors.accent-deep}"
    typography: "{typography.button}"
    rounded: "{rounded.small}"
    padding: "3px 10px"
    height: "28px"
  button-danger:
    backgroundColor: "{colors.danger-wash}"
    textColor: "{colors.danger}"
    typography: "{typography.button}"
    rounded: "{rounded.small}"
    padding: "6px 14px"
    height: "34px"
  field:
    backgroundColor: "{colors.raised}"
    textColor: "{colors.ink}"
    typography: "{typography.body}"
    rounded: "{rounded.small}"
    padding: "6px 10px"
    height: "34px"
  chat-row:
    backgroundColor: "{colors.side}"
    textColor: "{colors.ink}"
    typography: "{typography.body}"
    rounded: "{rounded.small}"
    padding: "8px"
    height: "62px"
  chat-row-chosen:
    backgroundColor: "{colors.chosen}"
    textColor: "{colors.ink}"
  work-card:
    backgroundColor: "{colors.side}"
    textColor: "{colors.ink}"
    typography: "{typography.label}"
    rounded: "{rounded.small}"
    padding: "6px 10px 6px 8px"
    width: "164px"
  bubble-other:
    backgroundColor: "{colors.bubble}"
    textColor: "{colors.ink}"
    typography: "{typography.body}"
    rounded: "{rounded.bubble}"
    padding: "8px 13px"
  bubble-mine:
    backgroundColor: "{colors.mine}"
    textColor: "{colors.on-mine}"
    typography: "{typography.body}"
    rounded: "{rounded.bubble}"
    padding: "8px 13px"
  bubble-mine-dark:
    backgroundColor: "{colors.mine-dark}"
    textColor: "{colors.on-mine}"
    typography: "{typography.body}"
    rounded: "{rounded.bubble}"
    padding: "8px 13px"
  composer:
    backgroundColor: "{colors.raised}"
    textColor: "{colors.ink}"
    typography: "{typography.body}"
    rounded: "{rounded.round}"
    padding: "7px"
  card:
    backgroundColor: "{colors.raised}"
    textColor: "{colors.ink}"
    typography: "{typography.body}"
    rounded: "{rounded.round}"
    padding: "11px 15px"
    height: "68px"
  sheet:
    backgroundColor: "{colors.raised}"
    textColor: "{colors.ink}"
    typography: "{typography.body}"
    rounded: "{rounded.round}"
    padding: "18px 20px 20px"
    width: "460px"
  unread-count:
    backgroundColor: "{colors.accent}"
    textColor: "{colors.on-accent}"
    typography: "{typography.tag}"
    rounded: "{rounded.media}"
    padding: "0 6px"
    height: "20px"
---

# Design System: Home Agents

## Overview

**Creative North Star: "The Plain Group Chat"**

Home Agents looks like an ordinary group chat. Nobody has to learn it. A deep petrol bar holds the four places of the app. Beside it are a pale list and a white conversation. In the dark, the conversation is nearly black.

Nothing is there only to decorate. Every surface is solid and every colour has a job. The one thing an ordinary chat doesn't have is the work strip. It sits under the chat's name and shows which agent is waiting, working or done.

The values here come from the finished Windows app. The Android app (Jetpack Compose) and the iPhone and Mac app (SwiftUI) use the same look. Sizes are plain numbers: 1 is one px on Windows, one dp on Android and one pt on Apple systems.

| Same everywhere | Windows only |
|---|---|
| All colours, light and dark | Three columns side by side, and their widths |
| Bubble shapes, and your messages at the end edge | Every hover colour, and buttons that appear on hover |
| Square agents, round people, and their 8 colours | Window breakpoints |
| The work strip: its order, icons and words | Control heights made for a mouse |
| The words for every state | Segoe UI and Cascadia Code |
| Solid surfaces, corner radii, light and dark, right-to-left | Keyboard focus rings as drawn here |

The phone layouts are not designed yet. This file doesn't describe them.

**Key Characteristics:**

- Solid surfaces, one step of tone apart.
- One accent: petrol.
- Square agents and round people, each with one steady colour.
- The system's own typeface, in a small range of sizes.
- States written as words, with an icon in the work strip.
- Thin lines instead of shadows. Only things that float have a shadow.

## Colors

The neutrals lean slightly towards petrol, so the whole app feels like one material. Each role has a light and a dark value. All values are sRGB. The source is OKLCH in `apps/windows/ui/src/styles.css`.

### Primary

| Role | Light | Dark | Use |
|---|---|---|---|
| **Petrol** (`accent`) | #006972 | #6ccbd0 | Main button, unread count, selected tab line, focus ring, active composer border |
| **Deep Petrol** (`accent-deep`) | #00545c | #8bdce1 | Links, quiet buttons, "Working", "2 pending", hover on the main button |
| **On Petrol** (`on-accent`) | #f9fdfd | #031a1c | Text and icons on `accent` |
| **Your Bubble** (`mine`) | #006972 | #085c64 | Your own messages |
| **On Your Bubble** (`on-mine`) | #f9fdfd | #f9fdfd | Text in your own messages |
| **Petrol Bar** (`bar`) | #023f44 | #043338 | The navigation bar |
| **On the Bar** (`on-bar`) | #ecf6f6 | #ecf6f6 | Icons and names on the bar |
| **Chosen** (`chosen`) | #cbeaeb | #213f42 | The open chat, the picked mention, the details button while details are open |

In the dark, `accent` turns bright and its text turns dark. `mine` stays deep and its text stays light. They are two roles, so don't use one for the other.

### Neutral

| Role | Light | Dark | Use |
|---|---|---|---|
| **Ground** (`ground`) | #ffffff | #11191a | The conversation and the pages |
| **Side** (`side`) | #f1f7f8 | #182123 | The chat list, the details, work cards, code to copy |
| **Raised** (`raised`) | #ffffff | #1e282b | Fields, composer, cards, sheets, menus, plain buttons |
| **Bubble** (`bubble`) | #e9f0f1 | #232d30 | Messages from others |
| **Ink** (`ink`) | #142023 | #e8eeef | Text |
| **Soft Ink** (`ink-soft`) | #4d5d60 | #a9b5b7 | Times, hints, previews, placeholders, quiet icons |
| **Line** (`line`) | #dae1e2 | #2e393b | Lines between areas, card borders |
| **Field Line** (`field-line`) | #738487 | #69777b | Borders of fields, the composer and plain buttons |

### States

| Role | Light | Dark | Use |
|---|---|---|---|
| **Danger** (`danger`) | #ae1b24 | #faa29f | Text of problems and of buttons that remove something |
| **Danger Wash** (`danger-wash`) | #ffebe9 | #482424 | The surface behind that text |
| **Good** (`good`) | #1d6839 | #7ed49d | "Done" in the work strip |

### Agent and person colours

Every agent and every person has one of these 8 colours. It is the same in every app and every chat. The number comes from the id, by the rule AGT-8 in `docs/spec.md`. Only 3 and 6 change in the dark.

| Number | Name | Light | Dark | Letters |
|---|---|---|---|---|
| 0 | Blue | #0e5794 | #0e5794 | #f9fcfe |
| 1 | Yellow | #f4cd4b | #f4cd4b | #2e220b |
| 2 | Red | #ac262c | #ac262c | #f9fcfe |
| 3 | Brown | #613f27 | #7e5232 | #f9fcfe |
| 4 | Green | #22683b | #22683b | #f9fcfe |
| 5 | Orange | #f39e4c | #f39e4c | #341a09 |
| 6 | Slate | #282f35 | #5f6770 | #f9fcfe |
| 7 | Purple | #743981 | #743981 | #f9fcfe |

These colours are only for the tile or circle. They never colour a name, a bubble or a state.

### Fixed pairs

| Part | Light | Dark |
|---|---|---|
| Code block, surface | #1e2830 | #0a1015 |
| Code block, text | #e1e9ed | #e1e9ed |
| Copy button on code, surface | #3a444d | #3a444d |
| Copy button on code, text | #eff7fb | #eff7fb |
| Selected place on the bar | #2d6064 | #2f565a |
| Count on the bar, surface | #ecf6f6 | #ecf6f6 |
| Count on the bar, text | #02353a | #02353a |
| Dimming behind a sheet | #04191e at 38% | #000101 at 62% |
| Shadow colour (`shade`) | #0f252b at 20% | #000101 at 60% |

### Hover colours (Windows only)

The code lays a thin wash (`hover`: #3a5c60 at 7.5%, or #e0f3f5 at 7% in the dark) over a solid surface. These are the solid results.

| On | Light | Dark |
|---|---|---|
| Ground | #f0f3f3 | #1f282a |
| Side | #e4ebec | #263032 |
| Raised | #f0f3f3 | #2c3739 |
| Bar | #195055 | #1a464a |
| Danger Wash | #f7d0cd | #5f3433 |

The Ground result is also the resting surface of a quoted message, on every platform.

### Named Rules

**The Petrol Rule.** Petrol is only for place, your own messages and actions. Place means where you are: the bar, the open chat, the selected tab, the focus. The build also uses it for three signals: the unread count, "2 pending" and "Working". Don't add more.

**The Word Rule.** A state always has a word. Colour is never the only sign. In the work strip the word also has an icon, because the cards are small and read at a glance.

**The Contrast Rule.** Text has a contrast of at least 4.5:1. Field borders have at least 3:1. The lowest measured text pair at rest is 5.44 in light and 5.41 in dark: `ink-soft` on `chosen`. The lowest field border is 3.92 in light and 3.25 in dark, against `raised`. Under the mouse, the danger button goes down to 4.97 and 5.32.

## Typography

**Text font:** the system's own. On Windows: Segoe UI Variable Text, then Segoe UI.
**Code font:** Cascadia Code on Windows, then the system's own fixed-width font.

There is one text family. Size and weight do the work, not a second typeface. The phone sizes are not decided yet. Every app follows the text size set in the system.

### Hierarchy

| Role | Size | Weight | Line height | Use |
|---|---|---|---|---|
| **Headline** | 22 | 650 | 1.25 | Page names: Agents, Friends, Settings |
| **List title** | 20 | 650 | 1.35 | "Chats" above the list |
| **Title** | 17 | 650 | 1.35 | Sheet names, sections, empty states |
| **Chat name** | 16 | 650 | 1.25 | The name on top of a chat. One line, cut at its end |
| **Body** | 14 | 400 | 1.5 | Messages, fields, everything else |
| **Strong** | 14 | 650 | 1.5 | Names of senders, chats and agents |
| **Button** | 14 | 600 | 1.5 | All buttons with text |
| **Label** | 13 | 600 | 1.5 | Field names |
| **Preview** | 13 | 400 | 1.5 | Last message in the list, quoted messages |
| **Small** | 12.5 | 400 | 1.5 | Times, hints, the line under a chat's name |
| **Tag** | 12 | 400 or 600 | 1.3 to 1.65 | Names on the bar, counts, states in the work strip |
| **Code** | 13 | 400 | 1.55 | Code blocks. Inline code is 0.92 of its text |

- Headings inside a message are 19, 17 and 15.
- A message is at most 72 characters wide. An explanation in Settings is at most 62.
- Times and counts use digits of equal width.
- 650 is a variable weight. Where the font doesn't have it, use semibold (600).

## Layout

Space is tight but regular. Parts that belong together are 4 to 9 apart. Separate parts are 14 to 20 apart. The conversation has 20 at both sides.

### Same everywhere

- The chat has this order, from the top: name, work strip, messages, composer.
- Other people's and agents' messages start at the start edge, beside their tile. Yours sit at the end edge, without a tile.
- Messages from one sender within 5 minutes stay together. They are 4 apart, and only the first has the tile, the name and the time. Otherwise the space is 14.
- A new day has its name in the middle: Today, Yesterday, a weekday, then a date.
- Everything mirrors in right-to-left languages. Use start and end, never left and right. A name in the other direction still starts beside its tile. Code always runs left to right.

### Windows only

- **Columns:** bar 72, chat list 280, then the conversation. The details open as a column of 312 at the end.
- **Window:** opens at 1180 by 760. The smallest is 720 by 520.
- **Below 1040:** the details lie over the conversation.
- **Below 860:** the list narrows to 232, and the details take the place of the conversation.
- **Widths:** messages and composer at most 820, pages at most 760, both in the middle. The first-agent panel is at most 500.
- **Top rows:** 60 high in the list, the chat and the details, so their lines meet.
- **Rows:** a chat 62, an agent card 68, a member 36, a line in Settings 42.
- **Controls:** buttons and fields 34, quiet buttons 28, icon buttons 34 by 34. These are for a mouse.

## Elevation & Depth

The app is flat. Tone and thin lines separate areas: `side` for lists, `ground` for the conversation, `raised` for what you fill in or pick up. Lines are 1 thick.

### Shadow Vocabulary

Only parts that float over others have a shadow. Each also has a 1 thick outline in `line`. The details have that line only at their start edge.

- **Newest button** (`0 3px 10px` in `shade`): the button that returns to the last message.
- **Mention menu** (`0 8px 24px -4px` in `shade`): the menu over the composer.
- **Sheet** (`0 18px 48px -8px` in `shade`): dialogs, over the dimmed window.
- **Details over the chat** (`-10px 0 24px -10px` in `shade`): Windows only, below 1040. It mirrors in right-to-left.

### Motion

Motion shows a change and then stops. `ease` is `cubic-bezier(0.2, 0.8, 0.2, 1)`.

- Colour changes under the mouse: 150 ms. Message buttons fade in 120 ms.
- A pressed button shrinks to 0.97.
- A sheet comes up by 10 and fades in: 200 ms, `ease`.
- A new card in the work strip comes down by 10: 200 ms, ease-out. A card that changes place slides there: 240 ms, `ease`.
- The message you jump to gets a ring of 6 in petrol at 34%. It fades in 1200 ms.
- Loading rows fade to 45% and back, 1400 ms each way.
- With reduced motion, nothing moves or fades. The ring stays still.

### Named Rules

**The Solid Rule.** Every surface is solid. There is no glass, no blur and no see-through panel, on any platform. The dimming behind a sheet is a plain colour without blur.

## Shapes

Corners are gently round. Big parts are rounder than small ones.

| Part | Radius |
|---|---|
| Sheets, cards, panels, composer, menus | 12 |
| Buttons, fields, chat rows, work cards, problems | 8 |
| Message bubble | 14 |
| The bubble corner beside its sender | 4 |
| Code blocks, pictures | 10 |
| Unread count | 10, at 20 high |
| Newest button | 17, at 34 high |

**Bubbles.** The first bubble of a group has one corner of 4: the top start corner for others, the top end corner for you. The bubbles after it have 14 on all corners. There is no tail.

**Tiles and circles.** An agent is a square with round corners. A person is a full circle. Both hold one or two capital letters in weight 650: the first letters of the first and last word, or the first two letters of a single word.

| Size | Side | Agent radius | Letters | Where |
|---|---|---|---|---|
| Extra small | 19 | 5 | 11, one letter | Up to three together, for a chat with several others |
| Small | 24 | 6 | 10.5 | Work strip, members, menus, tasks |
| Medium | 36 | 9 | 13 | Messages, chat list |
| Large | 44 | 11 | 16 | Agent and friend cards |

**App icon.** On a canvas of 1024: a petrol square (#006972) of 896 with radius 204. On it is a white speech bubble with an orange square (#f39e4c, side 180, radius 44) and a dark petrol circle (#023f44, radius 92). An agent and a person share one conversation.

### Named Rules

**The Two Shapes Rule.** Agents are square and people are round, everywhere and at every size. The word "Agent" also stands beside an agent's name in a chat.

## Components

### Buttons

Plain and clear. The text says what happens. Radius 8, padding 6 by 14, 34 high, text 14 in weight 600. An icon is 16, with 7 between it and the text.

- **Main:** `accent` with `on-accent`. For the main action of a view or sheet.
- **Plain:** `raised` with a `field-line` border. For other actions.
- **Quiet:** no surface, `accent-deep` text, 28 high, padding 3 by 10. In rows that repeat, the text is `ink-soft` in weight 500.
- **Danger:** `danger-wash` with `danger` text. To remove, delete or report.
- **Icon button:** 34 by 34, icon 18 in `ink-soft`. Its name shows as a tip and is read aloud.
- **Disabled:** 55% strength. An icon button has 50%.
- **Focus:** an outline of 2 in `accent`, 2 away from the part.
- **Hover (Windows only):** main turns to `accent-deep`. The others take the hover colour of their surface.

Anything that can't be undone asks first, in a sheet. It has Cancel and a danger button that repeats the action, such as "Remove agent".

### Fields

The name is above the field, and a hint is below it. `raised` surface, `field-line` border of 1, radius 8, padding 6 by 10, 34 high. Placeholders are `ink-soft`. A list to choose from has an arrow at its end. Checkboxes are the system's own, in petrol, 17 on Windows.

A problem is a sentence in `danger` on `danger-wash`, padding 8 by 11. It appears near what caused it. Where it helps, "Try again" stands beside it.

### Navigation

Four places, in this order: Chats, Agents, Friends, Settings. Each has an icon and its name.

On Windows this is the petrol bar at the start edge. Icons are 21 and names 12. Settings is at the bottom. The current place has a lighter petrol surface and weight 600. New friend requests show as a count on Friends.

### Chat row

A tile of 36, then the name and time, then the last message and any signals. In a group, the message starts with its sender: "Writer: Done." Your own starts with "You:". The open chat has the `chosen` surface. "2 pending" means two agents still have to answer. The petrol count is the number of unread messages, up to "99+".

### Work strip

The signature part. It is under the chat's name in every chat that has an agent. It answers one question: who has the work?

Each agent with work has a card: tile of 24, name in 13 weight 600, then icon, word and time. The card is `side` with a `line` border and radius 8. On Windows it is 164 wide, with 8 between cards.

| Word | Icon | Colour | Time |
|---|---|---|---|
| **Waiting** | Hourglass | `ink-soft` | How long ago it was asked |
| **Working** | Filled play triangle | `accent-deep`, weight 600 | How long ago it read the message |
| **Done** | Check mark | `good` | The clock time of the answer |

- The order is always Waiting, Working, Done.
- Only whole cards show. If there is no room, done work gives up its place first.
- "1 more" opens a sheet called "Who has the work" with every card and its request.
- Choosing a card goes to the answer, or to the request if there is no answer yet.
- Without work, the strip says who will get your next message, such as "Every agent gets your messages."

### Messages

Above the bubble are the name in weight 650, "Agent" for an agent, and the time. Your own say "You". The bubble has padding 8 by 13. Others use `bubble`, you use `mine`.

- A quoted message is one line above the bubble, on the hover colour of Ground, radius 8.
- Inline code and quotes in a message have the text colour at 8% behind them.
- A file is a small `raised` card with an icon, its name, its size and a download icon. A picture is at most 380 by 300, above its file card.
- A recalled message says "Message recalled" in `ink-soft` italics, without a bubble. Recall asks first, because it can't be undone.
- On Windows, Reply and Recall appear beside the bubble on hover or keyboard focus. Their space is always kept, so nothing moves. Without a mouse, both must still be reachable. How is not decided yet.

### Composer

One solid box: attach at the start, text in the middle, Send at the end. `raised`, `field-line` border, radius 12, padding 7. While you write, the border is `accent` and 2 thick. It grows with the text, to 190 on Windows. Send has an icon and its word.

Typing @ opens the mention menu. Each row has a tile or circle, a name, and the word "Agent" or "Person". In a chat you only watch, a sentence takes the composer's place.

### Details

What a chat holds besides its messages: four tabs called About, Tasks, Notes and Files. The surface is `side`. The selected tab has `ink` text in weight 600 and a line of 2 in `accent`. The others are `ink-soft`. A finished task is `ink-soft` and struck through, and its status says Done.

### Cards and sheets

An agent or friend has a card: `raised`, `line` border, radius 12, padding 11 by 15, tile of 44. A sheet is `raised` with radius 12, at most 460 wide, or 600 for longer content. Its name and a Close button are on top, and its actions are at the end below.

### Words for states

Use exactly these words in every app.

| Where | Words |
|---|---|
| Work strip | Waiting, Working, Done |
| Chat list | "2 pending" |
| Agent | Active now (seen in the last 5 minutes), "Last active 12 min ago", "Connected, not heard from yet", Disconnected |
| Agent on this computer | "On this computer", "Switched off", "Can't answer" |
| Task | To do, Doing, Done |
| File | Uploading |
| Copy button | Copy, then Copied with a check mark |
| Message | "Message recalled" |
| No connection | "Connecting again. New messages will appear once it's back." with a crossed-out Wi-Fi icon |
| Short times | now, 5 min, 3 h, 2 d |

Icons are simple outlines, 18 in size with a stroke of 1.9 on a grid of 24. Agent states, task states, "2 pending" and problems are words without an icon.

## Do's and Don'ts

### Do:

- **Do** keep every surface solid, on every platform.
- **Do** use petrol only for place, your own messages and actions.
- **Do** give every state a word, and an icon too in the work strip.
- **Do** draw agents as squares and people as circles, with the colour from AGT-8.
- **Do** keep text at 4.5:1 or more and field borders at 3:1 or more, in light and dark.
- **Do** use `field-line` for the border of anything you type in, and `line` only to separate.
- **Do** follow the system: light or dark, text size, more contrast, reduced motion. With more contrast, `ink-soft` becomes `ink` and `line` becomes `field-line`.
- **Do** use each platform's own standard controls, in these colours.
- **Do** write short sentences that say what an action does and what happens next.

### Don't:

- **Don't** use glass, blur or see-through panels, even where the platform offers them as its default.
- **Don't** show a state by colour alone.
- **Don't** use the 8 agent and person colours for anything but tiles and circles.
- **Don't** use `accent` for your own bubble in the dark. Use `mine`.
- **Don't** put a shadow on a card, a row or a bubble. Only floating parts have one.
- **Don't** hide an action behind hover where there is no mouse.
- **Don't** copy the Windows columns or mouse sizes to a phone.
